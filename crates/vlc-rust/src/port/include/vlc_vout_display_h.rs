//! Pure-Rust port of `videolan/vlc` `include/vlc_vout_display.h` (`vout_display_t` definitions).
//!
//! Upstream source: `include/vlc_vout_display.h` (Copyright (C) 2009 Laurent Aimar).
//! Also incorporates the pure placement, default display size, and coordinate translation
//! geometry defined for `vout_display_GetDefaultDisplaySize`, `vout_display_PlacePicture`,
//! and `vout_display_TranslateCoordinates` in `src/video_output/display.c`.
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GNU General Public License v2.0 or later (GPL-2.0-or-later), matching upstream VLC.

#![allow(dead_code)]

use crate::prelude::*;

/// Horizontal/vertical center alignment (`VLC_VIDEO_ALIGN_CENTER`).
pub const VLC_VIDEO_ALIGN_CENTER: i8 = 0;
/// Left horizontal alignment (`VLC_VIDEO_ALIGN_LEFT`).
pub const VLC_VIDEO_ALIGN_LEFT: i8 = 1;
/// Right horizontal alignment (`VLC_VIDEO_ALIGN_RIGHT`).
pub const VLC_VIDEO_ALIGN_RIGHT: i8 = 2;
/// Top vertical alignment (`VLC_VIDEO_ALIGN_TOP`).
pub const VLC_VIDEO_ALIGN_TOP: i8 = 1;
/// Bottom vertical alignment (`VLC_VIDEO_ALIGN_BOTTOM`).
pub const VLC_VIDEO_ALIGN_BOTTOM: i8 = 2;

/// Default VR/360 field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum VR/360 field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum VR/360 field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Video alignment within the display (`vlc_video_align` / `vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcVideoAlign {
    /// Horizontal alignment: `VLC_VIDEO_ALIGN_CENTER`, `VLC_VIDEO_ALIGN_LEFT`, or `VLC_VIDEO_ALIGN_RIGHT`.
    pub horizontal: i8,
    /// Vertical alignment: `VLC_VIDEO_ALIGN_CENTER`, `VLC_VIDEO_ALIGN_TOP`, or `VLC_VIDEO_ALIGN_BOTTOM`.
    pub vertical: i8,
}

impl Default for VlcVideoAlign {
    fn default() -> Self {
        Self {
            horizontal: VLC_VIDEO_ALIGN_CENTER,
            vertical: VLC_VIDEO_ALIGN_CENTER,
        }
    }
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcVideoFitting {
    /// No automatic scaling; use explicit zoom ratio (`VLC_VIDEO_FIT_NONE`).
    #[default]
    None = 0,
    /// Fit inside / to smallest dimension (`VLC_VIDEO_FIT_SMALLER`).
    Smaller = 1,
    /// Fit outside / to largest dimension (`VLC_VIDEO_FIT_LARGER`).
    Larger = 2,
    /// Fit to width (`VLC_VIDEO_FIT_WIDTH`).
    Width = 3,
    /// Fit to height (`VLC_VIDEO_FIT_HEIGHT`).
    Height = 4,
}

/// Area to use to position subpictures that are not fixed within the video (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcSubpictureArea {
    /// Use the video area to position subpictures (`VLC_SUBPICTURE_AREA_VIDEO`).
    #[default]
    Video = 0,
    /// Use the whole window area to position subpictures (`VLC_SUBPICTURE_AREA_WINDOW`).
    Window = 1,
    /// Use the cropped video area to position subpictures (`VLC_SUBPICTURE_AREA_VIDEO_CROP`).
    VideoCrop = 2,
}

/// Picture orientation (`enum video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_TOP_LEFT` / `ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_TOP_RIGHT` / `ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_BOTTOM_LEFT` / `ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_BOTTOM_RIGHT` / `ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_LEFT_TOP` / `ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_LEFT_BOTTOM` / `ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_RIGHT_TOP` / `ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_RIGHT_BOTTOM` / `ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u32) & 4) != 0
    }

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        let v = self as u32;
        v.count_ones() % 2 == 1
    }
}

/// Video projection mode (`enum video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    /// Standard planar rectangular video (`PROJECTION_MODE_RECTANGULAR`).
    #[default]
    Rectangular = 0,
    /// Equirectangular 360-degree projection (`PROJECTION_MODE_EQUIRECTANGULAR`).
    Equirectangular = 1,
    /// Standard cubemap layout (`PROJECTION_MODE_CUBEMAP_LAYOUT_STANDARD`).
    CubemapLayoutStandard = 0x100,
}

/// Stereoscopic display mode (`enum vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcStereoscopicMode {
    /// Automatic stereoscopic output (`VIDEO_STEREO_OUTPUT_AUTO`).
    #[default]
    Auto = 0,
    /// Full stereo output (`VIDEO_STEREO_OUTPUT_STEREO`).
    Stereo = 1,
    /// Left eye only (`VIDEO_STEREO_OUTPUT_LEFT_ONLY`).
    LeftOnly = 2,
    /// Right eye only (`VIDEO_STEREO_OUTPUT_RIGHT_ONLY`).
    RightOnly = 3,
    /// Side-by-side stereo output (`VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE`).
    SideBySide = 4,
}

/// Window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcWindowType {
    /// Dummy window (`VLC_WINDOW_TYPE_DUMMY`).
    #[default]
    Dummy = 0,
    /// X11 window (`VLC_WINDOW_TYPE_XID`).
    Xid = 1,
    /// Win32 or OS/2 window (`VLC_WINDOW_TYPE_HWND`).
    Hwnd = 2,
    /// macOS/iOS view (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject = 3,
    /// Android native window (`VLC_WINDOW_TYPE_ANDROID_NATIVE`).
    AndroidNative = 4,
    /// Wayland surface (`VLC_WINDOW_TYPE_WAYLAND`).
    Wayland = 5,
    /// Win32 DirectComposition (`VLC_WINDOW_TYPE_DCOMP`).
    Dcomp = 6,
    /// DRM KMS CRTC (`VLC_WINDOW_TYPE_KMS`).
    Kms = 7,
    /// MMAL window (`VLC_WINDOW_TYPE_MMAL`).
    Mmal = 8,
}

/// Window mouse event types (`enum vlc_window_mouse_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcWindowMouseEventType {
    /// Pointer position change (`VLC_WINDOW_MOUSE_MOVED`).
    Moved = 0,
    /// Pointer button press (`VLC_WINDOW_MOUSE_PRESSED`).
    Pressed = 1,
    /// Pointer button release (`VLC_WINDOW_MOUSE_RELEASED`).
    Released = 2,
    /// Double click (`VLC_WINDOW_MOUSE_DOUBLE_CLICK`).
    DoubleClick = 3,
}

/// Window mouse event (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowMouseEvent {
    pub event_type: VlcWindowMouseEventType,
    pub x: i32,
    pub y: i32,
    pub button_mask: i32,
}

/// Lightweight safe representation of a `vlc_window` target.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    /// Window handle protocol type (`vlc_window::type`).
    pub window_type: VlcWindowType,
    /// Optional window title or identifier.
    pub title: String,
    /// Recorded mouse events reported via `vlc_window_ReportMouse*`.
    pub mouse_events: Vec<VlcWindowMouseEvent>,
}

impl VlcWindow {
    /// Creates a new window handle of the given type.
    pub fn new(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            title: String::new(),
            mouse_events: Vec::new(),
        }
    }

    /// Reports a mouse button press (`vlc_window_ReportMousePressed`).
    pub fn report_mouse_pressed(&mut self, button: i32) {
        self.mouse_events.push(VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Pressed,
            x: 0,
            y: 0,
            button_mask: button,
        });
    }

    /// Reports a mouse button release (`vlc_window_ReportMouseReleased`).
    pub fn report_mouse_released(&mut self, button: i32) {
        self.mouse_events.push(VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Released,
            x: 0,
            y: 0,
            button_mask: button,
        });
    }

    /// Reports a mouse move (`vlc_window_ReportMouseMoved`).
    pub fn report_mouse_moved(&mut self, x: i32, y: i32) {
        self.mouse_events.push(VlcWindowMouseEvent {
            event_type: VlcWindowMouseEventType::Moved,
            x,
            y,
            button_mask: 0,
        });
    }
}

/// ICC color profile (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// VR/360 viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    /// Yaw in degrees.
    pub yaw: f32,
    /// Pitch in degrees.
    pub pitch: f32,
    /// Roll in degrees.
    pub roll: f32,
    /// Field of view in degrees.
    pub fov: f32,
}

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
    /// Initializes a viewpoint to the default forward orientation (`vlc_viewpoint_init`).
    pub const fn init() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Wraps angles modulo 360 and clamps FOV (`vlc_viewpoint_clip`).
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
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
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
            orientation: VideoOrientation::TopLeft,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }

    /// Normalizes the format's orientation to `VideoOrientation::TopLeft` by swapping
    /// dimensions, offsets, and SAR when the orientation swaps axes (`video_format_ApplyRotation`).
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        if self.orientation.is_swap() {
            out.width = self.height;
            out.visible_width = self.visible_height;
            out.height = self.width;
            out.visible_height = self.visible_width;
            out.x_offset = self.y_offset;
            out.y_offset = self.x_offset;
            out.sar_num = self.sar_den;
            out.sar_den = self.sar_num;
        }
        out.orientation = VideoOrientation::TopLeft;
        out
    }
}

/// Hardware/decoder video context descriptor (`vlc_video_context`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub kind: String,
}

/// Picture buffer passed to display `prepare`/`display` callbacks (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl VlcPicture {
    /// Creates a new `VlcPicture` from a `VideoFormat` and frame payload.
    pub fn new(format: VideoFormat, frame: VlcFrame) -> Self {
        Self { format, frame }
    }
}

/// Rendered subpicture overlay (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<VlcFrame>,
    pub pts: VlcTick,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VoutDisplayPlacement {
    /// Requested display pixel width (`0` by default).
    pub width: u32,
    /// Requested display pixel height (`0` by default).
    pub height: u32,
    /// Requested sample aspect ratio.
    pub sar: VlcRational,
    /// Alignment within the window.
    pub align: VlcVideoAlign,
    /// Scaling/fitting mode.
    pub fitting: VlcVideoFitting,
    /// Zoom ratio (used when `fitting == VlcVideoFitting::None`).
    pub zoom: VlcRational,
    /// Whether rendering covers the whole display for subpicture positioning.
    pub full_fill: VlcSubpictureArea,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        }
    }
}

/// User configuration for a video output display (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    /// Target window (`vlc_window`).
    pub window: VlcWindow,
    /// Display placement properties.
    pub display: VoutDisplayPlacement,
    /// Currently active ICC profile, if any.
    pub icc_profile: Option<VlcIccProfile>,
    /// Final source projection requested for display.
    pub projection: VideoProjectionMode,
    /// Initial viewpoint when `projection != VideoProjectionMode::Rectangular`.
    pub viewpoint: VlcViewpoint,
    /// Stereoscopic/3D mode used by the display.
    pub stereo_mode: VlcStereoscopicMode,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window: VlcWindow::default(),
            display: VoutDisplayPlacement::default(),
            icc_profile: None,
            projection: VideoProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::default(),
            stereo_mode: VlcStereoscopicMode::Auto,
        }
    }
}

/// Information from a `vout_display` module to configure core behavior (`vout_display_info_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VoutDisplayInfo {
    /// List of supported chromas for subpicture rendering (`subpicture_chromas`).
    pub subpicture_chromas: Vec<VlcFourcc>,
}

/// Owner callback interface for events coming from a display module (`vout_display_owner_t`).
#[derive(Default)]
pub struct VoutDisplayOwner {
    /// Callback invoked when the VR/360 viewpoint changes (`viewpoint_moved`).
    pub viewpoint_moved: Option<Box<dyn FnMut(&VlcViewpoint) + Send>>,
}

impl VoutDisplayOwner {
    /// Creates an owner with a `viewpoint_moved` callback.
    pub fn with_viewpoint_moved<F>(cb: F) -> Self
    where
        F: FnMut(&VlcViewpoint) + Send + 'static,
    {
        Self {
            viewpoint_moved: Some(Box::new(cb)),
        }
    }
}

/// Video placement rectangle inside the display (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VoutDisplayPlace {
    /// Relative pixel offset from the display left edge.
    pub x: i32,
    /// Relative pixel offset from the display top edge.
    pub y: i32,
    /// Picture pixel width.
    pub width: u32,
    /// Picture pixel height.
    pub height: u32,
}

/// Display operations implemented by a `vout_display` module (`struct vlc_display_operations`).
///
/// Default implementations mirror `NULL` optional callbacks in C (`VLC_SUCCESS` or
/// `VLC_ENOTSUP` where documented).
pub trait VlcDisplayOperations {
    /// Destroys the display (`close`).
    fn close(&mut self) {}

    /// Prepares a picture and an optional subpicture for display (`prepare`).
    fn prepare(
        &mut self,
        _pic: &VlcPicture,
        _subpic: Option<&VlcRenderSubpicture>,
        _date: VlcTick,
    ) {
    }

    /// Displays a picture (`display`).
    fn display(&mut self, _pic: &VlcPicture) {}

    /// Notifies the display module that the display size has changed (`set_display_size`).
    ///
    /// Returning an error indicates `reset_pictures` must be called.
    fn set_display_size(&mut self, _width: u32, _height: u32) -> VlcResult<()> {
        Ok(())
    }

    /// Resets the picture format handled by the module (`reset_pictures`).
    fn reset_pictures(&mut self, _fmt: &mut VideoFormat) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of VR/360 viewpoint (`set_viewpoint`).
    fn set_viewpoint(&mut self, _vp: &VlcViewpoint) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_viewpoint not implemented".into()))
    }

    /// Notifies a change in output ICC profile (`set_icc_profile`).
    fn set_icc_profile(&mut self, _prof: Option<&VlcIccProfile>) {}

    /// Notifies a change in the input format (`update_format`).
    fn update_format(
        &mut self,
        _fmt: &VideoFormat,
        _ctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("update_format not implemented".into()))
    }

    /// Sets the source projection used by the display (`change_source_projection`).
    fn change_source_projection(&mut self, _projection: VideoProjectionMode) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "change_source_projection not implemented".into(),
        ))
    }

    /// Notifies that the stereoscopic 3D mode changed (`set_stereo`).
    fn set_stereo(&mut self, _mode: VlcStereoscopicMode) -> VlcResult<()> {
        Err(VlcError::Generic("set_stereo not implemented".into()))
    }

    /// Notifies that the placement of the video in the display changed (`video_place_changed`).
    fn video_place_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of the sample aspect ratio (`set_source_aspect`).
    fn set_source_aspect(&mut self, _fmt: &VideoFormat) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of the video crop values (`set_source_crop`).
    fn set_source_crop(&mut self, _fmt: &VideoFormat) -> VlcResult<()> {
        Ok(())
    }
}

/// Callback type for opening a display module (`vout_display_open_cb`).
pub type VoutDisplayOpenCb = fn(
    cfg: &VoutDisplayCfg,
    fmt: &mut VideoFormat,
    context: Option<&VlcVideoContext>,
) -> VlcResult<(Box<dyn VlcDisplayOperations>, VoutDisplayInfo)>;

/// Video output display instance (`struct vout_display_t`).
pub struct VoutDisplay {
    /// Current display configuration.
    pub cfg: VoutDisplayCfg,
    /// Source video format (after decoding and filtering).
    pub source: VideoFormat,
    /// Current placement of the source picture in the display.
    pub place: VoutDisplayPlace,
    /// Picture format expected by `prepare`/`display`.
    pub fmt: VideoFormat,
    /// Video context associated with `fmt`, if any.
    pub video_context: Option<VlcVideoContext>,
    /// Module capabilities reported at open time.
    pub info: VoutDisplayInfo,
    /// Owner callbacks.
    pub owner: VoutDisplayOwner,
    /// Display module operations implementation.
    pub ops: Box<dyn VlcDisplayOperations>,
    /// Tracks whether a picture is currently prepared awaiting display.
    prepared_pending: bool,
}

impl VoutDisplay {
    /// Creates a video output display (`vout_display_New`).
    pub fn new(
        source: VideoFormat,
        video_context: Option<VlcVideoContext>,
        cfg: VoutDisplayCfg,
        owner: VoutDisplayOwner,
        open_cb: VoutDisplayOpenCb,
    ) -> VlcResult<Self> {
        let mut fmt = source.clone();
        fmt.sar_num = 0;
        fmt.sar_den = 0;

        let (ops, info) = open_cb(&cfg, &mut fmt, video_context.as_ref())?;
        let place = vout_display_place_picture(&source, &cfg.display);

        Ok(Self {
            cfg,
            source,
            place,
            fmt,
            video_context,
            info,
            owner,
            ops,
            prepared_pending: false,
        })
    }

    /// Destroys a video output display, invoking its `close` operation (`vout_display_Delete`).
    pub fn delete(mut self) {
        self.ops.close();
    }

    /// Prepares a picture for subsequent display (`vout_display_Prepare`).
    ///
    /// Returns an error if `subpic` is `Some(_)` (matching upstream's unsupported subpic contract)
    /// or if a previous picture was already prepared without being displayed.
    pub fn prepare(
        &mut self,
        picture: VlcPicture,
        subpic: Option<&VlcRenderSubpicture>,
        date: VlcTick,
    ) -> VlcResult<VlcPicture> {
        if subpic.is_some() {
            return Err(VlcError::Unsupported(
                "rendering subpictures via vout_display_Prepare is not supported".into(),
            ));
        }
        if self.prepared_pending {
            return Err(VlcError::InvalidArg(
                "only one picture can be prepared at a time before display".into(),
            ));
        }
        self.ops.prepare(&picture, None, date);
        self.prepared_pending = true;
        Ok(picture)
    }

    /// Displays a prepared picture (`vout_display_Display`).
    pub fn display(&mut self, picture: &VlcPicture) {
        self.ops.display(picture);
        self.prepared_pending = false;
    }

    /// Updates the display size and recomputes picture placement (`vout_display_SetSize`).
    ///
    /// If `set_display_size` fails, `reset_pictures` is invoked per the upstream contract.
    pub fn set_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.cfg.display.width = width;
        self.cfg.display.height = height;

        let new_place = vout_display_place_picture(&self.source, &self.cfg.display);
        let place_changed = !vout_display_place_equals(&self.place, &new_place);
        self.place = new_place;

        let mut reset_needed = self.ops.set_display_size(width, height).is_err();
        if place_changed && self.ops.video_place_changed(&self.place).is_err() {
            reset_needed = true;
        }

        if reset_needed {
            self.ops.reset_pictures(&mut self.fmt)?;
        }
        Ok(())
    }

    /// Updates the video format for an existing display (`vout_display_SetFormat`).
    pub fn set_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        self.ops.update_format(fmt, vctx)?;
        self.fmt = fmt.clone();
        self.video_context = vctx.cloned();
        Ok(())
    }

    /// Reports a mouse button press event (`vout_display_SendEventMousePressed`).
    pub fn send_event_mouse_pressed(&mut self, button: i32) {
        self.cfg.window.report_mouse_pressed(button);
    }

    /// Reports a mouse button release event (`vout_display_SendEventMouseReleased`).
    pub fn send_event_mouse_released(&mut self, button: i32) {
        self.cfg.window.report_mouse_released(button);
    }

    /// Reports a viewpoint movement event to the display owner (`vout_display_SendEventViewpointMoved`).
    pub fn send_event_viewpoint_moved(&mut self, vp: &VlcViewpoint) {
        if let Some(ref mut cb) = self.owner.viewpoint_moved {
            cb(vp);
        }
    }

    /// Reports mouse motion in display coordinates (`vout_display_SendMouseMovedDisplayCoordinates`).
    pub fn send_mouse_moved_display_coordinates(&mut self, m_x: i32, m_y: i32) {
        self.cfg.window.report_mouse_moved(m_x, m_y);
    }

    /// Requests a change of source projection (`vout_display_ChangeProjection`).
    pub fn change_projection(&mut self, projection: VideoProjectionMode) -> VlcResult<()> {
        self.ops.change_source_projection(projection)?;
        self.cfg.projection = projection;
        Ok(())
    }
}

/// Creates a video output display (`vout_display_New`).
pub fn vout_display_new(
    source: VideoFormat,
    video_context: Option<VlcVideoContext>,
    cfg: VoutDisplayCfg,
    owner: VoutDisplayOwner,
    open_cb: VoutDisplayOpenCb,
) -> VlcResult<VoutDisplay> {
    VoutDisplay::new(source, video_context, cfg, owner, open_cb)
}

/// Destroys a video output display (`vout_display_Delete`).
pub fn vout_display_delete(vd: VoutDisplay) {
    vd.delete();
}

/// Prepares a picture for display (`vout_display_Prepare`).
pub fn vout_display_prepare(
    vd: &mut VoutDisplay,
    picture: VlcPicture,
    subpic: Option<&VlcRenderSubpicture>,
    date: VlcTick,
) -> VlcResult<VlcPicture> {
    vd.prepare(picture, subpic, date)
}

/// Displays a picture (`vout_display_Display`).
pub fn vout_display_display(vd: &mut VoutDisplay, picture: &VlcPicture) {
    vd.display(picture);
}

/// Updates the display size (`vout_display_SetSize`).
pub fn vout_display_set_size(vd: &mut VoutDisplay, width: u32, height: u32) -> VlcResult<()> {
    vd.set_size(width, height)
}

/// Updates the display input video format (`vout_display_SetFormat`).
pub fn vout_display_set_format(
    vd: &mut VoutDisplay,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
) -> VlcResult<()> {
    vd.set_format(fmt, vctx)
}

/// Reports a mouse button press (`vout_display_SendEventMousePressed`).
pub fn vout_display_send_event_mouse_pressed(vd: &mut VoutDisplay, button: i32) {
    vd.send_event_mouse_pressed(button);
}

/// Reports a mouse button release (`vout_display_SendEventMouseReleased`).
pub fn vout_display_send_event_mouse_released(vd: &mut VoutDisplay, button: i32) {
    vd.send_event_mouse_released(button);
}

/// Reports a viewpoint movement (`vout_display_SendEventViewpointMoved`).
pub fn vout_display_send_event_viewpoint_moved(vd: &mut VoutDisplay, vp: &VlcViewpoint) {
    vd.send_event_viewpoint_moved(vp);
}

/// Reports mouse motion in display coordinates (`vout_display_SendMouseMovedDisplayCoordinates`).
pub fn vout_display_send_mouse_moved_display_coordinates(
    vd: &mut VoutDisplay,
    m_x: i32,
    m_y: i32,
) {
    vd.send_mouse_moved_display_coordinates(m_x, m_y);
}

/// Returns `true` if the display uses a real window rather than `VlcWindowType::Dummy`
/// (`vout_display_cfg_IsWindowed`).
pub const fn vout_display_cfg_is_windowed(cfg: &VoutDisplayCfg) -> bool {
    !matches!(cfg.window.window_type, VlcWindowType::Dummy)
}

/// Requests a source projection change on the display (`vout_display_ChangeProjection`).
pub fn vout_display_change_projection(
    display: &mut VoutDisplay,
    projection: VideoProjectionMode,
) -> VlcResult<()> {
    display.change_projection(projection)
}

/// Compares two `VoutDisplayPlace` values (`vout_display_PlaceEquals`).
pub const fn vout_display_place_equals(p1: &VoutDisplayPlace, p2: &VoutDisplayPlace) -> bool {
    p1.x == p2.x && p1.width == p2.width && p1.y == p2.y && p1.height == p2.height
}

/// Normalizes a potentially zero rational component pair to positive `u64` values.
const fn sanitize_ratio(num: u32, den: u32) -> (u64, u64) {
    if num == 0 || den == 0 {
        (1, 1)
    } else {
        (num as u64, den as u64)
    }
}

/// Computes the default display size given the source format and display placement
/// (`vout_display_GetDefaultDisplaySize`).
///
/// Assumes that the picture is already cropped.
pub fn vout_display_get_default_display_size(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> (u32, u32) {
    let (src_sar_num, src_sar_den) = sanitize_ratio(source.sar_num, source.sar_den);
    let (dp_sar_num, dp_sar_den) = sanitize_ratio(dp.sar.num, dp.sar.den);
    let zoom_num = dp.zoom.num as u64;
    let zoom_den = if dp.zoom.den == 0 { 1 } else { dp.zoom.den as u64 };

    let (mut width, mut height) = if src_sar_num >= src_sar_den {
        let w = (source.visible_width as u64)
            .saturating_mul(src_sar_num)
            .saturating_mul(dp_sar_den)
            / src_sar_den
            / dp_sar_num;
        (w, source.visible_height as u64)
    } else {
        let h = (source.visible_height as u64)
            .saturating_mul(src_sar_den)
            .saturating_mul(dp_sar_num)
            / src_sar_num
            / dp_sar_den;
        (source.visible_width as u64, h)
    };

    width = width.saturating_mul(zoom_num) / zoom_den;
    height = height.saturating_mul(zoom_num) / zoom_den;

    if source.orientation.is_swap() {
        std::mem::swap(&mut width, &mut height);
    }

    (
        width.min(u32::MAX as u64) as u32,
        height.min(u32::MAX as u64) as u32,
    )
}

/// Internal placement computation on an already orientation-normalized `VideoFormat`.
fn vout_display_place_rotated_picture(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    let mut place = VoutDisplayPlace::default();
    if dp.width == 0 || dp.height == 0 {
        return place;
    }

    let (display_width, display_height) = if dp.fitting != VlcVideoFitting::None {
        (dp.width, dp.height)
    } else {
        vout_display_get_default_display_size(source, dp)
    };

    if source.projection_mode == VideoProjectionMode::Rectangular {
        let (src_sar_num, src_sar_den) = sanitize_ratio(source.sar_num, source.sar_den);
        let (dp_sar_num, dp_sar_den) = sanitize_ratio(dp.sar.num, dp.sar.den);

        if source.visible_width == 0 || source.visible_height == 0 {
            place.width = display_width;
            place.height = display_height;
        } else {
            let vw = source.visible_width as i128;
            let vh = source.visible_height as i128;
            let s_num = src_sar_num as i128;
            let s_den = src_sar_den as i128;
            let d_num = dp_sar_num as i128;
            let d_den = dp_sar_den as i128;

            let scaled_height = (vh * s_den * d_num * display_width as i128) / (vw * s_num * d_den);
            let scaled_width = (vw * s_num * d_den * display_height as i128) / (vh * s_den * d_num);

            let fit_height = match dp.fitting {
                VlcVideoFitting::None | VlcVideoFitting::Smaller => {
                    scaled_width <= dp.width as i128
                }
                VlcVideoFitting::Larger => scaled_width >= dp.width as i128,
                VlcVideoFitting::Width => false,
                VlcVideoFitting::Height => true,
            };

            if fit_height {
                place.width = scaled_width.clamp(0, u32::MAX as i128) as u32;
                place.height = display_height;
            } else {
                place.width = display_width;
                place.height = scaled_height.clamp(0, u32::MAX as i128) as u32;
            }
        }
    } else {
        // 360/spherical projections fill the display without preserving planar AR.
        place.width = display_width;
        place.height = display_height;
    }

    place.x = match dp.align.horizontal {
        VLC_VIDEO_ALIGN_LEFT => 0,
        VLC_VIDEO_ALIGN_RIGHT => dp.width as i32 - place.width as i32,
        _ => (dp.width as i32 - place.width as i32) / 2,
    };

    place.y = match dp.align.vertical {
        VLC_VIDEO_ALIGN_TOP => 0,
        VLC_VIDEO_ALIGN_BOTTOM => dp.height as i32 - place.height as i32,
        _ => (dp.height as i32 - place.height as i32) / 2,
    };

    place
}

/// Computes the intended picture placement inside the display (`vout_display_PlacePicture`).
///
/// Assumes that cropping is already applied in `source`.
pub fn vout_display_place_picture(
    source: &VideoFormat,
    cfg: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    let source_rot = source.apply_rotation();
    vout_display_place_rotated_picture(&source_rot, cfg)
}

/// Translates window pixel coordinates to original video sample coordinates
/// (`vout_display_TranslateCoordinates`).
pub fn vout_display_translate_coordinates(
    wx: i32,
    wy: i32,
    fmt: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> (i32, i32) {
    let source_rot = fmt.apply_rotation();
    let place = vout_display_place_rotated_picture(&source_rot, dp);

    if place.width == 0 || place.height == 0 {
        return (wx, wy);
    }

    let pw = place.width as i32;
    let ph = place.height as i32;

    let (x, y) = match fmt.orientation {
        VideoOrientation::TopLeft => (wx, wy),
        VideoOrientation::TopRight => (pw - wx, wy),
        VideoOrientation::BottomLeft => (wx, ph - wy),
        VideoOrientation::BottomRight => (pw - wx, ph - wy),
        VideoOrientation::LeftTop => (wy, wx),
        VideoOrientation::LeftBottom => (ph - wy, wx),
        VideoOrientation::RightTop => (wy, pw - wx),
        VideoOrientation::RightBottom => (ph - wy, pw - wx),
    };

    let out_x = source_rot.x_offset as i32
        + ((x as i64 - place.x as i64) * source_rot.visible_width as i64 / place.width as i64)
            as i32;
    let out_y = source_rot.y_offset as i32
        + ((y as i64 - place.y as i64) * source_rot.visible_height as i64 / place.height as i64)
            as i32;

    (out_x, out_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct MockDisplayOps {
        size_accepted: bool,
        reset_called: Arc<Mutex<bool>>,
        prepared_count: Arc<Mutex<u32>>,
        displayed_count: Arc<Mutex<u32>>,
    }

    impl VlcDisplayOperations for MockDisplayOps {
        fn prepare(
            &mut self,
            _pic: &VlcPicture,
            _subpic: Option<&VlcRenderSubpicture>,
            _date: VlcTick,
        ) {
            *self.prepared_count.lock().unwrap() += 1;
        }

        fn display(&mut self, _pic: &VlcPicture) {
            *self.displayed_count.lock().unwrap() += 1;
        }

        fn set_display_size(&mut self, _width: u32, _height: u32) -> VlcResult<()> {
            if self.size_accepted {
                Ok(())
            } else {
                Err(VlcError::Generic("resize rejected".into()))
            }
        }

        fn reset_pictures(&mut self, fmt: &mut VideoFormat) -> VlcResult<()> {
            *self.reset_called.lock().unwrap() = true;
            fmt.width = 640;
            fmt.height = 480;
            Ok(())
        }
    }

    fn make_1080p_source() -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            x_offset: 0,
            y_offset: 0,
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 1,
            sar_den: 1,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn default_display_size_handles_sar_zoom_and_orientation() {
        let mut src = make_1080p_source();
        src.visible_width = 720;
        src.visible_height = 576;
        src.sar_num = 16;
        src.sar_den = 15;

        let dp = VoutDisplayPlacement {
            zoom: VlcRational::new(1, 2),
            ..VoutDisplayPlacement::default()
        };

        // 720 * 16 / 15 = 768, halved by zoom 1/2 -> (384, 288)
        assert_eq!(vout_display_get_default_display_size(&src, &dp), (384, 288));

        src.orientation = VideoOrientation::RightTop;
        assert_eq!(vout_display_get_default_display_size(&src, &dp), (288, 384));
    }

    #[test]
    fn place_picture_letterbox_pillarbox_and_alignment() {
        let src = make_1080p_source(); // 16:9
        let dp = VoutDisplayPlacement {
            width: 1920,
            height: 1200,
            fitting: VlcVideoFitting::Smaller,
            align: VlcVideoAlign {
                horizontal: VLC_VIDEO_ALIGN_CENTER,
                vertical: VLC_VIDEO_ALIGN_CENTER,
            },
            ..VoutDisplayPlacement::default()
        };

        let place = vout_display_place_picture(&src, &dp);
        assert_eq!(
            place,
            VoutDisplayPlace {
                x: 0,
                y: 60,
                width: 1920,
                height: 1080,
            }
        );

        let mut rotated = src.clone();
        rotated.orientation = VideoOrientation::RightTop; // becomes 1080x1920
        let mut dp_bottom_right = dp;
        dp_bottom_right.width = 1600;
        dp_bottom_right.height = 1920;
        dp_bottom_right.align = VlcVideoAlign {
            horizontal: VLC_VIDEO_ALIGN_RIGHT,
            vertical: VLC_VIDEO_ALIGN_BOTTOM,
        };
        let rot_place = vout_display_place_picture(&rotated, &dp_bottom_right);
        assert_eq!(
            rot_place,
            VoutDisplayPlace {
                x: 520,
                y: 0,
                width: 1080,
                height: 1920,
            }
        );
    }

    #[test]
    fn translate_coordinates_with_crop_letterbox_and_flip() {
        let mut src = make_1080p_source();
        src.x_offset = 100;
        src.y_offset = 50;
        src.visible_width = 1000;
        src.visible_height = 500;

        let dp = VoutDisplayPlacement {
            width: 1000,
            height: 1000,
            fitting: VlcVideoFitting::Smaller,
            ..VoutDisplayPlacement::default()
        };
        // Letterboxed: y=250, height=500, width=1000.
        assert_eq!(vout_display_translate_coordinates(500, 250, &src, &dp), (600, 50));
        assert_eq!(vout_display_translate_coordinates(500, 500, &src, &dp), (600, 300));

        // Horizontal flip maps x -> place.width - x.
        src.orientation = VideoOrientation::TopRight;
        assert_eq!(vout_display_translate_coordinates(0, 250, &src, &dp), (1100, 50));
    }

    #[test]
    fn display_lifecycle_resize_reset_and_events() {
        let reset_called = Arc::new(Mutex::new(false));
        let prepared_count = Arc::new(Mutex::new(0));
        let displayed_count = Arc::new(Mutex::new(0));
        let moved_vps = Arc::new(Mutex::new(Vec::new()));

        let reset_flag = Arc::clone(&reset_called);
        let prep_flag = Arc::clone(&prepared_count);
        let disp_flag = Arc::clone(&displayed_count);

        let mut cfg = VoutDisplayCfg::default();
        assert!(!vout_display_cfg_is_windowed(&cfg));
        cfg.window = VlcWindow::new(VlcWindowType::Hwnd);
        assert!(vout_display_cfg_is_windowed(&cfg));

        let moved_clone = Arc::clone(&moved_vps);
        let owner = VoutDisplayOwner::with_viewpoint_moved(move |vp| {
            moved_clone.lock().unwrap().push(*vp);
        });

        let open_cb: VoutDisplayOpenCb = |_cfg, fmt, _ctx| {
            fmt.chroma = VlcFourcc::from_bytes(*b"RGBA");
            let info = VoutDisplayInfo {
                subpicture_chromas: vec![VlcFourcc::from_bytes(*b"RGBA")],
            };
            // Leak-free test stub using thread-local or simple stateless ops isn't needed:
            // construct default MockDisplayOps directly here, verified separately below.
            Ok((
                Box::new(MockDisplayOps {
                    size_accepted: false,
                    reset_called: Arc::new(Mutex::new(false)),
                    prepared_count: Arc::new(Mutex::new(0)),
                    displayed_count: Arc::new(Mutex::new(0)),
                }),
                info,
            ))
        };

        let mut vd = vout_display_new(make_1080p_source(), None, cfg, owner, open_cb).unwrap();
        vd.ops = Box::new(MockDisplayOps {
            size_accepted: false,
            reset_called: reset_flag,
            prepared_count: prep_flag,
            displayed_count: disp_flag,
        });

        // Default change_source_projection returns Unsupported.
        assert!(matches!(
            vout_display_change_projection(&mut vd, VideoProjectionMode::Equirectangular),
            Err(VlcError::Unsupported(_))
        ));

        // Rejected resize triggers reset_pictures.
        vout_display_set_size(&mut vd, 800, 600).unwrap();
        assert!(*reset_called.lock().unwrap());
        assert_eq!(vd.fmt.width, 640);

        // Prepare + Display sequence and mouse/viewpoint events.
        let pic = VlcPicture::new(vd.fmt.clone(), VlcFrame::new(vec![0; 16]));
        let prepared = vout_display_prepare(&mut vd, pic, None, vlc_tick_from_ms(40)).unwrap();
        vout_display_display(&mut vd, &prepared);
        assert_eq!(*prepared_count.lock().unwrap(), 1);
        assert_eq!(*displayed_count.lock().unwrap(), 1);

        vout_display_send_event_mouse_pressed(&mut vd, 1);
        vout_display_send_mouse_moved_display_coordinates(&mut vd, 12, 34);
        vout_display_send_event_mouse_released(&mut vd, 1);
        assert_eq!(vd.cfg.window.mouse_events.len(), 3);

        let mut vp = VlcViewpoint::init();
        vp.yaw = 45.0;
        vout_display_send_event_viewpoint_moved(&mut vd, &vp);
        assert_eq!(moved_vps.lock().unwrap().len(), 1);
        assert_eq!(moved_vps.lock().unwrap()[0].yaw, 45.0);

        vout_display_delete(vd);
    }
}
