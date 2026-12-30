//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx.cpp`
//! (and its paired declarations from `modules/gui/qt/maininterface/mainctx.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/mainctx.cpp`
//! - Authors: Clément Stenac, Jean-Baptiste Kempf, Ilkka Ollakka, and VideoLAN AUTHORS
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later port)
//!
//! This module implements the Qt main interface context (`MainCtx`), window state
//! tracking (`WindowStateHolder`), side-panel and search/sort submodels, settings
//! persistence & preference synchronization, DPI-aware UI scaling, clipboard URL
//! batch parsing, MRL folder resolution, update-check fallback state handling,
//! and LibVLC interface callbacks in 100% safe, self-contained Rust.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Standard reference DPI used by VLC's Qt interface scale factor calculation (`96.0` DPI).
pub const VLC_REFERENCE_SCALE_FACTOR: f64 = 96.0;

/// Minimum user-configurable interface scale factor (`0.3`).
pub const MIN_INTF_USER_SCALE_FACTOR: f64 = 0.3;

/// Maximum user-configurable interface scale factor (`3.0`).
pub const MAX_INTF_USER_SCALE_FACTOR: f64 = 3.0;

/// Resolution multiplier used to quantize `intfScaleFactor` before emitting change signals.
pub const INTF_SCALE_FACTOR_RESOLUTION: i32 = 100;

/// Client-side decoration border thickness in logical pixels (`CSDBorderSize()`).
pub const CSD_BORDER_SIZE: i32 = 10;

/// Day of the year after which the festive VLC cone icon may be shown (`QT_XMAS_JOKE_DAY` in `qt.hpp`).
pub const QT_XMAS_JOKE_DAY: u32 = 354;

/// Dynamic QML engine property name used for shared tooltips on Qt < 6.12.
pub const TOOLTIP_PROP_QT_LT_6_12: &str = "_q_QQuickToolTip";

/// Dynamic QML engine property name used for shared tooltips on Qt >= 6.12.
pub const TOOLTIP_PROP_QT_GE_6_12: &str = "_q_shared_QQuickToolTip";

/// Control visibility flags (`MainCtx` anonymous enum in `mainctx.hpp`).
pub mod controls_flags {
    pub const CONTROLS_VISIBLE: u32 = 0x1;
    pub const CONTROLS_HIDDEN: u32 = 0x2;
    pub const CONTROLS_ADVANCED: u32 = 0x4;
}

/// Auto-raise behavior flags (`qt-auto-raise` option).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AutoRaiseMode {
    #[default]
    Never = 0,
    Video = 1,
    Audio = 2,
    AudioVideo = 3,
}

impl AutoRaiseMode {
    pub const fn from_i32(v: i32) -> i32 {
        v
    }

    pub const fn allows_video(mask: i32) -> bool {
        mask != Self::Never as i32 && (mask & (Self::Video as i32)) != 0
    }

    pub const fn allows_audio(mask: i32) -> bool {
        mask != Self::Never as i32 && (mask & (Self::Audio as i32)) != 0
    }
}

/// Media library grouping mode (`MainCtx::Grouping`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum Grouping {
    #[default]
    None = 0,
    Name = 1,
    Folder = 2,
}

impl Grouping {
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Name,
            2 => Self::Folder,
            _ => Self::None,
        }
    }
}

/// Detected host operating system family (`MainCtx::OsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OsType {
    Windows,
    #[default]
    Unknown,
}

/// Bitflag values for active main interface display modes (`MainCtx::MainInterfaceMode`).
///
/// Priority order when multiple modes are enabled: `Minimal > Player > MainDisplay`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum MainInterfaceMode {
    #[default]
    Invalid = 0,
    MainDisplay = 1,
    Player = 2,
    Minimal = 4,
}

/// Bitmask wrapper corresponding to `QFlags<MainCtx::MainInterfaceMode>` (`MainInterfaceModes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MainInterfaceModes(pub u32);

impl Default for MainInterfaceModes {
    fn default() -> Self {
        Self(MainInterfaceMode::MainDisplay as u32)
    }
}

impl MainInterfaceModes {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_mode(mode: MainInterfaceMode) -> Self {
        Self(mode as u32)
    }

    pub const fn test_flag(self, mode: MainInterfaceMode) -> bool {
        let bits = mode as u32;
        if bits == 0 {
            self.0 == 0
        } else {
            (self.0 & bits) != 0
        }
    }

    pub fn set_flag(&mut self, mode: MainInterfaceMode, on: bool) {
        let bits = mode as u32;
        if on {
            self.0 |= bits;
        } else {
            self.0 &= !bits;
        }
    }

    /// Resolves the highest-priority active mode (`Minimal > Player > MainDisplay > Invalid`).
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

/// Window visibility state mirroring `QWindow::Visibility`.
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

/// Color scheme choice (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorScheme {
    #[default]
    System = 0,
    Day = 1,
    Night = 2,
}

impl ColorScheme {
    pub const fn from_index(index: i32) -> Self {
        match index {
            1 => Self::Day,
            2 => Self::Night,
            _ => Self::System,
        }
    }

    pub const fn to_qt_hint(self) -> QtColorSchemeHint {
        match self {
            Self::Day => QtColorSchemeHint::Light,
            Self::Night => QtColorSchemeHint::Dark,
            Self::System => QtColorSchemeHint::Unset,
        }
    }
}

/// Resolved platform style-hint color scheme (`Qt::ColorScheme` or `unsetColorScheme()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtColorSchemeHint {
    #[default]
    Unset,
    Light,
    Dark,
}

/// Side-panel notification badge state (`SidePanelCtx::BadgeType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BadgeType {
    #[default]
    None,
    Neutral,
    Positive,
    Negative,
}

/// Side panel context model (`SidePanelCtx` in `mainctx_submodels.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct SidePanelCtx {
    pub visible: bool,
    pub docked: bool,
    pub badge: BadgeType,
    /// Size in dp.
    pub width: f64,
}

impl Default for SidePanelCtx {
    fn default() -> Self {
        Self {
            visible: true,
            docked: false,
            badge: BadgeType::None,
            width: 120.0,
        }
    }
}

/// Search box state (`SearchCtx`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchCtx {
    pub pattern: String,
    pub available: bool,
}

/// Sort state (`SortCtx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortCtx {
    pub criteria: String,
    pub ascending: bool,
    pub available: bool,
}

impl Default for SortCtx {
    fn default() -> Self {
        Self {
            criteria: String::new(),
            ascending: false,
            available: false,
        }
    }
}

/// Requester source for `WindowStateHolder` reference-counted flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum WindowHoldSource {
    Interface = 1,
    Video = 2,
}

/// Tracks multi-source fullscreen and always-on-top locks on a window (`WindowStateHolder`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WindowStateHolder {
    pub fullscreen_counter: u32,
    pub on_top_counter: u32,
    pub is_fullscreen: bool,
    pub is_on_top: bool,
    pub has_platform_handle: bool,
}

impl WindowStateHolder {
    pub fn new(has_platform_handle: bool) -> Self {
        Self {
            has_platform_handle,
            ..Self::default()
        }
    }

    /// Mirrors `WindowStateHolder::holdFullscreen`.
    pub fn hold_fullscreen(&mut self, source: WindowHoldSource, hold: bool) -> bool {
        let bit = source as u32;
        if hold {
            self.fullscreen_counter |= bit;
        } else {
            self.fullscreen_counter &= !bit;
        }
        self.is_fullscreen = self.fullscreen_counter != 0;
        self.is_fullscreen
    }

    /// Mirrors `WindowStateHolder::holdOnTop`.
    ///
    /// On Windows without a platform window handle, upstream returns `false` early
    /// without mutating the stored `__windowOnTop` counter property.
    pub fn hold_on_top(
        &mut self,
        source: WindowHoldSource,
        hold: bool,
        enforce_handle_check: bool,
    ) -> bool {
        let mut next_counter = self.on_top_counter;
        let bit = source as u32;
        if hold {
            next_counter |= bit;
        } else {
            next_counter &= !bit;
        }

        if enforce_handle_check && !self.has_platform_handle {
            return false;
        }

        self.on_top_counter = next_counter;
        self.is_on_top = self.on_top_counter != 0;
        self.is_on_top
    }
}

/// Player playback state relevant to `MainCtx::onWindowClose`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Playing,
    Paused,
    Stopping,
}

/// Update-check status (`UpdateModel::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UpdateStatus {
    #[default]
    Unchecked,
    Checking,
    UpToDate,
    NeedUpdate,
    Failed,
}

/// State tracked for `MainCtx::getUpdateModel()` legacy fallback dialog checks.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UpdateModelState {
    pub explicit_check: bool,
    pub status: UpdateStatus,
    pub status_on_acknowledgment: UpdateStatus,
    pub modern_pane_ready: bool,
    pub modern_button_ready: bool,
    pub compositor_available: bool,
}

/// Outcome of `MainCtx::evaluate_update_status_change`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpdateDialogAction {
    None,
    OpenLegacyDialogForcedShow,
    OpenLegacyDialogDefault,
}

/// Dialog requests corresponding to `DialogsProvider` (`THEDP`) / `pf_show_dialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IntfDialogKind {
    PopupMenu,
    FirstRun,
    OpenUrl,
    UpdateDefault,
    UpdateShow,
}

/// Signals and asynchronous actions emitted by `MainCtx`.
#[derive(Debug, Clone, PartialEq)]
pub enum MainCtxSignal {
    FullscreenInterfaceToggled(bool),
    SetInterfaceVisible { visible: bool, request_activate: bool },
    SetInterfaceFullScreen(bool),
    ToggleWindowVisibility { request_activate: bool },
    AskToQuit,
    AskShow,
    AskBoss,
    AskRaise,
    PlayerPlaylistWidthChanged(f64),
    InterfaceAlwaysOnTopChanged(bool),
    HasEmbededVideoChanged(bool),
    ShowRemainingTimeChanged(bool),
    GridViewChanged(bool),
    GroupingChanged(Grouping),
    AlbumSectionsChanged(bool),
    LyricsModeChanged(bool),
    UseClientSideDecorationChanged,
    HasToolbarMenuChanged,
    IntfScaleFactorChanged,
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
    BgConeToggled,
    WindowSupportExtendedFrameChanged,
    WindowExtendedMarginChanged(u32),
    ArtistAlbumsWidthChanged(f64),
    MainInterfaceModesChanged(MainInterfaceModes),
    UsingTouchChanged,
    PlayqueuePanelDockedChanged(bool),
    PlayqueuePanelVisibleChanged(bool),
    PlayqueuePanelWidthChanged(f64),
    NavigationPanelVisibleChanged(bool),
    NavigationPanelWidthChanged(f64),
    ColorSchemeHintChanged(QtColorSchemeHint),
    ShowDialog { kind: IntfDialogKind, arg: bool },
    ReloadMediaLibrary,
    HotkeyPressed(i64),
    EnqueueMrl { mrl: String, start: bool },
    StopPlaybackRequested,
}

/// Typed setting value stored in the Qt `QSettings` abstraction.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
}

impl SettingValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Int(i) => Some(*i != 0),
            Self::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            },
            Self::Float(_) => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Int(i) => i32::try_from(*i).ok(),
            Self::Float(f) => Some(*f as i32),
            Self::String(s) => s.trim().parse::<i32>().ok(),
            Self::Bool(b) => Some(i32::from(*b)),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(f) => Some(*f),
            Self::Int(i) => Some(*i as f64),
            Self::String(s) => s.trim().parse::<f64>().ok(),
            Self::Bool(_) => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// In-memory key-value store modeling Qt `QSettings` and LibVLC variables/options.
#[derive(Debug, Clone, Default)]
pub struct ConfigStore {
    pub settings: BTreeMap<String, SettingValue>,
    pub vlc_options: BTreeMap<String, VlcValue>,
    pub vlc_vars: BTreeMap<String, VlcValue>,
}

impl ConfigStore {
    pub fn set_setting(&mut self, key: impl Into<String>, value: SettingValue) {
        self.settings.insert(key.into(), value);
    }

    pub fn remove_setting(&mut self, key: &str) {
        self.settings.remove(key);
    }

    pub fn remove_group(&mut self, group_prefix: &str) {
        let prefix = format!("{group_prefix}/");
        self.settings.retain(|k, _| !k.starts_with(&prefix) && k != group_prefix);
    }

    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        self.settings
            .get(key)
            .and_then(SettingValue::as_bool)
            .unwrap_or(default)
    }

    pub fn setting_i32(&self, key: &str, default: i32) -> i32 {
        self.settings
            .get(key)
            .and_then(SettingValue::as_i32)
            .unwrap_or(default)
    }

    pub fn setting_f64(&self, key: &str, default: f64) -> f64 {
        self.settings
            .get(key)
            .and_then(SettingValue::as_f64)
            .unwrap_or(default)
    }

    pub fn setting_string(&self, key: &str, default: &str) -> String {
        self.settings
            .get(key)
            .and_then(SettingValue::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| default.to_owned())
    }

    pub fn inherit_bool(&self, name: &str, default: bool) -> bool {
        match self.vlc_options.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => default,
        }
    }

    pub fn inherit_int(&self, name: &str, default: i32) -> i32 {
        match self.vlc_options.get(name) {
            Some(VlcValue::Int(i)) => i32::try_from(*i).unwrap_or(default),
            Some(VlcValue::Bool(b)) => i32::from(*b),
            _ => default,
        }
    }

    pub fn inherit_float(&self, name: &str, default: f32) -> f32 {
        match self.vlc_options.get(name) {
            Some(VlcValue::Float(f)) => *f,
            Some(VlcValue::Int(i)) => *i as f32,
            _ => default,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vlc_options.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn put_int(&mut self, name: impl Into<String>, val: i64) {
        self.vlc_options.insert(name.into(), VlcValue::Int(val));
    }

    pub fn set_var_int(&mut self, name: impl Into<String>, val: i64) {
        self.vlc_vars.insert(name.into(), VlcValue::Int(val));
    }
}

/// Clipboard MIME payload inspected by `MainCtx::paste_from_clipboard`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardPayload {
    pub urls: Vec<String>,
    pub text: String,
    pub has_text: bool,
}

/// Result of inspecting clipboard contents before user confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardInspectResult {
    NothingToPaste,
    OpenUrlDialog,
    PromptMultiLine { placeholder: String },
}

/// Runtime environment descriptors injected into `MainCtx` construction.
#[derive(Debug, Clone, PartialEq)]
pub struct MainCtxInitEnv {
    pub playlist_count: usize,
    pub os_name: OsType,
    pub os_version: i32,
    pub platform_name: String,
    pub has_medialibrary: bool,
    pub systray_available: bool,
    pub home_dir: String,
    pub vlm_enabled: bool,
    pub logical_dpi: Option<f64>,
    pub compositor_is_dummy: bool,
    pub compositor_supports_fractional_pos: bool,
}

impl Default for MainCtxInitEnv {
    fn default() -> Self {
        Self {
            playlist_count: 0,
            os_name: OsType::Unknown,
            os_version: 0,
            platform_name: String::new(),
            has_medialibrary: false,
            systray_available: false,
            home_dir: String::new(),
            vlm_enabled: false,
            logical_dpi: None,
            compositor_is_dummy: false,
            compositor_supports_fractional_pos: true,
        }
    }
}

/// Pure-Rust port of `MainCtx` (`modules/gui/qt/maininterface/mainctx.cpp`).
#[derive(Debug, Clone)]
pub struct MainCtx {
    pub config: ConfigStore,
    pub signals: Vec<MainCtxSignal>,

    // Submodels
    pub sort: SortCtx,
    pub search: SearchCtx,
    pub playqueue_panel: SidePanelCtx,
    pub navigation_panel: SidePanelCtx,

    // Color scheme & OS metadata
    pub color_scheme_index: i32,
    pub os_name: OsType,
    pub os_version: i32,

    // Flags & UI state
    pub has_embeded_video: bool,
    pub show_remaining_time: bool,
    pub intf_user_scale_factor: f64,
    pub intf_scale_factor: f64,
    pub notification_setting: i32,
    pub hide_after_creation: bool,
    pub systray_active: bool,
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
    pub bg_cone: bool,
    pub window_support_extended_frame: bool,
    pub window_extended_margin: u32,
    pub vlm_enabled: bool,
    pub preferences_reset_pending: bool,
    pub has_video_output: bool,
    pub waiting_stop_to_quit: bool,
    pub compositor_is_dummy: bool,
    pub compositor_supports_fractional_pos: bool,
    pub logical_dpi: Option<f64>,
    pub update_model: Option<UpdateModelState>,
    pub attached_tooltip_prop: Option<&'static str>,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            config: ConfigStore::default(),
            signals: Vec::new(),
            sort: SortCtx::default(),
            search: SearchCtx::default(),
            playqueue_panel: SidePanelCtx::default(),
            navigation_panel: SidePanelCtx::default(),
            color_scheme_index: 0,
            os_name: OsType::Unknown,
            os_version: 0,
            has_embeded_video: false,
            show_remaining_time: false,
            intf_user_scale_factor: 1.0,
            intf_scale_factor: 1.0,
            notification_setting: 0,
            hide_after_creation: false,
            systray_active: false,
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
            main_interface_modes: MainInterfaceModes::default(),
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
            bg_cone: true,
            window_support_extended_frame: false,
            window_extended_margin: 0,
            vlm_enabled: false,
            preferences_reset_pending: false,
            has_video_output: false,
            waiting_stop_to_quit: false,
            compositor_is_dummy: false,
            compositor_supports_fractional_pos: true,
            logical_dpi: None,
            update_model: None,
            attached_tooltip_prop: None,
        }
    }
}

impl fmt::Display for MainInterfaceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => f.write_str("invalid"),
            Self::MainDisplay => f.write_str("main-display"),
            Self::Player => f.write_str("player"),
            Self::Minimal => f.write_str("minimal"),
        }
    }
}

impl MainCtx {
    /// Constructs and initializes a `MainCtx`, mirroring `MainCtx::MainCtx(qt_intf_t *)`.
    pub fn new(config: ConfigStore, env: MainCtxInitEnv) -> Self {
        let mut ctx = Self {
            config,
            os_name: env.os_name,
            os_version: env.os_version,
            has_medialibrary: env.has_medialibrary,
            vlm_enabled: env.vlm_enabled,
            logical_dpi: env.logical_dpi,
            compositor_is_dummy: env.compositor_is_dummy,
            compositor_supports_fractional_pos: env.compositor_supports_fractional_pos,
            has_wayland: env.platform_name.to_ascii_lowercase().starts_with("wayland"),
            ..Self::default()
        };

        if ctx.config.inherit_bool("playlist-autostart", false) && env.playlist_count > 0 {
            ctx.main_interface_modes
                .set_flag(MainInterfaceMode::Player, true);
        }

        ctx.load_prefs(false);
        ctx.load_from_settings_impl(false);

        let home_url = if env.home_dir.is_empty() {
            String::new()
        } else {
            local_path_to_file_url(&env.home_dir)
        };
        ctx.dialog_filepath = ctx.config.setting_string("filedialog-path", &home_url);

        ctx.init_systray(env.systray_available);

        if ctx.config.inherit_bool("qt-privacy-ask", false) {
            ctx.signals.push(MainCtxSignal::ShowDialog {
                kind: IntfDialogKind::FirstRun,
                arg: false,
            });
        } else if ctx.has_medialibrary {
            ctx.signals.push(MainCtxSignal::ReloadMediaLibrary);
        }

        ctx.initial_effective_main_interface_mode = ctx.get_effective_main_interface_mode();
        ctx
    }

    /// Mirrors `MainCtx::~MainCtx()` state persistence and reset cleanup.
    pub fn save_state_on_destroy(&mut self) {
        if !self.preferences_reset_pending {
            self.config.set_setting(
                "MainWindow/ShowRemainingTime",
                SettingValue::Bool(self.show_remaining_time),
            );
            self.config.set_setting(
                "MainWindow/interface-scale",
                SettingValue::String(self.intf_user_scale_factor.to_string()),
            );
            self.config.set_setting(
                "MainWindow/playqueue-panel-docked",
                SettingValue::Bool(self.playqueue_panel.docked),
            );
            self.config.set_setting(
                "MainWindow/playqueue-panel-visible",
                SettingValue::Bool(self.playqueue_panel.visible),
            );
            self.config.set_setting(
                "MainWindow/playqueue-panel-width",
                SettingValue::String(self.playqueue_panel.width.to_string()),
            );
            self.config.set_setting(
                "MainWindow/navigation-panel-visible",
                SettingValue::Bool(self.navigation_panel.visible),
            );
            self.config.set_setting(
                "MainWindow/navigation-panel-width",
                SettingValue::String(self.navigation_panel.width.to_string()),
            );
            self.config.set_setting(
                "MainWindow/player-playlist-width",
                SettingValue::String(self.player_playlist_width.to_string()),
            );
            self.config.set_setting(
                "MainWindow/artist-albums-width",
                SettingValue::String(self.artist_albums_width.to_string()),
            );
            self.config
                .set_setting("MainWindow/grid-view", SettingValue::Bool(self.grid_view));
            self.config.set_setting(
                "MainWindow/grouping",
                SettingValue::Int(self.grouping as i64),
            );
            self.config.set_setting(
                "MainWindow/color-scheme-index",
                SettingValue::Int(i64::from(self.color_scheme_index)),
            );
            self.config.set_setting(
                "MainWindow/album-sections",
                SettingValue::Bool(self.album_sections),
            );
            self.config
                .set_setting("MainWindow/lyrics-mode", SettingValue::Bool(self.lyrics_mode));
        } else {
            self.config.remove_group("MainWindow");
        }

        if !self.preferences_reset_pending && self.config.inherit_bool("save-recentplay", true) {
            self.config.set_setting(
                "filedialog-path",
                SettingValue::String(self.dialog_filepath.clone()),
            );
        } else {
            self.config.remove_setting("filedialog-path");
        }
    }

    pub fn take_signals(&mut self) -> Vec<MainCtxSignal> {
        std::mem::take(&mut self.signals)
    }

    pub fn has_vlm(&self) -> bool {
        self.vlm_enabled
    }

    /// Mirrors `MainCtx::useClientSideDecoration()`: `!m_windowTitlebar`.
    pub fn use_client_side_decoration(&self) -> bool {
        !self.window_titlebar
    }

    pub fn has_firstrun(&self) -> bool {
        self.config.inherit_bool("qt-privacy-ask", false)
    }

    pub fn csd_border_size(&self) -> i32 {
        CSD_BORDER_SIZE
    }

    pub fn set_use_global_shortcuts(&mut self, use_shortcuts: bool) {
        if self.use_global_shortcuts == use_shortcuts {
            return;
        }
        self.use_global_shortcuts = use_shortcuts;
        self.signals
            .push(MainCtxSignal::UseGlobalShortcutsChanged(use_shortcuts));
    }

    pub fn set_window_support_extended_frame(&mut self, support: bool) {
        if self.window_support_extended_frame == support {
            return;
        }
        self.window_support_extended_frame = support;
        self.signals
            .push(MainCtxSignal::WindowSupportExtendedFrameChanged);
    }

    pub fn set_window_extended_margin(&mut self, margin: u32) {
        if self.window_extended_margin == margin {
            return;
        }
        self.window_extended_margin = margin;
        self.signals
            .push(MainCtxSignal::WindowExtendedMarginChanged(margin));
    }

    /// Mirrors `MainCtx::loadPrefs(bool callSignals)`.
    pub fn load_prefs(&mut self, call_signals: bool) {
        let minimal_mode = self.config.inherit_bool("qt-minimal-view", false);
        self.set_minimal_view(minimal_mode);

        let bg_cone = self.config.inherit_bool("qt-bgcone", self.bg_cone);
        if bg_cone != self.bg_cone {
            self.bg_cone = bg_cone;
            if call_signals {
                self.signals.push(MainCtxSignal::BgConeToggled);
            }
        }

        let on_top = self
            .config
            .inherit_bool("video-on-top", self.interface_on_top);
        if on_top != self.interface_on_top {
            self.interface_on_top = on_top;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::InterfaceAlwaysOnTopChanged(on_top));
            }
        }

        let has_toolbar_menu = self
            .config
            .inherit_bool("qt-menubar", self.has_toolbar_menu);
        if has_toolbar_menu != self.has_toolbar_menu {
            self.has_toolbar_menu = has_toolbar_menu;
            if call_signals {
                self.signals.push(MainCtxSignal::HasToolbarMenuChanged);
            }
        }

        let window_titlebar = self
            .config
            .inherit_bool("qt-titlebar", self.window_titlebar);
        if window_titlebar != self.window_titlebar {
            self.window_titlebar = window_titlebar;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::UseClientSideDecorationChanged);
            }
        }

        let smooth_scroll = self
            .config
            .inherit_bool("qt-smooth-scrolling", self.smooth_scroll);
        if smooth_scroll != self.smooth_scroll {
            self.smooth_scroll = smooth_scroll;
            if call_signals {
                self.signals.push(MainCtxSignal::SmoothScrollChanged);
            }
        }

        let max_volume = self.config.inherit_int("qt-max-volume", self.max_volume);
        if max_volume != self.max_volume {
            self.max_volume = max_volume;
            if call_signals {
                self.signals.push(MainCtxSignal::MaxVolumeChanged);
            }
        }

        let pin_video_controls = self
            .config
            .inherit_bool("qt-pin-controls", self.pin_video_controls);
        if pin_video_controls != self.pin_video_controls {
            self.pin_video_controls = pin_video_controls;
            if call_signals {
                self.signals.push(MainCtxSignal::PinVideoControlsChanged);
            }
        }

        let pin_opacity = self.config.inherit_float("qt-fs-opacity", self.pin_opacity);
        if pin_opacity != self.pin_opacity {
            self.pin_opacity = pin_opacity;
            if call_signals {
                self.signals.push(MainCtxSignal::PinOpacityChanged);
            }
        }

        let safe_area = self.config.inherit_float("qt-safe-area", self.safe_area);
        if safe_area != self.safe_area {
            self.safe_area = safe_area;
            if call_signals {
                self.signals.push(MainCtxSignal::SafeAreaChanged);
            }
        }

        let mouse_hide_timeout = self
            .config
            .inherit_int("mouse-hide-timeout", self.mouse_hide_timeout);
        if mouse_hide_timeout != self.mouse_hide_timeout {
            self.mouse_hide_timeout = mouse_hide_timeout;
            if call_signals {
                self.signals.push(MainCtxSignal::MouseHideTimeoutChanged);
            }
        }
    }

    /// Mirrors `MainCtx::loadFromSettingsImpl(bool callSignals)`.
    pub fn load_from_settings_impl(&mut self, call_signals: bool) {
        let pq_docked = self
            .config
            .setting_bool("MainWindow/playqueue-panel-docked", true);
        if pq_docked != self.playqueue_panel.docked {
            self.playqueue_panel.docked = pq_docked;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::PlayqueuePanelDockedChanged(pq_docked));
            }
        }

        let pq_visible = self
            .config
            .setting_bool("MainWindow/playqueue-panel-visible", false);
        if pq_visible != self.playqueue_panel.visible {
            self.playqueue_panel.visible = pq_visible;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::PlayqueuePanelVisibleChanged(pq_visible));
            }
        }

        let pq_width = self
            .config
            .setting_f64("MainWindow/playqueue-panel-width", 120.0);
        if pq_width != self.playqueue_panel.width {
            self.playqueue_panel.width = pq_width;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::PlayqueuePanelWidthChanged(pq_width));
            }
        }

        let nav_visible = self
            .config
            .setting_bool("MainWindow/navigation-panel-visible", true);
        if nav_visible != self.navigation_panel.visible {
            self.navigation_panel.visible = nav_visible;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::NavigationPanelVisibleChanged(nav_visible));
            }
        }

        let nav_width = self
            .config
            .setting_f64("MainWindow/navigation-panel-width", 120.0);
        if nav_width != self.navigation_panel.width {
            self.navigation_panel.width = nav_width;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::NavigationPanelWidthChanged(nav_width));
            }
        }

        let player_pl_width = self
            .config
            .setting_f64("MainWindow/player-playlist-width", 120.0);
        if player_pl_width != self.player_playlist_width {
            self.player_playlist_width = player_pl_width;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::PlayerPlaylistWidthChanged(player_pl_width));
            }
        }

        let artist_albums_width = self
            .config
            .setting_f64("MainWindow/artist-albums-width", 120.0);
        if artist_albums_width != self.artist_albums_width {
            self.artist_albums_width = artist_albums_width;
            if call_signals {
                self.signals.push(MainCtxSignal::ArtistAlbumsWidthChanged(
                    artist_albums_width,
                ));
            }
        }

        let grid_view = self.config.setting_bool("MainWindow/grid-view", true);
        if grid_view != self.grid_view {
            self.grid_view = grid_view;
            if call_signals {
                self.signals.push(MainCtxSignal::GridViewChanged(grid_view));
            }
        }

        let grouping = Grouping::from_i32(
            self.config
                .setting_i32("MainWindow/grouping", Grouping::None as i32),
        );
        if grouping != self.grouping {
            self.grouping = grouping;
            if call_signals {
                self.signals.push(MainCtxSignal::GroupingChanged(grouping));
            }
        }

        let show_remaining = self
            .config
            .setting_bool("MainWindow/ShowRemainingTime", false);
        if show_remaining != self.show_remaining_time {
            self.show_remaining_time = show_remaining;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::ShowRemainingTimeChanged(show_remaining));
            }
        }

        let album_sections = self.config.setting_bool("MainWindow/album-sections", true);
        if album_sections != self.album_sections {
            self.album_sections = album_sections;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::AlbumSectionsChanged(album_sections));
            }
        }

        let lyrics_mode = self.config.setting_bool("MainWindow/lyrics-mode", true);
        if lyrics_mode != self.lyrics_mode {
            self.lyrics_mode = lyrics_mode;
            if call_signals {
                self.signals
                    .push(MainCtxSignal::LyricsModeChanged(lyrics_mode));
            }
        }

        let color_scheme_index = self.config.setting_i32("MainWindow/color-scheme-index", 0);
        self.set_color_scheme_index(color_scheme_index);

        let mut user_scale = f64::from(self.config.inherit_float("qt-interface-scale", -1.0));
        if user_scale == -1.0 {
            user_scale = self.config.setting_f64("MainWindow/interface-scale", 1.0);
        }
        if self.intf_user_scale_factor != user_scale {
            self.intf_user_scale_factor = user_scale;
            self.update_intf_scale_factor();
        }
    }

    pub fn set_color_scheme_index(&mut self, index: i32) {
        if self.color_scheme_index == index {
            return;
        }
        self.color_scheme_index = index;
        let hint = ColorScheme::from_index(index).to_qt_hint();
        self.signals
            .push(MainCtxSignal::ColorSchemeHintChanged(hint));
    }

    pub fn reload_prefs(&mut self) {
        self.load_prefs(true);
    }

    pub fn reload_from_settings(&mut self) {
        self.load_from_settings_impl(true);
    }

    /// Mirrors `MainCtx::onInputChanged(bool hasInput)`.
    pub fn on_input_changed(&mut self, has_input: bool) {
        if !has_input {
            return;
        }
        let auto_raise = self
            .config
            .inherit_int("qt-auto-raise", AutoRaiseMode::Never as i32);
        if auto_raise == AutoRaiseMode::Never as i32 {
            return;
        }
        if self.has_video_output {
            if !AutoRaiseMode::allows_video(auto_raise) {
                return;
            }
        } else if !AutoRaiseMode::allows_audio(auto_raise) {
            return;
        }
        self.signals.push(MainCtxSignal::AskRaise);
    }

    /// Mirrors `MainCtx::onVOutChanged(bool video)`.
    pub fn on_vout_changed(&mut self, video: bool) {
        self.has_video_output = video;
        let auto_raise = self
            .config
            .inherit_int("qt-auto-raise", AutoRaiseMode::Never as i32);
        if video && AutoRaiseMode::allows_video(auto_raise) {
            self.signals.push(MainCtxSignal::AskRaise);
        }
    }

    /// Mirrors `MainCtx::sendVLCHotkey(int vlcHotkey)`.
    pub fn send_vlc_hotkey(&mut self, vlc_hotkey: i32) {
        let key = i64::from(vlc_hotkey);
        self.config.set_var_int("key-pressed", key);
        self.signals.push(MainCtxSignal::HotkeyPressed(key));
    }

    /// Mirrors `MainCtx::updateIntfScaleFactor()`.
    pub fn update_intf_scale_factor(&mut self) {
        let new_value = match self.logical_dpi {
            Some(dpi) => self.intf_user_scale_factor * dpi / VLC_REFERENCE_SCALE_FACTOR,
            None => self.intf_user_scale_factor,
        };

        let cur_quantized = (self.intf_scale_factor * f64::from(INTF_SCALE_FACTOR_RESOLUTION)) as i32;
        let new_quantized = (new_value * f64::from(INTF_SCALE_FACTOR_RESOLUTION)) as i32;
        if cur_quantized == new_quantized {
            return;
        }

        self.intf_scale_factor = new_value;
        self.signals.push(MainCtxSignal::IntfScaleFactorChanged);
    }

    pub fn on_window_visibility_changed(&mut self, visibility: WindowVisibility) {
        self.window_visibility = visibility;
    }

    pub fn set_has_acrylic_surface(&mut self, v: bool) {
        if self.has_acrylic_surface == v {
            return;
        }
        self.has_acrylic_surface = v;
        self.signals.push(MainCtxSignal::HasAcrylicSurfaceChanged(v));
    }

    pub fn increment_intf_user_scale_factor(&mut self, increment: bool) {
        if increment {
            self.set_intf_user_scale_factor(self.intf_user_scale_factor + 0.1);
        } else {
            self.set_intf_user_scale_factor(self.intf_user_scale_factor - 0.1);
        }
    }

    pub fn set_intf_user_scale_factor(&mut self, new_value: f64) {
        let bounded = bound_scale_factor(
            new_value,
            MIN_INTF_USER_SCALE_FACTOR,
            MAX_INTF_USER_SCALE_FACTOR,
        );
        if fuzzy_compare_f64(bounded, self.intf_user_scale_factor) {
            return;
        }
        self.intf_user_scale_factor = bounded;
        self.update_intf_scale_factor();
    }

    pub fn set_has_toolbar_menu(&mut self, has_toolbar_menu: bool) {
        if self.has_toolbar_menu == has_toolbar_menu {
            return;
        }
        self.has_toolbar_menu = has_toolbar_menu;
        self.config
            .put_int("qt-menubar", i64::from(has_toolbar_menu));
        self.signals.push(MainCtxSignal::HasToolbarMenuChanged);
    }

    pub fn set_pin_video_controls(&mut self, pin_video_controls: bool) {
        if self.pin_video_controls == pin_video_controls {
            return;
        }
        self.pin_video_controls = pin_video_controls;
        self.signals.push(MainCtxSignal::PinVideoControlsChanged);
    }

    pub fn set_pin_opacity(&mut self, pin_opacity: f32) {
        if self.pin_opacity == pin_opacity {
            return;
        }
        self.pin_opacity = pin_opacity;
        self.signals.push(MainCtxSignal::PinOpacityChanged);
    }

    fn init_systray(&mut self, systray_available: bool) {
        let mut systray_wanted = self.config.inherit_bool("qt-system-tray", false);
        if self.config.inherit_bool("qt-start-minimized", false) && systray_available {
            systray_wanted = true;
            self.hide_after_creation = true;
        }
        self.systray_active = systray_available && systray_wanted;
    }

    /// Mirrors `MainCtx::folderMRL(const QString &fileMRL)` and `folderMRL(const QUrl &fileMRL)`.
    pub fn folder_mrl(file_mrl: &str) -> Option<String> {
        let trimmed = file_mrl.trim();
        if trimmed.is_empty() {
            return None;
        }

        let local_path = if let Some(rest) = trimmed.strip_prefix("file://") {
            // Handle `file:///C:/...` and `file:///home/...`
            if rest.starts_with('/') && rest.as_bytes().get(2) == Some(&b':') {
                &rest[1..]
            } else if rest.starts_with('/') {
                rest
            } else {
                // UNC or host-qualified file URL (`file://host/share/file`)
                rest
            }
        } else if !trimmed.contains("://") {
            trimmed
        } else {
            return None;
        };

        let parent = parent_dir_str(local_path)?;
        Some(local_path_to_file_url(&parent))
    }

    pub fn set_player_playlist_width(&mut self, factor: f64) {
        if factor > 0.0 {
            self.player_playlist_width = factor;
            self.signals
                .push(MainCtxSignal::PlayerPlaylistWidthChanged(factor));
        }
    }

    pub fn set_bg_cone(&mut self, bg_cone: bool) {
        if self.bg_cone == bg_cone {
            return;
        }
        self.bg_cone = bg_cone;
        self.signals.push(MainCtxSignal::BgConeToggled);
    }

    pub fn set_minimal_view(&mut self, enable: bool) {
        if self
            .main_interface_modes
            .test_flag(MainInterfaceMode::Minimal)
            == enable
        {
            return;
        }
        self.main_interface_modes
            .set_flag(MainInterfaceMode::Minimal, enable);
        self.signals
            .push(MainCtxSignal::MainInterfaceModesChanged(self.main_interface_modes));
    }

    pub fn set_player_view(&mut self, enable: bool) {
        if self
            .main_interface_modes
            .test_flag(MainInterfaceMode::Player)
            == enable
        {
            return;
        }
        self.main_interface_modes
            .set_flag(MainInterfaceMode::Player, enable);
        self.signals
            .push(MainCtxSignal::MainInterfaceModesChanged(self.main_interface_modes));
    }

    pub fn set_show_remaining_time(&mut self, show: bool) {
        self.show_remaining_time = show;
        self.signals
            .push(MainCtxSignal::ShowRemainingTimeChanged(show));
    }

    pub fn set_grid_view(&mut self, as_grid: bool) {
        self.grid_view = as_grid;
        self.signals.push(MainCtxSignal::GridViewChanged(as_grid));
    }

    pub fn set_grouping(&mut self, grouping: Grouping) {
        self.grouping = grouping;
        self.signals.push(MainCtxSignal::GroupingChanged(grouping));
    }

    pub fn set_album_sections(&mut self, enabled: bool) {
        if self.album_sections == enabled {
            return;
        }
        self.album_sections = enabled;
        self.signals
            .push(MainCtxSignal::AlbumSectionsChanged(enabled));
    }

    pub fn set_lyrics_mode(&mut self, enabled: bool) {
        if self.lyrics_mode == enabled {
            return;
        }
        self.lyrics_mode = enabled;
        self.signals.push(MainCtxSignal::LyricsModeChanged(enabled));
    }

    pub fn set_interface_always_on_top(&mut self, on_top: bool) {
        if self.interface_on_top == on_top {
            return;
        }
        self.interface_on_top = on_top;
        self.signals
            .push(MainCtxSignal::InterfaceAlwaysOnTopChanged(on_top));
    }

    pub fn set_has_embeded_video(&mut self, has_embeded: bool) {
        if self.has_embeded_video == has_embeded {
            return;
        }
        self.has_embeded_video = has_embeded;
        self.signals
            .push(MainCtxSignal::HasEmbededVideoChanged(has_embeded));
    }

    /// Mirrors `MainCtx::onWindowClose(QWindow *)`.
    pub fn on_window_close(&mut self) {
        if self.has_video_output {
            self.waiting_stop_to_quit = true;
            self.signals.push(MainCtxSignal::StopPlaybackRequested);
        } else {
            self.signals.push(MainCtxSignal::AskToQuit);
        }
    }

    /// Handles `PlayerController::playingStateChanged` after `on_window_close`.
    pub fn on_playing_state_changed(&mut self, state: PlayingState) {
        if self.waiting_stop_to_quit && state == PlayingState::Stopped {
            self.waiting_stop_to_quit = false;
            self.signals.push(MainCtxSignal::AskToQuit);
        }
    }

    pub fn toggle_toolbar_menu(&mut self) {
        self.set_has_toolbar_menu(!self.has_toolbar_menu);
    }

    pub fn toggle_interface_full_screen(&mut self) {
        let enter_fullscreen = self.window_visibility != WindowVisibility::FullScreen;
        self.signals
            .push(MainCtxSignal::SetInterfaceFullScreen(enter_fullscreen));
    }

    pub fn emit_boss(&mut self) {
        self.signals.push(MainCtxSignal::AskBoss);
    }

    pub fn emit_show(&mut self) {
        self.signals.push(MainCtxSignal::AskShow);
    }

    pub fn emit_raise(&mut self) {
        self.signals.push(MainCtxSignal::AskRaise);
    }

    /// First stage of `MainCtx::pasteFromClipboard()`: selects clipboard MIME data
    /// (X11 selection when it contains URLs, otherwise primary clipboard) and builds
    /// the multiline placeholder or single-URL dialog trigger.
    pub fn inspect_clipboard(
        selection: Option<&ClipboardPayload>,
        clipboard: Option<&ClipboardPayload>,
    ) -> ClipboardInspectResult {
        let mime = match selection {
            Some(sel) if !sel.urls.is_empty() => sel,
            _ => match clipboard {
                Some(cb) => cb,
                None => return ClipboardInspectResult::NothingToPaste,
            },
        };

        if mime.urls.len() > 1 || mime.text.contains('\n') {
            let placeholder = if mime.urls.is_empty() {
                mime.text.clone()
            } else {
                mime.urls.join("\n")
            };
            ClipboardInspectResult::PromptMultiLine { placeholder }
        } else if mime.urls.len() == 1 || mime.has_text {
            ClipboardInspectResult::OpenUrlDialog
        } else {
            ClipboardInspectResult::NothingToPaste
        }
    }

    /// Applies confirmed multiline clipboard paste text (`QInputDialog::getMultiLineText` accepted)
    /// or single-URL dialog trigger.
    pub fn apply_clipboard_paste(
        &mut self,
        selection: Option<&ClipboardPayload>,
        clipboard: Option<&ClipboardPayload>,
        confirmed_multiline_text: Option<&str>,
    ) -> bool {
        match Self::inspect_clipboard(selection, clipboard) {
            ClipboardInspectResult::PromptMultiLine { .. } => {
                let Some(accepted) = confirmed_multiline_text else {
                    return false;
                };
                for line in accepted.split('\n') {
                    if !line.is_empty() {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            self.signals.push(MainCtxSignal::EnqueueMrl {
                                mrl: trimmed.to_owned(),
                                start: false,
                            });
                        }
                    }
                }
                true
            }
            ClipboardInspectResult::OpenUrlDialog => {
                self.signals.push(MainCtxSignal::ShowDialog {
                    kind: IntfDialogKind::OpenUrl,
                    arg: false,
                });
                true
            }
            ClipboardInspectResult::NothingToPaste => false,
        }
    }

    pub fn acrylic_active(&self) -> bool {
        self.acrylic_active
    }

    pub fn set_acrylic_active(&mut self, new_acrylic_active: bool) {
        if self.acrylic_active == new_acrylic_active {
            return;
        }
        self.acrylic_active = new_acrylic_active;
        self.signals.push(MainCtxSignal::AcrylicActiveChanged);
    }

    pub fn prefer_hotkeys(&self) -> bool {
        self.prefer_hotkeys
    }

    pub fn set_prefer_hotkeys(&mut self, enable: bool) {
        if self.prefer_hotkeys == enable {
            return;
        }
        self.prefer_hotkeys = enable;
        self.signals.push(MainCtxSignal::PreferHotkeysChanged);
    }

    pub fn video_surface_can_have_fractional_position(&self) -> bool {
        if self.compositor_is_dummy {
            return true;
        }
        self.compositor_supports_fractional_pos
    }

    pub fn setting_value(&self, key: &str) -> Option<&SettingValue> {
        self.config.settings.get(key)
    }

    pub fn set_setting_value(&mut self, key: impl Into<String>, value: SettingValue) {
        self.config.set_setting(key, value);
    }

    /// Resolves the internal `QQmlEngine` tooltip property name for the given Qt version.
    pub fn tooltip_property_name(qt_major: u8, qt_minor: u8, qt_patch: u8) -> &'static str {
        let ver = qt_version_check(qt_major, qt_minor, qt_patch);
        if ver < qt_version_check(6, 12, 0) {
            TOOLTIP_PROP_QT_LT_6_12
        } else {
            TOOLTIP_PROP_QT_GE_6_12
        }
    }

    pub fn set_attached_tool_tip(&mut self, qt_major: u8, qt_minor: u8, qt_patch: u8) {
        self.attached_tooltip_prop = Some(Self::tooltip_property_name(qt_major, qt_minor, qt_patch));
    }

    pub fn volume_slider_colors(&self) -> String {
        self.config
            .inherit_string("qt-slider-colours")
            .unwrap_or("")
            .to_owned()
    }

    pub fn get_effective_main_interface_mode(&self) -> MainInterfaceMode {
        self.main_interface_modes.effective_mode()
    }

    /// Mirrors `MainCtx::dp(double px, double scale)`: `std::round(px * scale)`.
    pub fn dp_scaled(px: f64, scale: f64) -> f64 {
        (px * scale).round()
    }

    /// Mirrors `MainCtx::dp(double px) const`.
    pub fn dp(&self, px: f64) -> f64 {
        Self::dp_scaled(px, self.intf_scale_factor)
    }

    /// Mirrors `MainCtx::useXmasCone() const`, parameterized by 1-based day-of-year (`1..=366`).
    pub fn use_xmas_cone(&self, day_of_year: u32) -> bool {
        day_of_year >= QT_XMAS_JOKE_DAY && self.config.inherit_bool("qt-icon-change", false)
    }

    pub fn artist_albums_width(&self) -> f64 {
        self.dp(self.artist_albums_width)
    }

    pub fn set_artist_albums_width(&mut self, new_artist_albums_width: f64) {
        let unscaled = new_artist_albums_width / self.intf_scale_factor;
        if fuzzy_compare_f64(self.artist_albums_width, unscaled) {
            return;
        }
        self.artist_albums_width = unscaled;
        let scaled = self.dp(self.artist_albums_width);
        self.signals
            .push(MainCtxSignal::ArtistAlbumsWidthChanged(scaled));
    }

    pub fn set_using_touch(&mut self, touch: bool) {
        if self.using_touch == touch {
            return;
        }
        self.using_touch = touch;
        self.signals.push(MainCtxSignal::UsingTouchChanged);
    }

    /// Mirrors the `UpdateModel::updateStatusChanged` handler in `MainCtx::getUpdateModel()`.
    pub fn evaluate_update_status_change(model: &UpdateModelState) -> UpdateDialogAction {
        let open_legacy = || {
            if model.compositor_available {
                if !model.modern_pane_ready && !model.modern_button_ready {
                    UpdateDialogAction::OpenLegacyDialogForcedShow
                } else {
                    UpdateDialogAction::None
                }
            } else {
                UpdateDialogAction::OpenLegacyDialogDefault
            }
        };

        if model.explicit_check {
            if model.status != UpdateStatus::Unchecked {
                open_legacy()
            } else {
                UpdateDialogAction::None
            }
        } else {
            if model.status == model.status_on_acknowledgment {
                return UpdateDialogAction::None;
            }
            match model.status {
                UpdateStatus::UpToDate | UpdateStatus::Unchecked | UpdateStatus::Checking => {
                    UpdateDialogAction::None
                }
                UpdateStatus::NeedUpdate | UpdateStatus::Failed => open_legacy(),
            }
        }
    }
}

/// Qt version packing helper mirroring `QT_VERSION_CHECK(major, minor, patch)`.
pub const fn qt_version_check(major: u8, minor: u8, patch: u8) -> u32 {
    ((major as u32) << 16) | ((minor as u32) << 8) | (patch as u32)
}

/// Callback port of `PopupMenuCB` (`intf-popupmenu`).
pub fn popup_menu_cb(
    new_val: &VlcValue,
    ctx: &mut MainCtx,
) -> VlcResult<()> {
    let show = match new_val {
        VlcValue::Bool(b) => *b,
        VlcValue::Int(i) => *i != 0,
        _ => return Err(VlcError::BadVar),
    };
    ctx.signals.push(MainCtxSignal::ShowDialog {
        kind: IntfDialogKind::PopupMenu,
        arg: show,
    });
    Ok(())
}

/// Callback port of `IntfShowCB` (`intf-toggle-fscontrol`).
pub fn intf_show_cb(ctx: &mut MainCtx) -> VlcResult<()> {
    ctx.emit_show();
    Ok(())
}

/// Callback port of `IntfRaiseMainCB` (`intf-show`).
pub fn intf_raise_main_cb(ctx: &mut MainCtx) -> VlcResult<()> {
    ctx.emit_raise();
    Ok(())
}

/// Callback port of `IntfBossCB` (`intf-boss`).
pub fn intf_boss_cb(ctx: &mut MainCtx) -> VlcResult<()> {
    ctx.emit_boss();
    Ok(())
}

fn fuzzy_compare_f64(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    (a - b).abs() * 1_000_000_000_000.0 <= a.abs().min(b.abs())
}

fn bound_scale_factor(value: f64, min: f64, max: f64) -> f64 {
    if value.is_nan() {
        return min;
    }
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

fn parent_dir_str(path: &str) -> Option<String> {
    let normalized = path.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    let idx = trimmed.rfind('/')?;
    if idx == 0 {
        Some("/".to_owned())
    } else if idx == 2 && trimmed.as_bytes().get(1) == Some(&b':') {
        // Windows drive root e.g. `C:/file.mkv` -> `C:/`
        Some(format!("{}/", &trimmed[..2]))
    } else {
        Some(trimmed[..idx].to_owned())
    }
}

fn local_path_to_file_url(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_mode_priority_and_scaling() {
        let mut modes = MainInterfaceModes::empty();
        assert_eq!(modes.effective_mode(), MainInterfaceMode::Invalid);

        modes.set_flag(MainInterfaceMode::MainDisplay, true);
        assert_eq!(modes.effective_mode(), MainInterfaceMode::MainDisplay);

        modes.set_flag(MainInterfaceMode::Player, true);
        assert_eq!(modes.effective_mode(), MainInterfaceMode::Player);

        modes.set_flag(MainInterfaceMode::Minimal, true);
        assert_eq!(modes.effective_mode(), MainInterfaceMode::Minimal);

        modes.set_flag(MainInterfaceMode::Minimal, false);
        assert_eq!(modes.effective_mode(), MainInterfaceMode::Player);

        let mut config = ConfigStore::default();
        config.vlc_options.insert("qt-interface-scale".into(), VlcValue::Float(-1.0));
        config.set_setting("MainWindow/interface-scale", SettingValue::Float(1.25));
        let env = MainCtxInitEnv {
            logical_dpi: Some(144.0),
            ..MainCtxInitEnv::default()
        };
        let mut ctx = MainCtx::new(config, env);
        // 1.25 * (144 / 96) = 1.875
        assert!((ctx.intf_scale_factor - 1.875).abs() < 1e-9);
        assert_eq!(ctx.dp(10.0), 19.0);

        // User scale factor clamps to [0.3, 3.0]
        ctx.set_intf_user_scale_factor(10.0);
        assert_eq!(ctx.intf_user_scale_factor, MAX_INTF_USER_SCALE_FACTOR);
        ctx.set_intf_user_scale_factor(0.05);
        assert_eq!(ctx.intf_user_scale_factor, MIN_INTF_USER_SCALE_FACTOR);
    }

    #[test]
    fn window_state_holder_refcounts() {
        let mut holder = WindowStateHolder::new(false);
        assert!(holder.hold_fullscreen(WindowHoldSource::Interface, true));
        assert!(holder.hold_fullscreen(WindowHoldSource::Video, true));
        // Releasing one source keeps fullscreen active
        assert!(holder.hold_fullscreen(WindowHoldSource::Interface, false));
        assert!(!holder.hold_fullscreen(WindowHoldSource::Video, false));

        // On Windows without platform handle, hold_on_top returns false early
        assert!(!holder.hold_on_top(WindowHoldSource::Video, true, true));
        assert_eq!(holder.on_top_counter, 0);

        holder.has_platform_handle = true;
        assert!(holder.hold_on_top(WindowHoldSource::Video, true, true));
        assert!(holder.hold_on_top(WindowHoldSource::Interface, true, true));
        assert!(holder.hold_on_top(WindowHoldSource::Video, false, true));
        assert!(!holder.hold_on_top(WindowHoldSource::Interface, false, true));
    }

    #[test]
    fn clipboard_folder_mrl_and_callbacks() {
        assert_eq!(
            MainCtx::folder_mrl("file:///home/user/videos/clip.mp4"),
            Some("file:///home/user/videos".to_owned())
        );
        assert_eq!(
            MainCtx::folder_mrl("file:///C:/Media/clip.mp4"),
            Some("file:///C:/Media".to_owned())
        );
        assert_eq!(MainCtx::folder_mrl("https://example.com/live.m3u8"), None);

        let mut ctx = MainCtx::default();
        let cb = ClipboardPayload {
            urls: vec![
                "https://example.com/1.mkv".into(),
                "https://example.com/2.mkv".into(),
            ],
            text: String::new(),
            has_text: false,
        };
        assert_eq!(
            MainCtx::inspect_clipboard(None, Some(&cb)),
            ClipboardInspectResult::PromptMultiLine {
                placeholder: "https://example.com/1.mkv\nhttps://example.com/2.mkv".into(),
            }
        );
        assert!(ctx.apply_clipboard_paste(
            None,
            Some(&cb),
            Some("  https://example.com/1.mkv \n\nhttps://example.com/2.mkv")
        ));
        let signals = ctx.take_signals();
        assert_eq!(
            signals,
            vec![
                MainCtxSignal::EnqueueMrl {
                    mrl: "https://example.com/1.mkv".into(),
                    start: false,
                },
                MainCtxSignal::EnqueueMrl {
                    mrl: "https://example.com/2.mkv".into(),
                    start: false,
                },
            ]
        );

        assert!(popup_menu_cb(&VlcValue::Bool(true), &mut ctx).is_ok());
        assert!(intf_show_cb(&mut ctx).is_ok());
        assert!(intf_boss_cb(&mut ctx).is_ok());
        assert!(intf_raise_main_cb(&mut ctx).is_ok());
        assert_eq!(ctx.take_signals().len(), 4);
    }

    #[test]
    fn settings_roundtrip_xmas_and_update_fallback() {
        let mut config = ConfigStore::default();
        config
            .vlc_options
            .insert("qt-icon-change".into(), VlcValue::Bool(true));
        config
            .vlc_options
            .insert("save-recentplay".into(), VlcValue::Bool(true));

        let mut ctx = MainCtx::new(config, MainCtxInitEnv::default());
        assert!(!ctx.use_xmas_cone(353));
        assert!(ctx.use_xmas_cone(354));
        assert_eq!(MainCtx::tooltip_property_name(6, 11, 2), TOOLTIP_PROP_QT_LT_6_12);
        assert_eq!(MainCtx::tooltip_property_name(6, 12, 0), TOOLTIP_PROP_QT_GE_6_12);

        ctx.set_show_remaining_time(true);
        ctx.set_grouping(Grouping::Folder);
        ctx.dialog_filepath = "file:///tmp/media".into();
        ctx.save_state_on_destroy();

        assert_eq!(
            ctx.config.setting_bool("MainWindow/ShowRemainingTime", false),
            true
        );
        assert_eq!(
            ctx.config.setting_i32("MainWindow/grouping", 0),
            Grouping::Folder as i32
        );
        assert_eq!(
            ctx.config.setting_string("filedialog-path", ""),
            "file:///tmp/media"
        );

        let update = UpdateModelState {
            explicit_check: false,
            status: UpdateStatus::NeedUpdate,
            status_on_acknowledgment: UpdateStatus::Unchecked,
            modern_pane_ready: false,
            modern_button_ready: false,
            compositor_available: true,
        };
        assert_eq!(
            MainCtx::evaluate_update_status_change(&update),
            UpdateDialogAction::OpenLegacyDialogForcedShow
        );
    }
}
