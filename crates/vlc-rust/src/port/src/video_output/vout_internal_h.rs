//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_internal.h`
//! (internal video output definitions and control/SPU interfaces).
//!
//! Upstream provenance:
//! - File: `src/video_output/vout_internal.h`
//! - Copyright (C) 2008-2018 VLC authors and VideoLAN
//! - Copyright (C) 2008 Laurent Aimar
//! - Authors: Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Display Aspect Ratio (DAR) sentinel constants and helpers
// ---------------------------------------------------------------------------

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational::new(0, 0);

/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational::new(1, 0);

/// Returns `true` if `r` matches [`VLC_DAR_FROM_SOURCE`].
pub const fn vlc_dar_is_from_source(r: VlcRational) -> bool {
    r.num == VLC_DAR_FROM_SOURCE.num && r.den == VLC_DAR_FROM_SOURCE.den
}

/// Returns `true` if `r` matches [`VLC_DAR_FILL_DISPLAY`].
pub const fn vlc_dar_is_fill_display(r: VlcRational) -> bool {
    r.num == VLC_DAR_FILL_DISPLAY.num && r.den == VLC_DAR_FILL_DISPLAY.den
}

/// Macro-equivalent function for upstream `VLC_DAR_IS_FROM_SOURCE(r)`.
#[allow(non_snake_case)]
pub const fn VLC_DAR_IS_FROM_SOURCE(r: VlcRational) -> bool {
    vlc_dar_is_from_source(r)
}

/// Macro-equivalent function for upstream `VLC_DAR_IS_FILL_DISPLAY(r)`.
#[allow(non_snake_case)]
pub const fn VLC_DAR_IS_FILL_DISPLAY(r: VlcRational) -> bool {
    vlc_dar_is_fill_display(r)
}

/// Invalid subpicture channel sentinel (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;

/// Default field-of-view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

// ---------------------------------------------------------------------------
// Supporting self-contained VLC core/video/SPU descriptors
// ---------------------------------------------------------------------------

/// Lightweight VLC object descriptor (`vlc_object_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub meta: VlcMeta,
}

#[allow(non_camel_case_types)]
pub type vlc_object_t = VlcObject;

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Input thread descriptor (`input_thread_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputThread {
    pub name: String,
    pub title: Option<String>,
}

#[allow(non_camel_case_types)]
pub type input_thread_t = InputThread;

impl InputThread {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            title: None,
        }
    }
}

/// Clock reference descriptor (`vlc_clock_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcClock {
    pub id: u64,
    pub delay: VlcTick,
    pub rate: f32,
}

#[allow(non_camel_case_types)]
pub type vlc_clock_t = VlcClock;

impl Default for VlcClock {
    fn default() -> Self {
        Self {
            id: 0,
            delay: 0,
            rate: 1.0,
        }
    }
}

impl VlcClock {
    pub const fn new(id: u64) -> Self {
        Self {
            id,
            delay: 0,
            rate: 1.0,
        }
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

#[allow(non_camel_case_types)]
pub type video_projection_mode_t = VideoProjectionMode;

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    #[default]
    None = 0,
    Smaller = 1,
    Larger = 2,
    Width = 3,
    Height = 4,
}

#[allow(non_camel_case_types)]
pub type vlc_video_fitting = VlcVideoFitting;

/// Video output or SPU channel order (`enum vlc_vout_order`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None = 0,
    Primary = 1,
    Secondary = 2,
}

#[allow(non_camel_case_types)]
pub type vlc_vout_order = VlcVoutOrder;

/// Stereoscopic 3D display mode (`vlc_stereoscopic_mode_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

#[allow(non_camel_case_types)]
pub type vlc_stereoscopic_mode_t = VlcStereoscopicMode;

/// 360-degree camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

#[allow(non_camel_case_types)]
pub type vlc_viewpoint_t = VlcViewpoint;

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl VlcViewpoint {
    pub const fn new(yaw: f32, pitch: f32, roll: f32, fov: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov,
        }
    }

    pub fn init(&mut self) {
        *self = Self::default();
    }

    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

#[allow(non_camel_case_types)]
pub type vlc_icc_profile_t = VlcIccProfile;

/// Decoder hardware device descriptor (`vlc_decoder_device`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub name: String,
    pub device_type: u32,
}

#[allow(non_camel_case_types)]
pub type vlc_decoder_device = VlcDecoderDevice;

/// Decoder video context descriptor (`vlc_video_context`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub context_type: u32,
    pub device: Option<VlcDecoderDevice>,
}

#[allow(non_camel_case_types)]
pub type vlc_video_context = VlcVideoContext;

/// Video elementary stream format descriptor (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub projection_mode: VideoProjectionMode,
}

#[allow(non_camel_case_types)]
pub type video_format_t = VideoFormat;

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
            projection_mode: VideoProjectionMode::Rectangular,
        }
    }
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.chroma.0 != 0 && self.width > 0 && self.height > 0
    }
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: i32,
    pub b_double_click: bool,
}

#[allow(non_camel_case_types)]
pub type vlc_mouse_t = VlcMouse;

/// Mouse event callback type (`vlc_mouse_event`).
pub type VlcMouseEvent = Arc<dyn Fn(Option<&VlcMouse>) + Send + Sync>;

#[allow(non_camel_case_types)]
pub type vlc_mouse_event = VlcMouseEvent;

/// Mouse filter callback used by `vout_FilterMouse`.
pub type VlcMouseFilterFn = Box<dyn Fn(&mut VlcMouse) -> bool + Send + Sync>;

/// DVD/Blu-ray SPU menu highlight rectangle and palette (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: Vec<u32>,
}

#[allow(non_camel_case_types)]
pub type vlc_spu_highlight_t = VlcSpuHighlight;

// ---------------------------------------------------------------------------
// Crop types, comparison, and parsing
// ---------------------------------------------------------------------------

/// Crop mode (`enum vout_crop_mode`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None = 0,
    Ratio = 1,
    Window = 2,
    Border = 3,
}

#[allow(non_camel_case_types)]
pub type vout_crop_mode = VoutCropMode;

pub const VOUT_CROP_NONE: VoutCropMode = VoutCropMode::None;
pub const VOUT_CROP_RATIO: VoutCropMode = VoutCropMode::Ratio;
pub const VOUT_CROP_WINDOW: VoutCropMode = VoutCropMode::Window;
pub const VOUT_CROP_BORDER: VoutCropMode = VoutCropMode::Border;

/// Crop window coordinates (`struct vout_crop::window`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VoutCropWindow {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Crop border margins (`struct vout_crop::border`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VoutCropBorder {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

/// Video crop configuration (`struct vout_crop`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub enum VoutCrop {
    #[default]
    None,
    Ratio(VlcRational),
    Window(VoutCropWindow),
    Border(VoutCropBorder),
}

#[allow(non_camel_case_types)]
pub type vout_crop = VoutCrop;

impl VoutCrop {
    /// Returns the active [`VoutCropMode`] discriminant.
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window(_) => VoutCropMode::Window,
            Self::Border(_) => VoutCropMode::Border,
        }
    }

    /// Compares two crop specifications (`vout_CropEqual`).
    ///
    /// Ratios are compared by cross-multiplication (`a.num * b.den == b.num * a.den`),
    /// while window and border variants compare field-for-field.
    pub const fn equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Ratio(a), Self::Ratio(b)) => {
                (a.num as u64) * (b.den as u64) == (b.num as u64) * (a.den as u64)
            }
            (Self::Window(a), Self::Window(b)) => {
                a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
            }
            (Self::Border(a), Self::Border(b)) => {
                a.left == b.left && a.right == b.right && a.top == b.top && a.bottom == b.bottom
            }
            _ => false,
        }
    }
}

/// Compares two crop configurations (`vout_CropEqual`).
pub const fn vout_crop_equal(a: &VoutCrop, b: &VoutCrop) -> bool {
    a.equal(b)
}

/// Upstream C-name alias for [`vout_crop_equal`].
#[allow(non_snake_case)]
pub const fn vout_CropEqual(a: &VoutCrop, b: &VoutCrop) -> bool {
    vout_crop_equal(a, b)
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn split_exact_two_u32(s: &str, sep: char) -> Option<(u32, u32)> {
    let (a, b) = s.split_once(sep)?;
    let num = a.parse::<u32>().ok()?;
    let den = b.parse::<u32>().ok()?;
    Some((num, den))
}

fn split_window_u32(s: &str) -> Option<VoutCropWindow> {
    let (w_str, rest) = s.split_once('x')?;
    let (h_str, rest) = rest.split_once('+')?;
    let (x_str, y_str) = rest.split_once('+')?;
    Some(VoutCropWindow {
        width: w_str.parse::<u32>().ok()?,
        height: h_str.parse::<u32>().ok()?,
        x: x_str.parse::<u32>().ok()?,
        y: y_str.parse::<u32>().ok()?,
    })
}

fn split_border_u32(s: &str) -> Option<VoutCropBorder> {
    let (l_str, rest) = s.split_once('+')?;
    let (t_str, rest) = rest.split_once('+')?;
    let (r_str, b_str) = rest.split_once('+')?;
    Some(VoutCropBorder {
        left: l_str.parse::<u32>().ok()?,
        top: t_str.parse::<u32>().ok()?,
        right: r_str.parse::<u32>().ok()?,
        bottom: b_str.parse::<u32>().ok()?,
    })
}

fn split_float_ratio(s: &str) -> Option<VlcRational> {
    let (a, b) = s.split_once(':')?;
    let fnum = a.parse::<f64>().ok()?;
    let fden = b.parse::<f64>().ok()?;
    if !fnum.is_finite() || !fden.is_finite() || fnum < 0.0 || fden <= 0.0 {
        return None;
    }
    let scale = (1u64 << 24) as f64;
    let num = (fnum * scale).round() as u64;
    let den = (fden * scale).round() as u64;
    let g = gcd_u64(num, den);
    if g == 0 {
        return None;
    }
    let num_reduced = u32::try_from(num / g).ok()?;
    let den_reduced = u32::try_from(den / g).ok()?;
    Some(VlcRational::new(num_reduced, den_reduced))
}

/// Parses a crop string (`vout_ParseCrop`).
///
/// Supported formats:
/// - `""` -> [`VoutCrop::None`]
/// - `"num:den"` (integers; `0:0` or zero component yields [`VoutCrop::None`])
/// - `"WxH+X+Y"` -> [`VoutCrop::Window`]
/// - `"L+T+R+B"` -> [`VoutCrop::Border`]
/// - `"fnum:fden"` (floating-point ratio reduced via 24-bit fixed-point GCD)
pub fn vout_parse_crop(crop_str: &str) -> VlcResult<VoutCrop> {
    if crop_str.is_empty() {
        return Ok(VoutCrop::None);
    }
    if let Some((num, den)) = split_exact_two_u32(crop_str, ':') {
        if num != 0 && den != 0 {
            return Ok(VoutCrop::Ratio(VlcRational::new(num, den)));
        }
        return Ok(VoutCrop::None);
    }
    if let Some(window) = split_window_u32(crop_str) {
        return Ok(VoutCrop::Window(window));
    }
    if let Some(border) = split_border_u32(crop_str) {
        return Ok(VoutCrop::Border(border));
    }
    if let Some(ratio) = split_float_ratio(crop_str) {
        return Ok(VoutCrop::Ratio(ratio));
    }
    Err(VlcError::InvalidArg(format!(
        "unknown crop format: {crop_str:?}"
    )))
}

/// C-signature wrapper mirroring `vout_ParseCrop`.
#[allow(non_snake_case)]
pub fn vout_ParseCrop(cfg: &mut VoutCrop, crop_str: &str) -> bool {
    match vout_parse_crop(crop_str) {
        Ok(parsed) => {
            *cfg = parsed;
            true
        }
        Err(_) => false,
    }
}

/// Parses a display aspect ratio string (`vout_ParseDisplayAspectRatio`).
///
/// Supported formats:
/// - `""` -> [`VLC_DAR_FROM_SOURCE`]
/// - `"fill"` -> [`VLC_DAR_FILL_DISPLAY`]
/// - `"num:den"` where `(num != 0) == (den != 0)`
pub fn vout_parse_display_aspect_ratio(ar_str: &str) -> VlcResult<VlcRational> {
    if ar_str.is_empty() {
        return Ok(VLC_DAR_FROM_SOURCE);
    }
    if ar_str == "fill" {
        return Ok(VLC_DAR_FILL_DISPLAY);
    }
    if let Some((num, den)) = split_exact_two_u32(ar_str, ':') {
        if (num != 0) == (den != 0) {
            return Ok(VlcRational::new(num, den));
        }
    }
    Err(VlcError::InvalidArg(format!(
        "invalid display aspect ratio: {ar_str:?}"
    )))
}

/// C-signature wrapper mirroring `vout_ParseDisplayAspectRatio`.
#[allow(non_snake_case)]
pub fn vout_ParseDisplayAspectRatio(ar: &mut VlcRational, ar_str: &str) -> bool {
    match vout_parse_display_aspect_ratio(ar_str) {
        Ok(parsed) => {
            *ar = parsed;
            true
        }
        Err(_) => false,
    }
}

// ---------------------------------------------------------------------------
// SPU (Subpicture Unit) internal interface
// ---------------------------------------------------------------------------

/// Registered subpicture channel descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct SpuChannel {
    pub id: usize,
    pub clock: Option<VlcClock>,
    pub order: VlcVoutOrder,
    pub delay: VlcTick,
    pub rate: f32,
}

/// Subpicture unit (`spu_t`) managed by a video output thread.
#[derive(Debug, Clone, Default)]
pub struct Spu {
    channels: Vec<SpuChannel>,
    next_channel_id: usize,
    order_margins: [i32; 3],
    attached_input: Option<String>,
    highlight: Option<VlcSpuHighlight>,
}

#[allow(non_camel_case_types)]
pub type spu_t = Spu;

impl Spu {
    pub fn new() -> Self {
        Self {
            channels: Vec::new(),
            next_channel_id: 4, // Mirrors VOUT_SPU_CHANNEL_OSD_COUNT
            order_margins: [0; 3],
            attached_input: None,
            highlight: None,
        }
    }

    /// Registers a subpicture channel (`spu_RegisterChannelInternal`).
    pub fn register_channel_internal(
        &mut self,
        clock: Option<VlcClock>,
        out_order: Option<&mut VlcVoutOrder>,
    ) -> isize {
        let id = self.next_channel_id;
        self.next_channel_id = self.next_channel_id.saturating_add(1);
        let order = if self.channels.is_empty() {
            VlcVoutOrder::Primary
        } else {
            VlcVoutOrder::Secondary
        };
        if let Some(out) = out_order {
            *out = order;
        }
        self.channels.push(SpuChannel {
            id,
            clock,
            order,
            delay: 0,
            rate: 1.0,
        });
        id as isize
    }

    /// Attaches an input thread to the SPU (`spu_Attach`).
    pub fn attach(&mut self, input: Option<&InputThread>) {
        self.attached_input = input.map(|i| i.name.clone());
    }

    /// Detaches the current input thread (`spu_Detach`).
    pub fn detach(&mut self) {
        self.attached_input = None;
    }

    /// Sets the clock delay for `channel_id` (`spu_SetClockDelay`).
    pub fn set_clock_delay(&mut self, channel_id: usize, delay: VlcTick) {
        if let Some(ch) = self.channels.iter_mut().find(|c| c.id == channel_id) {
            ch.delay = delay;
            if let Some(ref mut clk) = ch.clock {
                clk.delay = delay;
            }
        }
    }

    /// Sets the clock rate for `channel_id` (`spu_SetClockRate`).
    pub fn set_clock_rate(&mut self, channel_id: usize, rate: f32) {
        if let Some(ch) = self.channels.iter_mut().find(|c| c.id == channel_id) {
            ch.rate = rate;
            if let Some(ref mut clk) = ch.clock {
                clk.rate = rate;
            }
        }
    }

    /// Updates the margin for a given [`VlcVoutOrder`] (`spu_ChangeChannelOrderMargin`).
    pub fn change_channel_order_margin(&mut self, order: VlcVoutOrder, margin: i32) {
        let idx = match order {
            VlcVoutOrder::None => 0,
            VlcVoutOrder::Primary => 1,
            VlcVoutOrder::Secondary => 2,
        };
        self.order_margins[idx] = margin;
    }

    /// Updates the active SPU highlight (`spu_SetHighlight`).
    pub fn set_highlight(&mut self, highlight: Option<&VlcSpuHighlight>) {
        self.highlight = highlight.cloned();
    }

    pub fn attached_input(&self) -> Option<&str> {
        self.attached_input.as_deref()
    }

    pub fn channel(&self, channel_id: usize) -> Option<&SpuChannel> {
        self.channels.iter().find(|c| c.id == channel_id)
    }

    pub fn order_margin(&self, order: VlcVoutOrder) -> i32 {
        match order {
            VlcVoutOrder::None => self.order_margins[0],
            VlcVoutOrder::Primary => self.order_margins[1],
            VlcVoutOrder::Secondary => self.order_margins[2],
        }
    }

    pub fn highlight(&self) -> Option<&VlcSpuHighlight> {
        self.highlight.as_ref()
    }
}

#[allow(non_snake_case)]
pub fn spu_RegisterChannelInternal(
    spu: &mut Spu,
    clock: Option<VlcClock>,
    out_order: Option<&mut VlcVoutOrder>,
) -> isize {
    spu.register_channel_internal(clock, out_order)
}

#[allow(non_snake_case)]
pub fn spu_Attach(spu: &mut Spu, input: Option<&InputThread>) {
    spu.attach(input);
}

#[allow(non_snake_case)]
pub fn spu_Detach(spu: &mut Spu) {
    spu.detach();
}

#[allow(non_snake_case)]
pub fn spu_SetClockDelay(spu: &mut Spu, channel_id: usize, delay: VlcTick) {
    spu.set_clock_delay(channel_id, delay);
}

#[allow(non_snake_case)]
pub fn spu_SetClockRate(spu: &mut Spu, channel_id: usize, rate: f32) {
    spu.set_clock_rate(channel_id, rate);
}

#[allow(non_snake_case)]
pub fn spu_ChangeChannelOrderMargin(spu: &mut Spu, order: VlcVoutOrder, margin: i32) {
    spu.change_channel_order_margin(order, margin);
}

#[allow(non_snake_case)]
pub fn spu_SetHighlight(spu: &mut Spu, highlight: Option<&VlcSpuHighlight>) {
    spu.set_highlight(highlight);
}

// ---------------------------------------------------------------------------
// Vout configuration, statistics, and thread state
// ---------------------------------------------------------------------------

/// Video output configuration passed to `vout_Request` (`vout_configuration_t`).
#[derive(Clone, Default)]
pub struct VoutConfiguration {
    pub vout: Option<VoutThread>,
    pub clock: Option<VlcClock>,
    pub str_id: Option<String>,
    pub fmt: Option<VideoFormat>,
    pub fade_in: VlcTick,
    pub mouse_event: Option<VlcMouseEvent>,
}

#[allow(non_camel_case_types)]
pub type vout_configuration_t = VoutConfiguration;

impl fmt::Debug for VoutConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoutConfiguration")
            .field("has_vout", &self.vout.is_some())
            .field("clock", &self.clock)
            .field("str_id", &self.str_id)
            .field("fmt", &self.fmt)
            .field("fade_in", &self.fade_in)
            .field("has_mouse_event", &self.mouse_event.is_some())
            .finish()
    }
}

/// Video output frame statistics returned by [`VoutThread::get_reset_statistic`].
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VoutStatistics {
    pub displayed: u32,
    pub lost: u32,
    pub late: u32,
}

/// Video output thread descriptor and internal state (`vout_thread_t`).
pub struct VoutThread {
    pub obj: VlcObject,
    pub dummy: bool,
    pub started: bool,
    pub display_started: bool,
    pub source_format: Option<VideoFormat>,
    pub video_context: Option<VlcVideoContext>,
    pub decoder_device: Option<VlcDecoderDevice>,
    pub clock: Option<VlcClock>,
    pub str_id: Option<String>,
    pub spu: Option<Spu>,

    pub is_fullscreen: bool,
    pub fullscreen_id: Option<String>,
    pub window_state: u32,
    pub display_width: u32,
    pub display_height: u32,
    pub fitting: VlcVideoFitting,
    pub zoom: VlcRational,
    pub dar: VlcRational,
    pub crop: VoutCrop,

    pub filters: String,
    pub interlacing: bool,
    pub sub_sources: String,
    pub sub_filters: String,
    pub viewpoint: VlcViewpoint,
    pub stereo_mode: VlcStereoscopicMode,
    pub icc_profile: Option<VlcIccProfile>,
    pub projection: VideoProjectionMode,
    pub projection_enabled: bool,
    pub title: Option<String>,

    pub vars_created: bool,
    pub intf_initialized: bool,

    pub paused: bool,
    pub pause_date: VlcTick,
    pub rate: f32,
    pub delay: VlcTick,

    pub displayed: u32,
    pub lost: u32,
    pub late: u32,
    pub queued_pictures: usize,
    pub next_picture_requests: usize,

    pub fade_in_duration: VlcTick,
    pub fading_in: bool,
    pub fade_out_duration: VlcTick,
    pub fade_out_requested: bool,
    pub fade_out_running: bool,

    pub mouse_event: Option<VlcMouseEvent>,
    mouse_filters: Vec<VlcMouseFilterFn>,
}

#[allow(non_camel_case_types)]
pub type vout_thread_t = VoutThread;

impl Clone for VoutThread {
    fn clone(&self) -> Self {
        Self {
            obj: self.obj.clone(),
            dummy: self.dummy,
            started: self.started,
            display_started: self.display_started,
            source_format: self.source_format.clone(),
            video_context: self.video_context.clone(),
            decoder_device: self.decoder_device.clone(),
            clock: self.clock.clone(),
            str_id: self.str_id.clone(),
            spu: self.spu.clone(),
            is_fullscreen: self.is_fullscreen,
            fullscreen_id: self.fullscreen_id.clone(),
            window_state: self.window_state,
            display_width: self.display_width,
            display_height: self.display_height,
            fitting: self.fitting,
            zoom: self.zoom,
            dar: self.dar,
            crop: self.crop,
            filters: self.filters.clone(),
            interlacing: self.interlacing,
            sub_sources: self.sub_sources.clone(),
            sub_filters: self.sub_filters.clone(),
            viewpoint: self.viewpoint,
            stereo_mode: self.stereo_mode,
            icc_profile: self.icc_profile.clone(),
            projection: self.projection,
            projection_enabled: self.projection_enabled,
            title: self.title.clone(),
            vars_created: self.vars_created,
            intf_initialized: self.intf_initialized,
            paused: self.paused,
            pause_date: self.pause_date,
            rate: self.rate,
            delay: self.delay,
            displayed: self.displayed,
            lost: self.lost,
            late: self.late,
            queued_pictures: self.queued_pictures,
            next_picture_requests: self.next_picture_requests,
            fade_in_duration: self.fade_in_duration,
            fading_in: self.fading_in,
            fade_out_duration: self.fade_out_duration,
            fade_out_requested: self.fade_out_requested,
            fade_out_running: self.fade_out_running,
            mouse_event: self.mouse_event.clone(),
            mouse_filters: Vec::new(),
        }
    }
}

impl fmt::Debug for VoutThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoutThread")
            .field("obj", &self.obj)
            .field("dummy", &self.dummy)
            .field("started", &self.started)
            .field("display_started", &self.display_started)
            .field("source_format", &self.source_format)
            .field("paused", &self.paused)
            .field("rate", &self.rate)
            .field("delay", &self.delay)
            .field("queued_pictures", &self.queued_pictures)
            .finish()
    }
}

impl VoutThread {
    fn new_internal(obj: VlcObject, dummy: bool) -> Self {
        Self {
            obj,
            dummy,
            started: false,
            display_started: false,
            source_format: None,
            video_context: None,
            decoder_device: None,
            clock: None,
            str_id: None,
            spu: if dummy { None } else { Some(Spu::new()) },
            is_fullscreen: false,
            fullscreen_id: None,
            window_state: 0,
            display_width: 0,
            display_height: 0,
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            dar: VLC_DAR_FROM_SOURCE,
            crop: VoutCrop::None,
            filters: String::new(),
            interlacing: false,
            sub_sources: String::new(),
            sub_filters: String::new(),
            viewpoint: VlcViewpoint::default(),
            stereo_mode: VlcStereoscopicMode::Auto,
            icc_profile: None,
            projection: VideoProjectionMode::Rectangular,
            projection_enabled: true,
            title: None,
            vars_created: false,
            intf_initialized: false,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            rate: 1.0,
            delay: 0,
            displayed: 0,
            lost: 0,
            late: 0,
            queued_pictures: 0,
            next_picture_requests: 0,
            fade_in_duration: 0,
            fading_in: false,
            fade_out_duration: 0,
            fade_out_requested: false,
            fade_out_running: false,
            mouse_event: None,
            mouse_filters: Vec::new(),
        }
    }

    /// Creates a real video output thread (`vout_Create`).
    pub fn create(obj: VlcObject) -> Self {
        Self::new_internal(obj, false)
    }

    /// Creates a dummy video output thread (`vout_CreateDummy`).
    pub fn create_dummy(obj: VlcObject) -> Self {
        Self::new_internal(obj, true)
    }

    /// Returns the associated decoder device (`vout_GetDevice`).
    pub fn get_device(&mut self) -> Option<&VlcDecoderDevice> {
        if self.dummy {
            return None;
        }
        if self.decoder_device.is_none() {
            self.decoder_device = Some(VlcDecoderDevice {
                name: format!("{}:dec-dev", self.obj.name),
                device_type: 1,
            });
        }
        self.decoder_device.as_ref()
    }

    /// Stops the vout display and thread, keeping it reusable (`vout_Stop`).
    pub fn stop(&mut self) {
        self.display_started = false;
        self.started = false;
        self.fade_out_requested = false;
        self.fade_out_running = false;
        if let Some(ref mut spu) = self.spu {
            spu.detach();
        }
    }

    /// Stops only the display plugin while keeping the window plugin reusable (`vout_StopDisplay`).
    pub fn stop_display(&mut self) {
        self.display_started = false;
    }

    /// Updates the source format without restarting if compatible (`vout_ChangeSource`).
    pub fn change_source(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        if self.dummy || !self.started || !fmt.is_valid() {
            return Err(VlcError::InvalidArg(
                "vout cannot change source when unstarted or with invalid format".to_owned(),
            ));
        }
        if let Some(ref cur) = self.source_format {
            if cur.chroma != fmt.chroma
                || cur.width != fmt.width
                || cur.height != fmt.height
                || cur.projection_mode != fmt.projection_mode
            {
                return Err(VlcError::Unsupported(
                    "source format change requires vout restart".to_owned(),
                ));
            }
        }
        self.source_format = Some(fmt.clone());
        self.video_context = vctx.cloned();
        self.projection = fmt.projection_mode;
        Ok(())
    }

    pub fn change_fullscreen(&mut self, id: Option<&str>) {
        if self.dummy {
            return;
        }
        self.is_fullscreen = true;
        self.fullscreen_id = id.map(str::to_owned);
    }

    pub fn change_windowed(&mut self) {
        if self.dummy {
            return;
        }
        self.is_fullscreen = false;
        self.fullscreen_id = None;
    }

    pub fn change_window_state(&mut self, state: u32) {
        if self.dummy {
            return;
        }
        self.window_state = state;
    }

    pub fn change_display_size<F>(&mut self, width: u32, height: u32, ack_cb: Option<F>)
    where
        F: FnOnce(),
    {
        if self.dummy {
            return;
        }
        self.display_width = width;
        self.display_height = height;
        if let Some(cb) = ack_cb {
            cb();
        }
    }

    pub fn change_display_fitting(&mut self, fitting: VlcVideoFitting) {
        if !self.dummy {
            self.fitting = fitting;
        }
    }

    pub fn change_zoom(&mut self, num: u32, den: u32) {
        if !self.dummy {
            self.zoom = VlcRational::new(num, den);
        }
    }

    pub fn change_display_aspect_ratio(&mut self, dar: VlcRational) {
        if !self.dummy {
            self.dar = dar;
        }
    }

    pub fn change_crop(&mut self, crop: &VoutCrop) {
        if !self.dummy {
            self.crop = *crop;
        }
    }

    pub fn control_change_filters(&mut self, filters: Option<&str>) {
        if !self.dummy {
            self.filters = filters.unwrap_or("").to_owned();
        }
    }

    pub fn control_change_interlacing(&mut self, deinterlace: bool) {
        if !self.dummy {
            self.interlacing = deinterlace;
        }
    }

    pub fn control_change_sub_sources(&mut self, sources: Option<&str>) {
        if !self.dummy {
            self.sub_sources = sources.unwrap_or("").to_owned();
        }
    }

    pub fn control_change_sub_filters(&mut self, filters: Option<&str>) {
        if !self.dummy {
            self.sub_filters = filters.unwrap_or("").to_owned();
        }
    }

    pub fn change_spu_channel_margin(&mut self, order: VlcVoutOrder, margin: i32) {
        if !self.dummy {
            if let Some(ref mut spu) = self.spu {
                spu.change_channel_order_margin(order, margin);
            }
        }
    }

    pub fn change_viewpoint(&mut self, viewpoint: &VlcViewpoint) {
        if !self.dummy {
            let mut vp = *viewpoint;
            vp.clip();
            self.viewpoint = vp;
        }
    }

    pub fn control_change_stereo(&mut self, mode: VlcStereoscopicMode) {
        if !self.dummy {
            self.stereo_mode = mode;
        }
    }

    pub fn change_icc_profile(&mut self, profile: Option<VlcIccProfile>) {
        if !self.dummy {
            self.icc_profile = profile;
        }
    }

    pub fn change_projection(&mut self, projection: VideoProjectionMode) {
        if !self.dummy {
            self.projection = projection;
        }
    }

    pub fn toggle_projection(&mut self, enabled: bool) {
        if !self.dummy {
            self.projection_enabled = enabled;
        }
    }

    pub fn reset_projection(&mut self) {
        if !self.dummy {
            self.projection = self
                .source_format
                .as_ref()
                .map_or(VideoProjectionMode::Rectangular, |f| f.projection_mode);
            self.projection_enabled = true;
            self.viewpoint.init();
        }
    }

    /// Registers a mouse filter callback used by [`Self::filter_mouse`].
    pub fn add_mouse_filter(&mut self, filter: VlcMouseFilterFn) {
        self.mouse_filters.push(filter);
    }

    /// Passes mouse events through the video filter chain (`vout_FilterMouse`).
    ///
    /// Filter callbacks return `true` if they consumed the event.
    pub fn filter_mouse(&self, mouse: &mut VlcMouse) -> bool {
        let mut consumed = false;
        for filter in &self.mouse_filters {
            if filter(mouse) {
                consumed = true;
            }
        }
        consumed
    }

    pub fn create_vars(&mut self) {
        self.vars_created = true;
    }

    pub fn intf_init(&mut self) {
        self.intf_initialized = true;
    }

    pub fn intf_reinit(&mut self) {
        self.intf_initialized = true;
    }

    pub fn register_subpicture_channel_internal(
        &mut self,
        clock: Option<VlcClock>,
        out_order: Option<&mut VlcVoutOrder>,
    ) -> isize {
        if self.dummy {
            return VOUT_SPU_CHANNEL_INVALID;
        }
        match self.spu {
            Some(ref mut spu) => spu.register_channel_internal(clock, out_order),
            None => VOUT_SPU_CHANNEL_INVALID,
        }
    }

    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        if !self.dummy {
            self.paused = paused;
            self.pause_date = date;
        }
    }

    pub fn change_rate(&mut self, rate: f32) {
        if !self.dummy {
            self.rate = rate;
        }
    }

    pub fn change_delay(&mut self, delay: VlcTick) {
        if !self.dummy {
            self.delay = delay;
        }
    }

    pub fn change_spu_rate(&mut self, channel_id: usize, rate: f32) {
        if !self.dummy {
            if let Some(ref mut spu) = self.spu {
                spu.set_clock_rate(channel_id, rate);
            }
        }
    }

    pub fn change_spu_delay(&mut self, channel_id: usize, delay: VlcTick) {
        if !self.dummy {
            if let Some(ref mut spu) = self.spu {
                spu.set_clock_delay(channel_id, delay);
            }
        }
    }

    pub fn get_reset_statistic(&mut self) -> VoutStatistics {
        let stats = VoutStatistics {
            displayed: self.displayed,
            lost: self.lost,
            late: self.late,
        };
        self.displayed = 0;
        self.lost = 0;
        self.late = 0;
        stats
    }

    pub fn next_picture(&mut self, request_frame_count: usize) -> usize {
        if self.dummy || !self.paused {
            return 0;
        }
        let needed = request_frame_count.saturating_sub(self.queued_pictures);
        self.next_picture_requests = self.next_picture_requests.saturating_add(request_frame_count);
        needed
    }

    pub fn display_title(&mut self, title: Option<&str>) {
        if !self.dummy {
            self.title = title.map(str::to_owned);
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.queued_pictures == 0
    }

    /// Requests a fade-out to black (`vout_FadeOut`).
    ///
    /// Skipped when `duration <= 0` or the current picture is still fading in.
    /// Does not start running while paused; a full flush cancels it.
    pub fn fade_out(&mut self, duration: VlcTick) {
        if self.dummy || duration <= 0 || self.fading_in {
            return;
        }
        self.fade_out_duration = duration;
        self.fade_out_requested = true;
        if !self.paused && self.queued_pictures == 0 {
            self.fade_out_running = true;
        }
    }

    /// Cancels any pending or active fade-out (mirroring full flush behavior).
    pub fn cancel_fade_out(&mut self) {
        self.fade_out_duration = 0;
        self.fade_out_requested = false;
        self.fade_out_running = false;
    }

    pub const fn is_fading_out(&self) -> bool {
        self.fade_out_requested || self.fade_out_running
    }

    pub fn set_spu_highlight(&mut self, highlight: Option<&VlcSpuHighlight>) {
        if !self.dummy {
            if let Some(ref mut spu) = self.spu {
                spu.set_highlight(highlight);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Free-function wrappers mirroring `src/video_output/vout_internal.h`
// ---------------------------------------------------------------------------

#[allow(non_snake_case)]
pub fn vout_Create(obj: VlcObject) -> VoutThread {
    VoutThread::create(obj)
}

#[allow(non_snake_case)]
pub fn vout_CreateDummy(obj: VlcObject) -> VoutThread {
    VoutThread::create_dummy(obj)
}

#[allow(non_snake_case)]
pub fn vout_GetDevice(vout: &mut VoutThread) -> Option<&VlcDecoderDevice> {
    vout.get_device()
}

/// Configures and starts a `vout_thread_t` for `cfg` (`vout_Request`).
///
/// If `cfg.fmt` is present and valid and `cfg.vout` is available, configures and
/// returns `Ok(())` (`0`); otherwise stops/releases any unused vout in `cfg` and
/// returns `Err(...)` (`-1` in [`vout_Request`]).
pub fn vout_request(
    cfg: &mut VoutConfiguration,
    vctx: Option<&VlcVideoContext>,
    input: Option<&InputThread>,
) -> VlcResult<()> {
    let Some(fmt) = cfg.fmt.as_ref().filter(|f| f.is_valid()).cloned() else {
        if let Some(mut vout) = cfg.vout.take() {
            vout.stop();
        }
        return Err(VlcError::InvalidArg(
            "vout_Request requires a valid video format".to_owned(),
        ));
    };

    let Some(vout) = cfg.vout.as_mut() else {
        return Err(VlcError::NoObj);
    };

    vout.clock = cfg.clock.clone();
    vout.str_id = cfg.str_id.clone();
    vout.source_format = Some(fmt.clone());
    vout.video_context = vctx.cloned();
    vout.projection = fmt.projection_mode;
    vout.fade_in_duration = cfg.fade_in.max(0);
    vout.fading_in = cfg.fade_in > 0;
    vout.mouse_event = cfg.mouse_event.clone();
    vout.started = true;
    vout.display_started = !vout.dummy;
    if let Some(ref mut spu) = vout.spu {
        spu.attach(input);
    }
    if let Some(ref cb) = vout.mouse_event {
        cb(None);
    }
    Ok(())
}

/// C-return-code wrapper mirroring `int vout_Request(...)` (`0` on success, `-1` on error).
#[allow(non_snake_case)]
pub fn vout_Request(
    cfg: &mut VoutConfiguration,
    vctx: Option<&VlcVideoContext>,
    input: Option<&InputThread>,
) -> i32 {
    if vout_request(cfg, vctx, input).is_ok() {
        0
    } else {
        -1
    }
}

#[allow(non_snake_case)]
pub fn vout_Stop(vout: &mut VoutThread) {
    vout.stop();
}

#[allow(non_snake_case)]
pub fn vout_StopDisplay(vout: &mut VoutThread) {
    vout.stop_display();
}

#[allow(non_snake_case)]
pub fn vout_ChangeSource(
    vout: &mut VoutThread,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
) -> i32 {
    if vout.change_source(fmt, vctx).is_ok() {
        0
    } else {
        -1
    }
}

#[allow(non_snake_case)]
pub fn vout_ChangeFullscreen(vout: &mut VoutThread, id: Option<&str>) {
    vout.change_fullscreen(id);
}

#[allow(non_snake_case)]
pub fn vout_ChangeWindowed(vout: &mut VoutThread) {
    vout.change_windowed();
}

#[allow(non_snake_case)]
pub fn vout_ChangeWindowState(vout: &mut VoutThread, state: u32) {
    vout.change_window_state(state);
}

#[allow(non_snake_case)]
pub fn vout_ChangeDisplaySize<F>(vout: &mut VoutThread, width: u32, height: u32, ack_cb: Option<F>)
where
    F: FnOnce(),
{
    vout.change_display_size(width, height, ack_cb);
}

#[allow(non_snake_case)]
pub fn vout_ChangeDisplayFitting(vout: &mut VoutThread, fitting: VlcVideoFitting) {
    vout.change_display_fitting(fitting);
}

#[allow(non_snake_case)]
pub fn vout_ChangeZoom(vout: &mut VoutThread, num: u32, den: u32) {
    vout.change_zoom(num, den);
}

#[allow(non_snake_case)]
pub fn vout_ChangeDisplayAspectRatio(vout: &mut VoutThread, dar: VlcRational) {
    vout.change_display_aspect_ratio(dar);
}

#[allow(non_snake_case)]
pub fn vout_ChangeCrop(vout: &mut VoutThread, crop: &VoutCrop) {
    vout.change_crop(crop);
}

#[allow(non_snake_case)]
pub fn vout_ControlChangeFilters(vout: &mut VoutThread, filters: Option<&str>) {
    vout.control_change_filters(filters);
}

#[allow(non_snake_case)]
pub fn vout_ControlChangeInterlacing(vout: &mut VoutThread, deinterlace: bool) {
    vout.control_change_interlacing(deinterlace);
}

#[allow(non_snake_case)]
pub fn vout_ControlChangeSubSources(vout: &mut VoutThread, sources: Option<&str>) {
    vout.control_change_sub_sources(sources);
}

#[allow(non_snake_case)]
pub fn vout_ControlChangeSubFilters(vout: &mut VoutThread, filters: Option<&str>) {
    vout.control_change_sub_filters(filters);
}

#[allow(non_snake_case)]
pub fn vout_ChangeSpuChannelMargin(vout: &mut VoutThread, order: VlcVoutOrder, margin: i32) {
    vout.change_spu_channel_margin(order, margin);
}

#[allow(non_snake_case)]
pub fn vout_ChangeViewpoint(vout: &mut VoutThread, viewpoint: &VlcViewpoint) {
    vout.change_viewpoint(viewpoint);
}

#[allow(non_snake_case)]
pub fn vout_ControlChangeStereo(vout: &mut VoutThread, mode: VlcStereoscopicMode) {
    vout.control_change_stereo(mode);
}

#[allow(non_snake_case)]
pub fn vout_ChangeIccProfile(vout: &mut VoutThread, profile: Option<VlcIccProfile>) {
    vout.change_icc_profile(profile);
}

#[allow(non_snake_case)]
pub fn vout_ChangeProjection(vout: &mut VoutThread, projection: VideoProjectionMode) {
    vout.change_projection(projection);
}

#[allow(non_snake_case)]
pub fn vout_ToggleProjection(vout: &mut VoutThread, enabled: bool) {
    vout.toggle_projection(enabled);
}

#[allow(non_snake_case)]
pub fn vout_ResetProjection(vout: &mut VoutThread) {
    vout.reset_projection();
}

#[allow(non_snake_case)]
pub fn vout_FilterMouse(vout: &VoutThread, mouse: &mut VlcMouse) -> bool {
    vout.filter_mouse(mouse)
}

#[allow(non_snake_case)]
pub fn vout_CreateVars(vout: &mut VoutThread) {
    vout.create_vars();
}

#[allow(non_snake_case)]
pub fn vout_IntfInit(vout: &mut VoutThread) {
    vout.intf_init();
}

#[allow(non_snake_case)]
pub fn vout_IntfReinit(vout: &mut VoutThread) {
    vout.intf_reinit();
}

#[allow(non_snake_case)]
pub fn vout_IntfDeinit(obj: &mut VlcObject) {
    obj.meta.fields.clear();
}

#[allow(non_snake_case)]
pub fn var_InheritFit(obj: &VlcObject) -> VlcVideoFitting {
    match obj.meta.get("fit").map(str::trim) {
        Some("0") | Some("none") => VlcVideoFitting::None,
        Some("1") | Some("smaller") => VlcVideoFitting::Smaller,
        Some("2") | Some("larger") => VlcVideoFitting::Larger,
        Some("3") | Some("width") => VlcVideoFitting::Width,
        Some("4") | Some("height") => VlcVideoFitting::Height,
        _ => VlcVideoFitting::Smaller,
    }
}

#[allow(non_snake_case)]
pub fn vout_RegisterSubpictureChannelInternal(
    vout: &mut VoutThread,
    clock: Option<VlcClock>,
    out_order: Option<&mut VlcVoutOrder>,
) -> isize {
    vout.register_subpicture_channel_internal(clock, out_order)
}

#[allow(non_snake_case)]
pub fn vout_ChangePause(vout: &mut VoutThread, paused: bool, date: VlcTick) {
    vout.change_pause(paused, date);
}

#[allow(non_snake_case)]
pub fn vout_ChangeRate(vout: &mut VoutThread, rate: f32) {
    vout.change_rate(rate);
}

#[allow(non_snake_case)]
pub fn vout_ChangeDelay(vout: &mut VoutThread, delay: VlcTick) {
    vout.change_delay(delay);
}

#[allow(non_snake_case)]
pub fn vout_ChangeSpuRate(vout: &mut VoutThread, channel_id: usize, rate: f32) {
    vout.change_spu_rate(channel_id, rate);
}

#[allow(non_snake_case)]
pub fn vout_ChangeSpuDelay(vout: &mut VoutThread, channel_id: usize, delay: VlcTick) {
    vout.change_spu_delay(channel_id, delay);
}

#[allow(non_snake_case)]
pub fn vout_GetResetStatistic(
    vout: &mut VoutThread,
    displayed: Option<&mut u32>,
    lost: Option<&mut u32>,
    late: Option<&mut u32>,
) {
    let stats = vout.get_reset_statistic();
    if let Some(d) = displayed {
        *d = stats.displayed;
    }
    if let Some(l) = lost {
        *l = stats.lost;
    }
    if let Some(la) = late {
        *la = stats.late;
    }
}

#[allow(non_snake_case)]
pub fn vout_NextPicture(vout: &mut VoutThread, request_frame_count: usize) -> usize {
    vout.next_picture(request_frame_count)
}

#[allow(non_snake_case)]
pub fn vout_DisplayTitle(vout: &mut VoutThread, title: Option<&str>) {
    vout.display_title(title);
}

#[allow(non_snake_case)]
pub fn vout_IsEmpty(vout: &VoutThread) -> bool {
    vout.is_empty()
}

#[allow(non_snake_case)]
pub fn vout_FadeOut(vout: &mut VoutThread, duration: VlcTick) {
    vout.fade_out(duration);
}

#[allow(non_snake_case)]
pub fn vout_IsFadingOut(vout: &VoutThread) -> bool {
    vout.is_fading_out()
}

#[allow(non_snake_case)]
pub fn vout_SetSpuHighlight(vout: &mut VoutThread, highlight: Option<&VlcSpuHighlight>) {
    vout.set_spu_highlight(highlight);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dar_sentinels_and_parsing() {
        assert!(VLC_DAR_IS_FROM_SOURCE(VLC_DAR_FROM_SOURCE));
        assert!(!VLC_DAR_IS_FILL_DISPLAY(VLC_DAR_FROM_SOURCE));
        assert!(VLC_DAR_IS_FILL_DISPLAY(VLC_DAR_FILL_DISPLAY));
        assert!(!VLC_DAR_IS_FROM_SOURCE(VLC_DAR_FILL_DISPLAY));

        assert_eq!(
            vout_parse_display_aspect_ratio("").unwrap(),
            VLC_DAR_FROM_SOURCE
        );
        assert_eq!(
            vout_parse_display_aspect_ratio("fill").unwrap(),
            VLC_DAR_FILL_DISPLAY
        );
        assert_eq!(
            vout_parse_display_aspect_ratio("16:9").unwrap(),
            VlcRational::new(16, 9)
        );
        assert_eq!(
            vout_parse_display_aspect_ratio("0:0").unwrap(),
            VlcRational::new(0, 0)
        );
        assert!(vout_parse_display_aspect_ratio("16:0").is_err());
        assert!(vout_parse_display_aspect_ratio("0:9").is_err());
        assert!(vout_parse_display_aspect_ratio("invalid").is_err());
    }

    #[test]
    fn crop_parsing_and_equality() {
        let mut crop = VoutCrop::default();
        assert!(vout_ParseCrop(&mut crop, "16:9"));
        assert_eq!(crop, VoutCrop::Ratio(VlcRational::new(16, 9)));
        assert!(vout_CropEqual(
            &crop,
            &VoutCrop::Ratio(VlcRational::new(32, 18))
        ));
        assert!(!vout_CropEqual(
            &crop,
            &VoutCrop::Ratio(VlcRational::new(4, 3))
        ));

        assert!(vout_ParseCrop(&mut crop, "0:9"));
        assert_eq!(crop, VoutCrop::None);

        assert!(vout_ParseCrop(&mut crop, "1280x720+10+20"));
        assert_eq!(
            crop,
            VoutCrop::Window(VoutCropWindow {
                x: 10,
                y: 20,
                width: 1280,
                height: 720,
            })
        );

        assert!(vout_ParseCrop(&mut crop, "4+8+12+16"));
        assert_eq!(
            crop,
            VoutCrop::Border(VoutCropBorder {
                left: 4,
                top: 8,
                right: 12,
                bottom: 16,
            })
        );

        assert!(vout_ParseCrop(&mut crop, "2.35:1"));
        assert_eq!(crop.mode(), VoutCropMode::Ratio);
        if let VoutCrop::Ratio(r) = crop {
            assert!((r.as_f64() - 2.35).abs() < 1e-5);
        } else {
            panic!("expected ratio crop");
        }

        assert!(!vout_ParseCrop(&mut crop, "not-a-crop"));
    }

    #[test]
    fn vout_request_change_source_and_stop() {
        let mut vout = vout_Create(VlcObject::new("main-vout"));
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        let input = InputThread::new("file:///sample.mkv");

        let mut cfg = VoutConfiguration {
            vout: Some(vout),
            clock: Some(VlcClock::new(1)),
            str_id: Some("video/0".to_owned()),
            fmt: Some(fmt.clone()),
            fade_in: vlc_tick_from_ms(250),
            mouse_event: None,
        };

        assert_eq!(vout_Request(&mut cfg, None, Some(&input)), 0);
        vout = cfg.vout.take().expect("vout should remain in cfg");
        assert!(vout.started);
        assert!(vout.display_started);
        assert_eq!(
            vout.spu.as_ref().and_then(|s| s.attached_input()),
            Some("file:///sample.mkv")
        );

        // Compatible format update (same chroma, size, projection) succeeds.
        let mut same_dim_fmt = fmt.clone();
        same_dim_fmt.frame_rate = VlcRational::new(60, 1);
        assert_eq!(vout_ChangeSource(&mut vout, &same_dim_fmt, None), 0);

        // Incompatible dimension change signals restart required (-1).
        let resized_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1280, 720);
        assert_eq!(vout_ChangeSource(&mut vout, &resized_fmt, None), -1);

        // Fade-out is skipped while fading in, then starts once fade-in finishes.
        vout_FadeOut(&mut vout, vlc_tick_from_ms(500));
        assert!(!vout_IsFadingOut(&vout));
        vout.fading_in = false;
        vout_FadeOut(&mut vout, vlc_tick_from_ms(500));
        assert!(vout_IsFadingOut(&vout));

        vout_Stop(&mut vout);
        assert!(!vout.started);
        assert!(!vout.display_started);
        assert!(!vout_IsFadingOut(&vout));

        // Invalid cfg.fmt closes & drops cfg.vout and returns -1.
        let mut bad_cfg = VoutConfiguration {
            vout: Some(vout),
            ..VoutConfiguration::default()
        };
        assert_eq!(vout_Request(&mut bad_cfg, None, None), -1);
        assert!(bad_cfg.vout.is_none());
    }

    #[test]
    fn spu_channels_clocks_and_statistics() {
        let mut vout = vout_Create(VlcObject::new("spu-vout"));

        let mut order1 = VlcVoutOrder::None;
        let ch1 = vout_RegisterSubpictureChannelInternal(
            &mut vout,
            Some(VlcClock::new(10)),
            Some(&mut order1),
        );
        assert!(ch1 >= 0);
        assert_eq!(order1, VlcVoutOrder::Primary);

        let mut order2 = VlcVoutOrder::None;
        let ch2 = vout_RegisterSubpictureChannelInternal(
            &mut vout,
            Some(VlcClock::new(11)),
            Some(&mut order2),
        );
        assert!(ch2 > ch1);
        assert_eq!(order2, VlcVoutOrder::Secondary);

        vout_ChangeSpuDelay(&mut vout, ch1 as usize, vlc_tick_from_ms(120));
        vout_ChangeSpuRate(&mut vout, ch1 as usize, 1.25);
        vout_ChangeSpuChannelMargin(&mut vout, VlcVoutOrder::Secondary, 24);

        let spu = vout.spu.as_ref().expect("real vout owns SPU");
        let ch1_info = spu.channel(ch1 as usize).unwrap();
        assert_eq!(ch1_info.delay, vlc_tick_from_ms(120));
        assert_eq!(ch1_info.rate, 1.25);
        assert_eq!(spu.order_margin(VlcVoutOrder::Secondary), 24);

        vout.displayed = 42;
        vout.lost = 2;
        vout.late = 1;
        let (mut d, mut l, mut la) = (0, 0, 0);
        vout_GetResetStatistic(&mut vout, Some(&mut d), Some(&mut l), Some(&mut la));
        assert_eq!((d, l, la), (42, 2, 1));
        assert_eq!(
            vout.get_reset_statistic(),
            VoutStatistics {
                displayed: 0,
                lost: 0,
                late: 0,
            }
        );

        let mut obj = VlcObject::new("fit-test");
        obj.meta.set("fit", "width");
        assert_eq!(var_InheritFit(&obj), VlcVideoFitting::Width);
        vout_IntfDeinit(&mut obj);
        assert_eq!(var_InheritFit(&obj), VlcVideoFitting::Smaller);
    }
}
