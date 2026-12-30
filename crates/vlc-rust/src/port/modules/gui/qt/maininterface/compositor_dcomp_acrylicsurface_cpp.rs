//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_dcomp_acrylicsurface.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_dcomp_acrylicsurface.cpp`
//! - Copyright (C) 2021 the VideoLAN team (Author: Prince Gupta)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Models the Windows DirectComposition acrylic backdrop surface lifecycle:
//! dynamic `dwmapi.dll` / `user32.dll` symbol resolution, OS version gating
//! (`is_win_pre_iron`), high-contrast & personalization transparency checks,
//! DirectComposition effect graph setup (saturation + hard-border Gaussian blur),
//! desktop & multi-window back-host visuals, window-position / CSD frame sync,
//! and Win32 native event filtering.

use std::collections::HashSet;

use crate::prelude::*;

/// Minimum Windows target version (`_WIN32_WINNT_WINBLUE`, Windows 8.1) required
/// for `IDCompositionDevice3` / `IDCompositionVisual2`.
pub const WIN32_WINNT_WINBLUE: u16 = 0x0603;

/// Registry path queried for Windows transparency personalization.
pub const TRANSPARENCY_SETTING_PATH: &str =
    r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Registry key queried under [`TRANSPARENCY_SETTING_PATH`].
pub const TRANSPARENCY_SETTING_KEY: &str = "EnableTransparency";

/// Windows build number threshold separating pre-Iron (`< 20000`) from Iron/Cobalt (`20xxx+`).
pub const WIN_IRON_BUILD_THRESHOLD: u32 = 20_000;

/// High-contrast active flag (`HCF_HIGHCONTRASTON`).
pub const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

/// Default DirectComposition saturation factor applied to the backdrop.
pub const DEFAULT_ACRYLIC_SATURATION: f32 = 2.0;

/// Default DirectComposition Gaussian blur standard deviation applied to the backdrop.
pub const DEFAULT_ACRYLIC_BLUR_STD_DEV: f32 = 40.0;

/// Undocumented `dwmapi.dll` ordinal for `DwmpCreateSharedThumbnailVisual`.
pub const ORD_DWMP_CREATE_SHARED_THUMBNAIL_VISUAL: u16 = 147;
/// Undocumented `dwmapi.dll` ordinal for `DwmpCreateSharedMultiWindowVisual`.
pub const ORD_DWMP_CREATE_SHARED_MULTI_WINDOW_VISUAL: u16 = 163;
/// Undocumented `dwmapi.dll` ordinal for `DwmpUpdateSharedVirtualDesktopVisual` /
/// `DwmpUpdateSharedMultiWindowVisual`.
pub const ORD_DWMP_UPDATE_SHARED_VISUAL: u16 = 164;

/// `user32.dll` symbol name for `SetWindowCompositionAttribute`.
pub const SYM_SET_WINDOW_COMPOSITION_ATTRIBUTE: &str = "SetWindowCompositionAttribute";
/// `user32.dll` symbol name for `GetWindowCompositionAttribute`.
pub const SYM_GET_WINDOW_COMPOSITION_ATTRIBUTE: &str = "GetWindowCompositionAttribute";

/// DWM thumbnail property flags (`DWM_TNP_*`).
pub const DWM_TNP_RECTDESTINATION: u32 = 0x0000_0001;
pub const DWM_TNP_RECTSOURCE: u32 = 0x0000_0002;
pub const DWM_TNP_OPACITY: u32 = 0x0000_0004;
pub const DWM_TNP_VISIBLE: u32 = 0x0000_0008;
pub const DWM_TNP_SOURCECLIENTAREAONLY: u32 = 0x0000_0010;
pub const DWM_TNP_FREEZE: u32 = 0x0010_0000;
pub const DWM_TNP_ENABLE3D: u32 = 0x0400_0000;
pub const DWM_TNP_DISABLE3D: u32 = 0x0800_0000;
pub const DWM_TNP_FORCECVI: u32 = 0x4000_0000;
pub const DWM_TNP_DISABLEFORCECVI: u32 = 0x8000_0000;

/// Window style / show / DWM cloaking constants.
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const SW_SHOWNOACTIVATE: i32 = 4;
pub const DWMWA_CLOAK: u32 = 13;
pub const DWM_CLOAKED_APP: i32 = 0x0000_0001;

/// Win32 window messages handled by `CompositorDCompositionAcrylicSurface::native_event_filter`.
pub const WM_SYSCOLORCHANGE: u32 = 0x0015;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_WINDOWPOSCHANGED: u32 = 0x0047;

/// Setting change topic string monitored under `WM_SETTINGCHANGE`.
pub const IMMERSIVE_COLOR_SET: &str = "ImmersiveColorSet";

/// `dwFlags` passed to `DwmpUpdateSharedMultiWindowVisual` on Windows 20xxx+.
pub const MULTI_WINDOW_UPDATE_FLAG_DEFAULT: u32 = 1;

/// Opaque window handle (`HWND`). `0` represents null.
pub type Hwnd = u64;
/// Opaque DWM thumbnail handle (`HTHUMBNAIL`). `0` represents null.
pub type HThumbnail = u64;
/// Opaque DirectComposition visual identifier.
pub type VisualId = u64;
/// Opaque DirectComposition clip identifier.
pub type ClipId = u64;
/// Opaque DirectComposition transform identifier.
pub type TransformId = u64;
/// Opaque DirectComposition effect identifier.
pub type EffectId = u64;

/// Win32 `RECT`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Win32 `SIZE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub cx: i32,
    pub cy: i32,
}

/// `THUMBNAIL_TYPE` enumeration from private DWM APIs.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThumbnailType {
    Default = 0x0,
    Snapshot = 0x1,
    Iconic = 0x2,
    BitmapPending = 0x3,
    Bitmap = 0x4,
}

/// `WINDOWCOMPOSITIONATTRIB` enumeration.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowCompositionAttrib {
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

/// `DWM_THUMBNAIL_PROPERTIES` descriptor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DwmThumbnailProperties {
    pub dw_flags: u32,
    pub rc_destination: Rect,
    pub rc_source: Rect,
    pub opacity: u8,
    pub visible: bool,
    pub source_client_area_only: bool,
}

/// Direct2D border mode used by `IDCompositionGaussianBlurEffect::SetBorderMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum D2D1BorderMode {
    Soft,
    #[default]
    Hard,
}

/// Windows OS version information matching `RTL_OSVERSIONINFOW` fields used in `isWinPreIron`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OsVersionInfo {
    pub major_version: u32,
    pub minor_version: u32,
    pub build_number: u32,
}

/// System metrics required by [`CompositorDCompositionAcrylicSurface::sync`] and visual sizing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemMetrics {
    pub cx_virtual_screen: i32,
    pub cy_virtual_screen: i32,
    pub cx_frame: i32,
    pub cy_frame: i32,
    pub cy_caption: i32,
    pub cx_padded_border: i32,
    pub cx_size_frame: i32,
    pub cy_size_frame: i32,
}

/// Screen geometry descriptor (`QScreen::geometry()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenGeometry {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Window state mirroring `QWindow` properties queried by the acrylic surface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub hwnd: Hwnd,
    pub has_screen: bool,
    pub maximized: bool,
}

/// Native Win32 message passed to [`CompositorDCompositionAcrylicSurface::native_event_filter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeMessage {
    pub hwnd: Hwnd,
    pub message: u32,
    pub setting_name: Option<String>,
}

/// Resolved dynamic entrypoints loaded from `dwmapi.dll` and `user32.dll`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LoadedFunctions {
    pub dwmp_create_shared_thumbnail_visual: bool,
    pub dwmp_create_shared_multi_window_visual: bool,
    pub dwmp_update_shared_virtual_desktop_visual: bool,
    pub dwmp_update_shared_multi_window_visual: bool,
    pub set_window_composition_attribute: bool,
    pub get_window_composition_attribute: bool,
}

/// Pure-Rust representation of `DComp` visual, clip, transform, and effect state.
#[derive(Debug, Clone, PartialEq)]
pub struct DcompSceneState {
    pub root_visual: Option<VisualId>,
    pub desktop_visual: Option<VisualId>,
    pub back_host_visual: Option<VisualId>,
    pub root_clip: Option<ClipId>,
    pub translate_transform: Option<TransformId>,
    pub saturation_effect: Option<EffectId>,
    pub gaussian_blur: Option<EffectId>,
    pub saturation: f32,
    pub blur_border_mode: D2D1BorderMode,
    pub blur_std_dev: f32,
    pub clip_rect: [f32; 4], // [left, top, right, bottom]
    pub offset_x: f32,
    pub offset_y: f32,
    pub root_effect: Option<EffectId>,
    pub attached_visuals: Vec<VisualId>,
    pub committed_count: u64,
    pub dwm_flush_count: u64,
}

impl Default for DcompSceneState {
    fn default() -> Self {
        Self {
            root_visual: None,
            desktop_visual: None,
            back_host_visual: None,
            root_clip: None,
            translate_transform: None,
            saturation_effect: None,
            gaussian_blur: None,
            saturation: 0.0,
            blur_border_mode: D2D1BorderMode::Soft,
            blur_std_dev: 0.0,
            clip_rect: [0.0; 4],
            offset_x: 0.0,
            offset_y: 0.0,
            root_effect: None,
            attached_visuals: Vec::new(),
            committed_count: 0,
            dwm_flush_count: 0,
        }
    }
}

/// Abstract platform/compositor backend allowing pure-Rust execution of all
/// Win32, DWM, DirectComposition, Qt `MainCtx`, and `CompositorDirectComposition` interactions.
pub trait AcrylicPlatformBackend {
    /// Returns high-contrast info (`(api_succeeded, dw_flags)`).
    fn get_high_contrast_flags(&self) -> (bool, u32);
    /// Queries `EnableTransparency` in the Windows Personalize registry key.
    fn read_enable_transparency_setting(&self) -> bool;
    /// Queries `RtlGetVersion` if available.
    fn rtl_get_version(&self) -> Option<OsVersionInfo>;
    /// Loads a DLL and verifies availability of an ordinal or named symbol.
    fn resolve_library_symbol(&mut self, library: &str, symbol: &str) -> VlcResult<()>;

    /// Returns available display screens.
    fn screens(&self) -> Vec<ScreenGeometry>;
    /// Returns the main interface window snapshot, if created.
    fn main_window(&self) -> Option<WindowSnapshot>;
    /// Returns the Windows shell desktop window (`GetShellWindow()`).
    fn shell_window(&self) -> Hwnd;
    /// Returns `GetWindowRect(hwnd)`.
    fn window_rect(&self, hwnd: Hwnd) -> Rect;
    /// Returns `GetSystemMetrics(...)` values.
    fn system_metrics(&self) -> SystemMetrics;

    /// DirectComposition object creation & effect wiring.
    fn create_visual(&mut self) -> VlcResult<VisualId>;
    fn create_rectangle_clip(&mut self) -> VlcResult<ClipId>;
    fn create_translate_transform(&mut self) -> VlcResult<TransformId>;
    fn create_saturation_effect(&mut self) -> VlcResult<EffectId>;
    fn create_gaussian_blur_effect(&mut self) -> VlcResult<EffectId>;
    fn set_saturation(&mut self, effect: EffectId, saturation: f32) -> VlcResult<()>;
    fn set_blur_border_mode(&mut self, effect: EffectId, mode: D2D1BorderMode) -> VlcResult<()>;
    fn set_blur_std_dev(&mut self, effect: EffectId, std_dev: f32) -> VlcResult<()>;
    fn set_effect_input(&mut self, effect: EffectId, index: u32, input: EffectId) -> VlcResult<()>;
    fn set_visual_effect(&mut self, visual: VisualId, effect: EffectId) -> VlcResult<()>;
    fn add_child_visual(
        &mut self,
        parent: VisualId,
        child: VisualId,
        insert_above: bool,
        reference: Option<VisualId>,
    ) -> VlcResult<()>;
    fn set_clip_rect(&mut self, clip: ClipId, left: f32, top: f32, right: f32, bottom: f32);
    fn set_visual_clip(&mut self, visual: VisualId, clip: ClipId);
    fn set_translate_offset(&mut self, transform: TransformId, offset_x: f32, offset_y: f32);
    fn set_visual_transform(&mut self, visual: VisualId, transform: TransformId);
    fn commit_dcomp(&mut self);
    fn dwm_flush(&mut self);

    /// DWM / Win32 dummy window & shared thumbnail visual lifecycle.
    fn create_shared_thumbnail_visual(
        &mut self,
        dest_hwnd: Hwnd,
        src_hwnd: Hwnd,
        thumb_type: ThumbnailType,
        props: &DwmThumbnailProperties,
    ) -> VlcResult<(VisualId, HThumbnail)>;
    fn create_dummy_tool_window(&mut self) -> VlcResult<Hwnd>;
    fn destroy_window(&mut self, hwnd: Hwnd);
    fn show_window_no_activate(&mut self, hwnd: Hwnd);
    fn cloak_window(&mut self, hwnd: Hwnd);
    fn exclude_from_live_preview(&mut self, hwnd: Hwnd) -> VlcResult<()>;
    fn create_shared_multi_window_visual(&mut self, hwnd: Hwnd) -> VlcResult<(VisualId, HThumbnail)>;
    fn update_shared_virtual_desktop_visual(
        &mut self,
        thumbnail: HThumbnail,
        exclusions: &[Hwnd],
        source_rect: Rect,
        dest_size: Size,
    ) -> VlcResult<()>;
    fn update_shared_multi_window_visual(
        &mut self,
        thumbnail: HThumbnail,
        exclusions: &[Hwnd],
        source_rect: Rect,
        dest_size: Size,
        flags: u32,
    ) -> VlcResult<()>;

    /// `CompositorDirectComposition` & `MainCtx` state hooks.
    fn compositor_add_visual(&mut self, visual: VisualId);
    fn compositor_remove_visual(&mut self, visual: VisualId);
    fn main_ctx_use_csd(&self) -> bool;
    fn main_ctx_acrylic_active(&self) -> bool;
    fn main_ctx_set_has_acrylic_surface(&mut self, has_surface: bool);
    fn log_error(&mut self, message: &str);
    fn log_debug(&mut self, message: &str);
}

/// Evaluates `isTransparencyEnabled()` from the upstream anonymous namespace:
/// returns `false` when Windows High Contrast mode is active, otherwise returns
/// the `EnableTransparency` personalization setting.
pub fn is_transparency_enabled<B: AcrylicPlatformBackend>(backend: &B) -> bool {
    let (ret, dw_flags) = backend.get_high_contrast_flags();
    let use_high_contrast = ret && ((dw_flags & HCF_HIGHCONTRASTON) == HCF_HIGHCONTRASTON);
    if use_high_contrast {
        return false;
    }
    backend.read_enable_transparency_setting()
}

/// Evaluates `isWinPreIron()` from the upstream anonymous namespace:
/// returns `true` when `RtlGetVersion` succeeds and reports `major <= 10 && build < 20000`.
pub fn is_win_pre_iron<B: AcrylicPlatformBackend>(backend: &B) -> bool {
    if let Some(info) = backend.rtl_get_version() {
        return info.major_version <= 10 && info.build_number < WIN_IRON_BUILD_THRESHOLD;
    }
    false
}

/// Formats an ordinal resource name (`MAKEINTRESOURCEA(ord)`) for dynamic resolution.
pub fn make_int_resource(ordinal: u16) -> String {
    format!("#{ordinal}")
}

/// Pure-Rust port of `vlc::CompositorDCompositionAcrylicSurface`.
#[derive(Debug)]
pub struct CompositorDCompositionAcrylicSurface<B: AcrylicPlatformBackend> {
    backend: B,
    functions: LoadedFunctions,
    back_host_thumbnail: HThumbnail,
    dummy_window: Hwnd,
    root_visual: Option<VisualId>,
    back_host_visual: Option<VisualId>,
    desktop_visual: Option<VisualId>,
    root_clip: Option<ClipId>,
    translate_transform: Option<TransformId>,
    saturation_effect: Option<EffectId>,
    gaussian_blur: Option<EffectId>,
    reset_pending: bool,
    active: bool,
    transparency_enabled: bool,
    left_most_screen_x: i32,
    top_most_screen_y: i32,
    disposed: bool,
}

impl<B: AcrylicPlatformBackend> CompositorDCompositionAcrylicSurface<B> {
    /// Constructs and initializes the DirectComposition acrylic surface, matching
    /// `CompositorDCompositionAcrylicSurface::CompositorDCompositionAcrylicSurface`.
    pub fn new(backend: B) -> VlcResult<Self> {
        let mut surface = Self {
            backend,
            functions: LoadedFunctions::default(),
            back_host_thumbnail: 0,
            dummy_window: 0,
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
            disposed: false,
        };

        if !surface.init() {
            return Err(VlcError::Generic(
                "failed to initialize CompositorDCompositionAcrylicSurface".to_string(),
            ));
        }

        let initial_active =
            surface.transparency_enabled && surface.backend.main_ctx_acrylic_active();
        surface.set_active(initial_active);

        Ok(surface)
    }

    /// Returns a reference to the platform backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the platform backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns whether the acrylic visual is currently attached to the compositor.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns whether system transparency is currently enabled.
    pub fn is_transparency_enabled_cached(&self) -> bool {
        self.transparency_enabled
    }

    /// Returns the leftmost virtual-screen X coordinate discovered at init.
    pub fn left_most_screen_x(&self) -> i32 {
        self.left_most_screen_x
    }

    /// Returns the topmost virtual-screen Y coordinate discovered at init.
    pub fn top_most_screen_y(&self) -> i32 {
        self.top_most_screen_y
    }

    /// Returns the loaded DWM/User32 function flags.
    pub fn loaded_functions(&self) -> LoadedFunctions {
        self.functions
    }

    /// Returns whether a reset is pending (`m_resetPending`).
    pub fn is_reset_pending(&self) -> bool {
        self.reset_pending
    }

    /// Handles Qt `MainCtx::acrylicActiveChanged` signal.
    pub fn on_acrylic_active_changed(&mut self) {
        let should_activate = self.transparency_enabled && self.backend.main_ctx_acrylic_active();
        self.set_active(should_activate);
    }

    /// Handles Qt `QWindow::windowStateChanged` signal (queued in upstream).
    pub fn on_window_state_changed(&mut self) {
        self.sync();
        self.commit_changes();
    }

    /// Ports `CompositorDCompositionAcrylicSurface::nativeEventFilter`.
    /// Always returns `false` so Win32 messages continue propagating.
    pub fn native_event_filter(&mut self, msg: &NativeMessage) -> bool {
        if msg.hwnd == 0 || msg.hwnd != self.hwnd() {
            return false;
        }

        match msg.message {
            WM_WINDOWPOSCHANGED => {
                if self.active {
                    self.sync();
                    self.commit_changes();
                }
            }
            WM_SETTINGCHANGE => {
                if msg.setting_name.as_deref() == Some(IMMERSIVE_COLOR_SET) {
                    self.update_transparency_state();
                }
            }
            WM_SYSCOLORCHANGE => {
                self.update_transparency_state();
            }
            _ => {}
        }

        false
    }

    fn init(&mut self) -> bool {
        if !self.load_functions() {
            return false;
        }
        if !self.initialize_effects() {
            return false;
        }
        if !self.create_desktop_visual() {
            return false;
        }
        if !self.create_back_host_visual() {
            return false;
        }

        self.left_most_screen_x = 0;
        self.top_most_screen_y = 0;
        for geom in self.backend.screens() {
            self.left_most_screen_x = self.left_most_screen_x.min(geom.left);
            self.top_most_screen_y = self.top_most_screen_y.min(geom.top);
        }

        self.transparency_enabled = is_transparency_enabled(&self.backend);
        self.backend
            .main_ctx_set_has_acrylic_surface(self.transparency_enabled);

        true
    }

    /// Ports `CompositorDCompositionAcrylicSurface::updateTransparencyState`.
    pub fn update_transparency_state(&mut self) {
        let transparency_enabled = is_transparency_enabled(&self.backend);
        if self.transparency_enabled == transparency_enabled {
            return;
        }

        self.transparency_enabled = transparency_enabled;
        self.backend
            .main_ctx_set_has_acrylic_surface(self.transparency_enabled);
        let active = self.transparency_enabled && self.backend.main_ctx_acrylic_active();
        self.set_active(active);
    }

    fn load_functions(&mut self) -> bool {
        let res: VlcResult<()> = (|| {
            self.backend.resolve_library_symbol(
                "dwmapi.dll",
                &make_int_resource(ORD_DWMP_CREATE_SHARED_THUMBNAIL_VISUAL),
            )?;
            self.functions.dwmp_create_shared_thumbnail_visual = true;

            self.backend.resolve_library_symbol(
                "dwmapi.dll",
                &make_int_resource(ORD_DWMP_CREATE_SHARED_MULTI_WINDOW_VISUAL),
            )?;
            self.functions.dwmp_create_shared_multi_window_visual = true;

            let ord_164 = make_int_resource(ORD_DWMP_UPDATE_SHARED_VISUAL);
            if is_win_pre_iron(&self.backend) {
                self.backend.resolve_library_symbol("dwmapi.dll", &ord_164)?;
                self.functions.dwmp_update_shared_virtual_desktop_visual = true;
            } else {
                self.backend.resolve_library_symbol("dwmapi.dll", &ord_164)?;
                self.functions.dwmp_update_shared_multi_window_visual = true;
            }

            self.backend
                .resolve_library_symbol("user32.dll", SYM_SET_WINDOW_COMPOSITION_ATTRIBUTE)?;
            self.functions.set_window_composition_attribute = true;

            self.backend
                .resolve_library_symbol("user32.dll", SYM_GET_WINDOW_COMPOSITION_ATTRIBUTE)?;
            self.functions.get_window_composition_attribute = true;

            Ok(())
        })();

        if let Err(err) = res {
            self.backend.log_error(&err.to_string());
            return false;
        }
        true
    }

    fn initialize_effects(&mut self) -> bool {
        let res: VlcResult<()> = (|| {
            let root_visual = self.backend.create_visual()?;
            let root_clip = self.backend.create_rectangle_clip()?;
            let translate_transform = self.backend.create_translate_transform()?;
            let saturation_effect = self.backend.create_saturation_effect()?;
            let gaussian_blur = self.backend.create_gaussian_blur_effect()?;

            self.backend
                .set_saturation(saturation_effect, DEFAULT_ACRYLIC_SATURATION)?;
            self.backend
                .set_blur_border_mode(gaussian_blur, D2D1BorderMode::Hard)?;
            self.backend
                .set_blur_std_dev(gaussian_blur, DEFAULT_ACRYLIC_BLUR_STD_DEV)?;
            self.backend
                .set_effect_input(gaussian_blur, 0, saturation_effect)?;
            self.backend
                .set_visual_effect(root_visual, gaussian_blur)?;

            self.root_visual = Some(root_visual);
            self.root_clip = Some(root_clip);
            self.translate_transform = Some(translate_transform);
            self.saturation_effect = Some(saturation_effect);
            self.gaussian_blur = Some(gaussian_blur);

            Ok(())
        })();

        if let Err(err) = res {
            self.backend.log_error(&format!(
                "failed to initialise compositor acrylic surface: '{err}'"
            ));
            return false;
        }
        true
    }

    fn create_desktop_visual(&mut self) -> bool {
        let res: VlcResult<()> = (|| {
            if self.desktop_visual.is_some() {
                return Err(VlcError::Generic("desktop visual already created".to_string()));
            }
            let desktop_window = self.backend.shell_window();
            if desktop_window == 0 {
                return Err(VlcError::NotFound("failed to get desktop window".to_string()));
            }

            let metrics = self.backend.system_metrics();
            let desktop_width = metrics.cx_virtual_screen;
            let desktop_height = metrics.cy_virtual_screen;

            let thumbnail = DwmThumbnailProperties {
                dw_flags: DWM_TNP_SOURCECLIENTAREAONLY
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_RECTDESTINATION
                    | DWM_TNP_RECTSOURCE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_ENABLE3D,
                rc_destination: Rect {
                    left: 0,
                    top: 0,
                    right: desktop_width,
                    bottom: desktop_height,
                },
                rc_source: Rect {
                    left: 0,
                    top: 0,
                    right: desktop_width,
                    bottom: desktop_height,
                },
                opacity: 255,
                visible: true,
                source_client_area_only: false,
            };

            let (desktop_visual, _desktop_thumb) = self.backend.create_shared_thumbnail_visual(
                self.hwnd(),
                desktop_window,
                ThumbnailType::Iconic,
                &thumbnail,
            )?;

            let root_visual = self
                .root_visual
                .ok_or_else(|| VlcError::NoObj)?;
            self.backend
                .add_child_visual(root_visual, desktop_visual, false, None)?;
            self.desktop_visual = Some(desktop_visual);

            Ok(())
        })();

        if let Err(err) = res {
            self.backend
                .log_error(&format!("failed to create desktop visual: '{err}'"));
            return false;
        }
        true
    }

    fn create_back_host_visual(&mut self) -> bool {
        let res: VlcResult<()> = (|| {
            if self.dummy_window != 0 {
                return Err(VlcError::Generic("dummy window already exists".to_string()));
            }
            let dummy = self.backend.create_dummy_tool_window()?;
            if dummy == 0 {
                return Err(VlcError::Generic("failed to create dummy window".to_string()));
            }
            self.dummy_window = dummy;

            self.backend.show_window_no_activate(dummy);
            self.backend.cloak_window(dummy);
            self.backend.exclude_from_live_preview(dummy)?;

            if self.back_host_visual.is_some() {
                return Err(VlcError::Generic("back host visual already created".to_string()));
            }
            let (back_host_visual, back_host_thumbnail) =
                self.backend.create_shared_multi_window_visual(dummy)?;
            self.back_host_visual = Some(back_host_visual);
            self.back_host_thumbnail = back_host_thumbnail;

            self.update_visual();

            let root_visual = self.root_visual.ok_or(VlcError::NoObj)?;
            self.backend
                .add_child_visual(root_visual, back_host_visual, true, self.desktop_visual)?;

            Ok(())
        })();

        if let Err(err) = res {
            self.backend.log_error(&format!(
                "failed to create acrylic back host visual: '{err}'"
            ));
            return false;
        }
        true
    }

    /// Ports `CompositorDCompositionAcrylicSurface::sync`.
    pub fn sync(&mut self) {
        let hwnd = self.hwnd();
        if hwnd == 0 {
            return;
        }

        let dx = self.left_most_screen_x.abs();
        let dy = self.top_most_screen_y.abs();

        let rect = self.backend.window_rect(hwnd);
        if let (Some(root_clip), Some(root_visual)) = (self.root_clip, self.root_visual) {
            self.backend.set_clip_rect(
                root_clip,
                rect.left as f32 + dx as f32,
                rect.top as f32 + dy as f32,
                rect.right as f32 + dx as f32,
                rect.bottom as f32 + dy as f32,
            );
            self.backend.set_visual_clip(root_visual, root_clip);
        }

        let metrics = self.backend.system_metrics();
        let mut frame_x = 0;
        let mut frame_y = 0;

        if !self.backend.main_ctx_use_csd() {
            frame_x = metrics.cx_frame + metrics.cx_padded_border;
            frame_y = metrics.cy_frame + metrics.cy_caption + metrics.cx_padded_border;
        } else if self.backend.main_window().is_some_and(|w| w.maximized) {
            frame_x = metrics.cx_size_frame + metrics.cx_padded_border;
            frame_y = metrics.cy_size_frame + metrics.cx_padded_border;
        }

        if let (Some(transform), Some(root_visual)) = (self.translate_transform, self.root_visual) {
            self.backend.set_translate_offset(
                transform,
                -((rect.left + frame_x + dx) as f32),
                -((rect.top + frame_y + dy) as f32),
            );
            self.backend.set_visual_transform(root_visual, transform);
        }
    }

    /// Ports `CompositorDCompositionAcrylicSurface::updateVisual`.
    pub fn update_visual(&mut self) {
        let Some(w) = self.backend.main_window() else {
            return;
        };
        if !w.has_screen {
            return;
        }

        let source_rect = self.backend.window_rect(self.backend.shell_window());
        let metrics = self.backend.system_metrics();
        let destination_size = Size {
            cx: metrics.cx_virtual_screen,
            cy: metrics.cy_virtual_screen,
        };

        let exclusions = [self.hwnd(), self.dummy_window];

        let res = if self.functions.dwmp_update_shared_virtual_desktop_visual {
            self.backend.update_shared_virtual_desktop_visual(
                self.back_host_thumbnail,
                &exclusions,
                source_rect,
                destination_size,
            )
        } else if self.functions.dwmp_update_shared_multi_window_visual {
            self.backend.update_shared_multi_window_visual(
                self.back_host_thumbnail,
                &exclusions,
                source_rect,
                destination_size,
                MULTI_WINDOW_UPDATE_FLAG_DEFAULT,
            )
        } else {
            Err(VlcError::Unsupported(
                "no DWM shared visual update function loaded".to_string(),
            ))
        };

        if res.is_err() {
            self.backend
                .log_debug("failed to update shared multi window visual");
        }
    }

    /// Ports `CompositorDCompositionAcrylicSurface::commitChanges`.
    pub fn commit_changes(&mut self) {
        self.backend.commit_dcomp();
        self.backend.dwm_flush();
    }

    /// Ports `CompositorDCompositionAcrylicSurface::setActive`.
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

    /// Returns the `HWND` of the main interface window, or `0` if unavailable.
    pub fn hwnd(&self) -> Hwnd {
        self.backend.main_window().map_or(0, |w| w.hwnd)
    }

    /// Explicitly tears down the surface (also invoked on `Drop`).
    pub fn teardown(&mut self) {
        if self.disposed {
            return;
        }
        self.disposed = true;
        self.backend.main_ctx_set_has_acrylic_surface(false);
        if self.dummy_window != 0 {
            let hwnd = self.dummy_window;
            self.dummy_window = 0;
            self.backend.destroy_window(hwnd);
        }
    }
}

impl<B: AcrylicPlatformBackend> Drop for CompositorDCompositionAcrylicSurface<B> {
    fn drop(&mut self) {
        self.teardown();
    }
}

/// Deterministic in-memory [`AcrylicPlatformBackend`] suitable for host-agnostic
/// verification and unit testing.
#[derive(Debug, Clone)]
pub struct SimulatedAcrylicBackend {
    pub high_contrast: (bool, u32),
    pub enable_transparency_setting: bool,
    pub os_version: Option<OsVersionInfo>,
    pub available_symbols: HashSet<(String, String)>,
    pub screens: Vec<ScreenGeometry>,
    pub main_window: Option<WindowSnapshot>,
    pub shell_window: Hwnd,
    pub window_rects: Vec<(Hwnd, Rect)>,
    pub metrics: SystemMetrics,
    pub use_csd: bool,
    pub acrylic_active: bool,
    pub has_acrylic_surface: bool,
    pub scene: DcompSceneState,
    pub next_id: u64,
    pub dummy_window_created: Hwnd,
    pub destroyed_windows: Vec<Hwnd>,
    pub cloaked_windows: Vec<Hwnd>,
    pub live_preview_excluded: Vec<Hwnd>,
    pub last_exclusions: Vec<Hwnd>,
    pub last_multi_window_flags: Option<u32>,
    pub last_thumbnail_props: Option<DwmThumbnailProperties>,
    pub error_logs: Vec<String>,
    pub debug_logs: Vec<String>,
}

impl Default for SimulatedAcrylicBackend {
    fn default() -> Self {
        let mut available_symbols = HashSet::new();
        for (lib, sym) in [
            ("dwmapi.dll", make_int_resource(ORD_DWMP_CREATE_SHARED_THUMBNAIL_VISUAL)),
            ("dwmapi.dll", make_int_resource(ORD_DWMP_CREATE_SHARED_MULTI_WINDOW_VISUAL)),
            ("dwmapi.dll", make_int_resource(ORD_DWMP_UPDATE_SHARED_VISUAL)),
            ("user32.dll", SYM_SET_WINDOW_COMPOSITION_ATTRIBUTE.to_string()),
            ("user32.dll", SYM_GET_WINDOW_COMPOSITION_ATTRIBUTE.to_string()),
        ] {
            available_symbols.insert((lib.to_string(), sym));
        }

        Self {
            high_contrast: (true, 0),
            enable_transparency_setting: true,
            os_version: Some(OsVersionInfo {
                major_version: 10,
                minor_version: 0,
                build_number: 22621,
            }),
            available_symbols,
            screens: vec![ScreenGeometry {
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
            }],
            main_window: Some(WindowSnapshot {
                hwnd: 0x1001,
                has_screen: true,
                maximized: false,
            }),
            shell_window: 0x0001,
            window_rects: vec![
                (
                    0x1001,
                    Rect {
                        left: 100,
                        top: 50,
                        right: 900,
                        bottom: 650,
                    },
                ),
                (
                    0x0001,
                    Rect {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1080,
                    },
                ),
            ],
            metrics: SystemMetrics {
                cx_virtual_screen: 1920,
                cy_virtual_screen: 1080,
                cx_frame: 8,
                cy_frame: 8,
                cy_caption: 23,
                cx_padded_border: 4,
                cx_size_frame: 8,
                cy_size_frame: 8,
            },
            use_csd: true,
            acrylic_active: true,
            has_acrylic_surface: false,
            scene: DcompSceneState::default(),
            next_id: 1,
            dummy_window_created: 0,
            destroyed_windows: Vec::new(),
            cloaked_windows: Vec::new(),
            live_preview_excluded: Vec::new(),
            last_exclusions: Vec::new(),
            last_multi_window_flags: None,
            last_thumbnail_props: None,
            error_logs: Vec::new(),
            debug_logs: Vec::new(),
        }
    }
}

impl SimulatedAcrylicBackend {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl AcrylicPlatformBackend for SimulatedAcrylicBackend {
    fn get_high_contrast_flags(&self) -> (bool, u32) {
        self.high_contrast
    }

    fn read_enable_transparency_setting(&self) -> bool {
        self.enable_transparency_setting
    }

    fn rtl_get_version(&self) -> Option<OsVersionInfo> {
        self.os_version
    }

    fn resolve_library_symbol(&mut self, library: &str, symbol: &str) -> VlcResult<()> {
        if self
            .available_symbols
            .contains(&(library.to_string(), symbol.to_string()))
        {
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "failed to load {symbol} from {library}"
            )))
        }
    }

    fn screens(&self) -> Vec<ScreenGeometry> {
        self.screens.clone()
    }

    fn main_window(&self) -> Option<WindowSnapshot> {
        self.main_window
    }

    fn shell_window(&self) -> Hwnd {
        self.shell_window
    }

    fn window_rect(&self, hwnd: Hwnd) -> Rect {
        self.window_rects
            .iter()
            .find(|(id, _)| *id == hwnd)
            .map(|(_, r)| *r)
            .unwrap_or_default()
    }

    fn system_metrics(&self) -> SystemMetrics {
        self.metrics
    }

    fn create_visual(&mut self) -> VlcResult<VisualId> {
        let id = self.alloc_id();
        if self.scene.root_visual.is_none() {
            self.scene.root_visual = Some(id);
        }
        Ok(id)
    }

    fn create_rectangle_clip(&mut self) -> VlcResult<ClipId> {
        let id = self.alloc_id();
        self.scene.root_clip = Some(id);
        Ok(id)
    }

    fn create_translate_transform(&mut self) -> VlcResult<TransformId> {
        let id = self.alloc_id();
        self.scene.translate_transform = Some(id);
        Ok(id)
    }

    fn create_saturation_effect(&mut self) -> VlcResult<EffectId> {
        let id = self.alloc_id();
        self.scene.saturation_effect = Some(id);
        Ok(id)
    }

    fn create_gaussian_blur_effect(&mut self) -> VlcResult<EffectId> {
        let id = self.alloc_id();
        self.scene.gaussian_blur = Some(id);
        Ok(id)
    }

    fn set_saturation(&mut self, _effect: EffectId, saturation: f32) -> VlcResult<()> {
        self.scene.saturation = saturation;
        Ok(())
    }

    fn set_blur_border_mode(&mut self, _effect: EffectId, mode: D2D1BorderMode) -> VlcResult<()> {
        self.scene.blur_border_mode = mode;
        Ok(())
    }

    fn set_blur_std_dev(&mut self, _effect: EffectId, std_dev: f32) -> VlcResult<()> {
        self.scene.blur_std_dev = std_dev;
        Ok(())
    }

    fn set_effect_input(&mut self, _effect: EffectId, _index: u32, _input: EffectId) -> VlcResult<()> {
        Ok(())
    }

    fn set_visual_effect(&mut self, _visual: VisualId, effect: EffectId) -> VlcResult<()> {
        self.scene.root_effect = Some(effect);
        Ok(())
    }

    fn add_child_visual(
        &mut self,
        _parent: VisualId,
        child: VisualId,
        insert_above: bool,
        reference: Option<VisualId>,
    ) -> VlcResult<()> {
        if let Some(ref_id) = reference {
            if let Some(pos) = self.scene.attached_visuals.iter().position(|&v| v == ref_id) {
                let idx = if insert_above { pos + 1 } else { pos };
                self.scene.attached_visuals.insert(idx, child);
                return Ok(());
            }
        }
        self.scene.attached_visuals.push(child);
        Ok(())
    }

    fn set_clip_rect(&mut self, _clip: ClipId, left: f32, top: f32, right: f32, bottom: f32) {
        self.scene.clip_rect = [left, top, right, bottom];
    }

    fn set_visual_clip(&mut self, _visual: VisualId, clip: ClipId) {
        self.scene.root_clip = Some(clip);
    }

    fn set_translate_offset(&mut self, _transform: TransformId, offset_x: f32, offset_y: f32) {
        self.scene.offset_x = offset_x;
        self.scene.offset_y = offset_y;
    }

    fn set_visual_transform(&mut self, _visual: VisualId, transform: TransformId) {
        self.scene.translate_transform = Some(transform);
    }

    fn commit_dcomp(&mut self) {
        self.scene.committed_count += 1;
    }

    fn dwm_flush(&mut self) {
        self.scene.dwm_flush_count += 1;
    }

    fn create_shared_thumbnail_visual(
        &mut self,
        _dest_hwnd: Hwnd,
        _src_hwnd: Hwnd,
        _thumb_type: ThumbnailType,
        props: &DwmThumbnailProperties,
    ) -> VlcResult<(VisualId, HThumbnail)> {
        self.last_thumbnail_props = Some(*props);
        let vis = self.alloc_id();
        let thumb = self.alloc_id();
        self.scene.desktop_visual = Some(vis);
        Ok((vis, thumb))
    }

    fn create_dummy_tool_window(&mut self) -> VlcResult<Hwnd> {
        let hwnd = 0x9000 + self.alloc_id();
        self.dummy_window_created = hwnd;
        Ok(hwnd)
    }

    fn destroy_window(&mut self, hwnd: Hwnd) {
        self.destroyed_windows.push(hwnd);
    }

    fn show_window_no_activate(&mut self, _hwnd: Hwnd) {}

    fn cloak_window(&mut self, hwnd: Hwnd) {
        self.cloaked_windows.push(hwnd);
    }

    fn exclude_from_live_preview(&mut self, hwnd: Hwnd) -> VlcResult<()> {
        self.live_preview_excluded.push(hwnd);
        Ok(())
    }

    fn create_shared_multi_window_visual(&mut self, _hwnd: Hwnd) -> VlcResult<(VisualId, HThumbnail)> {
        let vis = self.alloc_id();
        let thumb = self.alloc_id();
        self.scene.back_host_visual = Some(vis);
        Ok((vis, thumb))
    }

    fn update_shared_virtual_desktop_visual(
        &mut self,
        _thumbnail: HThumbnail,
        exclusions: &[Hwnd],
        _source_rect: Rect,
        _dest_size: Size,
    ) -> VlcResult<()> {
        self.last_exclusions = exclusions.to_vec();
        self.last_multi_window_flags = None;
        Ok(())
    }

    fn update_shared_multi_window_visual(
        &mut self,
        _thumbnail: HThumbnail,
        exclusions: &[Hwnd],
        _source_rect: Rect,
        _dest_size: Size,
        flags: u32,
    ) -> VlcResult<()> {
        self.last_exclusions = exclusions.to_vec();
        self.last_multi_window_flags = Some(flags);
        Ok(())
    }

    fn compositor_add_visual(&mut self, _visual: VisualId) {}

    fn compositor_remove_visual(&mut self, _visual: VisualId) {}

    fn main_ctx_use_csd(&self) -> bool {
        self.use_csd
    }

    fn main_ctx_acrylic_active(&self) -> bool {
        self.acrylic_active
    }

    fn main_ctx_set_has_acrylic_surface(&mut self, has_surface: bool) {
        self.has_acrylic_surface = has_surface;
    }

    fn log_error(&mut self, message: &str) {
        self.error_logs.push(message.to_string());
    }

    fn log_debug(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparency_respects_high_contrast_and_personalize_setting() {
        let mut backend = SimulatedAcrylicBackend::default();
        assert!(is_transparency_enabled(&backend));

        backend.high_contrast = (true, HCF_HIGHCONTRASTON);
        assert!(!is_transparency_enabled(&backend));

        backend.high_contrast = (true, 0);
        backend.enable_transparency_setting = false;
        assert!(!is_transparency_enabled(&backend));
    }

    #[test]
    fn pre_iron_detection_and_function_loading() {
        let mut pre_iron = SimulatedAcrylicBackend::default();
        pre_iron.os_version = Some(OsVersionInfo {
            major_version: 10,
            minor_version: 0,
            build_number: 19045,
        });
        assert!(is_win_pre_iron(&pre_iron));

        let surface_pre = CompositorDCompositionAcrylicSurface::new(pre_iron).unwrap();
        let funcs_pre = surface_pre.loaded_functions();
        assert!(funcs_pre.dwmp_update_shared_virtual_desktop_visual);
        assert!(!funcs_pre.dwmp_update_shared_multi_window_visual);

        let modern = SimulatedAcrylicBackend::default();
        assert!(!is_win_pre_iron(&modern));
        let surface_modern = CompositorDCompositionAcrylicSurface::new(modern).unwrap();
        let funcs_modern = surface_modern.loaded_functions();
        assert!(!funcs_modern.dwmp_update_shared_virtual_desktop_visual);
        assert!(funcs_modern.dwmp_update_shared_multi_window_visual);
        assert_eq!(
            surface_modern.backend().last_multi_window_flags,
            Some(MULTI_WINDOW_UPDATE_FLAG_DEFAULT)
        );
    }

    #[test]
    fn sync_computes_clip_and_offset_across_negative_screen_and_csd_modes() {
        let mut backend = SimulatedAcrylicBackend::default();
        backend.screens = vec![
            ScreenGeometry {
                left: -1920,
                top: -120,
                width: 1920,
                height: 1080,
            },
            ScreenGeometry {
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
            },
        ];
        backend.use_csd = false;

        let surface = CompositorDCompositionAcrylicSurface::new(backend).unwrap();
        assert_eq!(surface.left_most_screen_x(), -1920);
        assert_eq!(surface.top_most_screen_y(), -120);

        // Rect is [100, 50, 900, 650], dx=1920, dy=120.
        assert_eq!(
            surface.backend().scene.clip_rect,
            [2020.0, 170.0, 2820.0, 770.0]
        );
        // Non-CSD frame: frameX = 8 + 4 = 12; frameY = 8 + 23 + 4 = 35.
        assert_eq!(surface.backend().scene.offset_x, -(100 + 12 + 1920) as f32);
        assert_eq!(surface.backend().scene.offset_y, -(50 + 35 + 120) as f32);
        assert_eq!(surface.backend().scene.saturation, DEFAULT_ACRYLIC_SATURATION);
        assert_eq!(
            surface.backend().scene.blur_std_dev,
            DEFAULT_ACRYLIC_BLUR_STD_DEV
        );
    }

    #[test]
    fn native_event_filter_handles_position_and_setting_changes() {
        let backend = SimulatedAcrylicBackend::default();
        let mut surface = CompositorDCompositionAcrylicSurface::new(backend).unwrap();
        let commits_before = surface.backend().scene.committed_count;

        let handled = surface.native_event_filter(&NativeMessage {
            hwnd: 0x1001,
            message: WM_WINDOWPOSCHANGED,
            setting_name: None,
        });
        assert!(!handled);
        assert_eq!(surface.backend().scene.committed_count, commits_before + 1);

        // Toggle personalization transparency off and send ImmersiveColorSet change.
        surface.backend_mut().enable_transparency_setting = false;
        surface.native_event_filter(&NativeMessage {
            hwnd: 0x1001,
            message: WM_SETTINGCHANGE,
            setting_name: Some(IMMERSIVE_COLOR_SET.to_string()),
        });
        assert!(!surface.is_active());
        assert!(!surface.backend().has_acrylic_surface);
    }

    #[test]
    fn teardown_clears_surface_flag_and_destroys_dummy_window() {
        let backend = SimulatedAcrylicBackend::default();
        let mut surface = CompositorDCompositionAcrylicSurface::new(backend).unwrap();
        let dummy = surface.backend().dummy_window_created;
        assert_ne!(dummy, 0);
        assert!(surface.backend().has_acrylic_surface);

        surface.teardown();
        assert!(!surface.backend().has_acrylic_surface);
        assert_eq!(surface.backend().destroyed_windows, vec![dummy]);
    }
}
