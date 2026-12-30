//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx.hpp`.
//!
//! Upstream source: `modules/gui/qt/maininterface/mainctx.hpp` (~635 LOC).
//! Copyright (C) 2006-2010 VideoLAN and AUTHORS (Clément Stenac, Jean-Baptiste Kempf).
//! Licensed under GPL-2.0-or-later (compatible with upstream VLC Qt interface terms).
//!
//! Provides the core `MainCtx` singleton state model, `WindowStateHolder`, interface
//! mode bitflags, grouping/OS/visibility enums, scale factor clamping, cursor/window
//! helpers, settings persistence state, and typed signal/event queues without Qt FFI.

use std::collections::HashMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Minimum user-configurable interface scale factor (`MainCtx::MIN_INTF_USER_SCALE_FACTOR`).
pub const MIN_INTF_USER_SCALE_FACTOR: f64 = 0.3;

/// Maximum user-configurable interface scale factor (`MainCtx::MAX_INTF_USER_SCALE_FACTOR`).
pub const MAX_INTF_USER_SCALE_FACTOR: f64 = 3.0;

/// Default client-side decoration border size in logical pixels (`MainCtx::CSDBorderSize()`).
pub const CSD_BORDER_SIZE: i32 = 10;

/// Default step used when incrementing/decrementing the user interface scale factor.
pub const INTF_USER_SCALE_STEP: f64 = 0.1;

/// Controls visibility bitflag constants matching `MainCtx` unnamed enum.
pub const CONTROLS_VISIBLE: u32 = 0x1;
pub const CONTROLS_HIDDEN: u32 = 0x2;
pub const CONTROLS_ADVANCED: u32 = 0x4;

/// Default Qt version packed constant (`QT_VERSION_CHECK(6, 5, 0)`).
pub const DEFAULT_QT_VERSION: u32 = MainCtx::qt_version_check(6, 5, 0);

/// Source requesting a window state hold (`WindowStateHolder::Source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum WindowStateSource {
    Interface = 1,
    Video = 2,
}

/// Per-window fullscreen and always-on-top hold bitmasks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowHoldState {
    pub fullscreen_mask: u8,
    pub on_top_mask: u8,
}

impl WindowHoldState {
    #[inline]
    pub fn apply_fullscreen(&mut self, source: WindowStateSource, hold: bool) -> bool {
        let bit = source as u8;
        if hold {
            self.fullscreen_mask |= bit;
        } else {
            self.fullscreen_mask &= !bit;
        }
        self.fullscreen_mask != 0
    }

    #[inline]
    pub fn apply_on_top(&mut self, source: WindowStateSource, hold: bool) -> bool {
        let bit = source as u8;
        if hold {
            self.on_top_mask |= bit;
        } else {
            self.on_top_mask &= !bit;
        }
        self.on_top_mask != 0
    }

    #[inline]
    pub const fn is_fullscreen_held(&self) -> bool {
        self.fullscreen_mask != 0
    }

    #[inline]
    pub const fn is_on_top_held(&self) -> bool {
        self.on_top_mask != 0
    }
}

/// Manages fullscreen and on-top hold states across windows (`WindowStateHolder`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowStateHolder {
    windows: HashMap<u64, WindowHoldState>,
}

impl WindowStateHolder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates fullscreen hold for `window_id` from `source`; returns `true` if any source holds fullscreen.
    pub fn hold_fullscreen(
        &mut self,
        window_id: u64,
        source: WindowStateSource,
        hold: bool,
    ) -> bool {
        let entry = self.windows.entry(window_id).or_default();
        let held = entry.apply_fullscreen(source, hold);
        if !entry.is_fullscreen_held() && !entry.is_on_top_held() {
            self.windows.remove(&window_id);
        }
        held
    }

    /// Updates always-on-top hold for `window_id` from `source`; returns `true` if any source holds on-top.
    pub fn hold_on_top(&mut self, window_id: u64, source: WindowStateSource, hold: bool) -> bool {
        let entry = self.windows.entry(window_id).or_default();
        let held = entry.apply_on_top(source, hold);
        if !entry.is_fullscreen_held() && !entry.is_on_top_held() {
            self.windows.remove(&window_id);
        }
        held
    }

    pub fn is_fullscreen_held(&self, window_id: u64) -> bool {
        self.windows
            .get(&window_id)
            .is_some_and(WindowHoldState::is_fullscreen_held)
    }

    pub fn is_on_top_held(&self, window_id: u64) -> bool {
        self.windows
            .get(&window_id)
            .is_some_and(WindowHoldState::is_on_top_held)
    }
}

/// Controls visibility bitmask wrapper (`CONTROLS_VISIBLE | CONTROLS_HIDDEN | CONTROLS_ADVANCED`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ControlsVisibility(pub u32);

impl ControlsVisibility {
    pub const VISIBLE: Self = Self(CONTROLS_VISIBLE);
    pub const HIDDEN: Self = Self(CONTROLS_HIDDEN);
    pub const ADVANCED: Self = Self(CONTROLS_ADVANCED);

    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

impl BitOr for ControlsVisibility {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for ControlsVisibility {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Raise policy when playback starts (`MainCtx` `RAISE_*` unnamed enum).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum RaisePolicy {
    #[default]
    Never = 0,
    Video = 1,
    Audio = 2,
    AudioVideo = 3,
}

/// Media library grouping mode (`MainCtx::Grouping`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Grouping {
    #[default]
    None = 0,
    Name = 1,
    Folder = 2,
}

/// Host operating system classification (`MainCtx::OsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum OsType {
    Windows = 0,
    Unknown = 1,
}

impl Default for OsType {
    fn default() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Unknown
        }
    }
}

/// Main view mode flags (`MainCtx::MainInterfaceMode`).
///
/// Multiple modes may be enabled; priority across modes is `Minimal > Player > MainDisplay`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum MainInterfaceMode {
    Invalid = 0,
    #[default]
    MainDisplay = 1,
    Player = 2,
    Minimal = 4,
}

/// Bitflag combination of `MainInterfaceMode` (`MainCtx::MainInterfaceModes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MainInterfaceModes(pub u32);

impl Default for MainInterfaceModes {
    fn default() -> Self {
        Self(MainInterfaceMode::MainDisplay as u32)
    }
}

impl MainInterfaceModes {
    pub const INVALID: Self = Self(MainInterfaceMode::Invalid as u32);
    pub const MAIN_DISPLAY: Self = Self(MainInterfaceMode::MainDisplay as u32);
    pub const PLAYER: Self = Self(MainInterfaceMode::Player as u32);
    pub const MINIMAL: Self = Self(MainInterfaceMode::Minimal as u32);

    #[inline]
    pub const fn from_mode(mode: MainInterfaceMode) -> Self {
        Self(mode as u32)
    }

    #[inline]
    pub const fn contains(self, mode: MainInterfaceMode) -> bool {
        let bits = mode as u32;
        if bits == 0 {
            self.0 == 0
        } else {
            (self.0 & bits) == bits
        }
    }

    #[inline]
    pub fn set(&mut self, mode: MainInterfaceMode, enabled: bool) {
        let bits = mode as u32;
        if enabled {
            self.0 |= bits;
        } else {
            self.0 &= !bits;
        }
    }

    /// Resolves effective mode using priority `Minimal > Player > MainDisplay`.
    #[inline]
    pub const fn effective_mode(self) -> MainInterfaceMode {
        if (self.0 & (MainInterfaceMode::Minimal as u32)) != 0 {
            MainInterfaceMode::Minimal
        } else if (self.0 & (MainInterfaceMode::Player as u32)) != 0 {
            MainInterfaceMode::Player
        } else if (self.0 & (MainInterfaceMode::MainDisplay as u32)) != 0 {
            MainInterfaceMode::MainDisplay
        } else {
            MainInterfaceMode::Invalid
        }
    }
}

impl From<MainInterfaceMode> for MainInterfaceModes {
    fn from(mode: MainInterfaceMode) -> Self {
        Self(mode as u32)
    }
}

impl BitOr for MainInterfaceMode {
    type Output = MainInterfaceModes;
    fn bitor(self, rhs: Self) -> Self::Output {
        MainInterfaceModes((self as u32) | (rhs as u32))
    }
}

impl BitOr<MainInterfaceMode> for MainInterfaceModes {
    type Output = Self;
    fn bitor(self, rhs: MainInterfaceMode) -> Self::Output {
        Self(self.0 | (rhs as u32))
    }
}

impl BitOr for MainInterfaceModes {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign<MainInterfaceMode> for MainInterfaceModes {
    fn bitor_assign(&mut self, rhs: MainInterfaceMode) {
        self.0 |= rhs as u32;
    }
}

impl BitOrAssign for MainInterfaceModes {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for MainInterfaceModes {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAnd<MainInterfaceMode> for MainInterfaceModes {
    type Output = Self;
    fn bitand(self, rhs: MainInterfaceMode) -> Self::Output {
        Self(self.0 & (rhs as u32))
    }
}

impl BitAndAssign for MainInterfaceModes {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Window visibility state (`QWindow::Visibility`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    Hidden,
    AutomaticVisibility,
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Cursor shape (`Qt::CursorShape` subset used by QML/MainCtx).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorShape {
    #[default]
    Arrow,
    UpArrow,
    Cross,
    Wait,
    IBeam,
    SizeVer,
    SizeHor,
    SizeBDiag,
    SizeFDiag,
    SizeAll,
    Blank,
    SplitV,
    SplitH,
    PointingHand,
    Forbidden,
    OpenHand,
    ClosedHand,
    Busy,
}

/// Keyboard modifier bitmask (`Qt::KeyboardModifiers`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyModifiers(pub u32);

impl KeyModifiers {
    pub const NONE: Self = Self(0x0000_0000);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CTRL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);
}

impl BitOr for KeyModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// QML quick item flags (`QQuickItem::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum QuickItemFlag {
    ItemClipsChildrenToShape = 0x01,
    ItemAcceptsInputMethod = 0x02,
    ItemIsFocusScope = 0x04,
    ItemHasContents = 0x08,
    ItemAcceptsDrops = 0x10,
    ItemIsViewport = 0x20,
    ItemObservesViewport = 0x40,
}

/// Lightweight pure-Rust representation of a `QQuickItem` UI node for cursor/flag helpers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuickItemState {
    pub cursor: Option<CursorShape>,
    pub filters_child_mouse_events: bool,
    pub flags: u32,
}

impl QuickItemState {
    pub fn set_flag(&mut self, flag: QuickItemFlag, enabled: bool) {
        let bits = flag as u32;
        if enabled {
            self.flags |= bits;
        } else {
            self.flags &= !bits;
        }
    }

    pub const fn has_flag(&self, flag: QuickItemFlag) -> bool {
        (self.flags & (flag as u32)) != 0
    }
}

/// Pure-Rust window surface descriptor (`QWindow` / `QQuickWindow` properties inspected by `MainCtx`).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowSurfaceInfo {
    pub id: u64,
    pub is_quick_window: bool,
    pub initialized: bool,
    pub effective_device_pixel_ratio: f64,
    pub device_pixel_ratio: f64,
    pub depth_buffer_size: i32,
}

impl Default for WindowSurfaceInfo {
    fn default() -> Self {
        Self {
            id: 1,
            is_quick_window: true,
            initialized: true,
            effective_device_pixel_ratio: 1.0,
            device_pixel_ratio: 1.0,
            depth_buffer_size: 24,
        }
    }
}

/// Custom event types emitted by `MainCtx` (`MainCtx::ToolbarsNeedRebuild`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MainCtxEvent {
    ToolbarsNeedRebuild,
}

/// Dispatched hotkey invocation recorded by `sendHotkey` / `sendVLCHotkey`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HotkeyDispatch {
    QtKey {
        key: u32,
        modifiers: KeyModifiers,
    },
    VlcAction(i32),
}

/// Deferred callback request scheduled via `MainCtx::setTimeout`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimeoutRequest {
    pub id: u64,
    pub delay: VlcTick,
    pub label: String,
}

/// Typed representation of every Qt signal declared on `MainCtx`.
#[derive(Debug, Clone, PartialEq)]
pub enum MainCtxSignal {
    FullscreenInterfaceToggled(bool),
    SetInterfaceVisible {
        visible: bool,
        request_activate: bool,
    },
    SetInterfaceFullScreen(bool),
    ToggleWindowVisibility {
        request_activate: bool,
    },
    AskToQuit,
    AskShow,
    AskBoss,
    AskRaise,
    KcPressed,

    PlayerPlaylistWidthChanged(f64),
    InterfaceAlwaysOnTopChanged(bool),
    HasEmbededVideoChanged(bool),
    ShowRemainingTimeChanged(bool),
    GridViewChanged(bool),
    HasGridListModeChanged(bool),
    GroupingChanged(Grouping),
    AlbumSectionsChanged(bool),
    LyricsModeChanged(bool),
    ColorSchemeChanged(String),
    UseClientSideDecorationChanged,
    HasToolbarMenuChanged,

    RequestInterfaceMaximized,
    RequestInterfaceNormal,
    RequestInterfaceMinimized,

    IntfScaleFactorChanged,
    IntfDevicePixelRatioChanged,

    PinVideoControlsChanged,
    PinOpacityChanged,

    HasAcrylicSurfaceChanged(bool),
    AcrylicActiveChanged,
    SmoothScrollChanged,
    PreferHotkeysChanged,
    UseGlobalShortcutsChanged(bool),
    MaxVolumeChanged,
    SafeAreaChanged,
    MouseHideTimeoutChanged,
    NavBoxToggled,
    BgConeToggled,
    WindowSuportExtendedFrameChanged,
    WindowExtendedMarginChanged(u32),
    ArtistAlbumsWidthChanged(f64),
    MainInterfaceModesChanged(MainInterfaceModes),
    UsingTouchChanged,
}

/// Pure-Rust port of `MainCtx` (`modules/gui/qt/maininterface/mainctx.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtx {
    pub has_embeded_video: bool,
    pub video_surface_provider_id: Option<u64>,
    pub show_remaining_time: bool,

    pub intf_user_scale_factor: f64,
    pub intf_scale_factor: f64,
    pub notification_setting: i32,
    pub hide_after_creation: bool,
    pub playqueue_panel_id: Option<u64>,
    pub navigation_panel_id: Option<u64>,
    pub window_visibility: WindowVisibility,
    pub interface_on_top: bool,
    pub has_wayland: bool,
    pub has_medialibrary: bool,
    pub grid_view: bool,
    pub has_grid_list_mode: bool,
    pub grouping: Grouping,
    pub window_titlebar: bool,
    pub has_toolbar_menu: bool,
    pub can_show_video_pip: bool,

    pub pin_video_controls: bool,
    pub pin_opacity: f32,

    pub use_global_shortcuts: bool,
    pub dialog_filepath: String,

    pub player_playlist_width: f64,
    pub main_interface_modes: MainInterfaceModes,
    pub initial_effective_main_interface_mode: MainInterfaceMode,
    pub artist_albums_width: f64,

    pub has_acrylic_surface: bool,
    pub acrylic_active: bool,
    pub smooth_scroll: bool,
    pub prefer_hotkeys: bool,
    pub max_volume: i32,
    pub safe_area: f32,
    pub mouse_hide_timeout: i32,
    pub album_sections: bool,
    pub lyrics_mode: bool,
    pub using_touch: bool,

    pub os_name: OsType,
    pub os_version: i32,

    pub bg_cone: bool,
    pub window_suport_extended_frame: bool,
    pub window_extended_margin: u32,

    pub has_vlm: bool,
    pub use_client_side_decoration: bool,
    pub has_firstrun: bool,
    pub backdrop_blur_requested: bool,
    pub video_surface_can_have_fractional_position: bool,
    pub xmas_cone: bool,
    pub color_scheme_name: String,

    pub main_window: Option<WindowSurfaceInfo>,
    pub cursor_stack: Vec<CursorShape>,
    pub settings: HashMap<String, VlcValue>,
    pub hotkey_history: Vec<HotkeyDispatch>,
    pub timeouts: Vec<TimeoutRequest>,
    next_timeout_id: u64,
    signals: Vec<MainCtxSignal>,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl MainCtx {
    /// Creates a new `MainCtx` initialized with the exact upstream C++ default member values.
    pub fn new() -> Self {
        Self {
            has_embeded_video: false,
            video_surface_provider_id: None,
            show_remaining_time: false,

            intf_user_scale_factor: 1.0,
            intf_scale_factor: 1.0,
            notification_setting: 0,
            hide_after_creation: false,
            playqueue_panel_id: None,
            navigation_panel_id: None,
            window_visibility: WindowVisibility::Windowed,
            interface_on_top: false,
            has_wayland: false,
            has_medialibrary: false,
            grid_view: false,
            has_grid_list_mode: false,
            grouping: Grouping::None,
            window_titlebar: true,
            has_toolbar_menu: false,
            can_show_video_pip: false,

            pin_video_controls: false,
            pin_opacity: 1.0,

            use_global_shortcuts: true,
            dialog_filepath: String::new(),

            player_playlist_width: 120.0,
            main_interface_modes: MainInterfaceModes::MAIN_DISPLAY,
            initial_effective_main_interface_mode: MainInterfaceMode::MainDisplay,
            artist_albums_width: 120.0,

            has_acrylic_surface: false,
            acrylic_active: false,
            smooth_scroll: true,
            prefer_hotkeys: false,
            max_volume: 125,
            safe_area: 0.0,
            mouse_hide_timeout: 1000,
            album_sections: true,
            lyrics_mode: true,
            using_touch: false,

            os_name: OsType::default(),
            os_version: 0,

            bg_cone: true,
            window_suport_extended_frame: false,
            window_extended_margin: 0,

            has_vlm: false,
            use_client_side_decoration: false,
            has_firstrun: false,
            backdrop_blur_requested: false,
            video_surface_can_have_fractional_position: true,
            xmas_cone: false,
            color_scheme_name: String::from("System"),

            main_window: None,
            cursor_stack: Vec::new(),
            settings: HashMap::new(),
            hotkey_history: Vec::new(),
            timeouts: Vec::new(),
            next_timeout_id: 1,
            signals: Vec::new(),
        }
    }

    #[inline]
    fn emit(&mut self, signal: MainCtxSignal) {
        self.signals.push(signal);
    }

    pub fn signals(&self) -> &[MainCtxSignal] {
        &self.signals
    }

    pub fn drain_signals(&mut self) -> Vec<MainCtxSignal> {
        std::mem::take(&mut self.signals)
    }

    #[inline]
    pub const fn csd_border_size(&self) -> i32 {
        CSD_BORDER_SIZE
    }

    #[inline]
    pub const fn min_intf_user_scale_factor(&self) -> f64 {
        MIN_INTF_USER_SCALE_FACTOR
    }

    #[inline]
    pub const fn max_intf_user_scale_factor(&self) -> f64 {
        MAX_INTF_USER_SCALE_FACTOR
    }

    #[inline]
    pub fn mouse_hide_timeout_tick(&self) -> VlcTick {
        vlc_tick_from_ms(i64::from(self.mouse_hide_timeout.max(0)))
    }

    #[inline]
    pub const fn is_minimal_view(&self) -> bool {
        self.main_interface_modes.contains(MainInterfaceMode::Minimal)
    }

    #[inline]
    pub const fn is_player_view(&self) -> bool {
        self.main_interface_modes.contains(MainInterfaceMode::Player)
    }

    #[inline]
    pub const fn get_effective_main_interface_mode(&self) -> MainInterfaceMode {
        self.main_interface_modes.effective_mode()
    }

    pub fn set_minimal_view(&mut self, enabled: bool) {
        if self.is_minimal_view() == enabled {
            return;
        }
        self.main_interface_modes
            .set(MainInterfaceMode::Minimal, enabled);
        let modes = self.main_interface_modes;
        self.emit(MainCtxSignal::MainInterfaceModesChanged(modes));
    }

    pub fn set_player_view(&mut self, enabled: bool) {
        if self.is_player_view() == enabled {
            return;
        }
        self.main_interface_modes
            .set(MainInterfaceMode::Player, enabled);
        let modes = self.main_interface_modes;
        self.emit(MainCtxSignal::MainInterfaceModesChanged(modes));
    }

    pub fn set_player_playlist_width(&mut self, factor: f64) {
        if (self.player_playlist_width - factor).abs() < f64::EPSILON {
            return;
        }
        self.player_playlist_width = factor;
        self.emit(MainCtxSignal::PlayerPlaylistWidthChanged(factor));
    }

    pub fn set_artist_albums_width(&mut self, width: f64) {
        if (self.artist_albums_width - width).abs() < f64::EPSILON {
            return;
        }
        self.artist_albums_width = width;
        self.emit(MainCtxSignal::ArtistAlbumsWidthChanged(width));
    }

    pub fn set_interface_always_on_top(&mut self, on_top: bool) {
        if self.interface_on_top == on_top {
            return;
        }
        self.interface_on_top = on_top;
        self.emit(MainCtxSignal::InterfaceAlwaysOnTopChanged(on_top));
    }

    pub fn set_show_remaining_time(&mut self, show: bool) {
        if self.show_remaining_time == show {
            return;
        }
        self.show_remaining_time = show;
        self.emit(MainCtxSignal::ShowRemainingTimeChanged(show));
    }

    pub fn set_grid_view(&mut self, grid: bool) {
        if self.grid_view == grid {
            return;
        }
        self.grid_view = grid;
        self.emit(MainCtxSignal::GridViewChanged(grid));
    }

    pub fn set_has_grid_list_mode(&mut self, enabled: bool) {
        if self.has_grid_list_mode == enabled {
            return;
        }
        self.has_grid_list_mode = enabled;
        self.emit(MainCtxSignal::HasGridListModeChanged(enabled));
    }

    pub fn set_grouping(&mut self, grouping: Grouping) {
        if self.grouping == grouping {
            return;
        }
        self.grouping = grouping;
        self.emit(MainCtxSignal::GroupingChanged(grouping));
    }

    pub fn set_album_sections(&mut self, enabled: bool) {
        if self.album_sections == enabled {
            return;
        }
        self.album_sections = enabled;
        self.emit(MainCtxSignal::AlbumSectionsChanged(enabled));
    }

    pub fn set_lyrics_mode(&mut self, enabled: bool) {
        if self.lyrics_mode == enabled {
            return;
        }
        self.lyrics_mode = enabled;
        self.emit(MainCtxSignal::LyricsModeChanged(enabled));
    }

    pub fn set_has_toolbar_menu(&mut self, enabled: bool) {
        if self.has_toolbar_menu == enabled {
            return;
        }
        self.has_toolbar_menu = enabled;
        self.emit(MainCtxSignal::HasToolbarMenuChanged);
    }

    pub fn toggle_toolbar_menu(&mut self) {
        self.set_has_toolbar_menu(!self.has_toolbar_menu);
    }

    pub fn set_pin_video_controls(&mut self, pinned: bool) {
        if self.pin_video_controls == pinned {
            return;
        }
        self.pin_video_controls = pinned;
        self.emit(MainCtxSignal::PinVideoControlsChanged);
    }

    pub fn set_pin_opacity(&mut self, opacity: f32) {
        let clamped = opacity.clamp(0.0, 1.0);
        if (self.pin_opacity - clamped).abs() < f32::EPSILON {
            return;
        }
        self.pin_opacity = clamped;
        self.emit(MainCtxSignal::PinOpacityChanged);
    }

    pub fn set_bg_cone(&mut self, enabled: bool) {
        if self.bg_cone == enabled {
            return;
        }
        self.bg_cone = enabled;
        self.emit(MainCtxSignal::BgConeToggled);
    }

    pub fn set_has_acrylic_surface(&mut self, has_acrylic: bool) {
        if self.has_acrylic_surface == has_acrylic {
            return;
        }
        self.has_acrylic_surface = has_acrylic;
        self.emit(MainCtxSignal::HasAcrylicSurfaceChanged(has_acrylic));
    }

    pub fn set_acrylic_active(&mut self, active: bool) {
        if self.acrylic_active == active {
            return;
        }
        self.acrylic_active = active;
        self.emit(MainCtxSignal::AcrylicActiveChanged);
    }

    pub fn set_prefer_hotkeys(&mut self, enable: bool) {
        if self.prefer_hotkeys == enable {
            return;
        }
        self.prefer_hotkeys = enable;
        self.emit(MainCtxSignal::PreferHotkeysChanged);
    }

    pub fn set_use_global_shortcuts(&mut self, use_global: bool) {
        if self.use_global_shortcuts == use_global {
            return;
        }
        self.use_global_shortcuts = use_global;
        self.emit(MainCtxSignal::UseGlobalShortcutsChanged(use_global));
    }

    pub fn set_window_suport_extended_frame(&mut self, support: bool) {
        if self.window_suport_extended_frame == support {
            return;
        }
        self.window_suport_extended_frame = support;
        self.emit(MainCtxSignal::WindowSuportExtendedFrameChanged);
    }

    pub fn set_window_extended_margin(&mut self, margin: u32) {
        if self.window_extended_margin == margin {
            return;
        }
        self.window_extended_margin = margin;
        self.emit(MainCtxSignal::WindowExtendedMarginChanged(margin));
    }

    pub fn set_video_surface_provider(&mut self, provider_id: Option<u64>) {
        let had_video = self.has_embeded_video;
        self.video_surface_provider_id = provider_id;
        self.has_embeded_video = provider_id.is_some();
        if self.has_embeded_video != had_video {
            self.emit(MainCtxSignal::HasEmbededVideoChanged(self.has_embeded_video));
        }
    }

    pub fn set_using_touch(&mut self, touch: bool) {
        if self.using_touch == touch {
            return;
        }
        self.using_touch = touch;
        self.emit(MainCtxSignal::UsingTouchChanged);
    }

    pub fn set_intf_user_scale_factor(&mut self, factor: f64) {
        let clamped = factor.clamp(MIN_INTF_USER_SCALE_FACTOR, MAX_INTF_USER_SCALE_FACTOR);
        if (self.intf_user_scale_factor - clamped).abs() < f64::EPSILON {
            return;
        }
        self.intf_user_scale_factor = clamped;
        self.update_intf_scale_factor();
    }

    pub fn increment_intf_user_scale_factor(&mut self, increment: bool) {
        let delta = if increment {
            INTF_USER_SCALE_STEP
        } else {
            -INTF_USER_SCALE_STEP
        };
        self.set_intf_user_scale_factor(self.intf_user_scale_factor + delta);
    }

    pub fn update_intf_scale_factor(&mut self) {
        let dpr = self.effective_device_pixel_ratio(self.main_window.as_ref());
        let base = if dpr > 0.0 { dpr } else { 1.0 };
        let new_scale = self.intf_user_scale_factor * base;
        if (self.intf_scale_factor - new_scale).abs() >= f64::EPSILON {
            self.intf_scale_factor = new_scale;
            self.emit(MainCtxSignal::IntfScaleFactorChanged);
        }
    }

    pub fn toggle_interface_full_screen(&mut self) {
        let next = self.window_visibility != WindowVisibility::FullScreen;
        self.window_visibility = if next {
            WindowVisibility::FullScreen
        } else {
            WindowVisibility::Windowed
        };
        self.emit(MainCtxSignal::SetInterfaceFullScreen(next));
        self.emit(MainCtxSignal::FullscreenInterfaceToggled(next));
    }

    pub fn on_window_visibility_changed(&mut self, visibility: WindowVisibility) {
        if self.window_visibility == visibility {
            return;
        }
        let was_fs = self.window_visibility == WindowVisibility::FullScreen;
        self.window_visibility = visibility;
        let is_fs = visibility == WindowVisibility::FullScreen;
        if was_fs != is_fs {
            self.emit(MainCtxSignal::FullscreenInterfaceToggled(is_fs));
        }
    }

    /// Requests application termination (`onWindowClose`).
    pub fn on_window_close(&mut self, _window: Option<&WindowSurfaceInfo>) {
        self.emit(MainCtxSignal::AskToQuit);
    }

    pub fn emit_boss(&mut self) {
        self.emit(MainCtxSignal::AskBoss);
    }

    pub fn emit_raise(&mut self) {
        self.emit(MainCtxSignal::AskRaise);
    }

    pub fn emit_show(&mut self) {
        self.emit(MainCtxSignal::AskShow);
    }

    pub fn on_input_changed(&mut self, has_input: bool) {
        if !has_input {
            self.set_player_view(false);
        }
    }

    pub fn on_vout_changed(&mut self, has_vout: bool) {
        if self.has_embeded_video != has_vout {
            self.has_embeded_video = has_vout;
            self.emit(MainCtxSignal::HasEmbededVideoChanged(has_vout));
        }
    }

    pub fn send_hotkey(&mut self, key: u32, modifiers: KeyModifiers) {
        self.hotkey_history
            .push(HotkeyDispatch::QtKey { key, modifiers });
    }

    pub fn send_vlc_hotkey(&mut self, vlc_hotkey: i32) {
        self.hotkey_history
            .push(HotkeyDispatch::VlcAction(vlc_hotkey));
    }

    pub fn reload_prefs(&mut self) {
        self.load_prefs(true);
    }

    pub fn reload_from_settings(&mut self) {
        self.load_from_settings_impl(true);
    }

    fn load_prefs(&mut self, call_signals: bool) {
        if let Some(VlcValue::Int(max_vol)) = self.settings.get("qt-max-volume").cloned() {
            let max_vol_i32 = max_vol.clamp(100, 300) as i32;
            if self.max_volume != max_vol_i32 {
                self.max_volume = max_vol_i32;
                if call_signals {
                    self.emit(MainCtxSignal::MaxVolumeChanged);
                }
            }
        }
        if let Some(VlcValue::Bool(smooth)) = self.settings.get("qt-smooth-scroll").cloned() {
            if self.smooth_scroll != smooth {
                self.smooth_scroll = smooth;
                if call_signals {
                    self.emit(MainCtxSignal::SmoothScrollChanged);
                }
            }
        }
    }

    fn load_from_settings_impl(&mut self, call_signals: bool) {
        if let Some(VlcValue::Bool(grid)) = self.settings.get("MainWindow/gridView").cloned() {
            if self.grid_view != grid {
                self.grid_view = grid;
                if call_signals {
                    self.emit(MainCtxSignal::GridViewChanged(grid));
                }
            }
        }
        if let Some(VlcValue::String(scheme)) = self.settings.get("MainWindow/colorScheme").cloned()
        {
            if self.color_scheme_name != scheme {
                self.color_scheme_name = scheme.clone();
                if call_signals {
                    self.emit(MainCtxSignal::ColorSchemeChanged(scheme));
                }
            }
        }
    }

    pub fn setting_value(&self, key: &str, default_value: &VlcValue) -> VlcValue {
        self.settings
            .get(key)
            .cloned()
            .unwrap_or_else(|| default_value.clone())
    }

    pub fn set_setting_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.settings.insert(key.into(), value);
    }

    pub fn set_cursor(&mut self, cursor: CursorShape) {
        self.cursor_stack.push(cursor);
    }

    pub fn restore_cursor(&mut self) -> Option<CursorShape> {
        self.cursor_stack.pop()
    }

    pub fn set_item_cursor(item: &mut QuickItemState, cursor: CursorShape) {
        item.cursor = Some(cursor);
    }

    pub fn unset_item_cursor(item: &mut QuickItemState) {
        item.cursor = None;
    }

    pub fn set_filters_child_mouse_events(item: &mut QuickItemState, enable: bool) {
        item.filters_child_mouse_events = enable;
    }

    pub fn set_item_flag(item: &mut QuickItemState, flag: QuickItemFlag, enabled: bool) {
        item.set_flag(flag, enabled);
    }

    #[inline]
    pub const fn qt_version() -> u32 {
        DEFAULT_QT_VERSION
    }

    #[inline]
    pub const fn qt_version_check(major: u8, minor: u8, patch: u8) -> u32 {
        ((major as u32) << 16) | ((minor as u32) << 8) | (patch as u32)
    }

    /// Mirrors `MainCtx::effectiveDevicePixelRatio(const QQuickWindow*)`.
    /// Returns `0.0` when neither `window` nor `intfMainWindow()` is available so callers
    /// avoid loading intermediate images only to discard them.
    pub fn effective_device_pixel_ratio(&self, window: Option<&WindowSurfaceInfo>) -> f64 {
        if let Some(w) = window {
            return w.effective_device_pixel_ratio;
        }
        if let Some(main_w) = self.main_window.as_ref() {
            if main_w.is_quick_window {
                return main_w.effective_device_pixel_ratio;
            }
            return main_w.device_pixel_ratio;
        }
        0.0
    }

    /// Mirrors `MainCtx::windowHasDepthBuffer(const QWindow*)`.
    pub fn window_has_depth_buffer(window: &WindowSurfaceInfo) -> VlcResult<bool> {
        if !window.initialized {
            return Err(VlcError::InvalidArg(
                "window handle must be initialized before querying depth buffer".into(),
            ));
        }
        Ok(window.depth_buffer_size > 0)
    }

    /// Schedules a deferred timeout request (`MainCtx::setTimeout`) without blocking.
    pub fn set_timeout(&mut self, delay_ms: i32, label: impl Into<String>) -> u64 {
        let id = self.next_timeout_id;
        self.next_timeout_id += 1;
        self.timeouts.push(TimeoutRequest {
            id,
            delay: vlc_tick_from_ms(i64::from(delay_ms.max(0))),
            label: label.into(),
        });
        id
    }

    #[inline]
    pub fn dp_with_scale(px: f64, scale: f64) -> f64 {
        px * scale
    }

    #[inline]
    pub fn dp(&self, px: f64) -> f64 {
        Self::dp_with_scale(px, self.intf_scale_factor)
    }

    /// Extracts the enclosing folder MRL from a file MRL (`MainCtx::folderMRL`).
    pub fn folder_mrl(file_mrl: &str) -> String {
        let trimmed = file_mrl.trim_end_matches('/');
        match trimmed.rfind('/') {
            Some(idx) if idx > 0 => {
                if trimmed[..idx].ends_with(":/") {
                    format!("{}/", &trimmed[..idx])
                } else {
                    trimmed[..idx].to_string()
                }
            }
            _ => file_mrl.to_string(),
        }
    }

    /// Produces a human-readable display string from an MRL (`MainCtx::displayMRL`).
    pub fn display_mrl(mrl: &str) -> String {
        if let Some(rest) = mrl.strip_prefix("file:///") {
            rest.to_string()
        } else if let Some(rest) = mrl.strip_prefix("file://") {
            rest.to_string()
        } else {
            mrl.to_string()
        }
    }

    pub fn volume_slider_colors(&self) -> &'static str {
        "gradient_default"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_state_holder_tracks_independent_sources() {
        let mut holder = WindowStateHolder::new();
        assert!(holder.hold_fullscreen(1, WindowStateSource::Interface, true));
        assert!(holder.hold_fullscreen(1, WindowStateSource::Video, true));
        assert!(holder.is_fullscreen_held(1));

        // Releasing only Interface keeps Video hold active.
        assert!(holder.hold_fullscreen(1, WindowStateSource::Interface, false));
        assert!(holder.is_fullscreen_held(1));

        // Releasing Video clears fullscreen hold.
        assert!(!holder.hold_fullscreen(1, WindowStateSource::Video, false));
        assert!(!holder.is_fullscreen_held(1));
    }

    #[test]
    fn main_interface_modes_priority_minimal_over_player_over_main_display() {
        let mut ctx = MainCtx::new();
        assert_eq!(
            ctx.get_effective_main_interface_mode(),
            MainInterfaceMode::MainDisplay
        );

        ctx.set_player_view(true);
        assert!(ctx.is_player_view());
        assert_eq!(
            ctx.get_effective_main_interface_mode(),
            MainInterfaceMode::Player
        );

        ctx.set_minimal_view(true);
        assert!(ctx.is_minimal_view());
        assert_eq!(
            ctx.get_effective_main_interface_mode(),
            MainInterfaceMode::Minimal
        );

        ctx.set_minimal_view(false);
        assert_eq!(
            ctx.get_effective_main_interface_mode(),
            MainInterfaceMode::Player
        );

        let sigs = ctx.drain_signals();
        assert_eq!(sigs.len(), 3);
    }

    #[test]
    fn scale_factor_clamping_and_dp_scaling() {
        let mut ctx = MainCtx::new();
        ctx.main_window = Some(WindowSurfaceInfo {
            effective_device_pixel_ratio: 2.0,
            ..WindowSurfaceInfo::default()
        });

        ctx.set_intf_user_scale_factor(10.0);
        assert!((ctx.intf_user_scale_factor - MAX_INTF_USER_SCALE_FACTOR).abs() < f64::EPSILON);
        assert!((ctx.intf_scale_factor - 6.0).abs() < f64::EPSILON);
        assert!((ctx.dp(10.0) - 60.0).abs() < f64::EPSILON);

        ctx.set_intf_user_scale_factor(0.01);
        assert!((ctx.intf_user_scale_factor - MIN_INTF_USER_SCALE_FACTOR).abs() < f64::EPSILON);
        assert!((ctx.intf_scale_factor - 0.6).abs() < f64::EPSILON);
    }

    #[test]
    fn device_pixel_ratio_fallback_and_depth_buffer_validation() {
        let mut ctx = MainCtx::new();
        assert!((ctx.effective_device_pixel_ratio(None) - 0.0).abs() < f64::EPSILON);

        let uninit = WindowSurfaceInfo {
            initialized: false,
            ..WindowSurfaceInfo::default()
        };
        assert!(MainCtx::window_has_depth_buffer(&uninit).is_err());

        let ready = WindowSurfaceInfo {
            initialized: true,
            depth_buffer_size: 24,
            effective_device_pixel_ratio: 1.5,
            ..WindowSurfaceInfo::default()
        };
        assert_eq!(MainCtx::window_has_depth_buffer(&ready), Ok(true));
        ctx.main_window = Some(ready);
        assert!((ctx.effective_device_pixel_ratio(None) - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn mrl_helpers_and_settings_roundtrip() {
        assert_eq!(
            MainCtx::folder_mrl("file:///C:/Media/video.mp4"),
            "file:///C:/Media"
        );
        assert_eq!(
            MainCtx::display_mrl("file:///C:/Media/video.mp4"),
            "C:/Media/video.mp4"
        );
        assert_eq!(MainCtx::qt_version_check(6, 5, 2), 0x0006_0502);

        let mut ctx = MainCtx::new();
        ctx.set_setting_value("qt-max-volume", VlcValue::Int(150));
        ctx.reload_prefs();
        assert_eq!(ctx.max_volume, 150);
        assert!(ctx.drain_signals().contains(&MainCtxSignal::MaxVolumeChanged));
    }
}
