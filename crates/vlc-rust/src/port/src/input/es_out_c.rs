//! Pure-Rust port of `videolan/vlc` `src/input/es_out.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/input/es_out.c` (and `src/input/es_out.h`, `include/vlc_es_out.h`)
//! - Copyright (C) 2003-2019 VLC authors, VideoLAN and Videolabs SAS
//! - Authors: Laurent Aimar, Jean-Paul Saman, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the input elementary stream output (`es_out_t` / `vlc_input_es_out`),
//! managing programs (PCR, clock sources, EPG/meta), elementary stream track lifecycle,
//! track selection policies (auto, exclusive, simultaneous, partial, language prefs),
//! preroll and buffering state machines, pause/rebuffering/rate/jitter synchronization,
//! and stream track metadata formatting.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Sentinel tick representing unset per-track delay (falls back to category delay).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Maximum total input PTS delay cap (`INPUT_PTS_DELAY_MAX`, 60 seconds).
pub const INPUT_PTS_DELAY_MAX: VlcTick = vlc_tick_from_sec(60);

/// High-watermark for extra buffering FIFO size (`10 MiB`, or `512 KiB` when memory-optimized).
pub const EXTRA_BUFFERING_LEVEL_HIGH: usize = 10 * 1024 * 1024;
pub const EXTRA_BUFFERING_LEVEL_HIGH_OPT_MEM: usize = 512 * 1024;

/// Default minimum sleep interval during decoder drain wait (20 ms).
pub const DRAIN_SLEEP_STEP: VlcTick = vlc_tick_from_ms(20);

/// Block flags mirrored from `<vlc_block.h>` / `<vlc_frame.h>`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 1;
pub const BLOCK_FLAG_PREROLL: u32 = 1 << 2;

/// ES priority thresholds mirrored from `<vlc_es.h>`.
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -2;
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_MIN: i32 = 0;

/// ES output operational mode (`enum es_out_mode_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutMode {
    /// Do not select any ES.
    #[default]
    None,
    /// Select all ES (e.g. for stream output).
    All,
    /// Automatic selection of best audio/video/SPU tracks.
    Auto,
    /// Select only programs listed in `--programs`.
    Partial,
    /// Mark `es_out` as terminated.
    End,
}

/// ES selection policy within a category (`enum es_out_policy_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutPolicy {
    /// Enforce single ES selection per category.
    #[default]
    Exclusive = 0,
    /// Allow multiple ES selected simultaneously per category.
    Simultaneous = 1,
    /// Exclusive by default, simultaneous when multiple track IDs are requested.
    Auto = 2,
}

/// Master clock source (`enum vlc_clock_master_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ClockMasterSource {
    #[default]
    Auto,
    Audio,
    Input,
    Monotonic,
}

/// Mouse pause policy (`enum vlc_mouse_pause_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MousePausePolicy {
    Disabled,
    #[default]
    ImmediatePauseOnReleased,
}

/// Video output order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Input mode (`enum input_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Input playback state (`input_state_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputState {
    #[default]
    Init,
    Opening,
    Playing,
    Pause,
    End,
    Error,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    LeftTop = 1,
    RightBottom = 2,
    TopRight = 3,
    BottomLeft = 4,
    BottomRight = 5,
    LeftBottom = 6,
    RightTop = 7,
}

impl VideoOrientation {
    pub const fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::LeftTop => "Left top",
            Self::RightBottom => "Right bottom",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
            Self::LeftBottom => "Left bottom",
            Self::RightTop => "Right top",
        }
    }
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
}

impl ColorPrimaries {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undef => "Undefined",
            Self::Bt601_525 => "ITU-R BT.601 (525 lines, 60 Hz)",
            Self::Bt601_625 => "ITU-R BT.601 (625 lines, 50 Hz)",
            Self::Bt709 => "ITU-R BT.709",
            Self::Bt2020 => "ITU-R BT.2020",
            Self::DciP3 => "DCI/P3 D65",
            Self::Bt470M => "ITU-R BT.470 M",
        }
    }
}

/// Color transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl TransferFunc {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undef => "Undefined",
            Self::Linear => "Linear",
            Self::Srgb => "sRGB",
            Self::Bt470Bg => "ITU-R BT.470 BG",
            Self::Bt470M => "ITU-R BT.470 M",
            Self::Bt709 => "ITU-R BT.709",
            Self::SmpteSt2084 => "SMPTE ST2084 (PQ)",
            Self::Smpte240 => "SMPTE 240M",
            Self::Hlg => "Hybrid Log-Gamma",
        }
    }
}

/// YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl ColorSpace {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undef => "Undefined",
            Self::Bt601 => "ITU-R BT.601",
            Self::Bt709 => "ITU-R BT.709",
            Self::Bt2020 => "ITU-R BT.2020",
        }
    }
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

impl ColorRange {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undef => "Undefined",
            Self::Full => "Full",
            Self::Limited => "Limited",
        }
    }
}

/// Chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

impl ChromaLocation {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Undef => "Undefined",
            Self::Left => "Left",
            Self::Center => "Center",
            Self::TopLeft => "Top Left",
            Self::TopCenter => "Top Center",
            Self::BottomLeft => "Bottom Left",
            Self::BottomCenter => "Bottom Center",
        }
    }
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

impl MultiviewMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mode2D => "2D",
            Self::StereoSbs => "Side-By-Side",
            Self::StereoTb => "Top-Bottom",
            Self::StereoRow => "Row Sequential",
            Self::StereoCol => "Column Sequential",
            Self::StereoFrame => "Frame Sequential",
            Self::StereoCheckerboard => "Checkboard",
        }
    }
}

/// Spherical video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 2,
}

impl ProjectionMode {
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::Rectangular => None,
            Self::Equirectangular => Some("Equirectangular"),
            Self::CubemapLayoutStandard => Some("Cubemap"),
        }
    }
}

/// Viewpoint pose (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ViewpointPose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for ViewpointPose {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Mastering display color volume (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringMetadata {
    /// Gx, Gy, Bx, By, Rx, Ry in 0.00002 units (`1 / 50000`).
    pub primaries: [u16; 6],
    /// White point Wx, Wy in 0.00002 units (`1 / 50000`).
    pub white_point: [u16; 2],
    /// Max luminance in 0.0001 cd/m^2 units.
    pub max_luminance: u32,
    /// Min luminance in 0.0001 cd/m^2 units.
    pub min_luminance: u32,
}

/// Content light level info (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format subset (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
    pub chroma_location: ChromaLocation,
    pub multiview_mode: MultiviewMode,
    pub multiview_right_eye_first: bool,
    pub projection_mode: ProjectionMode,
    pub pose: ViewpointPose,
    pub mastering: MasteringMetadata,
    pub lighting: ContentLightLevel,
}

/// Audio replay gain (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioReplayGain {
    pub pb_gain: [bool; 2],
    pub pf_gain: [f32; 2],
    pub pb_peak: [bool; 2],
    pub pf_peak: [f32; 2],
}

pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// Audio format subset (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u16,
    pub bitspersample: u16,
}

/// Subtitle format subset (`subs_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubsFormat {
    pub encoding: Option<String>,
    pub cc_channel: i32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra_languages: Vec<(String, String)>,
    pub audio_replay_gain: AudioReplayGain,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            group: 0,
            priority: ES_PRIORITY_MIN,
            bitrate: 0,
            language: None,
            description: None,
            extra_languages: Vec::new(),
            audio_replay_gain: AudioReplayGain::default(),
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            subs: SubsFormat {
                encoding: None,
                cc_channel: -1,
            },
        }
    }
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed_buttons: u32,
}

pub const MOUSE_BUTTON_LEFT: u32 = 1 << 0;

impl VlcMouse {
    pub fn has_dragged(&self, new_mouse: &Self) -> bool {
        (self.pressed_buttons & MOUSE_BUTTON_LEFT) != 0
            && (self.x != new_mouse.x || self.y != new_mouse.y)
    }

    pub fn has_released(&self, new_mouse: &Self, button: u32) -> bool {
        (self.pressed_buttons & button) != 0 && (new_mouse.pressed_buttons & button) == 0
    }
}

/// EPG event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpgEvent {
    pub id: u32,
    pub start: i64,
    pub duration: u32,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
}

/// Electronic Program Guide (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcEpg {
    pub id: u32,
    pub source_id: i32,
    pub name: Option<String>,
    pub present: bool,
    pub current: Option<VlcEpgEvent>,
    pub events: Vec<VlcEpgEvent>,
}

/// Opaque ES identifier propagated via input ES events (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub i_id: i32,
    pub i_cat: EsCategory,
    pub source_id: usize,
    pub stable: bool,
    pub str_id: String,
}

impl VlcEsId {
    pub fn input_id(&self) -> i32 {
        self.i_id
    }

    pub fn is_str_id_stable(&self) -> bool {
        self.stable
    }

    pub fn str_id(&self) -> &str {
        &self.str_id
    }

    pub fn category(&self) -> EsCategory {
        self.i_cat
    }

    pub fn source_id(&self) -> usize {
        self.source_id
    }
}

/// Input source descriptor (`input_source_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSource {
    pub id: usize,
    pub str_id: Option<String>,
    pub auto_id: i32,
    pub auto_selected: bool,
    pub normal_time: VlcTick,
}

impl InputSource {
    pub fn new(id: usize, str_id: Option<String>, auto_selected: bool) -> Self {
        Self {
            id,
            str_id,
            auto_id: 0,
            auto_selected,
            normal_time: VLC_TICK_0,
        }
    }

    pub fn get_new_auto_id(&mut self) -> i32 {
        let id = self.auto_id;
        self.auto_id = self.auto_id.saturating_add(1);
        id
    }
}

/// ES event action (`enum vlc_input_event_es_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EsEventAction {
    Added,
    Deleted,
    Selected,
    Unselected,
    Updated,
}

/// Events emitted by `EsOutSys` to the input thread.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutEvent {
    Es {
        action: EsEventAction,
        id: VlcEsId,
        title: String,
        fmt: EsFormat,
        forced: bool,
        vout_order: VoutOrder,
    },
    ProgramAdd {
        id: i32,
        title: Option<String>,
    },
    ProgramDel {
        id: i32,
    },
    ProgramSelect {
        id: i32,
    },
    ProgramUpdated {
        id: i32,
        title: String,
    },
    ProgramScrambled {
        id: i32,
        scrambled: bool,
    },
    Cache {
        level: f64,
    },
    Times {
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    },
    State {
        state: InputState,
        date: VlcTick,
    },
    Meta,
    MetaInfo,
    MetaEpg,
    MouseLeft,
    VbiPage {
        page: u32,
    },
    VbiTransparency {
        transparent: bool,
    },
    OutputClock {
        id: VlcEsId,
        master: bool,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    },
}

/// Decoder state tracked per selected ES (`vlc_input_decoder_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DecoderState {
    pub handle: u64,
    pub is_record: bool,
    pub cat: EsCategory,
    pub paused: bool,
    pub pause_date: VlcTick,
    pub waiting: bool,
    pub drained: bool,
    pub empty: bool,
    pub rate: f32,
    pub delay: VlcTick,
    pub fifo_size: usize,
    pub frames_received: usize,
    pub last_frame_flags: u32,
    pub vbi_page: i32,
    pub vbi_opaque: bool,
    pub fade_out: VlcTick,
    pub overlays: BTreeMap<usize, Vec<u8>>,
    pub next_overlay_channel: usize,
    pub next_frame_requests: usize,
    pub prev_frame_requests: usize,
}

impl DecoderState {
    fn new(handle: u64, cat: EsCategory, is_record: bool) -> Self {
        Self {
            handle,
            is_record,
            cat,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            waiting: false,
            drained: false,
            empty: true,
            rate: 1.0,
            delay: 0,
            fifo_size: 0,
            frames_received: 0,
            last_frame_flags: 0,
            vbi_page: -1,
            vbi_opaque: true,
            fade_out: 0,
            overlays: BTreeMap::new(),
            next_overlay_channel: 0,
            next_frame_requests: 0,
            prev_frame_requests: 0,
        }
    }
}

/// Per-program input clock state (`input_clock_t` + `vlc_clock_main_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ProgramClockState {
    pub stream_start: Option<VlcTick>,
    pub system_start: Option<VlcTick>,
    pub last_stream: Option<VlcTick>,
    pub last_system: Option<VlcTick>,
    pub system_origin: Option<VlcTick>,
    pub rate: f32,
    pub jitter_delay: VlcTick,
    pub cr_average: i32,
    pub input_dejitter: VlcTick,
    pub output_dejitter: VlcTick,
    pub paused: bool,
    pub pause_date: VlcTick,
    pub has_input_master: bool,
    pub has_input_slave: bool,
    pub first_pcr: Option<(VlcTick, VlcTick)>,
}

impl ProgramClockState {
    fn new(rate: f32) -> Self {
        Self {
            stream_start: None,
            system_start: None,
            last_stream: None,
            last_system: None,
            system_origin: None,
            rate,
            jitter_delay: 0,
            cr_average: 0,
            input_dejitter: 0,
            output_dejitter: 0,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            has_input_master: false,
            has_input_slave: false,
            first_pcr: None,
        }
    }

    pub fn reset(&mut self) {
        self.stream_start = None;
        self.system_start = None;
        self.last_stream = None;
        self.last_system = None;
        self.system_origin = None;
        self.first_pcr = None;
    }

    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        if self.paused && !paused && self.pause_date != VLC_TICK_INVALID {
            let delta = date.saturating_sub(self.pause_date);
            if let Some(ref mut s) = self.system_start {
                *s = s.saturating_add(delta);
            }
            if let Some(ref mut s) = self.last_system {
                *s = s.saturating_add(delta);
            }
        }
        self.paused = paused;
        self.pause_date = date;
    }

    pub fn set_jitter(&mut self, delay: VlcTick, cr_average: i32) {
        self.jitter_delay = delay;
        self.cr_average = cr_average;
        self.input_dejitter = delay;
    }

    pub fn get_state(&self) -> Option<(VlcTick, VlcTick, VlcTick, VlcTick)> {
        let stream_start = self.stream_start?;
        let system_start = self.system_start?;
        let stream_dur = self.last_stream.unwrap_or(stream_start) - stream_start;
        let system_dur = self.last_system.unwrap_or(system_start) - system_start;
        Some((stream_start, system_start, stream_dur, system_dur))
    }

    pub fn get_buffering_duration(&self) -> Option<(VlcTick, VlcTick)> {
        let (_, _, stream_dur, system_dur) = self.get_state()?;
        Some((stream_dur, system_dur))
    }

    pub fn get_system_duration(&self, system_now: VlcTick) -> VlcTick {
        match self.system_start {
            Some(start) => system_now.saturating_sub(start),
            None => 0,
        }
    }

    pub fn update(
        &mut self,
        can_pace_control: bool,
        buffering: bool,
        _extra_buffering_allowed: bool,
        pcr: VlcTick,
        system_now: VlcTick,
    ) -> VlcTick {
        if self.stream_start.is_none() {
            self.stream_start = Some(pcr);
            self.system_start = Some(system_now);
        }
        self.last_stream = Some(pcr);
        self.last_system = Some(system_now);

        if buffering || can_pace_control {
            return 0;
        }
        let stream_dur = pcr - self.stream_start.unwrap_or(pcr);
        let system_dur = system_now - self.system_start.unwrap_or(system_now);
        let expected_system = ((stream_dur as f64) / (self.rate.max(0.001) as f64)) as i64;
        system_dur - expected_system - self.jitter_delay
    }

    pub fn get_wakeup(&self, system_now: VlcTick) -> VlcTick {
        let Some(stream_start) = self.stream_start else {
            return 0;
        };
        let Some(system_start) = self.system_start else {
            return 0;
        };
        let last_stream = self.last_stream.unwrap_or(stream_start);
        let stream_dur = last_stream - stream_start;
        let target_system = system_start
            .saturating_add(((stream_dur as f64) / (self.rate.max(0.001) as f64)) as i64)
            .saturating_sub(self.jitter_delay);
        if target_system > system_now {
            target_system
        } else {
            0
        }
    }
}

/// Program context (`es_out_pgrm_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsOutPgrm {
    pub source_id: usize,
    pub id: i32,
    pub es_count: usize,
    pub selected: bool,
    pub scrambled: bool,
    pub clock: ProgramClockState,
    pub master_es_clock_id: Option<u64>,
    pub active_clock_source: ClockMasterSource,
    pub last_pcr: VlcTick,
    pub meta: Option<VlcMeta>,
}

/// Elementary stream entry (`es_out_id_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsOutId {
    pub handle: u64,
    pub id: VlcEsId,
    pub pgrm_key: Option<(usize, i32)>,
    pub scrambled: bool,
    pub channel: usize,
    pub rc: usize,
    pub pos: usize,
    pub fmt: EsFormat,
    pub fmt_out: EsFormat,
    pub language: Option<String>,
    pub language_code: Option<String>,
    pub title: Option<String>,
    pub terminated: bool,
    pub forced: bool,
    pub dec: Option<DecoderState>,
    pub dec_record: Option<DecoderState>,
    pub clock_id: Option<u64>,
    pub master: bool,
    pub pts_level: VlcTick,
    pub delay: VlcTick,
    pub sub_es_handles: Vec<u64>,
    pub master_handle: Option<u64>,
    pub is_slave: bool,
    pub oldmouse: VlcMouse,
    pub mouse_being_dragged: bool,
}

impl EsOutId {
    pub fn is_selected(&self) -> bool {
        self.dec.is_some()
    }

    pub fn effective_fmt(&self) -> &EsFormat {
        if self.fmt_out.cat != EsCategory::Unknown {
            &self.fmt_out
        } else {
            &self.fmt
        }
    }
}

/// Category-specific ES properties (`es_out_es_props_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsOutEsProps {
    pub count: usize,
    pub main_es: Option<u64>,
    pub policy: EsOutPolicy,
    pub autoselect: bool,
    pub str_ids: Option<String>,
    pub demux_id: i32,
    pub channel: i32,
    pub languages: Vec<String>,
}

impl EsOutEsProps {
    pub fn new(
        autoselect: bool,
        default_policy: EsOutPolicy,
        str_ids: Option<String>,
        channel: i32,
        langs: Option<&str>,
        input_type: InputType,
    ) -> Self {
        let languages = if input_type != InputType::Preparsing {
            langs.map(language_split).unwrap_or_default()
        } else {
            Vec::new()
        };
        Self {
            count: 0,
            main_es: None,
            policy: default_policy,
            autoselect: autoselect,
            str_ids: str_ids.filter(|s| !s.is_empty()),
            demux_id: -1,
            channel,
            languages,
        }
    }
}

/// Configuration options read from VLC variables at `input_EsOutNew`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsOutConfig {
    pub input_type: InputType,
    pub rate: f32,
    pub clock_master: String,
    pub mouse_pause_policy: String,
    pub program: i32,
    pub programs_filter: Option<String>,
    pub video_enabled: bool,
    pub audio_enabled: bool,
    pub spu_enabled: bool,
    pub sout_active: bool,
    pub sout_video: bool,
    pub sout_audio: bool,
    pub sout_spu: bool,
    pub sout_synchronous: bool,
    pub video_track_id: Option<String>,
    pub video_track: i32,
    pub audio_track_id: Option<String>,
    pub audio_track: i32,
    pub audio_language: Option<String>,
    pub sub_track_id: Option<String>,
    pub sub_track: i32,
    pub sub_language: Option<String>,
    pub captions: u32,
    pub video_fade_in_ms: i64,
    pub video_fade_out_ms: i64,
    pub can_pace_control: bool,
    pub low_delay: bool,
    pub jitter_max: VlcTick,
    pub pause_after_buffering: bool,
    pub input_record_path: Option<String>,
}

impl Default for EsOutConfig {
    fn default() -> Self {
        Self {
            input_type: InputType::Playback,
            rate: 1.0,
            clock_master: "auto".to_string(),
            mouse_pause_policy: "auto".to_string(),
            program: 0,
            programs_filter: None,
            video_enabled: true,
            audio_enabled: true,
            spu_enabled: true,
            sout_active: false,
            sout_video: true,
            sout_audio: true,
            sout_spu: true,
            sout_synchronous: true,
            video_track_id: None,
            video_track: -1,
            audio_track_id: None,
            audio_track: -1,
            audio_language: None,
            sub_track_id: None,
            sub_track: -1,
            sub_language: None,
            captions: 0,
            video_fade_in_ms: 0,
            video_fade_out_ms: 0,
            can_pace_control: true,
            low_delay: false,
            jitter_max: vlc_tick_from_ms(5000),
            pause_after_buffering: false,
            input_record_path: None,
        }
    }
}

/// Public and private ES output control queries (`es_out_query_e` and `es_out_query_private_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutQuery {
    SetEs(Option<u64>),
    UnsetEs(u64),
    RestartEs(Option<u64>),
    SetEsDefault(Option<u64>),
    SetEsState { es: u64, select: bool },
    GetEsState { es: u64 },
    SetEsCatPolicy { cat: EsCategory, policy: EsOutPolicy },
    SetGroup(i32),
    SetPcr(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    SetEsFmt { es: u64, fmt: EsFormat },
    SetNextDisplayTime(VlcTick),
    SetGroupMeta { group: i32, meta: VlcMeta },
    SetGroupEpg { group: i32, epg: VlcEpg },
    SetGroupEpgEvent { group: i32, event: VlcEpgEvent },
    SetEpgTime(i64),
    DelGroup(i32),
    SetEsScrambledState { es: u64, scrambled: bool },
    Drain,
    IsEmpty,
    SetMeta(VlcMeta),
    VoutAddOverlay { es: u64, data: Vec<u8> },
    VoutDelOverlay { es: u64, channel: usize },
    SpuSetHighlight { es: u64 },
}

/// Private ES output control queries (`enum es_out_query_private_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivQuery {
    SetMode(EsOutMode),
    SetEs(u64),
    UnsetEs(u64),
    RestartEs(u64),
    GetWakeUp,
    SetEsList { cat: EsCategory, es_ids: Vec<u64> },
    SetEsCatIds { cat: EsCategory, str_ids: Option<String> },
    StopAllEs,
    StartAllEs(Vec<u64>),
    GetBuffering,
    SetEsDelay { es: u64, delay: VlcTick },
    SetDelay { cat: EsCategory, delay: VlcTick },
    SetRecordState { record: bool, dir_path: Option<String> },
    SetPauseState { source_paused: bool, paused: bool, date: VlcTick },
    SetRebufferState { rebuffering: bool, date: VlcTick },
    SetRate { src_rate: f32, rate: f32 },
    ResetPcrFramePrev(VlcTick),
    SetFrameNext,
    SetFramePrevious,
    SetTimes { position: f64, time: VlcTick, normal_time: VlcTick, length: VlcTick, live: bool },
    SetJitter { pts_delay: VlcTick, pts_jitter: VlcTick, cr_average: i32 },
    GetGroupForced,
    SetEos,
    FadeOut,
    SetVbiPage { es: u64, page: u32 },
    SetVbiTransparency { es: u64, transparent: bool },
}

/// Response from `EsOutSys::control` / `EsOutSys::priv_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutReply {
    Ok,
    Bool(bool),
    Tick(VlcTick),
    Int(i32),
    Size(usize),
    EsList(Vec<u64>),
}

/// Core ES Output state (`es_out_sys_t`).
#[derive(Debug, Clone)]
pub struct EsOutSys {
    pub config: EsOutConfig,
    pub sources: Vec<InputSource>,
    pub main_source_id: usize,

    pub programs: Vec<EsOutPgrm>,
    pub current_pgrm: Option<(usize, i32)>,

    pub user_clock_source: ClockMasterSource,
    pub next_handle: u64,
    pub es: Vec<EsOutId>,
    pub es_slaves: Vec<EsOutId>,

    pub active: bool,
    pub mode: EsOutMode,

    pub video: EsOutEsProps,
    pub audio: EsOutEsProps,
    pub sub: EsOutEsProps,

    pub group_id: i32,

    pub audio_delay: VlcTick,
    pub spu_delay: VlcTick,
    pub video_delay: VlcTick,

    pub pts_delay: VlcTick,
    pub tracks_pts_delay: VlcTick,
    pub pts_jitter: VlcTick,
    pub last_pts_jitter: VlcTick,
    pub cr_average: i32,
    pub rate: f32,

    pub paused: bool,
    pub rebuffering: bool,
    pub next_frame_es: Option<u64>,
    pub pause_date: VlcTick,

    pub preroll_end: VlcTick,

    pub buffering: bool,
    pub video_fade_in: VlcTick,
    pub buffering_extra_initial: VlcTick,
    pub buffering_extra_stream: VlcTick,
    pub buffering_extra_system: VlcTick,
    pub draining: bool,

    pub recording: bool,
    pub record_dir: Option<String>,
    pub prev_stream_level: i32,

    pub cc_decoder: u32,
    pub video_fade_out: VlcTick,
    pub mouse_pause_policy: MousePausePolicy,

    pub out_pace_control: bool,
    pub input_state: InputState,
    pub input_stopped: bool,
    pub item_meta: VlcMeta,
    pub item_epg: Vec<VlcEpg>,
    pub item_epg_time: i64,
    pub item_info: BTreeMap<String, BTreeMap<String, String>>,
    pub events: Vec<EsOutEvent>,
    pub now_tick: VlcTick,
}

impl EsOutSys {
    /// Mirrors `input_EsOutNew` (`src/input/es_out.c:4454`).
    pub fn new(config: EsOutConfig) -> Self {
        let video = EsOutEsProps::new(
            true,
            EsOutPolicy::Auto,
            config.video_track_id.clone(),
            config.video_track,
            None,
            config.input_type,
        );
        let audio = EsOutEsProps::new(
            true,
            EsOutPolicy::Exclusive,
            config.audio_track_id.clone(),
            config.audio_track,
            config.audio_language.as_deref(),
            config.input_type,
        );
        let sub = EsOutEsProps::new(
            false,
            EsOutPolicy::Auto,
            config.sub_track_id.clone(),
            config.sub_track,
            config.sub_language.as_deref(),
            config.input_type,
        );

        let user_clock_source = clock_source_inherit(&config.clock_master);
        let mouse_pause_policy = mouse_pause_policy_inherit(&config.mouse_pause_policy);
        let main_source = InputSource::new(0, None, true);

        Self {
            video_fade_out: vlc_tick_from_ms(config.video_fade_out_ms),
            video_fade_in: vlc_tick_from_ms(config.video_fade_in_ms),
            cc_decoder: config.captions,
            group_id: config.program,
            rate: config.rate,
            config,
            sources: vec![main_source],
            main_source_id: 0,
            programs: Vec::new(),
            current_pgrm: None,
            user_clock_source,
            next_handle: 1,
            es: Vec::new(),
            es_slaves: Vec::new(),
            active: false,
            mode: EsOutMode::None,
            video,
            audio,
            sub,
            audio_delay: 0,
            spu_delay: 0,
            video_delay: 0,
            pts_delay: VLC_TICK_INVALID,
            tracks_pts_delay: VLC_TICK_INVALID,
            pts_jitter: VLC_TICK_INVALID,
            last_pts_jitter: VLC_TICK_INVALID,
            cr_average: 0,
            paused: false,
            rebuffering: false,
            next_frame_es: None,
            pause_date: -1,
            preroll_end: -1,
            buffering: true,
            buffering_extra_initial: VLC_TICK_INVALID,
            buffering_extra_stream: VLC_TICK_INVALID,
            buffering_extra_system: VLC_TICK_INVALID,
            draining: false,
            recording: false,
            record_dir: None,
            prev_stream_level: -1,
            mouse_pause_policy,
            out_pace_control: false,
            input_state: InputState::Playing,
            input_stopped: false,
            item_meta: VlcMeta::new(),
            item_epg: Vec::new(),
            item_epg_time: 0,
            item_info: BTreeMap::new(),
            events: Vec::new(),
            now_tick: VLC_TICK_0,
        }
    }

    /// Registers an additional slave input source and returns its `source_id`.
    pub fn add_source(&mut self, str_id: Option<String>, auto_selected: bool) -> usize {
        let id = self.sources.len();
        self.sources.push(InputSource::new(id, str_id, auto_selected));
        id
    }

    pub fn is_paused(&self) -> bool {
        self.paused || self.rebuffering
    }

    pub fn is_buffering(&self) -> bool {
        self.buffering || self.rebuffering
    }

    fn props_by_cat(&self, cat: EsCategory) -> Option<&EsOutEsProps> {
        match cat {
            EsCategory::Audio => Some(&self.audio),
            EsCategory::Spu => Some(&self.sub),
            EsCategory::Video => Some(&self.video),
            _ => None,
        }
    }

    fn props_by_cat_mut(&mut self, cat: EsCategory) -> Option<&mut EsOutEsProps> {
        match cat {
            EsCategory::Audio => Some(&mut self.audio),
            EsCategory::Spu => Some(&mut self.sub),
            EsCategory::Video => Some(&mut self.video),
            _ => None,
        }
    }

    fn all_es_handles(&self) -> Vec<u64> {
        self.es
            .iter()
            .chain(self.es_slaves.iter())
            .map(|e| e.handle)
            .collect()
    }

    fn find_es(&self, handle: u64) -> Option<&EsOutId> {
        self.es
            .iter()
            .chain(self.es_slaves.iter())
            .find(|e| e.handle == handle)
    }

    fn find_es_mut(&mut self, handle: u64) -> Option<&mut EsOutId> {
        self.es
            .iter_mut()
            .chain(self.es_slaves.iter_mut())
            .find(|e| e.handle == handle)
    }

    fn find_pgrm(&self, key: (usize, i32)) -> Option<&EsOutPgrm> {
        self.programs
            .iter()
            .find(|p| p.source_id == key.0 && p.id == key.1)
    }

    fn find_pgrm_mut(&mut self, key: (usize, i32)) -> Option<&mut EsOutPgrm> {
        self.programs
            .iter_mut()
            .find(|p| p.source_id == key.0 && p.id == key.1)
    }

    fn is_group_sticky(&self, source_id: usize, group: i32) -> bool {
        source_id != self.main_source_id && group == 0
    }

    fn is_program_visible(&self, source_id: usize, group: i32) -> bool {
        self.group_id == 0
            || (self.group_id == group
                && self.current_pgrm.map(|(s, _)| s == source_id).unwrap_or(false))
    }

    /// Mirrors `EsOutAdd` / `EsOutAddLocked` (`src/input/es_out.c:2432`).
    pub fn add_es(
        &mut self,
        source_id: Option<usize>,
        fmt: &EsFormat,
    ) -> VlcResult<u64> {
        self.add_es_locked(source_id.unwrap_or(self.main_source_id), fmt, None)
    }

    fn add_es_locked(
        &mut self,
        source_id: usize,
        fmt: &EsFormat,
        master_handle: Option<u64>,
    ) -> VlcResult<u64> {
        if fmt.group < 0 {
            return Err(VlcError::InvalidArg("invalid group number".to_string()));
        }
        if source_id >= self.sources.len() {
            return Err(VlcError::NotFound("input source not found".to_string()));
        }

        let mut fmt_copy = fmt.clone();
        let stable;
        if fmt_copy.id < 0 {
            fmt_copy.id = self.sources[source_id].get_new_auto_id();
            stable = false;
        } else {
            stable = true;
        }

        if fmt_copy.original_fourcc == VlcFourcc(0) {
            fmt_copy.original_fourcc = fmt_copy.codec;
        }

        let master_str_id = master_handle.and_then(|mh| self.find_es(mh).map(|m| m.id.str_id.clone()));
        let source_str_id = self.sources[source_id].str_id.clone();
        let str_id = es_out_create_str_id(
            &fmt_copy,
            stable,
            source_str_id.as_deref(),
            master_str_id.as_deref(),
        )?;

        let pgrm_key = if !self.is_group_sticky(source_id, fmt_copy.group) {
            let key = self.program_insert(source_id, fmt_copy.group)?;
            if let Some(pgrm) = self.find_pgrm_mut(key) {
                pgrm.es_count += 1;
            }
            Some(key)
        } else {
            self.current_pgrm
        };

        let pos = self
            .es
            .iter()
            .chain(self.es_slaves.iter())
            .filter(|it| it.fmt.cat == fmt_copy.cat && it.fmt.group == fmt_copy.group)
            .count();

        let channel = match fmt_copy.cat {
            EsCategory::Audio => {
                let c = self.audio.count;
                self.audio.count += 1;
                c
            }
            EsCategory::Video => {
                let c = self.video.count;
                self.video.count += 1;
                c
            }
            EsCategory::Spu => {
                let c = self.sub.count;
                self.sub.count += 1;
                c
            }
            _ => 0,
        };

        es_out_fill_es_fmt(&self.item_meta, &mut fmt_copy);

        let language = language_get_name(fmt_copy.language.as_deref());
        let language_code = Some(language_get_code(fmt_copy.language.as_deref()));

        let handle = self.next_handle;
        self.next_handle += 1;

        let es_id = VlcEsId {
            i_id: fmt_copy.id,
            i_cat: fmt_copy.cat,
            source_id,
            stable,
            str_id,
        };

        let mut es = EsOutId {
            handle,
            id: es_id,
            pgrm_key,
            scrambled: false,
            channel,
            rc: 1,
            pos,
            fmt: fmt_copy,
            fmt_out: EsFormat::default(),
            language,
            language_code,
            title: None,
            terminated: false,
            forced: false,
            dec: None,
            dec_record: None,
            clock_id: None,
            master: false,
            pts_level: VLC_TICK_INVALID,
            delay: VLC_TICK_MAX,
            sub_es_handles: Vec::new(),
            master_handle,
            is_slave: master_handle.is_some(),
            oldmouse: VlcMouse::default(),
            mouse_being_dragged: false,
        };
        es.title = es_get_title(&es);

        let same_pgrm = es.pgrm_key.is_some() && es.pgrm_key == self.current_pgrm;
        if es.is_slave {
            self.es_slaves.push(es);
        } else {
            self.es.push(es);
        }

        if same_pgrm {
            self.send_es_event(handle, EsEventAction::Added, false, VoutOrder::Primary);
        }

        self.update_info(handle, None);
        self.select_es_auto(handle, false);

        Ok(handle)
    }

    /// Mirrors `EsOutProgramInsert` / `EsOutProgramAdd` (`src/input/es_out.c:1812`).
    fn program_insert(&mut self, source_id: usize, group: i32) -> VlcResult<(usize, i32)> {
        if let Some(p) = self
            .programs
            .iter()
            .find(|p| p.source_id == source_id && p.id == group)
        {
            return Ok((p.source_id, p.id));
        }
        self.program_add(source_id, group)
    }

    fn program_add(&mut self, source_id: usize, group: i32) -> VlcResult<(usize, i32)> {
        if self.is_group_sticky(source_id, group) {
            return Err(VlcError::Generic(
                "sticky group cannot create standalone program".to_string(),
            ));
        }

        let mut clock = ProgramClockState::new(self.rate);
        if self.is_paused() {
            clock.change_pause(true, self.pause_date);
        }
        let pts_delay = self.pts_delay.max(0)
            + self.pts_jitter.max(0)
            + self.tracks_pts_delay.max(0);
        clock.set_jitter(pts_delay, self.cr_average);
        if self.config.low_delay {
            clock.output_dejitter = 0;
        }

        let pgrm = EsOutPgrm {
            source_id,
            id: group,
            es_count: 0,
            selected: false,
            scrambled: false,
            clock,
            master_es_clock_id: None,
            active_clock_source: ClockMasterSource::Auto,
            last_pcr: VLC_TICK_INVALID,
            meta: None,
        };
        let key = (source_id, group);
        self.programs.push(pgrm);

        self.events.push(EsOutEvent::ProgramAdd {
            id: group,
            title: None,
        });

        if group == self.group_id || (self.current_pgrm.is_none() && self.group_id == 0) {
            self.program_select(key);
        }

        Ok(key)
    }

    /// Mirrors `EsOutProgramSelect` (`src/input/es_out.c:1721`).
    fn program_select(&mut self, key: (usize, i32)) {
        if self.current_pgrm == Some(key) {
            return;
        }

        if let Some(old_key) = self.current_pgrm {
            let handles = self.all_es_handles();
            for h in handles {
                let belongs = self.find_es(h).map(|e| e.pgrm_key == Some(old_key)).unwrap_or(false);
                if !belongs {
                    continue;
                }
                let is_sel = self.find_es(h).map(|e| e.is_selected()).unwrap_or(false);
                if is_sel && self.mode != EsOutMode::All {
                    self.unselect_es(h, true);
                }
                let sticky = self
                    .find_es(h)
                    .map(|e| self.is_group_sticky(e.id.source_id, e.fmt.group))
                    .unwrap_or(false);
                if sticky {
                    if let Some(es) = self.find_es_mut(h) {
                        es.pgrm_key = None;
                    }
                } else {
                    self.send_es_event(h, EsEventAction::Deleted, false, VoutOrder::Primary);
                }
            }

            self.audio.main_es = None;
            self.video.main_es = None;
            self.sub.main_es = None;
        }

        if let Some(pgrm) = self.find_pgrm_mut(key) {
            pgrm.selected = true;
        }
        self.current_pgrm = Some(key);

        let (pgrm_id, pgrm_scrambled, pgrm_meta) = match self.find_pgrm(key) {
            Some(p) => (p.id, p.scrambled, p.meta.clone()),
            None => return,
        };

        self.events.push(EsOutEvent::ProgramSelect { id: pgrm_id });
        self.events.push(EsOutEvent::ProgramScrambled {
            id: pgrm_id,
            scrambled: pgrm_scrambled,
        });

        let handles = self.all_es_handles();
        for h in handles {
            let pgrm = self.find_es(h).and_then(|e| e.pgrm_key);
            if pgrm.is_none() {
                if let Some(es) = self.find_es_mut(h) {
                    es.pgrm_key = Some(key);
                }
            } else if pgrm == Some(key) {
                self.send_es_event(h, EsEventAction::Added, false, VoutOrder::Primary);
                self.update_info(h, None);
            }
            self.select_es_auto(h, false);
        }

        if let Some(meta) = pgrm_meta {
            if let Some(now_playing) = meta.get("ESNowPlaying") {
                self.item_meta.set("ESNowPlaying", now_playing);
            }
            if let Some(publisher) = meta.get("Publisher") {
                self.item_meta.set("Publisher", publisher);
            }
            if let Some(title) = meta.get("Title") {
                self.item_meta.set("Title", title);
            }
            self.events.push(EsOutEvent::Meta);
        }
    }

    fn program_del(&mut self, source_id: usize, group: i32) -> VlcResult<()> {
        let key = (source_id, group);
        let pos = self
            .programs
            .iter()
            .position(|p| p.source_id == source_id && p.id == group)
            .ok_or_else(|| VlcError::NotFound(format!("program {group} not found")))?;

        if self.programs[pos].es_count > 0 {
            return Err(VlcError::Generic(format!(
                "can't delete program {group} which still has {} ES",
                self.programs[pos].es_count
            )));
        }

        let handles = self.all_es_handles();
        for h in handles {
            let matches = self.find_es(h).map(|e| e.pgrm_key == Some(key)).unwrap_or(false);
            if !matches {
                continue;
            }
            self.unselect_es(h, true);
            if let Some(es) = self.find_es_mut(h) {
                es.pgrm_key = None;
            }
        }

        self.programs.remove(pos);
        if self.current_pgrm == Some(key) {
            self.current_pgrm = None;
        }
        self.events.push(EsOutEvent::ProgramDel { id: group });
        Ok(())
    }

    fn program_handle_clock_source(&mut self, key: (usize, i32)) {
        let active_source = match self.user_clock_source {
            ClockMasterSource::Auto => {
                if self.active && self.config.can_pace_control {
                    ClockMasterSource::Audio
                } else {
                    ClockMasterSource::Input
                }
            }
            other => other,
        };

        if let Some(pgrm) = self.find_pgrm_mut(key) {
            pgrm.active_clock_source = active_source;
            if active_source == ClockMasterSource::Input {
                pgrm.clock.has_input_master = true;
            } else {
                pgrm.clock.has_input_slave = true;
            }
        }
    }

    fn send_es_event(
        &mut self,
        handle: u64,
        action: EsEventAction,
        forced: bool,
        vout_order: VoutOrder,
    ) {
        let Some(es) = self.find_es(handle) else {
            return;
        };
        let event = EsOutEvent::Es {
            action,
            id: es.id.clone(),
            title: es.title.clone().unwrap_or_default(),
            fmt: es.effective_fmt().clone(),
            forced,
            vout_order,
        };
        self.events.push(event);
    }

    /// Mirrors `EsOutCreateDecoder` (`src/input/es_out.c:2606`).
    fn create_decoder(&mut self, handle: u64) {
        let Some((cat, pgrm_key)) = self.find_es(handle).map(|e| (e.fmt.cat, e.pgrm_key)) else {
            return;
        };
        let Some(pgrm_key) = pgrm_key else {
            return;
        };

        let clock_source_cat = match self.user_clock_source {
            ClockMasterSource::Auto | ClockMasterSource::Audio => EsCategory::Audio,
            ClockMasterSource::Monotonic | ClockMasterSource::Input => EsCategory::Unknown,
        };

        let is_master = if let Some(pgrm) = self.find_pgrm_mut(pgrm_key) {
            if cat != EsCategory::Unknown
                && cat == clock_source_cat
                && pgrm.master_es_clock_id.is_none()
            {
                pgrm.master_es_clock_id = Some(handle);
                true
            } else {
                false
            }
        } else {
            return;
        };

        let rate = self.rate;
        let paused = self.is_paused();
        let pause_date = self.pause_date;
        let buffering = self.buffering;
        let recording = self.recording;

        if let Some(es) = self.find_es_mut(handle) {
            es.master = is_master;
            es.clock_id = Some(handle);
            let mut dec = DecoderState::new(handle, cat, false);
            dec.rate = rate;
            if paused {
                dec.paused = true;
                dec.pause_date = pause_date;
            }
            if buffering {
                dec.waiting = true;
            }
            es.dec = Some(dec);

            if !es.is_slave && recording {
                let mut rec = DecoderState::new(handle, cat, true);
                if buffering {
                    rec.waiting = true;
                }
                if paused {
                    rec.paused = true;
                    rec.pause_date = pause_date;
                }
                es.dec_record = Some(rec);
            }
        }

        self.decoder_change_delay(handle);
        self.update_delay_jitter();
    }

    /// Mirrors `EsOutDestroyDecoder` (`src/input/es_out.c:2746`).
    fn destroy_decoder(&mut self, handle: u64) {
        let (has_dec, pgrm_key, sub_handles) = match self.find_es(handle) {
            Some(es) => (es.dec.is_some(), es.pgrm_key, es.sub_es_handles.clone()),
            None => return,
        };
        if !has_dec {
            return;
        }

        for sub_h in sub_handles {
            self.del_es_locked(sub_h);
        }

        if let Some(es) = self.find_es_mut(handle) {
            es.sub_es_handles.clear();
            es.dec = None;
            es.dec_record = None;
            let clock_id = es.clock_id.take();
            es.fmt_out = EsFormat::default();

            if let (Some(pk), Some(cid)) = (pgrm_key, clock_id) {
                if let Some(pgrm) = self.find_pgrm_mut(pk) {
                    if pgrm.master_es_clock_id == Some(cid) {
                        pgrm.master_es_clock_id = None;
                    }
                }
            }
        }
    }

    /// Mirrors `EsOutSelectEs` (`src/input/es_out.c:2779`).
    fn select_es(&mut self, handle: u64, force: bool, vout_order: VoutOrder) {
        let Some((cat, pgrm_key, already_selected, is_slave)) = self
            .find_es(handle)
            .map(|e| (e.fmt.cat, e.pgrm_key, e.is_selected(), e.is_slave))
        else {
            return;
        };

        if already_selected || pgrm_key.is_none() {
            return;
        }

        let thumbnailing = self.config.input_type == InputType::Thumbnailing;
        let b_sout = self.config.sout_active;

        if !force {
            match cat {
                EsCategory::Video => {
                    let enabled = if b_sout {
                        self.config.sout_video
                    } else {
                        self.config.video_enabled
                    };
                    if !enabled {
                        return;
                    }
                }
                EsCategory::Audio => {
                    let enabled = if b_sout {
                        self.config.sout_audio
                    } else {
                        self.config.audio_enabled
                    };
                    if thumbnailing || !enabled {
                        return;
                    }
                }
                EsCategory::Spu => {
                    let v_enabled = if b_sout {
                        self.config.sout_video
                    } else {
                        self.config.video_enabled
                    };
                    let s_enabled = if b_sout {
                        self.config.sout_spu
                    } else {
                        self.config.spu_enabled
                    };
                    if thumbnailing || !v_enabled || !s_enabled {
                        return;
                    }
                }
                _ => {}
            }
        }

        self.create_decoder(handle);

        let (has_dec, same_pgrm, vbi_info) = match self.find_es(handle) {
            Some(es) => {
                let vbi = if !is_slave {
                    es.dec.as_ref().and_then(|d| {
                        if d.vbi_page >= 0 {
                            Some((d.vbi_page as u32, !d.vbi_opaque))
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };
                (es.dec.is_some(), es.pgrm_key == self.current_pgrm, vbi)
            }
            None => return,
        };

        if !has_dec || !same_pgrm {
            return;
        }

        self.send_es_event(handle, EsEventAction::Selected, force, vout_order);
        if let Some((page, transp)) = vbi_info {
            self.events.push(EsOutEvent::VbiPage { page });
            self.events
                .push(EsOutEvent::VbiTransparency { transparent: transp });
        }
    }

    /// Mirrors `EsOutUnselectEs` (`src/input/es_out.c:2865`).
    fn unselect_es(&mut self, handle: u64, update: bool) {
        let is_selected = self.find_es(handle).map(|e| e.is_selected()).unwrap_or(false);
        if !is_selected {
            return;
        }
        if self.next_frame_es == Some(handle) {
            self.resume_from_next_frame();
        }
        self.destroy_decoder(handle);
        if let Some(es) = self.find_es_mut(handle) {
            es.forced = false;
        }
        if update {
            self.send_es_event(handle, EsEventAction::Unselected, false, VoutOrder::Primary);
        }
    }

    /// Mirrors `EsOutSelect` (`src/input/es_out.c:2955`).
    fn select_es_auto(&mut self, handle: u64, force: bool) {
        let Some((cat, pgrm_key, source_id, str_id, channel, fmt_id, fmt_priority, lang_code)) =
            self.find_es(handle).map(|e| {
                (
                    e.fmt.cat,
                    e.pgrm_key,
                    e.id.source_id,
                    e.id.str_id.clone(),
                    e.channel,
                    e.fmt.id,
                    e.fmt.priority,
                    e.language_code.clone(),
                )
            })
        else {
            return;
        };

        if !self.active || pgrm_key.is_none() || self.props_by_cat(cat).is_none() {
            return;
        }

        let props = self.props_by_cat(cat).unwrap().clone();
        let mut policy = props.policy;
        if policy == EsOutPolicy::Auto {
            policy = if props
                .str_ids
                .as_ref()
                .map(|s| s.contains(','))
                .unwrap_or(false)
            {
                EsOutPolicy::Simultaneous
            } else {
                EsOutPolicy::Exclusive
            };
        }

        let source_auto = self
            .sources
            .get(source_id)
            .map(|s| s.auto_selected)
            .unwrap_or(false);
        let mut b_auto_selected = props.autoselect || source_auto;
        let b_auto_unselect = self.mode == EsOutMode::Auto
            && policy == EsOutPolicy::Exclusive
            && props.main_es.is_some()
            && props.main_es != Some(handle);

        let is_selected = self.find_es(handle).map(|e| e.is_selected()).unwrap_or(false);

        if self.mode == EsOutMode::All || force {
            if !is_selected {
                if b_auto_unselect {
                    if let Some(main_h) = props.main_es {
                        self.unselect_es(main_h, true);
                    }
                }
                self.select_es(handle, force, VoutOrder::Primary);
            }
        } else if self.mode == EsOutMode::Partial {
            if let Some(ref prgms) = self.config.programs_filter {
                if let Some(pk) = pgrm_key {
                    let target_id = pk.1;
                    let matches = prgms
                        .split(',')
                        .filter_map(|p| p.trim().parse::<i32>().ok())
                        .any(|p| p == target_id);
                    if matches && !is_selected {
                        self.select_es(handle, force, VoutOrder::Primary);
                    }
                }
            }
        } else if self.mode == EsOutMode::Auto {
            if pgrm_key != self.current_pgrm {
                return;
            }

            let mut wanted = false;
            if props.str_ids.is_some() || props.channel >= 0 {
                let matched_str = props
                    .str_ids
                    .as_deref()
                    .map(|s| es_out_id_match_str_ids(&str_id, s))
                    .unwrap_or(false);
                let matched_chan = props.channel >= 0 && channel as i32 == props.channel;
                if !matched_str && !(props.str_ids.is_none() && matched_chan) {
                    return;
                }
                wanted = true;
            } else if !props.languages.is_empty() {
                let stop_idx = language_array_index(&props.languages, Some("none"));
                let current_main = props.main_es.and_then(|mh| self.find_es(mh));
                let current_es_idx = current_main
                    .and_then(|m| language_array_index(&props.languages, m.language_code.as_deref()));
                let es_idx = language_array_index(&props.languages, lang_code.as_deref());

                if let Some(idx) = es_idx {
                    if stop_idx.map(|st| st > idx).unwrap_or(true) {
                        let better = match current_es_idx {
                            None => true,
                            Some(cur_idx) if idx < cur_idx => true,
                            Some(cur_idx) if idx == cur_idx => current_main
                                .map(|m| m.fmt.priority < fmt_priority)
                                .unwrap_or(false),
                            _ => false,
                        };
                        if better {
                            wanted = true;
                        }
                    }
                }

                if wanted || stop_idx.is_some() || current_es_idx.is_some() {
                    b_auto_selected = false;
                }
            }

            if !wanted && props.demux_id >= 0 && props.demux_id == fmt_id {
                wanted = true;
            }

            if b_auto_selected && !wanted {
                let main_info = props
                    .main_es
                    .and_then(|mh| self.find_es(mh).map(|m| (m.forced, m.fmt.priority)));
                let prio_ok = match main_info {
                    Some((m_forced, m_prio)) => !m_forced && fmt_priority > m_prio,
                    None => fmt_priority > ES_PRIORITY_NOT_DEFAULTABLE,
                };
                if prio_ok {
                    wanted = true;
                }
            }

            if wanted && !is_selected {
                if b_auto_unselect {
                    if let Some(main_h) = props.main_es {
                        self.unselect_es(main_h, true);
                    }
                }
                self.select_es(handle, force, VoutOrder::Primary);
            }
        }

        if force {
            if let Some(es) = self.find_es_mut(handle) {
                es.forced = true;
            }
        }

        let now_selected = self.find_es(handle).map(|e| e.is_selected()).unwrap_or(false);
        if self.mode == EsOutMode::Auto && now_selected {
            if let Some(p) = self.props_by_cat_mut(cat) {
                p.main_es = Some(handle);
            }
        }
    }

    fn select_list_from_props(&mut self, cat: EsCategory) {
        let Some(props) = self.props_by_cat(cat).cloned() else {
            return;
        };
        let Some(str_ids) = props.str_ids else {
            return;
        };

        let handles = self.all_es_handles();
        for h in &handles {
            let Some((e_cat, e_str, e_sel, same_pgrm)) = self.find_es(*h).map(|e| {
                (
                    e.fmt.cat,
                    e.id.str_id.clone(),
                    e.is_selected(),
                    e.pgrm_key == self.current_pgrm,
                )
            }) else {
                continue;
            };
            if e_cat != cat {
                continue;
            }
            if !es_out_id_match_str_ids(&e_str, &str_ids) && e_sel {
                self.unselect_es(*h, same_pgrm);
            }
        }

        for h in handles {
            let Some((e_cat, e_str, e_sel)) =
                self.find_es(h).map(|e| (e.fmt.cat, e.id.str_id.clone(), e.is_selected()))
            else {
                continue;
            };
            if e_cat != cat {
                continue;
            }
            if es_out_id_match_str_ids(&e_str, &str_ids) && !e_sel {
                self.select_es(h, true, VoutOrder::Primary);
                if props.policy == EsOutPolicy::Exclusive {
                    break;
                }
            }
        }
    }

    fn select_list(&mut self, cat: EsCategory, es_id_list: &[u64]) {
        let policy = self
            .props_by_cat(cat)
            .map(|p| p.policy)
            .unwrap_or(EsOutPolicy::Exclusive);

        let handles = self.all_es_handles();
        for h in &handles {
            let Some((e_cat, e_sel, same_pgrm)) = self
                .find_es(*h)
                .map(|e| (e.fmt.cat, e.is_selected(), e.pgrm_key == self.current_pgrm))
            else {
                continue;
            };
            if e_cat == cat && !es_id_list.contains(h) && e_sel {
                self.unselect_es(*h, same_pgrm);
            }
        }

        for h in handles {
            let Some((e_cat, e_sel)) = self.find_es(h).map(|e| (e.fmt.cat, e.is_selected())) else {
                continue;
            };
            if e_cat != cat || !es_id_list.contains(&h) || e_sel {
                continue;
            }
            let order = if es_id_list.first() == Some(&h) {
                VoutOrder::Primary
            } else {
                VoutOrder::Secondary
            };
            self.select_es(h, true, order);
            if policy == EsOutPolicy::Exclusive {
                break;
            }
        }
    }

    /// Mirrors `EsOutSend` (`src/input/es_out.c:3232`).
    pub fn send(&mut self, handle: u64, mut frame: VlcFrame) -> VlcResult<()> {
        if self.draining {
            return Err(VlcError::Generic("cannot send while draining".to_string()));
        }

        let Some((source_id, pgrm_key, has_dec)) = self
            .find_es(handle)
            .map(|e| (e.id.source_id, e.pgrm_key, e.dec.is_some()))
        else {
            return Err(VlcError::NotFound("ES not found".to_string()));
        };

        // Shift slave timestamps into main source normal time base.
        if source_id != self.main_source_id {
            let src_norm = self.sources[source_id].normal_time;
            let main_norm = self.sources[self.main_source_id].normal_time;
            if frame.dts != VLC_TICK_INVALID {
                frame.dts = frame.dts - (src_norm - VLC_TICK_0) + (main_norm - VLC_TICK_0);
            }
            if frame.pts != VLC_TICK_INVALID {
                frame.pts = frame.pts - (src_norm - VLC_TICK_0) + (main_norm - VLC_TICK_0);
            }
        }

        // Drop all ESes except the next-frame ES during frame stepping.
        if let Some(nf) = self.next_frame_es {
            if nf != handle {
                return Ok(());
            }
        }

        // Mark preroll blocks.
        if self.preroll_end >= 0 {
            let mut date = if frame.pts != VLC_TICK_INVALID {
                frame.pts
            } else {
                frame.dts
            };
            if date == VLC_TICK_INVALID {
                let pts_level = self
                    .find_es(handle)
                    .map(|e| e.pts_level)
                    .unwrap_or(VLC_TICK_INVALID);
                if pts_level != VLC_TICK_INVALID {
                    date = pts_level;
                } else if let Some(pk) = pgrm_key {
                    if let Some(p) = self.find_pgrm(pk) {
                        if p.last_pcr != VLC_TICK_INVALID {
                            date = p.last_pcr;
                        }
                    }
                }
            }

            if let Some(es) = self.find_es_mut(handle) {
                if date != VLC_TICK_INVALID {
                    es.pts_level = date + frame.length;
                }
                if date == VLC_TICK_INVALID || es.pts_level < self.preroll_end {
                    frame.flags |= BLOCK_FLAG_PREROLL;
                }
            }
        }

        if !has_dec {
            return Ok(());
        }

        if self.config.sout_active {
            self.out_pace_control = !self.config.sout_synchronous;
        }

        let frame_len = frame.data.len();
        let frame_flags = frame.flags;
        if let Some(es) = self.find_es_mut(handle) {
            if let Some(ref mut rec) = es.dec_record {
                rec.frames_received += 1;
                rec.last_frame_flags = frame_flags;
                rec.empty = false;
            }
            if let Some(ref mut dec) = es.dec {
                dec.frames_received += 1;
                dec.last_frame_flags = frame_flags;
                dec.fifo_size = dec.fifo_size.saturating_add(frame_len);
                dec.empty = false;
            }
        }

        Ok(())
    }

    /// Mirrors `EsOutDel` / `EsOutDelLocked` (`src/input/es_out.c:3405`).
    pub fn del_es(&mut self, handle: u64) {
        self.del_es_locked(handle);
    }

    fn del_es_locked(&mut self, handle: u64) {
        let Some((cat, pgrm_key, has_dec, scrambled, source_id, group)) = self
            .find_es(handle)
            .map(|e| (e.fmt.cat, e.pgrm_key, e.dec.is_some(), e.scrambled, e.id.source_id, e.fmt.group))
        else {
            return;
        };

        if has_dec {
            self.drain_decoder(handle, true);
            self.unselect_es(handle, pgrm_key == self.current_pgrm);
        }

        // Remove from es or es_slaves.
        if let Some(pos) = self.es.iter().position(|e| e.handle == handle) {
            self.es[pos].terminated = true;
            if pgrm_key == self.current_pgrm {
                self.send_es_event(handle, EsEventAction::Deleted, false, VoutOrder::Primary);
            }
            self.delete_info_es(handle);
            self.es.remove(pos);
        } else if let Some(pos) = self.es_slaves.iter().position(|e| e.handle == handle) {
            self.es_slaves[pos].terminated = true;
            if pgrm_key == self.current_pgrm {
                self.send_es_event(handle, EsEventAction::Deleted, false, VoutOrder::Primary);
            }
            self.delete_info_es(handle);
            self.es_slaves.remove(pos);
        }

        if !self.is_group_sticky(source_id, group) {
            if let Some(pk) = pgrm_key {
                if let Some(pgrm) = self.find_pgrm_mut(pk) {
                    pgrm.es_count = pgrm.es_count.saturating_sub(1);
                }
                if scrambled {
                    self.program_update_scrambled(pk);
                }
            }
        }

        let mut reselect = false;
        if let Some(props) = self.props_by_cat_mut(cat) {
            if props.main_es == Some(handle) {
                reselect = true;
                props.main_es = None;
            }
            props.count = props.count.saturating_sub(1);
        }

        if reselect {
            let handles = self.all_es_handles();
            for other in handles {
                let Some((o_cat, o_sel)) = self.find_es(other).map(|e| (e.fmt.cat, e.is_selected())) else {
                    continue;
                };
                if o_cat == cat {
                    if o_sel {
                        self.send_es_event(other, EsEventAction::Selected, false, VoutOrder::Primary);
                        if let Some(props) = self.props_by_cat_mut(cat) {
                            if props.main_es.is_none() {
                                props.main_es = Some(other);
                            }
                        }
                    } else {
                        self.select_es_auto(other, false);
                    }
                }
            }
        }
    }

    fn drain_decoder(&mut self, handle: u64, wait: bool) {
        let sub_handles = match self.find_es_mut(handle) {
            Some(es) => {
                if let Some(ref mut dec) = es.dec {
                    dec.drained = true;
                    dec.empty = true;
                    dec.fifo_size = 0;
                }
                es.sub_es_handles.clone()
            }
            None => return,
        };
        for sh in sub_handles {
            if let Some(sub) = self.find_es_mut(sh) {
                if let Some(ref mut dec) = sub.dec {
                    dec.drained = true;
                    dec.empty = true;
                    dec.fifo_size = 0;
                }
            }
        }
        if wait {
            if let Some(es) = self.find_es_mut(handle) {
                if let Some(ref mut rec) = es.dec_record {
                    rec.drained = true;
                    rec.empty = true;
                }
            }
        }
    }

    fn decoder_change_delay(&mut self, handle: u64) {
        let (audio_delay, spu_delay, video_delay) =
            (self.audio_delay, self.spu_delay, self.video_delay);
        let Some(es) = self.find_es_mut(handle) else {
            return;
        };
        let delay = if es.delay != VLC_TICK_MAX {
            es.delay
        } else {
            match es.fmt.cat {
                EsCategory::Audio => audio_delay,
                EsCategory::Spu => spu_delay,
                EsCategory::Video => video_delay,
                _ => return,
            }
        };
        if let Some(ref mut dec) = es.dec {
            dec.delay = delay;
        }
        if let Some(ref mut rec) = es.dec_record {
            rec.delay = delay;
        }
    }

    fn get_tracks_delay(&self) -> VlcTick {
        let mut tracks_delay: VlcTick = 0;
        let mut has_video = false;
        let mut has_audio = false;
        let mut has_spu = false;

        for es in self.es.iter().chain(self.es_slaves.iter()) {
            if es.dec.is_none() {
                continue;
            }
            if es.delay != VLC_TICK_MAX {
                tracks_delay = tracks_delay.min(es.delay);
            } else {
                match es.fmt.cat {
                    EsCategory::Video => has_video = true,
                    EsCategory::Audio => has_audio = true,
                    EsCategory::Spu => has_spu = true,
                    _ => {}
                }
            }
        }
        if has_video {
            tracks_delay = tracks_delay.min(self.video_delay);
        }
        if has_audio {
            tracks_delay = tracks_delay.min(self.audio_delay);
        }
        if has_spu {
            tracks_delay = tracks_delay.min(self.spu_delay);
        }
        -tracks_delay
    }

    fn set_jitter(&mut self, pts_delay: VlcTick, pts_jitter: VlcTick, cr_average: i32) {
        let tracks_pts_delay = self.get_tracks_delay();
        let changed = pts_delay != self.pts_delay
            || pts_jitter != self.pts_jitter
            || cr_average != self.cr_average
            || tracks_pts_delay != self.tracks_pts_delay;

        self.pts_delay = pts_delay;
        self.pts_jitter = pts_jitter.max(0);
        self.cr_average = cr_average;
        self.tracks_pts_delay = tracks_pts_delay;

        if !changed {
            return;
        }

        let total = pts_delay + self.pts_jitter + tracks_pts_delay;
        for pgrm in &mut self.programs {
            pgrm.clock.set_jitter(total, cr_average);
        }
    }

    fn update_delay_jitter(&mut self) {
        self.set_jitter(self.pts_delay, self.pts_jitter, self.cr_average);
    }

    fn stop_next_frame(&mut self) -> Option<u64> {
        let nf = self.next_frame_es.take()?;
        if self.last_pts_jitter != self.pts_jitter && self.last_pts_jitter != VLC_TICK_INVALID {
            self.set_jitter(self.pts_delay, self.last_pts_jitter, self.cr_average);
            self.last_pts_jitter = VLC_TICK_INVALID;
        }
        Some(nf)
    }

    fn resume_from_next_frame(&mut self) {
        let noflush = self.stop_next_frame();
        self.change_position(noflush);
    }

    fn change_position(&mut self, next_frame_es: Option<u64>) {
        self.events.push(EsOutEvent::Cache { level: 0.0 });
        for pgrm in &mut self.programs {
            pgrm.clock.reset();
            pgrm.last_pcr = VLC_TICK_INVALID;
        }
        let was_buffering = self.buffering;
        for es in self.es.iter_mut().chain(self.es_slaves.iter_mut()) {
            if let Some(ref mut dec) = es.dec {
                if Some(es.handle) != next_frame_es {
                    dec.fifo_size = 0;
                    dec.empty = true;
                }
                if !was_buffering {
                    dec.waiting = true;
                    if let Some(ref mut rec) = es.dec_record {
                        rec.waiting = true;
                    }
                }
            }
            es.pts_level = VLC_TICK_INVALID;
        }
        self.buffering = true;
        self.buffering_extra_initial = 0;
        self.buffering_extra_stream = 0;
        self.buffering_extra_system = 0;
        self.draining = false;
        self.preroll_end = -1;
        self.prev_stream_level = -1;
    }

    fn change_output_pause(&mut self, paused: bool, mut date: VlcTick) {
        if paused {
            self.decoders_change_pause(true, date);
            self.program_change_pause(true, date);
        } else {
            if self.next_frame_es.is_some() {
                self.resume_from_next_frame();
            }
            if self.buffering_extra_initial > 0 {
                if let Some(pk) = self.current_pgrm {
                    if let Some(p) = self.find_pgrm(pk) {
                        if p.clock.get_state().is_some() {
                            let used = self.buffering_extra_system - self.buffering_extra_initial;
                            date -= used;
                        }
                    }
                }
                self.buffering_extra_initial = 0;
                self.buffering_extra_stream = 0;
                self.buffering_extra_system = 0;
            }
            self.program_change_pause(false, date);
            self.decoders_change_pause(false, date);
            self.programs_change_rate();
        }
        self.pause_date = date;
    }

    fn decoders_change_pause(&mut self, paused: bool, date: VlcTick) {
        for es in self.es.iter_mut().chain(self.es_slaves.iter_mut()) {
            if let Some(ref mut dec) = es.dec {
                dec.paused = paused;
                dec.pause_date = date;
            }
            if let Some(ref mut rec) = es.dec_record {
                rec.paused = paused;
                rec.pause_date = date;
            }
        }
    }

    fn program_change_pause(&mut self, paused: bool, date: VlcTick) {
        for pgrm in &mut self.programs {
            pgrm.clock.change_pause(paused, date);
        }
    }

    fn programs_change_rate(&mut self) {
        let rate = self.rate;
        for pgrm in &mut self.programs {
            pgrm.clock.rate = rate;
        }
    }

    fn change_pause(&mut self, paused: bool, date: VlcTick) {
        let was_paused = self.is_paused();
        self.paused = paused;
        let is_paused = self.is_paused();
        if was_paused != is_paused {
            self.change_output_pause(is_paused, date);
        }
    }

    fn change_rebuffer(&mut self, rebuffering: bool, date: VlcTick) {
        if self.rebuffering == rebuffering {
            return;
        }
        let was_paused = self.is_paused();
        self.rebuffering = rebuffering;
        let is_paused = self.is_paused();
        if was_paused != is_paused {
            self.change_output_pause(is_paused, date);
        }
        if rebuffering || !self.buffering {
            self.events.push(EsOutEvent::Cache {
                level: if rebuffering { 0.0 } else { 1.0 },
            });
        }
    }

    fn change_rate(&mut self, rate: f32) {
        self.rate = rate;
        self.programs_change_rate();
        for es in self.es.iter_mut().chain(self.es_slaves.iter_mut()) {
            if let Some(ref mut dec) = es.dec {
                dec.rate = rate;
            }
        }
    }

    fn is_extra_buffering_allowed(&self) -> bool {
        let total: usize = self
            .es
            .iter()
            .chain(self.es_slaves.iter())
            .map(|e| {
                e.dec.as_ref().map(|d| d.fifo_size).unwrap_or(0)
                    + e.dec_record.as_ref().map(|d| d.fifo_size).unwrap_or(0)
            })
            .sum();
        total < EXTRA_BUFFERING_LEVEL_HIGH
    }

    fn decoders_stop_buffering(&mut self, forced: bool) {
        let Some(pk) = self.current_pgrm else {
            return;
        };
        let Some((stream_start, _system_start, stream_dur, _system_dur)) =
            self.find_pgrm(pk).and_then(|p| p.clock.get_state())
        else {
            return;
        };

        if stream_dur < 0 {
            self.stop_next_frame();
            self.change_position(None);
            return;
        }

        let preroll_dur = if self.preroll_end >= 0 {
            (self.preroll_end - stream_start).max(0)
        } else {
            0
        };

        let buffering_dur = self.pts_delay.max(0)
            + self.pts_jitter.max(0)
            + self.tracks_pts_delay.max(0)
            + preroll_dur
            + self.buffering_extra_stream.max(0)
            - self.buffering_extra_initial.max(0);

        if stream_dur < buffering_dur && !forced {
            let level = if buffering_dur == 0 {
                0.0
            } else {
                (stream_dur as f64 / buffering_dur as f64).max(0.0)
            };
            self.events.push(EsOutEvent::Cache { level });
            self.prev_stream_level = (100.0 * level) as i32;
            return;
        }

        self.events.push(EsOutEvent::Cache { level: 1.0 });
        self.buffering = false;
        self.video_fade_in = 0;
        self.preroll_end = -1;
        self.prev_stream_level = -1;

        if self.buffering_extra_initial > 0 {
            return;
        }

        let current_date = if self.is_paused() {
            self.pause_date
        } else {
            self.now_tick
        };

        let rate = self.rate.max(0.001) as f64;
        let update = current_date
            - buffering_dur
            - ((preroll_dur as f64) * (1.0 / rate - 1.0)) as i64;

        if let Some(pgrm) = self.find_pgrm_mut(pk) {
            pgrm.clock.system_origin = Some(update);
            pgrm.clock.first_pcr = Some((update, stream_start));
        }

        if self.config.pause_after_buffering {
            self.config.pause_after_buffering = false;
            let pause_date = self.now_tick;
            self.change_pause(true, pause_date);
            self.input_state = InputState::Pause;
            self.events.push(EsOutEvent::State {
                state: InputState::Pause,
                date: pause_date,
            });
        }

        for es in self.es.iter_mut().chain(self.es_slaves.iter_mut()) {
            if let Some(ref mut dec) = es.dec {
                dec.waiting = false;
            }
            if let Some(ref mut rec) = es.dec_record {
                rec.waiting = false;
            }
        }
    }

    pub fn get_buffering(&self) -> VlcTick {
        let Some(pk) = self.current_pgrm else {
            return 0;
        };
        let Some(pgrm) = self.find_pgrm(pk) else {
            return 0;
        };
        let Some((stream_dur, _)) = pgrm.clock.get_buffering_duration() else {
            return 0;
        };

        let delay = if self.buffering && self.buffering_extra_initial <= 0 {
            stream_dur
        } else {
            let mut sys_dur = if self.is_paused() {
                let mut d = pgrm.clock.get_system_duration(self.pause_date);
                if self.buffering_extra_initial > 0 {
                    d += self.buffering_extra_system - self.buffering_extra_initial;
                }
                d
            } else {
                pgrm.clock.get_system_duration(self.now_tick)
            };
            let _ = &mut sys_dur;
            let consumed = ((sys_dur as f64) * (self.rate as f64)) as i64 - stream_dur;
            self.pts_delay.max(0)
                + self.pts_jitter.max(0)
                + self.tracks_pts_delay.max(0)
                - consumed
        };
        delay.max(0)
    }

    pub fn get_wakeup(&self) -> VlcTick {
        let Some(pk) = self.current_pgrm else {
            return 0;
        };
        if !self.config.can_pace_control || self.out_pace_control || self.is_buffering() {
            return 0;
        }
        self.find_pgrm(pk)
            .map(|p| p.clock.get_wakeup(self.now_tick))
            .unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        if self.buffering {
            return true;
        }
        for es in self.es.iter().chain(self.es_slaves.iter()) {
            if let Some(ref dec) = es.dec {
                if !dec.empty {
                    return false;
                }
            }
            if let Some(ref rec) = es.dec_record {
                if !rec.empty {
                    return false;
                }
            }
        }
        true
    }

    pub fn drain(&mut self) -> VlcResult<()> {
        if self.current_pgrm.is_none() {
            return Ok(());
        }
        if self.buffering {
            self.decoders_stop_buffering(true);
            if self.buffering {
                return Err(VlcError::Generic("still buffering".to_string()));
            }
        }
        if !self.draining {
            let handles = self.all_es_handles();
            for h in handles {
                if self.find_es(h).map(|e| e.dec.is_some()).unwrap_or(false) {
                    self.drain_decoder(h, false);
                }
            }
            self.draining = true;
        }
        Ok(())
    }

    fn program_update_scrambled(&mut self, key: (usize, i32)) {
        let scrambled = self
            .es
            .iter()
            .any(|e| e.pgrm_key == Some(key) && e.scrambled);
        let changed = match self.find_pgrm_mut(key) {
            Some(p) if p.scrambled != scrambled => {
                p.scrambled = scrambled;
                Some(p.id)
            }
            _ => None,
        };
        if let Some(pgrm_id) = changed {
            if let Some(cat_name) = self.find_pgrm(key).map(es_out_program_get_meta_name) {
                if scrambled {
                    self.item_info
                        .entry(cat_name)
                        .or_default()
                        .insert("Scrambled".to_string(), "Yes".to_string());
                } else if let Some(m) = self.item_info.get_mut(&cat_name) {
                    m.remove("Scrambled");
                }
                self.events.push(EsOutEvent::MetaInfo);
            }
            self.events.push(EsOutEvent::ProgramScrambled {
                id: pgrm_id,
                scrambled,
            });
        }
    }

    fn update_info(&mut self, handle: u64, meta: Option<&VlcMeta>) {
        let Some(es) = self.find_es(handle).cloned() else {
            return;
        };
        let cat_name = es_info_category_name(&es);
        let info = build_es_info(&es, meta);
        self.item_info.insert(cat_name, info);
        self.events.push(EsOutEvent::MetaInfo);
    }

    fn delete_info_es(&mut self, handle: u64) {
        if let Some(es) = self.find_es(handle) {
            let cat_name = es_info_category_name(es);
            if self.item_info.remove(&cat_name).is_some() {
                self.events.push(EsOutEvent::MetaInfo);
            }
        }
    }

    /// Dispatches a mouse event for a video ES (`MouseEventCb`, `src/input/es_out.c:390`).
    pub fn on_mouse_event(&mut self, handle: u64, new_mouse: Option<VlcMouse>) {
        if self.mouse_pause_policy == MousePausePolicy::Disabled {
            return;
        }
        let mut emit_left = false;
        if let Some(es) = self.find_es_mut(handle) {
            match new_mouse {
                None => {
                    es.oldmouse = VlcMouse::default();
                    es.mouse_being_dragged = false;
                }
                Some(nm) => {
                    if es.effective_fmt().video.projection_mode != ProjectionMode::Rectangular
                        && es.oldmouse.has_dragged(&nm)
                    {
                        es.mouse_being_dragged = true;
                    }
                    if es.oldmouse.has_released(&nm, MOUSE_BUTTON_LEFT) {
                        if !es.mouse_being_dragged {
                            emit_left = true;
                        }
                        es.mouse_being_dragged = false;
                    }
                    es.oldmouse = nm;
                }
            }
        }
        if emit_left {
            self.events.push(EsOutEvent::MouseLeft);
        }
    }

    /// Handles public ES output control queries (`EsOutVaControlLocked`, `src/input/es_out.c:3561`).
    pub fn control(&mut self, source_id: Option<usize>, query: EsOutQuery) -> VlcResult<EsOutReply> {
        let src = source_id.unwrap_or(self.main_source_id);
        match query {
            EsOutQuery::SetEsState { es, select } => {
                let is_sel = self.find_es(es).map(|e| e.is_selected()).unwrap_or(false);
                if select && !is_sel {
                    self.select_es(es, true, VoutOrder::Primary);
                    let now_sel = self.find_es(es).map(|e| e.is_selected()).unwrap_or(false);
                    if now_sel {
                        Ok(EsOutReply::Ok)
                    } else {
                        Err(VlcError::Generic("failed to select ES".to_string()))
                    }
                } else {
                    if !select && is_sel {
                        let same = self
                            .find_es(es)
                            .map(|e| e.pgrm_key == self.current_pgrm)
                            .unwrap_or(false);
                        self.unselect_es(es, same);
                    }
                    Ok(EsOutReply::Ok)
                }
            }
            EsOutQuery::GetEsState { es } => {
                let is_sel = self.find_es(es).map(|e| e.is_selected()).unwrap_or(false);
                Ok(EsOutReply::Bool(is_sel))
            }
            EsOutQuery::SetEsCatPolicy { cat, policy } => {
                let p = self
                    .props_by_cat_mut(cat)
                    .ok_or_else(|| VlcError::InvalidArg("unsupported ES category".to_string()))?;
                p.policy = policy;
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetEs(es) | EsOutQuery::RestartEs(es) => {
                let is_restart = matches!(query, EsOutQuery::RestartEs(_));
                let cat = match es {
                    None => EsCategory::Unknown,
                    Some(h) => {
                        let e = self
                            .find_es(h)
                            .ok_or_else(|| VlcError::NotFound("ES not found".to_string()))?;
                        if e.terminated {
                            return Err(VlcError::Generic("ES terminated".to_string()));
                        }
                        e.fmt.cat
                    }
                };

                let handles = self.all_es_handles();
                for other in handles {
                    if Some(other) == es {
                        if is_restart {
                            if self.find_es(other).map(|e| e.dec.is_some()).unwrap_or(false) {
                                self.destroy_decoder(other);
                                self.create_decoder(other);
                            }
                        } else {
                            self.select_es_auto(other, true);
                        }
                        break;
                    } else {
                        let (o_cat, o_sel, same_pgrm) = match self.find_es(other) {
                            Some(e) => (e.fmt.cat, e.is_selected(), e.pgrm_key == self.current_pgrm),
                            None => continue,
                        };
                        if (cat == EsCategory::Unknown || o_cat == cat) && o_sel {
                            if is_restart {
                                self.destroy_decoder(other);
                                self.create_decoder(other);
                            } else {
                                self.unselect_es(other, same_pgrm);
                            }
                        }
                    }
                }
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::UnsetEs(es) => {
                let (terminated, is_sel, same_pgrm) = match self.find_es(es) {
                    Some(e) => (e.terminated, e.is_selected(), e.pgrm_key == self.current_pgrm),
                    None => return Err(VlcError::NotFound("ES not found".to_string())),
                };
                if terminated || !is_sel {
                    return Err(VlcError::Generic("ES not selected or terminated".to_string()));
                }
                self.unselect_es(es, same_pgrm);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetEsDefault(es) => {
                match es {
                    None => self.sub.demux_id = -1,
                    Some(h) => {
                        if let Some(e) = self.find_es(h) {
                            if e.fmt.cat == EsCategory::Spu {
                                self.sub.demux_id = e.fmt.id;
                            }
                        }
                    }
                }
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetPcr(pcr) => self.handle_set_pcr(src, None, pcr),
            EsOutQuery::SetGroupPcr { group, pcr } => self.handle_set_pcr(src, Some(group), pcr),
            EsOutQuery::ResetPcr => {
                self.stop_next_frame();
                self.change_position(None);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetGroup(group) => {
                self.group_id = group;
                let found = self
                    .programs
                    .iter()
                    .find(|p| p.id == group)
                    .map(|p| (p.source_id, p.id));
                if let Some(key) = found {
                    self.program_select(key);
                    Ok(EsOutReply::Ok)
                } else {
                    Err(VlcError::NotFound(format!("program {group} not found")))
                }
            }
            EsOutQuery::SetEsFmt { es, mut fmt } => {
                let (old_cat, old_id, old_group, was_selected) = match self.find_es(es) {
                    Some(e) => (e.fmt.cat, e.fmt.id, e.fmt.group, e.is_selected()),
                    None => return Err(VlcError::NotFound("ES not found".to_string())),
                };
                if old_cat != fmt.cat || (old_id != fmt.id && fmt.id != -1) || old_group != fmt.group {
                    return Err(VlcError::InvalidArg("incompatible ES format update".to_string()));
                }
                fmt.id = old_id;
                if fmt.original_fourcc == VlcFourcc(0) {
                    fmt.original_fourcc = fmt.codec;
                }
                es_out_fill_es_fmt(&self.item_meta, &mut fmt);
                let lang = language_get_name(fmt.language.as_deref());
                let lang_code = Some(language_get_code(fmt.language.as_deref()));

                if let Some(e) = self.find_es_mut(es) {
                    e.fmt = fmt;
                    e.language = lang;
                    e.language_code = lang_code;
                    e.title = es_get_title(e);
                }

                if was_selected {
                    self.drain_decoder(es, true);
                    self.destroy_decoder(es);
                    self.create_decoder(es);
                }
                self.send_es_event(es, EsEventAction::Updated, false, VoutOrder::Primary);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetEsScrambledState { es, scrambled } => {
                let pk = if let Some(e) = self.find_es_mut(es) {
                    if e.pgrm_key.is_some() && e.scrambled != scrambled {
                        e.scrambled = scrambled;
                        e.pgrm_key
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(key) = pk {
                    self.program_update_scrambled(key);
                }
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetNextDisplayTime(date) => {
                if date < 0 {
                    return Err(VlcError::InvalidArg("negative display time".to_string()));
                }
                self.preroll_end = date;
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetGroupMeta { group, meta } => {
                self.program_meta(src, group, &meta);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetGroupEpg { group, epg } => {
                self.program_epg(src, group, &epg);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetGroupEpgEvent { group, event } => {
                if self.is_program_visible(src, group) && self.program_insert(src, group).is_ok() {
                    if let Some(epg) = self.item_epg.iter_mut().find(|e| e.source_id == group) {
                        epg.events.push(event);
                    }
                }
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::SetEpgTime(time) => {
                self.item_epg_time = time;
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::DelGroup(group) => {
                self.program_del(src, group)?;
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::Drain => {
                self.drain()?;
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::IsEmpty => Ok(EsOutReply::Bool(self.is_empty())),
            EsOutQuery::SetMeta(meta) => {
                self.global_meta(&meta);
                Ok(EsOutReply::Ok)
            }
            EsOutQuery::VoutAddOverlay { es, data } => {
                if let Some(e) = self.find_es_mut(es) {
                    if e.fmt.cat == EsCategory::Video {
                        if let Some(ref mut dec) = e.dec {
                            let ch = dec.next_overlay_channel;
                            dec.next_overlay_channel += 1;
                            dec.overlays.insert(ch, data);
                            return Ok(EsOutReply::Size(ch));
                        }
                    }
                }
                Err(VlcError::Generic("cannot add overlay".to_string()))
            }
            EsOutQuery::VoutDelOverlay { es, channel } => {
                if let Some(e) = self.find_es_mut(es) {
                    if e.fmt.cat == EsCategory::Video {
                        if let Some(ref mut dec) = e.dec {
                            if dec.overlays.remove(&channel).is_some() {
                                return Ok(EsOutReply::Ok);
                            }
                        }
                    }
                }
                Err(VlcError::Generic("cannot delete overlay".to_string()))
            }
            EsOutQuery::SpuSetHighlight { es } => {
                if let Some(e) = self.find_es(es) {
                    if e.fmt.cat == EsCategory::Spu && e.dec.is_some() {
                        return Ok(EsOutReply::Ok);
                    }
                }
                Err(VlcError::Generic("cannot set SPU highlight".to_string()))
            }
        }
    }

    fn handle_set_pcr(
        &mut self,
        source_id: usize,
        group: Option<i32>,
        pcr: VlcTick,
    ) -> VlcResult<EsOutReply> {
        let key = match group {
            None => match self.current_pgrm {
                Some(k) => k,
                None => self.program_add(source_id, 0)?,
            },
            Some(g) => self.program_insert(source_id, g)?,
        };

        let need_clock_source = self
            .find_pgrm(key)
            .map(|p| p.active_clock_source == ClockMasterSource::Auto)
            .unwrap_or(false);
        if need_clock_source {
            self.program_handle_clock_source(key);
        }

        if pcr == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg("Invalid PCR value".to_string()));
        }

        let b_low_delay = self.config.low_delay;
        let extra_allowed = !b_low_delay && self.is_extra_buffering_allowed();
        let buffering = self.is_buffering() || self.next_frame_es.is_some();
        let system_now = if self.is_paused() {
            self.pause_date
        } else {
            self.now_tick
        };
        let can_pace = self.config.can_pace_control;

        let (late, clock_total_delay) = if let Some(pgrm) = self.find_pgrm_mut(key) {
            pgrm.last_pcr = pcr;
            let late = pgrm
                .clock
                .update(can_pace, buffering, extra_allowed, pcr, system_now);
            let jitter = pgrm.clock.jitter_delay;
            (late, jitter)
        } else {
            return Err(VlcError::NotFound("program disappeared".to_string()));
        };

        if self.current_pgrm.is_none() {
            return Ok(EsOutReply::Ok);
        }
        if self.buffering {
            self.decoders_stop_buffering(false);
            return Ok(EsOutReply::Ok);
        }
        if self.rebuffering
            || self.current_pgrm != Some(key)
            || self.next_frame_es.is_some()
            || late <= 0
            || (self.config.sout_active && self.out_pace_control)
        {
            return Ok(EsOutReply::Ok);
        }

        let mut new_jitter =
            clock_total_delay - self.tracks_pts_delay.max(0) - self.pts_delay.max(0);
        if new_jitter > self.config.jitter_max
            || clock_total_delay > INPUT_PTS_DELAY_MAX
            || (b_low_delay && late > self.config.jitter_max)
        {
            new_jitter = self.pts_jitter.max(0);
        }

        self.control(Some(source_id), EsOutQuery::ResetPcr)?;
        self.set_jitter(self.pts_delay, new_jitter, self.cr_average);
        Ok(EsOutReply::Ok)
    }

    /// Handles private ES output control queries (`EsOutVaPrivControlLocked`, `src/input/es_out.c:4059`).
    pub fn priv_control(&mut self, source_id: Option<usize>, query: EsOutPrivQuery) -> VlcResult<EsOutReply> {
        let src = source_id.unwrap_or(self.main_source_id);
        match query {
            EsOutPrivQuery::SetMode(mode) => {
                self.active = mode != EsOutMode::None;
                self.mode = mode;

                let handles = self.all_es_handles();
                for h in &handles {
                    if let Some((sel, same)) = self
                        .find_es(*h)
                        .map(|e| (e.is_selected(), e.pgrm_key == self.current_pgrm))
                    {
                        if sel {
                            self.unselect_es(*h, same);
                        }
                    }
                }
                for h in handles {
                    self.select_es_auto(h, false);
                }

                if mode == EsOutMode::End {
                    self.terminate();
                }
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetEs(es) => self.control(Some(src), EsOutQuery::SetEs(Some(es))),
            EsOutPrivQuery::UnsetEs(es) => self.control(Some(src), EsOutQuery::UnsetEs(es)),
            EsOutPrivQuery::RestartEs(es) => self.control(Some(src), EsOutQuery::RestartEs(Some(es))),
            EsOutPrivQuery::GetWakeUp => Ok(EsOutReply::Tick(self.get_wakeup())),
            EsOutPrivQuery::SetEsList { cat, es_ids } => {
                self.select_list(cat, &es_ids);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetEsCatIds { cat, str_ids } => {
                if let Some(p) = self.props_by_cat_mut(cat) {
                    p.str_ids = str_ids.clone();
                }
                if str_ids.is_some() {
                    self.select_list_from_props(cat);
                }
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::StopAllEs => {
                let handles = self.all_es_handles();
                let mut stopped = Vec::new();
                for h in handles {
                    if self.find_es(h).map(|e| e.is_selected()).unwrap_or(false) {
                        self.destroy_decoder(h);
                        stopped.push(h);
                    }
                }
                Ok(EsOutReply::EsList(stopped))
            }
            EsOutPrivQuery::StartAllEs(handles) => {
                for h in handles {
                    self.create_decoder(h);
                }
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::GetBuffering => Ok(EsOutReply::Bool(self.buffering)),
            EsOutPrivQuery::SetEsDelay { es, delay } => {
                if let Some(e) = self.find_es_mut(es) {
                    e.delay = delay;
                }
                self.decoder_change_delay(es);
                self.update_delay_jitter();
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetDelay { cat, delay } => {
                match cat {
                    EsCategory::Audio => self.audio_delay = delay,
                    EsCategory::Spu => self.spu_delay = delay,
                    EsCategory::Video => self.video_delay = delay,
                    _ => {}
                }
                let handles = self.all_es_handles();
                for h in handles {
                    self.decoder_change_delay(h);
                }
                self.update_delay_jitter();
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetRecordState { record, dir_path } => {
                self.set_record(record, dir_path)?;
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetPauseState { paused, date, .. } => {
                self.change_pause(paused, date);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetRebufferState { rebuffering, date } => {
                self.change_rebuffer(rebuffering, date);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetRate { rate, .. } => {
                self.change_rate(rate);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::ResetPcrFramePrev(buffering_duration) => {
                if buffering_duration == 0 {
                    self.resume_from_next_frame();
                    return Ok(EsOutReply::Ok);
                }
                let mut new_jitter = buffering_duration - self.pts_delay.max(0);
                if new_jitter > self.pts_jitter.max(0) {
                    new_jitter += self.pts_jitter.max(0);
                    if self.last_pts_jitter == VLC_TICK_INVALID {
                        self.last_pts_jitter = self.pts_jitter;
                    }
                    self.set_jitter(self.pts_delay, new_jitter, self.cr_average);
                }
                self.change_position(None);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetFrameNext | EsOutPrivQuery::SetFramePrevious => {
                let previous = matches!(query, EsOutPrivQuery::SetFramePrevious);
                if self.next_frame_es.is_none() {
                    self.next_frame_es = self
                        .es
                        .iter()
                        .find(|e| e.fmt.cat == EsCategory::Video && e.dec.is_some())
                        .map(|e| e.handle);
                }
                if let Some(nf) = self.next_frame_es {
                    if let Some(es) = self.find_es_mut(nf) {
                        if let Some(ref mut dec) = es.dec {
                            if previous {
                                dec.prev_frame_requests += 1;
                            } else {
                                dec.next_frame_requests += 1;
                            }
                        }
                    }
                }
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetTimes {
                mut position,
                mut time,
                normal_time,
                length,
                live,
            } => {
                if normal_time != VLC_TICK_INVALID {
                    if let Some(s) = self.sources.get_mut(src) {
                        s.normal_time = normal_time;
                    }
                }
                if src != self.main_source_id {
                    return Ok(EsOutReply::Ok);
                }
                if self.buffering {
                    self.events.push(EsOutEvent::Times {
                        position: 0.0,
                        time: VLC_TICK_INVALID,
                        normal_time,
                        length,
                        live,
                    });
                    return Ok(EsOutReply::Ok);
                }

                let delay = if !self.config.sout_active || !self.out_pace_control {
                    self.get_buffering()
                } else {
                    0
                };
                if time != VLC_TICK_INVALID {
                    time = (time - delay).max(VLC_TICK_0);
                }
                if length != 0 {
                    position -= delay as f64 / length as f64;
                }
                if position < 0.0 {
                    position = 0.0;
                }
                self.events.push(EsOutEvent::Times {
                    position,
                    time,
                    normal_time,
                    length,
                    live,
                });
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetJitter {
                pts_delay,
                pts_jitter,
                cr_average,
            } => {
                self.set_jitter(pts_delay, pts_jitter, cr_average);
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::GetGroupForced => Ok(EsOutReply::Int(self.group_id)),
            EsOutPrivQuery::SetEos => {
                self.drain()?;
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::FadeOut => {
                if self.video_fade_out == 0 {
                    return Err(VlcError::Generic("no fade-out configured".to_string()));
                }
                let fade = self.video_fade_out;
                for es in self.es.iter_mut().chain(self.es_slaves.iter_mut()) {
                    if es.fmt.cat == EsCategory::Video {
                        if let Some(ref mut dec) = es.dec {
                            dec.fade_out = fade;
                        }
                    }
                }
                Ok(EsOutReply::Ok)
            }
            EsOutPrivQuery::SetVbiPage { es, page } => {
                if let Some(e) = self.find_es_mut(es) {
                    if let Some(ref mut dec) = e.dec {
                        dec.vbi_page = page as i32;
                        self.events.push(EsOutEvent::VbiPage { page });
                        return Ok(EsOutReply::Ok);
                    }
                }
                Err(VlcError::Generic("no decoder for VBI page".to_string()))
            }
            EsOutPrivQuery::SetVbiTransparency { es, transparent } => {
                if let Some(e) = self.find_es_mut(es) {
                    if let Some(ref mut dec) = e.dec {
                        dec.vbi_opaque = !transparent;
                        self.events
                            .push(EsOutEvent::VbiTransparency { transparent });
                        return Ok(EsOutReply::Ok);
                    }
                }
                Err(VlcError::Generic("no decoder for VBI transparency".to_string()))
            }
        }
    }

    fn set_record(&mut self, record: bool, dir_path: Option<String>) -> VlcResult<()> {
        if !record {
            for es in &mut self.es {
                es.dec_record = None;
            }
            self.recording = false;
            self.record_dir = None;
            return Ok(());
        }
        let resolved_dir = dir_path.or_else(|| self.config.input_record_path.clone());
        self.recording = true;
        self.record_dir = resolved_dir;
        for es in &mut self.es {
            if es.dec.is_some() {
                let mut rec = DecoderState::new(es.handle, es.fmt.cat, true);
                if self.buffering {
                    rec.waiting = true;
                }
                es.dec_record = Some(rec);
            }
        }
        Ok(())
    }

    fn terminate(&mut self) {
        if self.recording {
            let _ = self.set_record(false, None);
        }
        let handles = self.all_es_handles();
        for h in handles {
            if let Some(es) = self.find_es_mut(h) {
                es.dec = None;
                es.dec_record = None;
                es.terminated = true;
            }
        }
        self.es.clear();
        self.es_slaves.clear();

        for pgrm in self.programs.drain(..) {
            self.events.push(EsOutEvent::ProgramDel { id: pgrm.id });
        }
        self.current_pgrm = None;
        self.events.push(EsOutEvent::MetaEpg);
    }

    fn global_meta(&mut self, meta: &VlcMeta) {
        let pgrm_meta = self
            .current_pgrm
            .and_then(|pk| self.find_pgrm(pk))
            .and_then(|p| p.meta.clone());
        self.apply_meta(Some(meta), pgrm_meta.as_ref());
    }

    fn apply_meta(&mut self, meta: Option<&VlcMeta>, program_meta: Option<&VlcMeta>) {
        if let Some(m) = meta {
            for (k, v) in &m.fields {
                self.item_meta.set(k.clone(), v.clone());
            }
            let pgrm_has_title = program_meta.and_then(|pm| pm.get("Title")).is_some();
            if !pgrm_has_title {
                if let Some(t) = m.get("Title") {
                    self.item_meta.set("Name", t);
                }
            }
        }
        let art = program_meta
            .and_then(|pm| pm.get("ArtworkURL"))
            .or_else(|| meta.and_then(|m| m.get("ArtworkURL")))
            .map(|s| s.to_string());
        if let Some(art_url) = art {
            if art_url.starts_with("attachment://") && self.config.sout_active {
                self.item_meta.fields.remove("ArtworkURL");
            } else {
                self.item_meta.set("ArtworkURL", art_url);
            }
        }
        self.events.push(EsOutEvent::Meta);
    }

    fn program_meta(&mut self, source_id: usize, group: i32, meta: &VlcMeta) {
        if meta.get("Title").is_none()
            && meta.get("ESNowPlaying").is_none()
            && meta.get("Publisher").is_none()
        {
            return;
        }
        if group < 0 {
            self.global_meta(meta);
            return;
        }
        if !self.is_program_visible(source_id, group) {
            return;
        }
        let Ok(key) = self.program_insert(source_id, group) else {
            return;
        };

        let mut merged = VlcMeta::new();
        for (k, v) in &meta.fields {
            merged.set(k.clone(), v.clone());
        }
        if let Some(pgrm) = self.find_pgrm_mut(key) {
            pgrm.meta = Some(merged);
        }
        if self.current_pgrm == Some(key) {
            self.apply_meta(None, Some(meta));
        }
        if let Some(title) = meta.get("Title").filter(|t| !t.is_empty()) {
            let text = match meta.get("Publisher").filter(|p| !p.is_empty()) {
                Some(pub_name) => format!("{title} [{pub_name}]"),
                None => title.to_string(),
            };
            self.events.push(EsOutEvent::ProgramUpdated {
                id: group,
                title: text,
            });
            if self.current_pgrm == Some(key) {
                self.events.push(EsOutEvent::ProgramSelect { id: group });
            }
        }
    }

    fn program_epg(&mut self, source_id: usize, group: i32, epg: &VlcEpg) {
        if !self.is_program_visible(source_id, group) {
            return;
        }
        let Ok(key) = self.program_insert(source_id, group) else {
            return;
        };
        let mut copy = epg.clone();
        copy.name = self.find_pgrm(key).map(es_out_program_get_program_name);

        if let Some(existing) = self.item_epg.iter_mut().find(|e| e.source_id == copy.source_id) {
            *existing = copy;
        } else {
            self.item_epg.push(copy);
        }
        self.events.push(EsOutEvent::MetaEpg);
    }
}

/// Parses `clock-master` option string (`clock_source_Inherit`, `src/input/es_out.c:318`).
pub fn clock_source_inherit(val: &str) -> ClockMasterSource {
    match val.trim().to_ascii_lowercase().as_str() {
        "0" | "audio" => ClockMasterSource::Audio,
        "1" | "monotonic" => ClockMasterSource::Monotonic,
        "input" => ClockMasterSource::Input,
        "auto" | _ => ClockMasterSource::Auto,
    }
}

/// Parses `mouse-pause-policy` option string (`mouse_pause_policy_inherit`, `src/input/es_out.c:364`).
pub fn mouse_pause_policy_inherit(val: &str) -> MousePausePolicy {
    match val.trim() {
        "disabled" => MousePausePolicy::Disabled,
        "auto" | "pause-on-released" | _ => MousePausePolicy::ImmediatePauseOnReleased,
    }
}

/// Reduces a fraction `num / den` by its GCD (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32) -> (u32, u32) {
    if num == 0 || den == 0 {
        return (num, den);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    (num / a, den / a)
}

/// Sanitizes ES format fields (`EsOutFillEsFmt`, `src/input/es_out.c:2326`).
pub fn es_out_fill_es_fmt(item_meta: &VlcMeta, fmt: &mut EsFormat) {
    match fmt.cat {
        EsCategory::Audio => {
            if let Some(g) = item_meta
                .get("REPLAYGAIN_TRACK_GAIN")
                .and_then(|s| s.trim_end_matches(" dB").trim().parse::<f32>().ok())
            {
                if !fmt.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_TRACK] {
                    fmt.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
                    fmt.audio_replay_gain.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = g;
                }
            }
            if let Some(g) = item_meta
                .get("REPLAYGAIN_ALBUM_GAIN")
                .and_then(|s| s.trim_end_matches(" dB").trim().parse::<f32>().ok())
            {
                if !fmt.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] {
                    fmt.audio_replay_gain.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
                    fmt.audio_replay_gain.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] = g;
                }
            }
        }
        EsCategory::Video => {
            if fmt.video.visible_width != 0 {
                if fmt.video.visible_width > fmt.video.width {
                    fmt.video.visible_width = fmt.video.width;
                }
                if fmt.video.x_offset > fmt.video.width - fmt.video.visible_width {
                    fmt.video.x_offset = fmt.video.width - fmt.video.visible_width;
                }
            } else if fmt.video.x_offset > fmt.video.width {
                fmt.video.x_offset = fmt.video.width;
            }

            if fmt.video.visible_height != 0 {
                if fmt.video.visible_height > fmt.video.height {
                    fmt.video.visible_height = fmt.video.height;
                }
                if fmt.video.y_offset > fmt.video.height - fmt.video.visible_height {
                    fmt.video.y_offset = fmt.video.height - fmt.video.visible_height;
                }
            } else if fmt.video.y_offset > fmt.video.height {
                fmt.video.y_offset = fmt.video.height;
            }

            if fmt.video.visible_width == 0 || fmt.video.visible_height == 0 {
                fmt.video.visible_width = fmt.video.width.saturating_sub(fmt.video.x_offset);
                fmt.video.visible_height = fmt.video.height.saturating_sub(fmt.video.y_offset);
            }

            if fmt.video.frame_rate != 0 && fmt.video.frame_rate_base != 0 {
                let (r, b) = vlc_ureduce(fmt.video.frame_rate, fmt.video.frame_rate_base);
                fmt.video.frame_rate = r;
                fmt.video.frame_rate_base = b;
            }
        }
        _ => {}
    }
}

/// Builds a stable string ES ID (`EsOutCreateStrId`, `src/input/es_out.c:2392`).
pub fn es_out_create_str_id(
    fmt: &EsFormat,
    stable: bool,
    source_id: Option<&str>,
    master_str_id: Option<&str>,
) -> VlcResult<String> {
    let mut out = String::new();
    if let Some(m) = master_str_id {
        out.push_str(m);
        out.push_str("/cc/");
    } else if let Some(src) = source_id {
        if src.contains(',') {
            return Err(VlcError::InvalidArg(
                "source str_id must not contain ','".to_string(),
            ));
        }
        out.push_str(src);
        out.push('/');
    }

    let cat_str = match fmt.cat {
        EsCategory::Video => "video",
        EsCategory::Audio => "audio",
        EsCategory::Spu => "spu",
        EsCategory::Data => "data",
        EsCategory::Unknown => "unknown",
    };
    out.push_str(cat_str);

    if !stable {
        out.push_str("/auto");
    }
    out.push('/');
    out.push_str(&fmt.id.to_string());
    Ok(out)
}

/// Checks whether `str_id` matches any comma-separated token in `str_ids` (`EsOutIdMatchStrIds`).
pub fn es_out_id_match_str_ids(str_id: &str, str_ids: &str) -> bool {
    str_ids.split(',').any(|tok| tok == str_id)
}

/// Generates a human-readable track title (`EsGetTitle`, `src/input/es_out.c:757`).
pub fn es_get_title(es: &EsOutId) -> Option<String> {
    let desc = es.fmt.description.as_deref().filter(|s| !s.is_empty());
    let lang = es.language.as_deref().filter(|s| !s.is_empty());
    match (desc, lang) {
        (Some(d), None) => Some(d.to_string()),
        (Some(d), Some(l)) => Some(format!("{d} - [{l}]")),
        (None, Some(l)) => Some(format!("Track {} - [{l}]", es.pos + 1)),
        (None, None) => Some(format!("Track {}", es.pos + 1)),
    }
}

pub fn es_out_program_get_meta_name(pgrm: &EsOutPgrm) -> String {
    if let Some(title) = pgrm.meta.as_ref().and_then(|m| m.get("Title")) {
        format!("{title} [Program {}]", pgrm.id)
    } else {
        format!("Program {}", pgrm.id)
    }
}

pub fn es_out_program_get_program_name(pgrm: &EsOutPgrm) -> String {
    if let Some(title) = pgrm.meta.as_ref().and_then(|m| m.get("Title")) {
        title.to_string()
    } else {
        format!("Program {}", pgrm.id)
    }
}

pub fn es_info_category_name(es: &EsOutId) -> String {
    format!("Stream '{}'", es.id.str_id)
}

/// Builds the metadata/info map for an ES track (`EsOutUpdateInfo`, `src/input/es_out.c:4685`).
pub fn build_es_info(es: &EsOutId, extra_meta: Option<&VlcMeta>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let fmt_es = &es.fmt;
    let fmt = es.effective_fmt();

    if let Some(ref title) = es.title {
        map.insert("Title".to_string(), title.clone());
    }
    if fmt_es.original_fourcc != VlcFourcc(0) {
        map.insert("Codec".to_string(), fmt_es.original_fourcc.to_string());
    }
    if let Some(ref lang) = es.language {
        if !lang.is_empty() {
            map.insert("Language".to_string(), lang.clone());
        }
    }
    let desc = fmt
        .description
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| fmt_es.description.as_deref().filter(|s| !s.is_empty()));
    if let Some(d) = desc {
        map.insert("Description".to_string(), d.to_string());
    }
    if fmt_es.bitrate > 0 {
        map.insert(
            "Bitrate".to_string(),
            format!("{} kb/s", fmt_es.bitrate / 1000),
        );
    }

    match fmt.cat {
        EsCategory::Audio => {
            map.insert("Type".to_string(), "Audio".to_string());
            if fmt_es.audio.channels != 0 || fmt_es.audio.physical_channels != 0 {
                let ch = if fmt_es.audio.channels != 0 {
                    fmt_es.audio.channels as u32
                } else {
                    fmt_es.audio.physical_channels.count_ones()
                };
                map.insert("Channels".to_string(), ch.to_string());
            }
            if fmt_es.audio.rate != 0 {
                map.insert("Sample rate".to_string(), format!("{} Hz", fmt_es.audio.rate));
            }
            if fmt_es.audio.bitspersample != 0 {
                map.insert(
                    "Bits per sample".to_string(),
                    fmt_es.audio.bitspersample.to_string(),
                );
            }
            if fmt.audio.format != VlcFourcc(0) && fmt.audio.format != fmt_es.codec {
                map.insert("Decoded format".to_string(), fmt.audio.format.to_string());
            }
            if fmt.audio.rate != 0 && fmt.audio.rate != fmt_es.audio.rate {
                map.insert(
                    "Decoded sample rate".to_string(),
                    format!("{} Hz", fmt.audio.rate),
                );
            }
            if fmt.audio.bitspersample != 0 && fmt.audio.bitspersample != fmt_es.audio.bitspersample {
                map.insert(
                    "Decoded bits per sample".to_string(),
                    fmt.audio.bitspersample.to_string(),
                );
            }
            if fmt.bitrate > 0 {
                map.insert(
                    "Decoded Bitrate".to_string(),
                    format!("{} kb/s", fmt.bitrate / 1000),
                );
            }
            for (idx, name) in [
                (AUDIO_REPLAY_GAIN_TRACK, "Track replay gain"),
                (AUDIO_REPLAY_GAIN_ALBUM, "Album replay gain"),
            ] {
                if fmt.audio_replay_gain.pb_gain[idx] {
                    map.insert(
                        name.to_string(),
                        format!("{:.2} dB", fmt.audio_replay_gain.pf_gain[idx]),
                    );
                }
            }
        }
        EsCategory::Video => {
            map.insert("Type".to_string(), "Video".to_string());
            if fmt.video.visible_width > 0 && fmt.video.visible_height > 0 {
                map.insert(
                    "Video resolution".to_string(),
                    format!("{}x{}", fmt.video.visible_width, fmt.video.visible_height),
                );
            }
            if fmt.video.width > 0 && fmt.video.height > 0 {
                map.insert(
                    "Buffer dimensions".to_string(),
                    format!("{}x{}", fmt.video.width, fmt.video.height),
                );
            }
            if fmt.video.frame_rate > 0 && fmt.video.frame_rate_base > 0 {
                let fps = if fmt.video.frame_rate_base == 1 {
                    fmt.video.frame_rate.to_string()
                } else {
                    format!(
                        "{:.6}",
                        fmt.video.frame_rate as f64 / fmt.video.frame_rate_base as f64
                    )
                };
                map.insert("Frame rate".to_string(), fps);
            }
            if fmt.video.chroma != VlcFourcc(0) {
                map.insert("Decoded format".to_string(), fmt.video.chroma.to_string());
            }
            map.insert(
                "Orientation".to_string(),
                fmt.video.orientation.name().to_string(),
            );
            if fmt.video.primaries != ColorPrimaries::Undef {
                map.insert(
                    "Color primaries".to_string(),
                    fmt.video.primaries.name().to_string(),
                );
            }
            if fmt.video.transfer != TransferFunc::Undef {
                map.insert(
                    "Color transfer function".to_string(),
                    fmt.video.transfer.name().to_string(),
                );
            }
            if fmt.video.space != ColorSpace::Undef {
                map.insert("Color space".to_string(), fmt.video.space.name().to_string());
            }
            if fmt.video.color_range != ColorRange::Undef {
                map.insert(
                    "Color Range".to_string(),
                    fmt.video.color_range.name().to_string(),
                );
            }
            if fmt.video.chroma_location != ChromaLocation::Undef {
                map.insert(
                    "Chroma location".to_string(),
                    fmt.video.chroma_location.name().to_string(),
                );
            }
            if fmt.video.multiview_mode != MultiviewMode::Mode2D {
                map.insert(
                    "Stereo Mode".to_string(),
                    fmt.video.multiview_mode.name().to_string(),
                );
                map.insert(
                    "First Stereo Eye".to_string(),
                    if fmt.video.multiview_right_eye_first {
                        "Right"
                    } else {
                        "Left"
                    }
                    .to_string(),
                );
            }
            if let Some(proj) = fmt.video.projection_mode.name() {
                map.insert("Projection".to_string(), proj.to_string());
                map.insert("Yaw".to_string(), format!("{:.2}", fmt.video.pose.yaw));
                map.insert("Pitch".to_string(), format!("{:.2}", fmt.video.pose.pitch));
                map.insert("Roll".to_string(), format!("{:.2}", fmt.video.pose.roll));
                map.insert(
                    "Field of view".to_string(),
                    format!("{:.2}", fmt.video.pose.fov),
                );
            }
            if fmt.video.mastering.max_luminance != 0 {
                map.insert(
                    "Max. mastering luminance".to_string(),
                    format!("{:.4} cd/m²", fmt.video.mastering.max_luminance as f32 / 10000.0),
                );
            }
            if fmt.video.mastering.min_luminance != 0 {
                map.insert(
                    "Min. mastering luminance".to_string(),
                    format!("{:.4} cd/m²", fmt.video.mastering.min_luminance as f32 / 10000.0),
                );
            }
            if fmt.video.mastering.primaries[4] != 0 && fmt.video.mastering.primaries[5] != 0 {
                map.insert(
                    "Mastering Primary R".to_string(),
                    format!(
                        "x={:.4} y={:.4}",
                        fmt.video.mastering.primaries[4] as f32 / 50000.0,
                        fmt.video.mastering.primaries[5] as f32 / 50000.0
                    ),
                );
            }
            if fmt.video.mastering.primaries[0] != 0 && fmt.video.mastering.primaries[1] != 0 {
                map.insert(
                    "Mastering Primary G".to_string(),
                    format!(
                        "x={:.4} y={:.4}",
                        fmt.video.mastering.primaries[0] as f32 / 50000.0,
                        fmt.video.mastering.primaries[1] as f32 / 50000.0
                    ),
                );
            }
            if fmt.video.mastering.primaries[2] != 0 && fmt.video.mastering.primaries[3] != 0 {
                map.insert(
                    "Mastering Primary B".to_string(),
                    format!(
                        "x={:.4} y={:.4}",
                        fmt.video.mastering.primaries[2] as f32 / 50000.0,
                        fmt.video.mastering.primaries[3] as f32 / 50000.0
                    ),
                );
            }
            if fmt.video.mastering.white_point[0] != 0 && fmt.video.mastering.white_point[1] != 0 {
                map.insert(
                    "Mastering White point".to_string(),
                    format!(
                        "x={:.4} y={:.4}",
                        fmt.video.mastering.white_point[0] as f32 / 50000.0,
                        fmt.video.mastering.white_point[1] as f32 / 50000.0
                    ),
                );
            }
            if fmt.video.lighting.max_cll != 0 {
                map.insert(
                    "MaxCLL".to_string(),
                    format!("{} cd/m²", fmt.video.lighting.max_cll),
                );
            }
            if fmt.video.lighting.max_fall != 0 {
                map.insert(
                    "MaxFALL".to_string(),
                    format!("{} cd/m²", fmt.video.lighting.max_fall),
                );
            }
        }
        EsCategory::Spu => {
            map.insert("Type".to_string(), "Subtitle".to_string());
        }
        _ => {}
    }

    if let Some(m) = extra_meta {
        for (k, v) in &m.fields {
            map.insert(k.clone(), v.clone());
        }
    }
    map
}

const ISO639_TABLE: &[(&str, &str, &str, &str)] = &[
    ("en", "eng", "eng", "English"),
    ("fr", "fre", "fra", "French"),
    ("de", "ger", "deu", "German"),
    ("es", "spa", "spa", "Spanish"),
    ("it", "ita", "ita", "Italian"),
    ("pt", "por", "por", "Portuguese"),
    ("ja", "jpn", "jpn", "Japanese"),
    ("ko", "kor", "kor", "Korean"),
    ("zh", "chi", "zho", "Chinese"),
    ("ru", "rus", "rus", "Russian"),
    ("ar", "ara", "ara", "Arabic"),
    ("nl", "dut", "nld", "Dutch"),
    ("pl", "pol", "pol", "Polish"),
    ("sv", "swe", "swe", "Swedish"),
    ("tr", "tur", "tur", "Turkish"),
    ("hi", "hin", "hin", "Hindi"),
];

fn find_iso639(code_or_name: &str, match_name: bool) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    let lower = code_or_name.trim().to_ascii_lowercase();
    ISO639_TABLE.iter().copied().find(|&(c2, c2b, c2t, name)| {
        c2 == lower
            || c2b == lower
            || c2t == lower
            || (match_name && name.to_ascii_lowercase() == lower)
    })
}

/// Expands an ISO-639 code into its English display name (`LanguageGetName`, `src/input/es_out.c:4530`).
pub fn language_get_name(code: Option<&str>) -> Option<String> {
    let Some(c) = code else {
        return Some(String::new());
    };
    if c == "und" {
        return Some(String::new());
    }
    let match_name = c.len() != 2 && c.len() != 3;
    match find_iso639(c, match_name) {
        Some((_, _, _, name)) => Some(name.to_string()),
        None => Some(c.to_string()),
    }
}

/// Normalizes a language tag or name into its 3-char ISO-639-2B code (`LanguageGetCode`, `src/input/es_out.c:4553`).
pub fn language_get_code(lang: Option<&str>) -> String {
    if let Some(l) = lang {
        if let Some((_, c2b, _, _)) = find_iso639(l, true) {
            return c2b.to_string();
        }
    }
    "???".to_string()
}

/// Splits a comma-separated list of language preferences (`LanguageSplit`, `src/input/es_out.c:4565`).
pub fn language_split(langs: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in langs.split(',') {
        if part.is_empty() {
            continue;
        }
        if part == "any" || part == "none" {
            out.push(part.to_string());
        } else {
            let code = language_get_code(Some(part));
            if code != "???" {
                out.push(code);
            }
        }
    }
    out
}

/// Returns the first matching index in a preference list (`LanguageArrayIndex`, `src/input/es_out.c:4617`).
pub fn language_array_index(langs: &[String], lang: Option<&str>) -> Option<usize> {
    let lang = lang?;
    for (i, entry) in langs.iter().enumerate() {
        if entry.eq_ignore_ascii_case(lang)
            || (entry.eq_ignore_ascii_case("any") && !lang.eq_ignore_ascii_case("none"))
        {
            return Some(i);
        }
        if entry.eq_ignore_ascii_case("none") {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_source_and_mouse_policy_parsing() {
        assert_eq!(clock_source_inherit("0"), ClockMasterSource::Audio);
        assert_eq!(clock_source_inherit("1"), ClockMasterSource::Monotonic);
        assert_eq!(clock_source_inherit("AUDIO"), ClockMasterSource::Audio);
        assert_eq!(clock_source_inherit("input"), ClockMasterSource::Input);
        assert_eq!(clock_source_inherit("unknown"), ClockMasterSource::Auto);

        assert_eq!(
            mouse_pause_policy_inherit("disabled"),
            MousePausePolicy::Disabled
        );
        assert_eq!(
            mouse_pause_policy_inherit("pause-on-released"),
            MousePausePolicy::ImmediatePauseOnReleased
        );
    }

    #[test]
    fn language_split_and_index_respect_any_and_none() {
        let prefs = language_split("fr,en,none,de");
        assert_eq!(prefs, vec!["fre", "eng", "none", "ger"]);
        assert_eq!(language_array_index(&prefs, Some("eng")), Some(1));
        // "ger" appears after "none", so it must not match.
        assert_eq!(language_array_index(&prefs, Some("ger")), None);

        let any_prefs = language_split("jpn,any");
        assert_eq!(language_array_index(&any_prefs, Some("spa")), Some(1));
        assert_eq!(language_array_index(&any_prefs, Some("none")), None);
    }

    #[test]
    fn es_fmt_sanitization_and_str_id() {
        let mut fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264"));
        fmt.id = 42;
        fmt.video.width = 1920;
        fmt.video.height = 1080;
        fmt.video.x_offset = 100;
        fmt.video.visible_width = 1900; // exceeds width - x_offset
        fmt.video.frame_rate = 60000;
        fmt.video.frame_rate_base = 1001;

        es_out_fill_es_fmt(&VlcMeta::new(), &mut fmt);
        assert_eq!(fmt.video.x_offset, 20);
        assert_eq!(fmt.video.visible_height, 1080);

        fmt.video.frame_rate = 60;
        fmt.video.frame_rate_base = 2;
        es_out_fill_es_fmt(&VlcMeta::new(), &mut fmt);
        assert_eq!((fmt.video.frame_rate, fmt.video.frame_rate_base), (30, 1));

        let sid = es_out_create_str_id(&fmt, true, Some("src0"), None).unwrap();
        assert_eq!(sid, "src0/video/42");
        let auto_sid = es_out_create_str_id(&fmt, false, None, Some("src0/video/42")).unwrap();
        assert_eq!(auto_sid, "src0/video/42/cc/video/auto/42");
    }

    #[test]
    fn es_out_selection_pcr_buffering_and_delay() {
        let mut cfg = EsOutConfig::default();
        cfg.audio_language = Some("fr,en".to_string());
        let mut out = EsOutSys::new(cfg);

        out.priv_control(None, EsOutPrivQuery::SetMode(EsOutMode::Auto))
            .unwrap();
        out.priv_control(
            None,
            EsOutPrivQuery::SetJitter {
                pts_delay: vlc_tick_from_ms(300),
                pts_jitter: vlc_tick_from_ms(50),
                cr_average: 40,
            },
        )
        .unwrap();

        let mut afmt_en = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        afmt_en.id = 1;
        afmt_en.language = Some("en".to_string());
        let h_en = out.add_es(None, &afmt_en).unwrap();

        let mut afmt_fr = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        afmt_fr.id = 2;
        afmt_fr.language = Some("fr".to_string());
        let h_fr = out.add_es(None, &afmt_fr).unwrap();

        // French should win over English and unselect English under Exclusive policy.
        assert_eq!(
            out.control(None, EsOutQuery::GetEsState { es: h_en }).unwrap(),
            EsOutReply::Bool(false)
        );
        assert_eq!(
            out.control(None, EsOutQuery::GetEsState { es: h_fr }).unwrap(),
            EsOutReply::Bool(true)
        );

        // Drive PCR past buffering window (300ms + 50ms = 350ms).
        out.now_tick = vlc_tick_from_ms(100);
        out.control(None, EsOutQuery::SetPcr(VLC_TICK_0))
            .unwrap();
        assert!(out.buffering);

        out.now_tick = vlc_tick_from_ms(500);
        out.control(None, EsOutQuery::SetPcr(VLC_TICK_0 + vlc_tick_from_ms(400)))
            .unwrap();
        assert!(!out.buffering);

        // Per-ES negative delay increases tracks_pts_delay.
        out.priv_control(
            None,
            EsOutPrivQuery::SetEsDelay {
                es: h_fr,
                delay: vlc_tick_from_ms(-120),
            },
        )
        .unwrap();
        assert_eq!(out.tracks_pts_delay, vlc_tick_from_ms(120));
    }

    #[test]
    fn mouse_drag_suppresses_click_for_360_video() {
        let mut out = EsOutSys::new(EsOutConfig::default());
        out.priv_control(None, EsOutPrivQuery::SetMode(EsOutMode::Auto))
            .unwrap();

        let mut vfmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        vfmt.id = 10;
        vfmt.video.projection_mode = ProjectionMode::Equirectangular;
        let hv = out.add_es(None, &vfmt).unwrap();

        out.events.clear();
        out.on_mouse_event(
            hv,
            Some(VlcMouse {
                x: 10,
                y: 10,
                pressed_buttons: MOUSE_BUTTON_LEFT,
            }),
        );
        out.on_mouse_event(
            hv,
            Some(VlcMouse {
                x: 25,
                y: 15,
                pressed_buttons: MOUSE_BUTTON_LEFT,
            }),
        );
        out.on_mouse_event(
            hv,
            Some(VlcMouse {
                x: 25,
                y: 15,
                pressed_buttons: 0,
            }),
        );
        assert!(!out.events.iter().any(|e| matches!(e, EsOutEvent::MouseLeft)));

        // Non-dragged click emits MouseLeft.
        out.on_mouse_event(
            hv,
            Some(VlcMouse {
                x: 25,
                y: 15,
                pressed_buttons: MOUSE_BUTTON_LEFT,
            }),
        );
        out.on_mouse_event(
            hv,
            Some(VlcMouse {
                x: 25,
                y: 15,
                pressed_buttons: 0,
            }),
        );
        assert!(out.events.iter().any(|e| matches!(e, EsOutEvent::MouseLeft)));
    }
}
