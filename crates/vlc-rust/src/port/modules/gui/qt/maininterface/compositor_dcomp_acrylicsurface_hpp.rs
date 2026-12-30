//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/qt/maininterface/compositor_dcomp_acrylicsurface.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_dcomp_acrylicsurface.hpp`
//! - Copyright (C) 2021 the VideoLAN team (Author: Prince Gupta)
//! - Upstream license: GPL-2.0-or-later (crate license: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Models the private Windows DWM thumbnail/multi-window visual APIs,
//! `WINDOWCOMPOSITIONATTRIB` definitions, and the
//! `CompositorDCompositionAcrylicSurface` state machine in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// DWM thumbnail property flag: freeze thumbnail updates.
pub const DWM_TNP_FREEZE: u32 = 0x0010_0000;
/// DWM thumbnail property flag: enable 3D composition.
pub const DWM_TNP_ENABLE3D: u32 = 0x0400_0000;
/// DWM thumbnail property flag: disable 3D composition.
pub const DWM_TNP_DISABLE3D: u32 = 0x0800_0000;
/// DWM thumbnail property flag: force cached visual image (CVI).
pub const DWM_TNP_FORCECVI: u32 = 0x4000_0000;
/// DWM thumbnail property flag: disable forced cached visual image (CVI).
pub const DWM_TNP_DISABLEFORCECVI: u32 = 0x8000_0000;

/// Windows build threshold separating pre-Cobalt/pre-Iron DWM visual update APIs
/// from Windows 10/11 20xxx+ multi-window visual update APIs.
pub const WIN_COBALT_IRON_MIN_BUILD: u32 = 20_000;

/// Default `dwFlags` value passed to `DwmpUpdateSharedMultiWindowVisual` on 20xxx+ builds.
pub const DWMP_MULTI_WINDOW_UPDATE_DEFAULT_FLAGS: u32 = 1;

/// Default acrylic saturation factor applied to `IDCompositionSaturationEffect`.
pub const ACRYLIC_DEFAULT_SATURATION: f32 = 2.0;

/// Default acrylic Gaussian blur standard deviation applied to `IDCompositionGaussianBlurEffect`.
pub const ACRYLIC_DEFAULT_BLUR_STD_DEV: f32 = 40.0;

/// Thumbnail representation type returned by `DwmpQueryThumbnailType` (`enum THUMBNAIL_TYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailType {
    #[default]
    Default = 0x0,
    Snapshot = 0x1,
    Iconic = 0x2,
    BitmapPending = 0x3,
    Bitmap = 0x4,
}

impl ThumbnailType {
    /// Converts a raw Win32 `THUMBNAIL_TYPE` value into `ThumbnailType`.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0x0 => Some(Self::Default),
            0x1 => Some(Self::Snapshot),
            0x2 => Some(Self::Iconic),
            0x3 => Some(Self::BitmapPending),
            0x4 => Some(Self::Bitmap),
            _ => None,
        }
    }

    /// Returns the raw Win32 integer discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for ThumbnailType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown THUMBNAIL_TYPE: 0x{value:x}")))
    }
}

impl From<ThumbnailType> for u32 {
    fn from(value: ThumbnailType) -> Self {
        value.as_raw()
    }
}

/// Undocumented Win32 window composition attribute (`enum WINDOWCOMPOSITIONATTRIB`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowCompositionAttrib {
    #[default]
    Undefined = 0x0,
    NcRenderingEnabled = 0x1,
    NcRenderingPolicy = 0x2,
    TransitionsForceDisabled = 0x3,
    AllowNcPaint = 0x4,
    CaptionButtonBounds = 0x5,
    NonClientRtlLayout = 0x6,
    ForceIconicRepresentation = 0x7,
    ExtendedFrameBounds = 0x8,
    HasIconicBitmap = 0x9,
    ThemeAttributes = 0xA,
    NcRenderingExiled = 0xB,
    NcAdornmentInfo = 0xC,
    ExcludedFromLivePreview = 0xD,
    VideoOverlayActive = 0xE,
    ForceActiveWindowAppearance = 0xF,
    DisallowPeek = 0x10,
    Cloak = 0x11,
    Cloaked = 0x12,
    AccentPolicy = 0x13,
    FreezeRepresentation = 0x14,
    EverUncloaked = 0x15,
    VisualOwner = 0x16,
    Holographic = 0x17,
    ExcludedFromDda = 0x18,
    PassiveUpdateMode = 0x19,
    Last = 0x1A,
}

impl WindowCompositionAttrib {
    /// Converts a raw Win32 `WINDOWCOMPOSITIONATTRIB` discriminant.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0x0 => Some(Self::Undefined),
            0x1 => Some(Self::NcRenderingEnabled),
            0x2 => Some(Self::NcRenderingPolicy),
            0x3 => Some(Self::TransitionsForceDisabled),
            0x4 => Some(Self::AllowNcPaint),
            0x5 => Some(Self::CaptionButtonBounds),
            0x6 => Some(Self::NonClientRtlLayout),
            0x7 => Some(Self::ForceIconicRepresentation),
            0x8 => Some(Self::ExtendedFrameBounds),
            0x9 => Some(Self::HasIconicBitmap),
            0xA => Some(Self::ThemeAttributes),
            0xB => Some(Self::NcRenderingExiled),
            0xC => Some(Self::NcAdornmentInfo),
            0xD => Some(Self::ExcludedFromLivePreview),
            0xE => Some(Self::VideoOverlayActive),
            0xF => Some(Self::ForceActiveWindowAppearance),
            0x10 => Some(Self::DisallowPeek),
            0x11 => Some(Self::Cloak),
            0x12 => Some(Self::Cloaked),
            0x13 => Some(Self::AccentPolicy),
            0x14 => Some(Self::FreezeRepresentation),
            0x15 => Some(Self::EverUncloaked),
            0x16 => Some(Self::VisualOwner),
            0x17 => Some(Self::Holographic),
            0x18 => Some(Self::ExcludedFromDda),
            0x19 => Some(Self::PassiveUpdateMode),
            0x1A => Some(Self::Last),
            _ => None,
        }
    }

    /// Returns the raw Win32 integer discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for WindowCompositionAttrib {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown WINDOWCOMPOSITIONATTRIB: 0x{value:x}"))
        })
    }
}

impl From<WindowCompositionAttrib> for u32 {
    fn from(value: WindowCompositionAttrib) -> Self {
        value.as_raw()
    }
}

/// Safe representation of `WINDOWCOMPOSITIONATTRIBDATA`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowCompositionAttribData {
    pub attrib: WindowCompositionAttrib,
    pub data: Vec<u8>,
}

impl WindowCompositionAttribData {
    /// Creates an attribute payload from raw bytes.
    pub fn new(attrib: WindowCompositionAttrib, data: Vec<u8>) -> Self {
        Self { attrib, data }
    }

    /// Creates a `BOOL`-sized (4-byte little-endian) attribute payload.
    pub fn from_bool(attrib: WindowCompositionAttrib, enabled: bool) -> Self {
        let raw: u32 = u32::from(enabled);
        Self {
            attrib,
            data: raw.to_le_bytes().to_vec(),
        }
    }

    /// Creates a `DWORD`-sized (4-byte little-endian) attribute payload.
    pub fn from_u32(attrib: WindowCompositionAttrib, value: u32) -> Self {
        Self {
            attrib,
            data: value.to_le_bytes().to_vec(),
        }
    }

    /// Returns `cbData` (byte length of the payload).
    pub fn cb_data(&self) -> u32 {
        u32::try_from(self.data.len()).unwrap_or(u32::MAX)
    }

    /// Interprets a 4-byte payload as a Win32 `BOOL`.
    pub fn as_bool(&self) -> Option<bool> {
        self.as_u32().map(|v| v != 0)
    }

    /// Interprets a 4-byte payload as a little-endian `u32`.
    pub fn as_u32(&self) -> Option<u32> {
        if self.data.len() != 4 {
            return None;
        }
        let bytes: [u8; 4] = self.data.as_slice().try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }
}

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque DWM thumbnail handle (`HTHUMBNAIL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HThumbnail(pub usize);

impl HThumbnail {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque DirectComposition visual handle (`IDCompositionVisual2`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VisualHandle(pub u64);

/// Opaque DirectComposition rectangle clip handle (`IDCompositionRectangleClip`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ClipHandle(pub u64);

/// Opaque DirectComposition translate transform handle (`IDCompositionTranslateTransform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TransformHandle(pub u64);

/// Opaque DirectComposition effect handle (`IDCompositionSaturationEffect` / `IDCompositionGaussianBlurEffect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EffectHandle(pub u64);

/// Win32 `RECT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Win32 `SIZE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WinSize {
    pub cx: i32,
    pub cy: i32,
}

impl WinSize {
    pub const fn new(cx: i32, cy: i32) -> Self {
        Self { cx, cy }
    }
}

/// Safe representation of `DWM_THUMBNAIL_PROPERTIES`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DwmThumbnailProperties {
    pub dw_flags: u32,
    pub rc_destination: WinRect,
    pub rc_source: WinRect,
    pub opacity: u8,
    pub visible: bool,
    pub source_client_area_only: bool,
}

/// Direct2D border mode for Gaussian blur effects.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D2d1BorderMode {
    #[default]
    Soft,
    Hard,
}

/// Selects between pre-Cobalt/pre-Iron and Windows 20xxx+ DWM multi-window APIs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DwmApiGeneration {
    PreIron,
    #[default]
    CobaltOrLater,
}

impl DwmApiGeneration {
    /// Determines generation from Windows major version and build number.
    pub const fn from_windows_version(major_version: u32, build_number: u32) -> Self {
        if major_version <= 10 && build_number < WIN_COBALT_IRON_MIN_BUILD {
            Self::PreIron
        } else {
            Self::CobaltOrLater
        }
    }
}

/// Tracks which private DWM / User32 functions have been dynamically resolved
/// (`lDwmp*` and `lSetWindowCompositionAttribute` / `lGetWindowCompositionAttribute`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DwmLoadedFunctions {
    pub dwmp_create_shared_thumbnail_visual: bool,
    pub dwmp_create_shared_multi_window_visual: bool,
    pub dwmp_update_shared_virtual_desktop_visual: bool,
    pub dwmp_update_shared_multi_window_visual: bool,
    pub set_window_composition_attribute: bool,
    pub get_window_composition_attribute: bool,
}

impl DwmLoadedFunctions {
    /// Returns `true` when all required creation, attribute, and at least one
    /// generation-specific update function are resolved.
    pub const fn is_complete(&self) -> bool {
        self.dwmp_create_shared_thumbnail_visual
            && self.dwmp_create_shared_multi_window_visual
            && (self.dwmp_update_shared_virtual_desktop_visual
                || self.dwmp_update_shared_multi_window_visual)
            && self.set_window_composition_attribute
            && self.get_window_composition_attribute
    }
}

/// Native Win32 event routed through `QAbstractNativeEventFilter::nativeEventFilter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NativeWindowMessage {
    WindowPosChanged,
    SettingChange(String),
    SysColorChange,
    Other(u32),
}

/// Platform-neutral representation of a native `MSG` passed to `nativeEventFilter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeWindowEvent {
    pub hwnd: Option<Hwnd>,
    pub message: NativeWindowMessage,
}

/// Frame decoration offsets computed for client-side vs server-side decorations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct FrameInsets {
    pub frame_x: i32,
    pub frame_y: i32,
}

/// Computed clip rectangle and translation offset for `sync()`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AcrylicSyncLayout {
    pub clip_left: f32,
    pub clip_right: f32,
    pub clip_top: f32,
    pub clip_bottom: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// Platform & DirectComposition backend abstraction used by `CompositorDCompositionAcrylicSurface`.
pub trait AcrylicSurfaceBackend {
    /// Queries Windows build generation (`PreIron` vs `CobaltOrLater`).
    fn dwm_api_generation(&self) -> DwmApiGeneration;

    /// Resolves private `dwmapi.dll` and `user32.dll` entry points.
    fn load_dwm_functions(&mut self, generation: DwmApiGeneration) -> VlcResult<DwmLoadedFunctions>;

    /// Queries whether system transparency is enabled (Personalize + not High Contrast).
    fn is_system_transparency_enabled(&self) -> bool;

    /// Queries `MainCtx::acrylicActive()`.
    fn main_ctx_acrylic_active(&self) -> bool;

    /// Updates `MainCtx::setHasAcrylicSurface(enabled)`.
    fn set_main_ctx_has_acrylic_surface(&mut self, enabled: bool);

    /// Queries `MainCtx::useClientSideDecoration()`.
    fn use_client_side_decoration(&self) -> bool;

    /// Returns whether the main window is attached to a screen and visible.
    fn has_active_window_screen(&self) -> bool;

    /// Returns whether the main window is currently maximized.
    fn is_window_maximized(&self) -> bool;

    /// Returns the main interface `HWND` if available.
    fn main_window_hwnd(&self) -> Option<Hwnd>;

    /// Returns the shell desktop `HWND` (`GetShellWindow`).
    fn shell_window_hwnd(&self) -> Option<Hwnd>;

    /// Returns all screen geometries `(left, top)` for virtual-desktop origin normalization.
    fn screen_top_lefts(&self) -> Vec<(i32, i32)>;

    /// Returns virtual screen size `(SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN)`.
    fn virtual_screen_size(&self) -> WinSize;

    /// Returns `GetWindowRect(hwnd)`.
    fn window_rect(&self, hwnd: Hwnd) -> Option<WinRect>;

    /// Returns decoration frame insets `(frame_x, frame_y)` for current window mode.
    fn frame_insets(&self, use_csd: bool, maximized: bool) -> FrameInsets;

    /// Creates a DirectComposition visual (`IDCompositionDevice3::CreateVisual`).
    fn create_visual(&mut self) -> VlcResult<VisualHandle>;

    /// Creates a rectangle clip (`IDCompositionDevice3::CreateRectangleClip`).
    fn create_rectangle_clip(&mut self) -> VlcResult<ClipHandle>;

    /// Creates a translate transform (`IDCompositionDevice3::CreateTranslateTransform`).
    fn create_translate_transform(&mut self) -> VlcResult<TransformHandle>;

    /// Creates a saturation effect (`IDCompositionDevice3::CreateSaturationEffect`).
    fn create_saturation_effect(&mut self) -> VlcResult<EffectHandle>;

    /// Creates a Gaussian blur effect (`IDCompositionDevice3::CreateGaussianBlurEffect`).
    fn create_gaussian_blur_effect(&mut self) -> VlcResult<EffectHandle>;

    /// Configures saturation effect amount.
    fn set_saturation(&mut self, effect: EffectHandle, saturation: f32) -> VlcResult<()>;

    /// Configures Gaussian blur border mode, standard deviation, and input effect.
    fn configure_gaussian_blur(
        &mut self,
        blur: EffectHandle,
        border_mode: D2d1BorderMode,
        std_dev: f32,
        input: EffectHandle,
    ) -> VlcResult<()>;

    /// Attaches an effect to a visual (`IDCompositionVisual2::SetEffect`).
    fn visual_set_effect(&mut self, visual: VisualHandle, effect: EffectHandle) -> VlcResult<()>;

    /// Adds a child visual (`IDCompositionVisual2::AddVisual`).
    fn visual_add_child(
        &mut self,
        parent: VisualHandle,
        child: VisualHandle,
        insert_above: bool,
        reference: Option<VisualHandle>,
    ) -> VlcResult<()>;

    /// Sets rectangle clip bounds and binds the clip to a visual.
    fn set_visual_clip(
        &mut self,
        visual: VisualHandle,
        clip: ClipHandle,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    ) -> VlcResult<()>;

    /// Sets translate transform offsets and binds the transform to a visual.
    fn set_visual_transform(
        &mut self,
        visual: VisualHandle,
        transform: TransformHandle,
        offset_x: f32,
        offset_y: f32,
    ) -> VlcResult<()>;

    /// Calls `DwmpCreateSharedThumbnailVisual`.
    fn dwmp_create_shared_thumbnail_visual(
        &mut self,
        hwnd_destination: Hwnd,
        hwnd_source: Hwnd,
        thumbnail_flags: u32,
        properties: &DwmThumbnailProperties,
    ) -> VlcResult<(VisualHandle, HThumbnail)>;

    /// Creates and cloaks the hidden dummy host window for multi-window visual capture.
    fn create_hidden_dummy_window(&mut self) -> VlcResult<Hwnd>;

    /// Destroys the hidden dummy window during teardown.
    fn destroy_window(&mut self, hwnd: Hwnd);

    /// Calls `SetWindowCompositionAttribute`.
    fn set_window_composition_attribute(
        &mut self,
        hwnd: Hwnd,
        data: &WindowCompositionAttribData,
    ) -> VlcResult<bool>;

    /// Calls `DwmpCreateSharedMultiWindowVisual`.
    fn dwmp_create_shared_multi_window_visual(
        &mut self,
        hwnd_destination: Hwnd,
    ) -> VlcResult<(VisualHandle, HThumbnail)>;

    /// Calls pre-Iron `DwmpUpdateSharedVirtualDesktopVisual`.
    fn dwmp_update_shared_virtual_desktop_visual(
        &mut self,
        thumbnail: HThumbnail,
        include: &[Hwnd],
        exclude: &[Hwnd],
        source_rect: &mut WinRect,
        destination_size: &mut WinSize,
    ) -> VlcResult<()>;

    /// Calls 20xxx+ `DwmpUpdateSharedMultiWindowVisual`.
    fn dwmp_update_shared_multi_window_visual(
        &mut self,
        thumbnail: HThumbnail,
        include: &[Hwnd],
        exclude: &[Hwnd],
        source_rect: &mut WinRect,
        destination_size: &mut WinSize,
        dw_flags: u32,
    ) -> VlcResult<()>;

    /// Commits DirectComposition changes and flushes DWM (`Commit` + `DwmFlush`).
    fn commit_and_flush(&mut self) -> VlcResult<()>;

    /// Attaches `m_rootVisual` to `CompositorDirectComposition`.
    fn compositor_add_visual(&mut self, root_visual: VisualHandle);

    /// Detaches `m_rootVisual` from `CompositorDirectComposition`.
    fn compositor_remove_visual(&mut self, root_visual: VisualHandle);
}

/// Adds an acrylic backdrop surface to `CompositorDirectComposition` when the
/// main window becomes active (`vlc::CompositorDCompositionAcrylicSurface`).
///
/// This acrylic surface is bound to the screen configuration active at
/// initialization time.
pub struct CompositorDCompositionAcrylicSurface<B: AcrylicSurfaceBackend> {
    backend: B,
    loaded_functions: DwmLoadedFunctions,

    back_host_thumbnail: Option<HThumbnail>,
    dummy_window: Option<Hwnd>,

    root_visual: Option<VisualHandle>,
    back_host_visual: Option<VisualHandle>,
    desktop_visual: Option<VisualHandle>,
    root_clip: Option<ClipHandle>,
    translate_transform: Option<TransformHandle>,
    saturation_effect: Option<EffectHandle>,
    gaussian_blur: Option<EffectHandle>,

    reset_pending: bool,
    active: bool,
    transparency_enabled: bool,
    left_most_screen_x: i32,
    top_most_screen_y: i32,
}

impl<B: AcrylicSurfaceBackend> fmt::Debug for CompositorDCompositionAcrylicSurface<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompositorDCompositionAcrylicSurface")
            .field("loaded_functions", &self.loaded_functions)
            .field("back_host_thumbnail", &self.back_host_thumbnail)
            .field("dummy_window", &self.dummy_window)
            .field("root_visual", &self.root_visual)
            .field("back_host_visual", &self.back_host_visual)
            .field("desktop_visual", &self.desktop_visual)
            .field("reset_pending", &self.reset_pending)
            .field("active", &self.active)
            .field("transparency_enabled", &self.transparency_enabled)
            .field("left_most_screen_x", &self.left_most_screen_x)
            .field("top_most_screen_y", &self.top_most_screen_y)
            .finish()
    }
}

impl<B: AcrylicSurfaceBackend> CompositorDCompositionAcrylicSurface<B> {
    /// Constructs and initializes a `CompositorDCompositionAcrylicSurface`.
    pub fn new(backend: B) -> VlcResult<Self> {
        let mut surface = Self {
            backend,
            loaded_functions: DwmLoadedFunctions::default(),
            back_host_thumbnail: None,
            dummy_window: None,
            root_visual: None,
            back_host_visual: None,
            desktop_visual: None,
            root_clip: None,
            translate_transform: None,
            saturation_effect: None,
            gaussian_blur: None,
            reset_pending: false,
            active: false,
            transparency_enabled: false,
            left_most_screen_x: 0,
            top_most_screen_y: 0,
        };

        surface.init()?;
        let should_activate =
            surface.transparency_enabled && surface.backend.main_ctx_acrylic_active();
        surface.set_active(should_activate);
        Ok(surface)
    }

    /// Returns whether the acrylic visual is currently attached and active.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns whether system transparency is currently enabled.
    pub const fn is_transparency_enabled(&self) -> bool {
        self.transparency_enabled
    }

    /// Returns whether a reset is pending.
    pub const fn is_reset_pending(&self) -> bool {
        self.reset_pending
    }

    /// Sets the reset-pending flag.
    pub fn set_reset_pending(&mut self, pending: bool) {
        self.reset_pending = pending;
    }

    /// Returns the resolved DWM / User32 function table state.
    pub const fn loaded_functions(&self) -> DwmLoadedFunctions {
        self.loaded_functions
    }

    /// Returns the leftmost virtual screen X coordinate recorded at init.
    pub const fn left_most_screen_x(&self) -> i32 {
        self.left_most_screen_x
    }

    /// Returns the topmost virtual screen Y coordinate recorded at init.
    pub const fn top_most_screen_y(&self) -> i32 {
        self.top_most_screen_y
    }

    /// Returns the main window `HWND` (`CompositorDCompositionAcrylicSurface::hwnd`).
    pub fn hwnd(&self) -> Option<Hwnd> {
        self.backend.main_window_hwnd().filter(|h| !h.is_null())
    }

    /// Filters native Win32 events for the main window (`nativeEventFilter`).
    ///
    /// Always returns `false` so Qt continues normal message processing after
    /// synchronizing acrylic visuals or updating transparency state.
    pub fn native_event_filter(&mut self, event: &NativeWindowEvent) -> bool {
        let Some(main_hwnd) = self.hwnd() else {
            return false;
        };
        if event.hwnd != Some(main_hwnd) {
            return false;
        }

        match &event.message {
            NativeWindowMessage::WindowPosChanged => {
                if self.active {
                    self.sync();
                    self.commit_changes();
                }
            }
            NativeWindowMessage::SettingChange(param) => {
                if param == "ImmersiveColorSet" {
                    self.update_transparency_state();
                }
            }
            NativeWindowMessage::SysColorChange => {
                self.update_transparency_state();
            }
            NativeWindowMessage::Other(_) => {}
        }

        false
    }

    /// Handles `MainCtx::acrylicActiveChanged` signal notifications.
    pub fn on_acrylic_active_changed(&mut self) {
        let should_activate =
            self.transparency_enabled && self.backend.main_ctx_acrylic_active();
        self.set_active(should_activate);
    }

    /// Handles `QWindow::windowStateChanged` notifications.
    pub fn on_window_state_changed(&mut self) {
        self.sync();
        self.commit_changes();
    }

    /// Updates transparency state and toggles active state when changed.
    pub fn update_transparency_state(&mut self) {
        let transparency_enabled = self.backend.is_system_transparency_enabled();
        if self.transparency_enabled == transparency_enabled {
            return;
        }

        self.transparency_enabled = transparency_enabled;
        self.backend
            .set_main_ctx_has_acrylic_surface(self.transparency_enabled);
        let should_activate =
            self.transparency_enabled && self.backend.main_ctx_acrylic_active();
        self.set_active(should_activate);
    }

    /// Activates or deactivates the acrylic surface (`setActive`).
    pub fn set_active(&mut self, new_active: bool) {
        if new_active == self.active {
            return;
        }

        self.active = new_active;
        let Some(root_visual) = self.root_visual else {
            return;
        };

        if self.active {
            self.backend.compositor_add_visual(root_visual);
            self.update_visual();
            self.sync();
            self.commit_changes();
        } else {
            self.backend.compositor_remove_visual(root_visual);
        }
    }

    /// Recomputes clip rectangle and translation transform for the current window rect.
    pub fn sync(&mut self) -> Option<AcrylicSyncLayout> {
        let main_hwnd = self.hwnd()?;
        let rect = self.backend.window_rect(main_hwnd)?;
        let root_visual = self.root_visual?;
        let root_clip = self.root_clip?;
        let translate_transform = self.translate_transform?;

        let dx = self.left_most_screen_x.saturating_abs();
        let dy = self.top_most_screen_y.saturating_abs();

        let clip_left = rect.left as f32 + dx as f32;
        let clip_right = rect.right as f32 + dx as f32;
        let clip_top = rect.top as f32 + dy as f32;
        let clip_bottom = rect.bottom as f32 + dy as f32;

        let _ = self.backend.set_visual_clip(
            root_visual,
            root_clip,
            clip_left,
            clip_top,
            clip_right,
            clip_bottom,
        );

        let use_csd = self.backend.use_client_side_decoration();
        let maximized = self.backend.is_window_maximized();
        let insets = self.backend.frame_insets(use_csd, maximized);

        let offset_x = -((rect.left + insets.frame_x + dx) as f32);
        let offset_y = -((rect.top + insets.frame_y + dy) as f32);

        let _ = self.backend.set_visual_transform(
            root_visual,
            translate_transform,
            offset_x,
            offset_y,
        );

        Some(AcrylicSyncLayout {
            clip_left,
            clip_right,
            clip_top,
            clip_bottom,
            offset_x,
            offset_y,
        })
    }

    /// Updates the shared multi-window visual excluding the main and dummy windows.
    pub fn update_visual(&mut self) {
        if !self.backend.has_active_window_screen() {
            return;
        }
        let Some(main_hwnd) = self.hwnd() else {
            return;
        };
        let Some(dummy_hwnd) = self.dummy_window else {
            return;
        };
        let Some(thumbnail) = self.back_host_thumbnail else {
            return;
        };

        let mut source_rect = self
            .backend
            .shell_window_hwnd()
            .and_then(|shell| self.backend.window_rect(shell))
            .unwrap_or_default();
        let mut destination_size = self.backend.virtual_screen_size();
        let exclusion_list = [main_hwnd, dummy_hwnd];

        if self.loaded_functions.dwmp_update_shared_virtual_desktop_visual {
            let _ = self.backend.dwmp_update_shared_virtual_desktop_visual(
                thumbnail,
                &[],
                &exclusion_list,
                &mut source_rect,
                &mut destination_size,
            );
        } else if self.loaded_functions.dwmp_update_shared_multi_window_visual {
            let _ = self.backend.dwmp_update_shared_multi_window_visual(
                thumbnail,
                &[],
                &exclusion_list,
                &mut source_rect,
                &mut destination_size,
                DWMP_MULTI_WINDOW_UPDATE_DEFAULT_FLAGS,
            );
        }
    }

    /// Commits pending DirectComposition updates and flushes DWM.
    pub fn commit_changes(&mut self) {
        let _ = self.backend.commit_and_flush();
    }

    /// Provides read-only access to the underlying backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Provides mutable access to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    fn init(&mut self) -> VlcResult<()> {
        self.load_functions()?;
        self.initialize_effects()?;
        self.create_desktop_visual()?;
        self.create_back_host_visual()?;

        self.left_most_screen_x = 0;
        self.top_most_screen_y = 0;
        for (left, top) in self.backend.screen_top_lefts() {
            self.left_most_screen_x = self.left_most_screen_x.min(left);
            self.top_most_screen_y = self.top_most_screen_y.min(top);
        }

        self.transparency_enabled = self.backend.is_system_transparency_enabled();
        self.backend
            .set_main_ctx_has_acrylic_surface(self.transparency_enabled);
        Ok(())
    }

    fn load_functions(&mut self) -> VlcResult<()> {
        let generation = self.backend.dwm_api_generation();
        let funcs = self.backend.load_dwm_functions(generation)?;
        if !funcs.is_complete() {
            return Err(VlcError::Unsupported(
                "incomplete DWM/User32 acrylic function table".to_string(),
            ));
        }
        self.loaded_functions = funcs;
        Ok(())
    }

    fn initialize_effects(&mut self) -> VlcResult<()> {
        let root_visual = self.backend.create_visual()?;
        let root_clip = self.backend.create_rectangle_clip()?;
        let translate_transform = self.backend.create_translate_transform()?;
        let saturation_effect = self.backend.create_saturation_effect()?;
        let gaussian_blur = self.backend.create_gaussian_blur_effect()?;

        self.backend
            .set_saturation(saturation_effect, ACRYLIC_DEFAULT_SATURATION)?;
        self.backend.configure_gaussian_blur(
            gaussian_blur,
            D2d1BorderMode::Hard,
            ACRYLIC_DEFAULT_BLUR_STD_DEV,
            saturation_effect,
        )?;
        self.backend.visual_set_effect(root_visual, gaussian_blur)?;

        self.root_visual = Some(root_visual);
        self.root_clip = Some(root_clip);
        self.translate_transform = Some(translate_transform);
        self.saturation_effect = Some(saturation_effect);
        self.gaussian_blur = Some(gaussian_blur);
        Ok(())
    }

    fn create_desktop_visual(&mut self) -> VlcResult<()> {
        if self.desktop_visual.is_some() {
            return Err(VlcError::InvalidArg(
                "desktop visual already created".to_string(),
            ));
        }
        let main_hwnd = self
            .hwnd()
            .ok_or_else(|| VlcError::NoObj)?;
        let desktop_hwnd = self
            .backend
            .shell_window_hwnd()
            .filter(|h| !h.is_null())
            .ok_or_else(|| VlcError::NotFound("desktop shell window".to_string()))?;
        let root_visual = self.root_visual.ok_or(VlcError::NoObj)?;

        let screen_size = self.backend.virtual_screen_size();
        let props = DwmThumbnailProperties {
            dw_flags: DWM_TNP_ENABLE3D,
            rc_destination: WinRect::new(0, 0, screen_size.cx, screen_size.cy),
            rc_source: WinRect::new(0, 0, screen_size.cx, screen_size.cy),
            opacity: 255,
            visible: true,
            source_client_area_only: false,
        };

        let (desktop_visual, _thumbnail) = self.backend.dwmp_create_shared_thumbnail_visual(
            main_hwnd,
            desktop_hwnd,
            2,
            &props,
        )?;
        self.backend
            .visual_add_child(root_visual, desktop_visual, false, None)?;
        self.desktop_visual = Some(desktop_visual);
        Ok(())
    }

    fn create_back_host_visual(&mut self) -> VlcResult<()> {
        if self.dummy_window.is_some() || self.back_host_visual.is_some() {
            return Err(VlcError::InvalidArg(
                "back host visual already created".to_string(),
            ));
        }
        let root_visual = self.root_visual.ok_or(VlcError::NoObj)?;
        let desktop_visual = self.desktop_visual.ok_or(VlcError::NoObj)?;

        let dummy_hwnd = self.backend.create_hidden_dummy_window()?;
        self.dummy_window = Some(dummy_hwnd);

        let excl = WindowCompositionAttribData::from_bool(
            WindowCompositionAttrib::ExcludedFromLivePreview,
            true,
        );
        let _ = self
            .backend
            .set_window_composition_attribute(dummy_hwnd, &excl)?;

        let (back_host_visual, thumbnail) = self
            .backend
            .dwmp_create_shared_multi_window_visual(dummy_hwnd)?;
        self.back_host_visual = Some(back_host_visual);
        self.back_host_thumbnail = Some(thumbnail);

        self.update_visual();
        self.backend
            .visual_add_child(root_visual, back_host_visual, true, Some(desktop_visual))?;
        Ok(())
    }
}

impl<B: AcrylicSurfaceBackend> Drop for CompositorDCompositionAcrylicSurface<B> {
    fn drop(&mut self) {
        self.backend.set_main_ctx_has_acrylic_surface(false);
        if let Some(dummy) = self.dummy_window.take() {
            self.backend.destroy_window(dummy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        generation: DwmApiGeneration,
        transparency: bool,
        acrylic_active: bool,
        has_acrylic_surface: bool,
        use_csd: bool,
        maximized: bool,
        main_hwnd: Hwnd,
        shell_hwnd: Hwnd,
        main_rect: WinRect,
        shell_rect: WinRect,
        screens: Vec<(i32, i32)>,
        virtual_size: WinSize,
        next_id: u64,
        attached_visuals: Vec<VisualHandle>,
        update_calls_pre_iron: usize,
        update_calls_20xxx: usize,
        last_update_flags: Option<u32>,
        last_exclusion_list: Vec<Hwnd>,
        commit_count: usize,
        destroyed_windows: Vec<Hwnd>,
        last_wca: Option<WindowCompositionAttribData>,
    }

    impl MockBackend {
        fn new_default() -> Self {
            Self {
                generation: DwmApiGeneration::CobaltOrLater,
                transparency: true,
                acrylic_active: true,
                has_acrylic_surface: false,
                use_csd: true,
                maximized: false,
                main_hwnd: Hwnd(0x1001),
                shell_hwnd: Hwnd(0x2002),
                main_rect: WinRect::new(100, 50, 900, 650),
                shell_rect: WinRect::new(-1920, 0, 1920, 1080),
                screens: vec![(-1920, 0), (0, 0)],
                virtual_size: WinSize::new(3840, 1080),
                next_id: 1,
                ..Self::default()
            }
        }

        fn alloc_id(&mut self) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    impl AcrylicSurfaceBackend for MockBackend {
        fn dwm_api_generation(&self) -> DwmApiGeneration {
            self.generation
        }

        fn load_dwm_functions(
            &mut self,
            generation: DwmApiGeneration,
        ) -> VlcResult<DwmLoadedFunctions> {
            Ok(DwmLoadedFunctions {
                dwmp_create_shared_thumbnail_visual: true,
                dwmp_create_shared_multi_window_visual: true,
                dwmp_update_shared_virtual_desktop_visual: generation == DwmApiGeneration::PreIron,
                dwmp_update_shared_multi_window_visual: generation
                    == DwmApiGeneration::CobaltOrLater,
                set_window_composition_attribute: true,
                get_window_composition_attribute: true,
            })
        }

        fn is_system_transparency_enabled(&self) -> bool {
            self.transparency
        }

        fn main_ctx_acrylic_active(&self) -> bool {
            self.acrylic_active
        }

        fn set_main_ctx_has_acrylic_surface(&mut self, enabled: bool) {
            self.has_acrylic_surface = enabled;
        }

        fn use_client_side_decoration(&self) -> bool {
            self.use_csd
        }

        fn has_active_window_screen(&self) -> bool {
            true
        }

        fn is_window_maximized(&self) -> bool {
            self.maximized
        }

        fn main_window_hwnd(&self) -> Option<Hwnd> {
            Some(self.main_hwnd)
        }

        fn shell_window_hwnd(&self) -> Option<Hwnd> {
            Some(self.shell_hwnd)
        }

        fn screen_top_lefts(&self) -> Vec<(i32, i32)> {
            self.screens.clone()
        }

        fn virtual_screen_size(&self) -> WinSize {
            self.virtual_size
        }

        fn window_rect(&self, hwnd: Hwnd) -> Option<WinRect> {
            if hwnd == self.main_hwnd {
                Some(self.main_rect)
            } else if hwnd == self.shell_hwnd {
                Some(self.shell_rect)
            } else {
                None
            }
        }

        fn frame_insets(&self, use_csd: bool, maximized: bool) -> FrameInsets {
            if !use_csd {
                FrameInsets {
                    frame_x: 8,
                    frame_y: 31,
                }
            } else if maximized {
                FrameInsets {
                    frame_x: 8,
                    frame_y: 8,
                }
            } else {
                FrameInsets::default()
            }
        }

        fn create_visual(&mut self) -> VlcResult<VisualHandle> {
            Ok(VisualHandle(self.alloc_id()))
        }

        fn create_rectangle_clip(&mut self) -> VlcResult<ClipHandle> {
            Ok(ClipHandle(self.alloc_id()))
        }

        fn create_translate_transform(&mut self) -> VlcResult<TransformHandle> {
            Ok(TransformHandle(self.alloc_id()))
        }

        fn create_saturation_effect(&mut self) -> VlcResult<EffectHandle> {
            Ok(EffectHandle(self.alloc_id()))
        }

        fn create_gaussian_blur_effect(&mut self) -> VlcResult<EffectHandle> {
            Ok(EffectHandle(self.alloc_id()))
        }

        fn set_saturation(&mut self, _effect: EffectHandle, _saturation: f32) -> VlcResult<()> {
            Ok(())
        }

        fn configure_gaussian_blur(
            &mut self,
            _blur: EffectHandle,
            _border_mode: D2d1BorderMode,
            _std_dev: f32,
            _input: EffectHandle,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn visual_set_effect(&mut self, _visual: VisualHandle, _effect: EffectHandle) -> VlcResult<()> {
            Ok(())
        }

        fn visual_add_child(
            &mut self,
            _parent: VisualHandle,
            _child: VisualHandle,
            _insert_above: bool,
            _reference: Option<VisualHandle>,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn set_visual_clip(
            &mut self,
            _visual: VisualHandle,
            _clip: ClipHandle,
            _left: f32,
            _top: f32,
            _right: f32,
            _bottom: f32,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn set_visual_transform(
            &mut self,
            _visual: VisualHandle,
            _transform: TransformHandle,
            _offset_x: f32,
            _offset_y: f32,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn dwmp_create_shared_thumbnail_visual(
            &mut self,
            _hwnd_destination: Hwnd,
            _hwnd_source: Hwnd,
            _thumbnail_flags: u32,
            _properties: &DwmThumbnailProperties,
        ) -> VlcResult<(VisualHandle, HThumbnail)> {
            let v = VisualHandle(self.alloc_id());
            let t = HThumbnail(self.alloc_id() as usize);
            Ok((v, t))
        }

        fn create_hidden_dummy_window(&mut self) -> VlcResult<Hwnd> {
            Ok(Hwnd(0x3003))
        }

        fn destroy_window(&mut self, hwnd: Hwnd) {
            self.destroyed_windows.push(hwnd);
        }

        fn set_window_composition_attribute(
            &mut self,
            _hwnd: Hwnd,
            data: &WindowCompositionAttribData,
        ) -> VlcResult<bool> {
            self.last_wca = Some(data.clone());
            Ok(true)
        }

        fn dwmp_create_shared_multi_window_visual(
            &mut self,
            _hwnd_destination: Hwnd,
        ) -> VlcResult<(VisualHandle, HThumbnail)> {
            let v = VisualHandle(self.alloc_id());
            let t = HThumbnail(self.alloc_id() as usize);
            Ok((v, t))
        }

        fn dwmp_update_shared_virtual_desktop_visual(
            &mut self,
            _thumbnail: HThumbnail,
            _include: &[Hwnd],
            exclude: &[Hwnd],
            _source_rect: &mut WinRect,
            _destination_size: &mut WinSize,
        ) -> VlcResult<()> {
            self.update_calls_pre_iron += 1;
            self.last_exclusion_list = exclude.to_vec();
            Ok(())
        }

        fn dwmp_update_shared_multi_window_visual(
            &mut self,
            _thumbnail: HThumbnail,
            _include: &[Hwnd],
            exclude: &[Hwnd],
            _source_rect: &mut WinRect,
            _destination_size: &mut WinSize,
            dw_flags: u32,
        ) -> VlcResult<()> {
            self.update_calls_20xxx += 1;
            self.last_update_flags = Some(dw_flags);
            self.last_exclusion_list = exclude.to_vec();
            Ok(())
        }

        fn commit_and_flush(&mut self) -> VlcResult<()> {
            self.commit_count += 1;
            Ok(())
        }

        fn compositor_add_visual(&mut self, root_visual: VisualHandle) {
            self.attached_visuals.push(root_visual);
        }

        fn compositor_remove_visual(&mut self, root_visual: VisualHandle) {
            self.attached_visuals.retain(|&v| v != root_visual);
        }
    }

    #[test]
    fn constants_and_enum_discriminants_match_upstream() {
        assert_eq!(DWM_TNP_FREEZE, 0x0010_0000);
        assert_eq!(DWM_TNP_ENABLE3D, 0x0400_0000);
        assert_eq!(DWM_TNP_DISABLE3D, 0x0800_0000);
        assert_eq!(DWM_TNP_FORCECVI, 0x4000_0000);
        assert_eq!(DWM_TNP_DISABLEFORCECVI, 0x8000_0000);

        assert_eq!(ThumbnailType::from_raw(0x0), Some(ThumbnailType::Default));
        assert_eq!(ThumbnailType::from_raw(0x4), Some(ThumbnailType::Bitmap));
        assert_eq!(ThumbnailType::from_raw(0x5), None);

        assert_eq!(
            WindowCompositionAttrib::from_raw(0xD),
            Some(WindowCompositionAttrib::ExcludedFromLivePreview)
        );
        assert_eq!(
            WindowCompositionAttrib::from_raw(0x1A),
            Some(WindowCompositionAttrib::Last)
        );
        assert_eq!(WindowCompositionAttrib::from_raw(0x1B), None);

        let wca = WindowCompositionAttribData::from_bool(
            WindowCompositionAttrib::ExcludedFromLivePreview,
            true,
        );
        assert_eq!(wca.cb_data(), 4);
        assert_eq!(wca.as_bool(), Some(true));
        assert_eq!(wca.as_u32(), Some(1));
    }

    #[test]
    fn init_and_sync_normalize_negative_screen_origins() {
        let mut backend = MockBackend::new_default();
        backend.screens = vec![(-1920, -120), (0, 0)];
        let mut surface = CompositorDCompositionAcrylicSurface::new(backend).expect("init succeeds");

        assert!(surface.is_active());
        assert!(surface.is_transparency_enabled());
        assert_eq!(surface.left_most_screen_x(), -1920);
        assert_eq!(surface.top_most_screen_y(), -120);
        assert_eq!(surface.backend().attached_visuals.len(), 1);
        // `update_visual()` runs once during `create_back_host_visual()` and once in `set_active(true)`.
        assert_eq!(surface.backend().update_calls_20xxx, 2);
        assert_eq!(
            surface.backend().last_update_flags,
            Some(DWMP_MULTI_WINDOW_UPDATE_DEFAULT_FLAGS)
        );
        assert_eq!(
            surface.backend().last_exclusion_list,
            vec![Hwnd(0x1001), Hwnd(0x3003)]
        );

        let layout = surface.sync().expect("sync returns computed layout");
        assert_eq!(layout.clip_left, 2020.0);
        assert_eq!(layout.clip_right, 2820.0);
        assert_eq!(layout.clip_top, 170.0);
        assert_eq!(layout.clip_bottom, 770.0);
        assert_eq!(layout.offset_x, -2020.0);
        assert_eq!(layout.offset_y, -170.0);
    }

    #[test]
    fn native_event_filter_handles_pos_and_transparency_changes() {
        let mut backend = MockBackend::new_default();
        backend.generation = DwmApiGeneration::PreIron;
        let mut surface = CompositorDCompositionAcrylicSurface::new(backend).expect("init succeeds");
        // `update_visual()` runs once during `create_back_host_visual()` and once in `set_active(true)`.
        assert_eq!(surface.backend().update_calls_pre_iron, 2);

        let commits_before = surface.backend().commit_count;
        // Message for another HWND is ignored.
        let ignored = surface.native_event_filter(&NativeWindowEvent {
            hwnd: Some(Hwnd(0x9999)),
            message: NativeWindowMessage::WindowPosChanged,
        });
        assert!(!ignored);
        assert_eq!(surface.backend().commit_count, commits_before);

        // WM_WINDOWPOSCHANGED for main HWND triggers sync + commit when active.
        surface.native_event_filter(&NativeWindowEvent {
            hwnd: Some(Hwnd(0x1001)),
            message: NativeWindowMessage::WindowPosChanged,
        });
        assert_eq!(surface.backend().commit_count, commits_before + 1);

        // WM_SETTINGCHANGE("ImmersiveColorSet") updates transparency state and detaches when disabled.
        surface.backend_mut().transparency = false;
        surface.native_event_filter(&NativeWindowEvent {
            hwnd: Some(Hwnd(0x1001)),
            message: NativeWindowMessage::SettingChange("ImmersiveColorSet".to_string()),
        });
        assert!(!surface.is_transparency_enabled());
        assert!(!surface.is_active());
        assert!(!surface.backend().has_acrylic_surface);
        assert!(surface.backend().attached_visuals.is_empty());
    }
}
