//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/chain.c`.
//!
//! Original upstream file: `modules/video_chroma/chain.c`
//! ("chain.c : chain multiple video filter modules as a last resort solution")
//! Copyright (C) 2007-2017 VLC authors and VideoLAN
//! Authors: Antoine Cellerier <dionoea at videolan dot org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::collections::{HashMap, HashSet};
use crate::prelude::*;

/// Module description string matching `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Video filtering using a chain of video filter modules";

/// Video converter module priority (`set_callback_video_converter( ActivateConverter, 1 )`).
pub const CONVERTER_PRIORITY: i32 = 1;

/// Maximum recursion depth constant (`CHAIN_LEVEL_MAX` in `chain.c`).
pub const CHAIN_LEVEL_MAX: u32 = 2;

/// Maximum number of indirect chroma conversion steps (`VLC_CHROMA_CONV_MAX_INDIRECT_STEPS`).
pub const VLC_CHROMA_CONV_MAX_INDIRECT_STEPS: usize = 1;

/// Maximum number of chromas in a probed chain (`VLC_CHROMA_CONV_CHAIN_COUNT_MAX`).
pub const VLC_CHROMA_CONV_CHAIN_COUNT_MAX: usize = 2 + VLC_CHROMA_CONV_MAX_INDIRECT_STEPS;

/// Object variable name used to guard against recursive `chain` instantiation.
pub const CHAIN_LEVEL_VAR: &str = "chain-level";

/// Object variable name triggered by `RestartFilterCallback`.
pub const VIDEO_FILTER_VAR: &str = "video-filter";

/// Chroma probe flags (`VLC_CHROMA_CONV_FLAG_*`).
pub const VLC_CHROMA_CONV_FLAG_ONLY_YUV: u32 = 0x1;
pub const VLC_CHROMA_CONV_FLAG_ONLY_RGB: u32 = 0x2;
pub const VLC_CHROMA_CONV_FLAG_SORT_COST: u32 = 0x4;

/// Picture orientation (`video_orientation_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        (self as u8).count_ones() % 2 == 1
    }

    /// Decomposes orientation into `(angle_deg, hflip)` matching `transform_GetBasicOps`.
    const fn basic_ops(self) -> (u32, bool) {
        let hflip = self.is_mirror();
        let angle = match self {
            Self::RightTop | Self::LeftTop => 90,
            Self::BottomRight | Self::BottomLeft => 180,
            Self::LeftBottom | Self::RightBottom => 270,
            Self::TopRight | Self::TopLeft => 0,
        };
        (angle, hflip)
    }

    const fn from_basic_ops(angle: u32, hflip: bool) -> Self {
        match (angle % 360, hflip) {
            (0, false) => Self::TopLeft,
            (0, true) => Self::TopRight,
            (90, false) => Self::RightTop,
            (90, true) => Self::LeftTop,
            (180, false) => Self::BottomRight,
            (180, true) => Self::BottomLeft,
            (270, false) => Self::LeftBottom,
            (270, true) => Self::RightBottom,
            _ => Self::TopLeft,
        }
    }

    const fn inverse(self) -> Self {
        match self {
            Self::RightTop => Self::LeftBottom,
            Self::LeftBottom => Self::RightTop,
            other => other,
        }
    }
}

/// Video format description (`video_format_t` subset needed for filter chains).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with given chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            ..Self::default()
        }
    }

    /// Checks whether two video formats have the same chroma (`video_format_IsSameChroma`).
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }

    /// Transforms this format to `dst_orientation` (`video_format_TransformTo` /
    /// `video_format_TransformBy` in `src/misc/es_format.c`).
    pub fn transform_to(&mut self, dst_orientation: VideoOrientation) {
        let (angle1, hflip1) = self.orientation.basic_ops();
        let (angle2, hflip2) = dst_orientation.inverse().basic_ops();
        let transform = VideoOrientation::from_basic_ops((angle1 + angle2) % 360, hflip1 ^ hflip2);

        let (t_angle, t_hflip) = transform.basic_ops();
        let (cur_angle, cur_hflip) = self.orientation.basic_ops();
        let new_angle = (cur_angle + 360 - t_angle) % 360;
        let new_hflip = cur_hflip ^ t_hflip;

        let new_orient = if new_hflip {
            match new_angle {
                0 => VideoOrientation::TopRight,
                90 => VideoOrientation::RightBottom,
                180 => VideoOrientation::BottomLeft,
                270 => VideoOrientation::LeftTop,
                _ => VideoOrientation::TopLeft,
            }
        } else {
            match new_angle {
                90 => VideoOrientation::RightTop,
                180 => VideoOrientation::BottomRight,
                270 => VideoOrientation::LeftBottom,
                _ => VideoOrientation::TopLeft,
            }
        };

        if self.orientation.is_swap() != new_orient.is_swap() {
            std::mem::swap(&mut self.width, &mut self.height);
            std::mem::swap(&mut self.visible_width, &mut self.visible_height);
            std::mem::swap(&mut self.x_offset, &mut self.y_offset);
            std::mem::swap(&mut self.sar_num, &mut self.sar_den);
        }

        self.orientation = new_orient;
    }
}

/// Elementary stream format (`es_format_t` subset needed for video filter chains).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc(0),
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    /// Initializes a video `EsFormat` from a `VideoFormat` (`es_format_InitFromVideo`).
    pub fn from_video(video: VideoFormat) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: video.chroma,
            video,
        }
    }
}

/// Opaque handle representing a VLC video context (`vlc_video_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoContext(pub u64);

/// Opaque handle representing a VLC decoder device (`vlc_decoder_device`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DecoderDevice(pub u64);

/// Video picture (`picture_t`) flowing through the filter chain.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
    pub context: Option<VideoContext>,
}

impl Picture {
    /// Allocates a new picture from a `VideoFormat`.
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            frame: VlcFrame::new(data),
            context: None,
        }
    }
}

/// Mouse state (`vlc_mouse_t` from `include/vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: i32,
    pub double_click: bool,
}

impl VlcMouse {
    /// Initializes mouse state (`vlc_mouse_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Returns `(dx, dy)` motion between `old` and `self` (`vlc_mouse_GetMotion`).
    pub const fn motion_from(&self, old: &Self) -> (i32, i32) {
        (self.x - old.x, self.y - old.y)
    }
}

/// Chroma conversion probe result (`struct vlc_chroma_conv_result`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromaConvResult {
    pub chain: Vec<VlcFourcc>,
    pub cost: u32,
    pub quality: u32,
}

impl ChromaConvResult {
    /// Formats the probed chroma chain (`vlc_chroma_conv_result_ToString`).
    pub fn to_string_repr(&self) -> String {
        self.chain
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" -> ")
    }
}

/// Configuration parameters passed to a chained filter (`config_chain_t` equivalent).
pub type FilterConfig = HashMap<String, VlcValue>;

/// Log severity level for chain diagnostics.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
}

/// Identifier of a filter instance inside a chain (`filter_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FilterHandle(pub u64);

/// Trait implemented by an individual stage in a video filter chain.
pub trait VideoFilterStage {
    /// Processes a picture (`filter_video`). Returning `Ok(None)` drops the picture.
    fn filter_video(&mut self, pic: Picture) -> VlcResult<Option<Picture>>;

    /// Flushes buffered frames (`flush`).
    fn flush(&mut self) {}

    /// Transforms mouse coordinates (`video_mouse`).
    fn video_mouse(&mut self, _mouse: &mut VlcMouse, _old: &VlcMouse) -> VlcResult<()> {
        Ok(())
    }

    /// Output format produced by this stage.
    fn fmt_out(&self) -> &EsFormat;

    /// Output video context produced by this stage.
    fn vctx_out(&self) -> Option<VideoContext> {
        None
    }
}

/// Host abstraction providing parent object variables, picture allocation,
/// chroma conversion probing, and stage instantiation.
pub trait ChainHost {
    /// Queries whether variable `name` exists on the parent object (`var_Type(parent, name) != 0`).
    fn parent_has_var(&self, name: &str) -> bool;

    /// Creates variable `name` on this filter object (`var_Create`).
    fn create_var(&mut self, name: &str);

    /// Destroys variable `name` on this filter object (`var_Destroy`).
    fn destroy_var(&mut self, name: &str);

    /// Triggers variable callback `name` (`var_TriggerCallback`).
    fn trigger_callback(&mut self, name: &str) -> VlcResult<()>;

    /// Allocates a new output picture from the parent filter (`filter_NewPicture`).
    fn new_picture(&mut self, fmt: &VideoFormat) -> VlcResult<Picture>;

    /// Holds the parent decoder device (`filter_HoldDecoderDevice`).
    fn hold_decoder_device(&mut self) -> Option<DecoderDevice>;

    /// Probes possible chroma conversion paths (`vlc_chroma_conv_Probe`).
    fn probe_chroma(
        &self,
        in_chroma: VlcFourcc,
        out_chroma: VlcFourcc,
        width: u32,
        height: u32,
        max_indirect_steps: usize,
        flags: u32,
    ) -> Vec<ChromaConvResult>;

    /// Instantiates a video converter stage from `fmt_in` (+ `vctx_in`) to `fmt_out`.
    fn create_converter(
        &mut self,
        fmt_in: &EsFormat,
        vctx_in: Option<VideoContext>,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn VideoFilterStage>>;

    /// Instantiates a named video filter stage.
    fn create_filter(
        &mut self,
        name: &str,
        cfg: &FilterConfig,
        fmt_in: &EsFormat,
        vctx_in: Option<VideoContext>,
    ) -> VlcResult<(FilterHandle, Box<dyn VideoFilterStage>)>;

    /// Registers proxy callbacks for a child video filter (`filter_AddProxyCallbacks`).
    fn add_proxy_callbacks(&mut self, _filter: FilterHandle) {}

    /// Removes proxy callbacks for a child video filter (`filter_DelProxyCallbacks`).
    fn del_proxy_callbacks(&mut self, _filter: FilterHandle) {}

    /// Logs a diagnostic message (`msg_Dbg` / `msg_Info` / `msg_Warn`).
    fn log(&mut self, _level: LogLevel, _message: &str) {}
}

/// Internal video filter chain (`filter_chain_t`).
struct InternalFilterChain {
    fmt_in: EsFormat,
    vctx_in: Option<VideoContext>,
    fmt_out: EsFormat,
    vctx_out: Option<VideoContext>,
    allow_fmt_out_change: bool,
    stages: Vec<Box<dyn VideoFilterStage>>,
}

impl InternalFilterChain {
    /// Mirrors `filter_chain_NewVideo`.
    fn new_video(fmt_in: EsFormat, vctx_in: Option<VideoContext>, allow_fmt_out_change: bool) -> Self {
        let fmt_out = fmt_in.clone();
        Self {
            fmt_in,
            vctx_in,
            fmt_out,
            vctx_out: vctx_in,
            allow_fmt_out_change,
            stages: Vec::new(),
        }
    }

    /// Mirrors `filter_chain_Reset`.
    fn reset(&mut self, fmt_in: &EsFormat, vctx_in: Option<VideoContext>, fmt_out: &EsFormat) {
        self.stages.clear();
        self.fmt_in = fmt_in.clone();
        self.vctx_in = vctx_in;
        self.fmt_out = fmt_out.clone();
        self.vctx_out = vctx_in;
    }

    /// Mirrors `filter_chain_Clear`.
    fn clear(&mut self) {
        self.stages.clear();
        self.vctx_out = self.vctx_in;
    }

    fn current_fmt_in(&self) -> &EsFormat {
        self.stages.last().map_or(&self.fmt_in, |s| s.fmt_out())
    }

    fn current_vctx_in(&self) -> Option<VideoContext> {
        self.stages.last().map_or(self.vctx_in, |s| s.vctx_out())
    }

    /// Mirrors `filter_chain_GetFmtOut`.
    fn fmt_out(&self) -> &EsFormat {
        self.stages.last().map_or(&self.fmt_out, |s| s.fmt_out())
    }

    /// Mirrors `filter_chain_GetVideoCtxOut`.
    fn video_ctx_out(&self) -> Option<VideoContext> {
        self.stages.last().map_or(self.vctx_out, |s| s.vctx_out())
    }

    /// Mirrors `filter_chain_AppendConverter`.
    fn append_converter(&mut self, host: &mut dyn ChainHost, fmt_target: &EsFormat) -> VlcResult<()> {
        let stage = host.create_converter(self.current_fmt_in(), self.current_vctx_in(), fmt_target)?;
        self.vctx_out = stage.vctx_out();
        if self.allow_fmt_out_change {
            self.fmt_out = stage.fmt_out().clone();
        }
        self.stages.push(stage);
        Ok(())
    }

    /// Mirrors `filter_chain_AppendFilter`.
    fn append_filter(
        &mut self,
        host: &mut dyn ChainHost,
        name: &str,
        cfg: &FilterConfig,
        fmt_target: &EsFormat,
    ) -> VlcResult<FilterHandle> {
        let (handle, stage) = host.create_filter(name, cfg, fmt_target, self.current_vctx_in())?;
        self.vctx_out = stage.vctx_out();
        if self.allow_fmt_out_change {
            self.fmt_out = stage.fmt_out().clone();
        }
        self.stages.push(stage);
        Ok(handle)
    }

    /// Mirrors `filter_chain_VideoFilter`.
    fn video_filter(&mut self, mut pic: Picture) -> VlcResult<Option<Picture>> {
        for stage in &mut self.stages {
            match stage.filter_video(pic)? {
                Some(next) => pic = next,
                None => return Ok(None),
            }
        }
        Ok(Some(pic))
    }

    /// Mirrors `filter_chain_VideoFlush`.
    fn video_flush(&mut self) {
        for stage in &mut self.stages {
            stage.flush();
        }
    }

    /// Mirrors `filter_chain_MouseFilter`.
    fn mouse_filter(&mut self, mouse: &mut VlcMouse, old: &VlcMouse) -> VlcResult<()> {
        for stage in self.stages.iter_mut().rev() {
            stage.video_mouse(mouse, old)?;
        }
        Ok(())
    }
}

/// Configuration describing the filter passed into `ActivateConverter` / `ActivateFilter`.
#[derive(Debug, Clone)]
pub struct ChainFilterConfig {
    pub psz_name: Option<String>,
    pub cfg: FilterConfig,
    pub fmt_in: EsFormat,
    pub vctx_in: Option<VideoContext>,
    pub fmt_out: EsFormat,
    pub vctx_out: Option<VideoContext>,
    pub allow_fmt_out_change: bool,
}

/// Builder mode selected during activation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ChainBuildMode {
    Transform,
    Chroma,
    Filter,
}

/// Port of `filter_t` + `filter_sys_t` for the `chain` video filter/converter module.
pub struct ChainFilter {
    pub fmt_in: EsFormat,
    pub vctx_in: Option<VideoContext>,
    pub fmt_out: EsFormat,
    pub vctx_out: Option<VideoContext>,
    pub allow_fmt_out_change: bool,
    pub psz_name: Option<String>,
    pub cfg: FilterConfig,
    p_chain: InternalFilterChain,
    p_video_filter: Option<FilterHandle>,
    active: bool,
}

impl ChainFilter {
    /// Entry point mirroring `ActivateConverter` in `chain.c`.
    pub fn activate_converter(config: ChainFilterConfig, host: &mut dyn ChainHost) -> VlcResult<Self> {
        let b_chroma = !config.fmt_in.video.is_same_chroma(&config.fmt_out.video);
        let b_transform = config.fmt_in.video.orientation != config.fmt_out.video.orientation;

        if !b_chroma && !b_transform {
            return Err(VlcError::Generic(
                "neither chroma conversion nor orientation transform requested".into(),
            ));
        }

        if host.parent_has_var(CHAIN_LEVEL_VAR) {
            return Err(VlcError::Generic("recursive chain-level detected".into()));
        }

        host.create_var(CHAIN_LEVEL_VAR);
        let mode = if b_transform {
            ChainBuildMode::Transform
        } else {
            ChainBuildMode::Chroma
        };
        let res = Self::activate(config, host, mode);
        host.destroy_var(CHAIN_LEVEL_VAR);
        res
    }

    /// Entry point mirroring `ActivateFilter` in `chain.c`.
    pub fn activate_filter(config: ChainFilterConfig, host: &mut dyn ChainHost) -> VlcResult<Self> {
        if !config.allow_fmt_out_change || config.psz_name.is_none() {
            return Err(VlcError::Generic(
                "ActivateFilter requires allow_fmt_out_change and psz_name".into(),
            ));
        }

        if host.parent_has_var(CHAIN_LEVEL_VAR) {
            return Err(VlcError::Generic("recursive chain-level detected".into()));
        }

        host.create_var(CHAIN_LEVEL_VAR);
        let res = Self::activate(config, host, ChainBuildMode::Filter);
        host.destroy_var(CHAIN_LEVEL_VAR);
        res
    }

    /// Shared activation routine mirroring `Activate` in `chain.c`.
    fn activate(
        config: ChainFilterConfig,
        host: &mut dyn ChainHost,
        mode: ChainBuildMode,
    ) -> VlcResult<Self> {
        let chain = InternalFilterChain::new_video(
            config.fmt_in.clone(),
            config.vctx_in,
            config.allow_fmt_out_change,
        );

        let mut filter = Self {
            fmt_in: config.fmt_in,
            vctx_in: config.vctx_in,
            fmt_out: config.fmt_out,
            vctx_out: config.vctx_out,
            allow_fmt_out_change: config.allow_fmt_out_change,
            psz_name: config.psz_name,
            cfg: config.cfg,
            p_chain: chain,
            p_video_filter: None,
            active: true,
        };

        let build_res = match mode {
            ChainBuildMode::Transform => filter.build_transform_chain(host),
            ChainBuildMode::Chroma => filter.build_chroma_chain(host),
            ChainBuildMode::Filter => filter.build_filter_chain(host),
        };

        if let Err(err) = build_res {
            if let Some(vf) = filter.p_video_filter.take() {
                host.del_proxy_callbacks(vf);
            }
            filter.p_chain.clear();
            filter.active = false;
            return Err(err);
        }

        if filter.allow_fmt_out_change {
            filter.fmt_out = filter.p_chain.fmt_out().clone();
            filter.vctx_out = filter.p_chain.video_ctx_out();
        }
        debug_assert_eq!(filter.vctx_out, filter.p_chain.video_ctx_out());

        Ok(filter)
    }

    /// Number of active stages in the underlying filter chain.
    pub fn stage_count(&self) -> usize {
        self.p_chain.stages.len()
    }

    /// Processes a picture through the filter chain (`Chain` in `chain.c`).
    pub fn chain(&mut self, pic: Picture) -> VlcResult<Option<Picture>> {
        self.p_chain.video_filter(pic)
    }

    /// Flushes the filter chain (`Flush` in `chain.c`).
    pub fn flush(&mut self) {
        self.p_chain.video_flush();
    }

    /// Processes mouse events through the filter chain (`ChainMouse` in `chain.c`).
    pub fn chain_mouse(&mut self, mouse: &mut VlcMouse, old: &VlcMouse) -> VlcResult<()> {
        self.p_chain.mouse_filter(mouse, old)
    }

    /// Destroys the filter chain and unregisters proxy callbacks (`Destroy` in `chain.c`).
    pub fn destroy(mut self, host: &mut dyn ChainHost) {
        if let Some(vf) = self.p_video_filter.take() {
            host.del_proxy_callbacks(vf);
        }
        self.p_chain.clear();
        self.active = false;
    }

    /// Allocates a new buffer from the parent source (`BufferChainNew` in `chain.c`).
    pub fn buffer_chain_new(&self, host: &mut dyn ChainHost) -> VlcResult<Picture> {
        host.new_picture(&self.fmt_out.video)
    }

    /// Holds the decoder device from the parent filter (`HoldChainDecoderDevice` in `chain.c`).
    pub fn hold_chain_decoder_device(host: &mut dyn ChainHost) -> Option<DecoderDevice> {
        host.hold_decoder_device()
    }

    /// Proxy callback restarting the parent `"video-filter"` (`RestartFilterCallback`).
    pub fn restart_filter_callback(host: &mut dyn ChainHost) -> VlcResult<()> {
        host.trigger_callback(VIDEO_FILTER_VAR)
    }

    /// Builds a chain handling orientation transforms (`BuildTransformChain` in `chain.c`).
    fn build_transform_chain(&mut self, host: &mut dyn ChainHost) -> VlcResult<()> {
        host.log(LogLevel::Debug, "Trying to build transform, then chroma+resize");
        let mut fmt_mid = self.fmt_in.clone();
        fmt_mid.video.transform_to(self.fmt_out.video.orientation);
        if self.create_chain(host, &fmt_mid).is_ok() {
            return Ok(());
        }

        host.log(LogLevel::Debug, "Trying to build chroma+resize");
        let fmt_mid = es_format_merge_size(&self.fmt_out, &self.fmt_in);
        self.create_chain(host, &fmt_mid)
    }

    /// Appends a sequence of chroma converters (`AppendChromaChain` in `chain.c`).
    fn append_chroma_chain(
        &mut self,
        host: &mut dyn ChainHost,
        chromas: &[VlcFourcc],
        last_fmt: Option<&EsFormat>,
    ) -> VlcResult<()> {
        let chroma_count = chromas.len();
        for (i, &chroma) in chromas.iter().enumerate() {
            let fmt_mid = match (i + 1 == chroma_count, last_fmt) {
                (true, Some(last)) => {
                    assert_eq!(last.codec, chroma);
                    last.clone()
                }
                _ => {
                    let mut f = self.fmt_in.clone();
                    f.codec = chroma;
                    f.video.chroma = chroma;
                    f
                }
            };

            self.p_chain.append_converter(host, &fmt_mid)?;
        }
        Ok(())
    }

    /// Builds a chroma (and optional resize) conversion chain (`BuildChromaChain` in `chain.c`).
    fn build_chroma_chain(&mut self, host: &mut dyn ChainHost) -> VlcResult<()> {
        let resize = self.fmt_in.video.width != self.fmt_out.video.width
            || self.fmt_in.video.height != self.fmt_out.video.height;

        let results = host.probe_chroma(
            self.fmt_in.video.chroma,
            self.fmt_out.video.chroma,
            self.fmt_in.video.width,
            self.fmt_in.video.height,
            1,
            0,
        );
        if results.is_empty() {
            return Err(VlcError::Generic("no chroma conversion path found".into()));
        }

        let mut last_err = VlcError::Generic("chroma chain construction failed".into());
        let fmt_out = self.fmt_out.clone();

        for res in &results {
            if res.chain.len() < 2 {
                continue;
            }
            let res_str = res.to_string_repr();
            host.log(
                LogLevel::Info,
                &format!("Trying to use chroma_chain: {res_str}..."),
            );

            self.p_chain
                .reset(&self.fmt_in, self.vctx_in, &self.fmt_out);

            // Try the one-pass chain: the last converter handles chroma+resize.
            let mut attempt = self.append_chroma_chain(host, &res.chain[1..], Some(&fmt_out));
            if attempt.is_err() && resize {
                host.log(
                    LogLevel::Warn,
                    "one-pass chain failed, trying chroma chain, then resize",
                );
                self.p_chain
                    .reset(&self.fmt_in, self.vctx_in, &self.fmt_out);

                attempt = self.append_chroma_chain(host, &res.chain[1..], None);
                if attempt.is_ok() {
                    attempt = self.p_chain.append_converter(host, &self.fmt_out);
                }
            }

            match attempt {
                Ok(()) => {
                    self.vctx_out = self.p_chain.video_ctx_out();
                    host.log(LogLevel::Info, "success");
                    return Ok(());
                }
                Err(e) => {
                    last_err = e;
                }
            }
        }

        Err(last_err)
    }

    /// Builds a chroma conversion + video filter chain (`BuildFilterChain` in `chain.c`).
    fn build_filter_chain(&mut self, host: &mut dyn ChainHost) -> VlcResult<()> {
        assert!(self.allow_fmt_out_change);

        let filter_name = self
            .psz_name
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("missing video filter name".into()))?;

        let results = host.probe_chroma(
            self.fmt_in.video.chroma,
            VlcFourcc(0),
            self.fmt_in.video.width,
            self.fmt_in.video.height,
            1,
            0,
        );
        if results.is_empty() {
            return Err(VlcError::Generic("no chroma probe results for filter chain".into()));
        }

        let mut last_err = VlcError::Generic("filter chain construction failed".into());

        for res in &results {
            assert!(res.chain.len() >= 2);

            let res_str = res.to_string_repr();
            host.log(
                LogLevel::Info,
                &format!("Trying to use chain: {res_str} -> {filter_name}"),
            );

            self.p_chain
                .reset(&self.fmt_in, self.vctx_in, &self.fmt_out);

            if let Err(e) = self.append_chroma_chain(host, &res.chain[1..], None) {
                last_err = e;
                continue;
            }

            let fmt_target = self.p_chain.fmt_out().clone();
            match self
                .p_chain
                .append_filter(host, &filter_name, &self.cfg, &fmt_target)
            {
                Ok(handle) => {
                    self.p_video_filter = Some(handle);
                    host.add_proxy_callbacks(handle);
                    self.vctx_out = self.p_chain.video_ctx_out();
                    return Ok(());
                }
                Err(e) => {
                    last_err = e;
                }
            }
        }

        self.p_chain
            .reset(&self.fmt_in, self.vctx_in, &self.fmt_out);
        Err(last_err)
    }

    /// Creates a two-step chain through `fmt_mid` (`CreateChain` in `chain.c`).
    fn create_chain(&mut self, host: &mut dyn ChainHost, fmt_mid: &EsFormat) -> VlcResult<()> {
        self.p_chain
            .reset(&self.fmt_in, self.vctx_in, &self.fmt_out);

        self.p_chain.append_converter(host, fmt_mid)?;

        if self.p_chain.append_converter(host, &self.fmt_out).is_err() {
            // Clean up.
            self.p_chain.clear();
            return Err(VlcError::Generic("failed to append second converter in CreateChain".into()));
        }

        self.vctx_out = self.p_chain.video_ctx_out();
        Ok(())
    }
}

/// Merges size, crop, orientation, and SAR fields from `size` into a copy of `base`
/// (`EsFormatMergeSize` in `chain.c`).
pub fn es_format_merge_size(base: &EsFormat, size: &EsFormat) -> EsFormat {
    let mut dst = base.clone();

    dst.video.width = size.video.width;
    dst.video.height = size.video.height;

    dst.video.visible_width = size.video.visible_width;
    dst.video.visible_height = size.video.visible_height;

    dst.video.x_offset = size.video.x_offset;
    dst.video.y_offset = size.video.y_offset;

    dst.video.orientation = size.video.orientation;
    dst.video.sar_num = size.video.sar_num;
    dst.video.sar_den = size.video.sar_den;

    dst
}

/// Utility helper to guard recursion state for hosts storing `chain-level` in a set.
#[derive(Debug, Default)]
pub struct VarRegistry {
    vars: HashSet<String>,
}

impl VarRegistry {
    pub fn contains(&self, name: &str) -> bool {
        self.vars.contains(name)
    }

    pub fn insert(&mut self, name: &str) {
        self.vars.insert(name.to_string());
    }

    pub fn remove(&mut self, name: &str) {
        self.vars.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOURCC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
    const FOURCC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
    const FOURCC_RV32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

    struct MockStage {
        fmt_out: EsFormat,
        vctx_out: Option<VideoContext>,
        tag: u8,
        flushed: bool,
    }

    impl VideoFilterStage for MockStage {
        fn filter_video(&mut self, mut pic: Picture) -> VlcResult<Option<Picture>> {
            pic.format = self.fmt_out.video.clone();
            pic.context = self.vctx_out;
            pic.frame.data.push(self.tag);
            Ok(Some(pic))
        }

        fn flush(&mut self) {
            self.flushed = true;
        }

        fn video_mouse(&mut self, mouse: &mut VlcMouse, _old: &VlcMouse) -> VlcResult<()> {
            mouse.x += 10;
            Ok(())
        }

        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn vctx_out(&self) -> Option<VideoContext> {
            self.vctx_out
        }
    }

    struct MockHost {
        parent_vars: HashSet<String>,
        local_vars: VarRegistry,
        probes: Vec<ChromaConvResult>,
        reject_resize_in_chroma_conv: bool,
        proxy_added: Vec<FilterHandle>,
        proxy_removed: Vec<FilterHandle>,
        triggered_callbacks: Vec<String>,
        next_handle: u64,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                parent_vars: HashSet::new(),
                local_vars: VarRegistry::default(),
                probes: Vec::new(),
                reject_resize_in_chroma_conv: false,
                proxy_added: Vec::new(),
                proxy_removed: Vec::new(),
                triggered_callbacks: Vec::new(),
                next_handle: 1,
            }
        }
    }

    impl ChainHost for MockHost {
        fn parent_has_var(&self, name: &str) -> bool {
            self.parent_vars.contains(name)
        }

        fn create_var(&mut self, name: &str) {
            self.local_vars.insert(name);
        }

        fn destroy_var(&mut self, name: &str) {
            self.local_vars.remove(name);
        }

        fn trigger_callback(&mut self, name: &str) -> VlcResult<()> {
            self.triggered_callbacks.push(name.to_string());
            Ok(())
        }

        fn new_picture(&mut self, fmt: &VideoFormat) -> VlcResult<Picture> {
            Ok(Picture::new(fmt.clone(), Vec::new()))
        }

        fn hold_decoder_device(&mut self) -> Option<DecoderDevice> {
            Some(DecoderDevice(42))
        }

        fn probe_chroma(
            &self,
            _in_chroma: VlcFourcc,
            _out_chroma: VlcFourcc,
            _width: u32,
            _height: u32,
            _max_indirect_steps: usize,
            _flags: u32,
        ) -> Vec<ChromaConvResult> {
            self.probes.clone()
        }

        fn create_converter(
            &mut self,
            fmt_in: &EsFormat,
            _vctx_in: Option<VideoContext>,
            fmt_out: &EsFormat,
        ) -> VlcResult<Box<dyn VideoFilterStage>> {
            let is_resize = fmt_in.video.width != fmt_out.video.width
                || fmt_in.video.height != fmt_out.video.height;
            let is_chroma = fmt_in.video.chroma != fmt_out.video.chroma;
            if self.reject_resize_in_chroma_conv && is_resize && is_chroma {
                return Err(VlcError::Unsupported(
                    "converter cannot chroma-convert and resize simultaneously".into(),
                ));
            }
            let tag = if is_resize { 2 } else { 1 };
            Ok(Box::new(MockStage {
                fmt_out: fmt_out.clone(),
                vctx_out: Some(VideoContext(7)),
                tag,
                flushed: false,
            }))
        }

        fn create_filter(
            &mut self,
            _name: &str,
            _cfg: &FilterConfig,
            fmt_in: &EsFormat,
            _vctx_in: Option<VideoContext>,
        ) -> VlcResult<(FilterHandle, Box<dyn VideoFilterStage>)> {
            let handle = FilterHandle(self.next_handle);
            self.next_handle += 1;
            let stage = Box::new(MockStage {
                fmt_out: fmt_in.clone(),
                vctx_out: Some(VideoContext(9)),
                tag: 3,
                flushed: false,
            });
            Ok((handle, stage))
        }

        fn add_proxy_callbacks(&mut self, filter: FilterHandle) {
            self.proxy_added.push(filter);
        }

        fn del_proxy_callbacks(&mut self, filter: FilterHandle) {
            self.proxy_removed.push(filter);
        }
    }

    #[test]
    fn test_es_format_merge_size_and_transform() {
        let mut base = EsFormat::from_video(VideoFormat::new(FOURCC_RV32, 640, 480));
        base.video.sar_num = 1;
        base.video.sar_den = 1;

        let mut size = EsFormat::from_video(VideoFormat::new(FOURCC_I420, 1920, 1080));
        size.video.x_offset = 4;
        size.video.y_offset = 8;
        size.video.visible_width = 1900;
        size.video.visible_height = 1060;
        size.video.orientation = VideoOrientation::RightTop;
        size.video.sar_num = 4;
        size.video.sar_den = 3;

        let merged = es_format_merge_size(&base, &size);
        assert_eq!(merged.video.chroma, FOURCC_RV32);
        assert_eq!(merged.video.width, 1920);
        assert_eq!(merged.video.height, 1080);
        assert_eq!(merged.video.visible_width, 1900);
        assert_eq!(merged.video.visible_height, 1060);
        assert_eq!(merged.video.x_offset, 4);
        assert_eq!(merged.video.y_offset, 8);
        assert_eq!(merged.video.orientation, VideoOrientation::RightTop);
        assert_eq!(merged.video.sar_num, 4);
        assert_eq!(merged.video.sar_den, 3);

        let mut rot = VideoFormat::new(FOURCC_I420, 1920, 1080);
        rot.transform_to(VideoOrientation::RightTop);
        assert_eq!(rot.orientation, VideoOrientation::RightTop);
        assert_eq!(rot.width, 1080);
        assert_eq!(rot.height, 1920);
    }

    #[test]
    fn test_chroma_chain_fallback_to_separate_resize() {
        let mut host = MockHost::new();
        host.reject_resize_in_chroma_conv = true;
        host.probes.push(ChromaConvResult {
            chain: vec![FOURCC_I420, FOURCC_NV12, FOURCC_RV32],
            cost: 2,
            quality: 90,
        });

        let cfg = ChainFilterConfig {
            psz_name: None,
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 640, 480)),
            vctx_in: None,
            fmt_out: EsFormat::from_video(VideoFormat::new(FOURCC_RV32, 1280, 720)),
            vctx_out: None,
            allow_fmt_out_change: false,
        };

        let mut filter = ChainFilter::activate_converter(cfg, &mut host).expect("chain builds");
        // Two chroma steps (NV12, RV32 at 640x480) + 1 resize step (RV32 at 1280x720).
        assert_eq!(filter.stage_count(), 3);
        assert!(!host.local_vars.contains(CHAIN_LEVEL_VAR));

        let pic = Picture::new(VideoFormat::new(FOURCC_I420, 640, 480), vec![0xAA]);
        let out = filter.chain(pic).expect("chain succeeds").expect("picture returned");
        assert_eq!(out.format.chroma, FOURCC_RV32);
        assert_eq!(out.format.width, 1280);
        assert_eq!(out.format.height, 720);
        assert_eq!(out.frame.data, vec![0xAA, 1, 1, 2]);
        filter.destroy(&mut host);
    }

    #[test]
    fn test_filter_chain_proxy_callbacks_and_mouse() {
        let mut host = MockHost::new();
        host.probes.push(ChromaConvResult {
            chain: vec![FOURCC_I420, FOURCC_RV32],
            cost: 1,
            quality: 100,
        });

        let cfg = ChainFilterConfig {
            psz_name: Some("adjust".into()),
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 320, 240)),
            vctx_in: None,
            fmt_out: EsFormat::default(),
            vctx_out: None,
            allow_fmt_out_change: true,
        };

        let mut filter = ChainFilter::activate_filter(cfg, &mut host).expect("filter chain builds");
        assert_eq!(filter.stage_count(), 2);
        assert_eq!(filter.fmt_out.video.chroma, FOURCC_RV32);
        assert_eq!(filter.vctx_out, Some(VideoContext(9)));
        assert_eq!(host.proxy_added.len(), 1);

        let mut mouse = VlcMouse::default();
        let old = VlcMouse::default();
        filter.chain_mouse(&mut mouse, &old).expect("mouse succeeds");
        assert_eq!(mouse.x, 20);

        ChainFilter::restart_filter_callback(&mut host).expect("callback triggers");
        assert_eq!(host.triggered_callbacks, vec![VIDEO_FILTER_VAR]);

        filter.destroy(&mut host);
        assert_eq!(host.proxy_removed.len(), 1);
    }

    #[test]
    fn test_activate_rejects_recursive_chain_level_and_noop() {
        let mut host = MockHost::new();
        host.parent_vars.insert(CHAIN_LEVEL_VAR.to_string());

        let cfg = ChainFilterConfig {
            psz_name: None,
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 320, 240)),
            vctx_in: None,
            fmt_out: EsFormat::from_video(VideoFormat::new(FOURCC_RV32, 320, 240)),
            vctx_out: None,
            allow_fmt_out_change: false,
        };
        assert!(ChainFilter::activate_converter(cfg, &mut host).is_err());

        host.parent_vars.clear();
        let noop_cfg = ChainFilterConfig {
            psz_name: None,
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 320, 240)),
            vctx_in: None,
            fmt_out: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 320, 240)),
            vctx_out: None,
            allow_fmt_out_change: false,
        };
        assert!(ChainFilter::activate_converter(noop_cfg, &mut host).is_err());
    }

    #[test]
    fn test_transform_chain_primary_and_fallback_and_flush() {
        let mut host = MockHost::new();
        let mut fmt_out = VideoFormat::new(FOURCC_RV32, 1080, 1920);
        fmt_out.orientation = VideoOrientation::RightTop;

        let cfg = ChainFilterConfig {
            psz_name: None,
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 1920, 1080)),
            vctx_in: None,
            fmt_out: EsFormat::from_video(fmt_out),
            vctx_out: Some(VideoContext(7)),
            allow_fmt_out_change: false,
        };

        let mut filter = ChainFilter::activate_converter(cfg, &mut host).expect("transform chain");
        assert_eq!(filter.stage_count(), 2);
        assert_eq!(ChainFilter::hold_chain_decoder_device(&mut host), Some(DecoderDevice(42)));
        let buf = filter.buffer_chain_new(&mut host).expect("buffer allocation");
        assert_eq!(buf.format.width, 1080);
        filter.flush();
        filter.destroy(&mut host);

        // Fallback path: reject combined chroma+resize in first converter so EsFormatMergeSize runs.
        let mut host2 = MockHost::new();
        host2.reject_resize_in_chroma_conv = true;
        let mut fmt_out2 = VideoFormat::new(FOURCC_RV32, 720, 1280);
        fmt_out2.orientation = VideoOrientation::RightTop;
        let cfg2 = ChainFilterConfig {
            psz_name: None,
            cfg: FilterConfig::new(),
            fmt_in: EsFormat::from_video(VideoFormat::new(FOURCC_I420, 1920, 1080)),
            vctx_in: None,
            fmt_out: EsFormat::from_video(fmt_out2),
            vctx_out: Some(VideoContext(7)),
            allow_fmt_out_change: false,
        };
        // Primary tries I420(1080x1920) -> RV32(720x1280) on step 2 (rejected),
        // fallback tries I420(1920x1080) -> RV32(1920x1080) then RV32(1920x1080) -> RV32(720x1280) (succeeds).
        let filter2 = ChainFilter::activate_converter(cfg2, &mut host2).expect("fallback transform chain");
        assert_eq!(filter2.stage_count(), 2);
        filter2.destroy(&mut host2);
    }
}
