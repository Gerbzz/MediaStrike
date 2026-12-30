//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/windows/video/VLCVideoOutputProvider.m`
//! (and its companion header `modules/gui/macosx/windows/video/VLCVideoOutputProvider.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2012-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Manages macOS video output (`vout`) windows: borderless/wallpaper windows,
//! main library embedded video playback, detached aspect-ratio-retaining
//! windows, window cascading, float-on-top level management, fullscreen
//! transitions, keyboard backlight dimming, and end-of-playback view handling.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Notification & preference keys (VLCVideoOutputProvider.h / .m)
// ---------------------------------------------------------------------------

pub const VLC_WINDOW_SHOULD_UPDATE_LEVEL: &str = "VLCWindowShouldUpdateLevel";
pub const VLC_WINDOW_LEVEL_KEY: &str = "VLCWindowLevelKey";
pub const VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME: &str =
    "VLCWindowFloatOnTopChanged";
pub const VLC_WINDOW_FLOAT_ON_TOP_ENABLED_NOTIFICATION_KEY: &str =
    "VLCWindowFloatOnTopEnabled";
pub const VLC_PLAYBACK_END_VIEW_ENABLED_KEY: &str = "VLCPlaybackEndViewEnabled";

// ---------------------------------------------------------------------------
// Cocoa / CoreGraphics / VLC window constants
// ---------------------------------------------------------------------------

pub const NS_NORMAL_WINDOW_LEVEL: isize = 0;
pub const NS_FLOATING_WINDOW_LEVEL: isize = 3;
pub const NS_STATUS_WINDOW_LEVEL: isize = 25;
/// Equivalent to `CGWindowLevelForKey(kCGDesktopWindowLevelKey)`.
pub const CG_DESKTOP_WINDOW_LEVEL: isize = -2_147_483_623;

pub const VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT: f64 = 70.0;

pub const VLC_WINDOW_STATE_NORMAL: u32 = 0;
pub const VLC_WINDOW_STATE_ABOVE: u32 = 1 << 0;
pub const VLC_WINDOW_STATE_BELOW: u32 = 1 << 1;

pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;
pub const NS_VIEW_HEIGHT_SIZABLE: u32 = 1 << 4;

const CASCADE_STEP_X: f64 = 20.0;
const CASCADE_STEP_Y: f64 = 22.0;

/// Global interface startup flag mirroring `static atomic_bool b_intf_starting`.
static INTF_STARTING: AtomicBool = AtomicBool::new(false);

pub fn set_intf_starting(starting: bool) {
    INTF_STARTING.store(starting, Ordering::SeqCst);
}

pub fn is_intf_starting() -> bool {
    INTF_STARTING.load(Ordering::SeqCst)
}

// ---------------------------------------------------------------------------
// Geometry & Cocoa style / behavior primitives
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStyleMask(pub u32);

impl WindowStyleMask {
    pub const BORDERLESS: Self = Self(0);
    pub const TITLED: Self = Self(1 << 0);
    pub const CLOSABLE: Self = Self(1 << 1);
    pub const MINIATURIZABLE: Self = Self(1 << 2);
    pub const RESIZABLE: Self = Self(1 << 3);
    pub const FULL_SIZE_CONTENT_VIEW: Self = Self(1 << 15);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowCollectionBehavior(pub u32);

impl WindowCollectionBehavior {
    pub const DEFAULT: Self = Self(0);
    pub const CAN_JOIN_ALL_SPACES: Self = Self(1 << 0);
    pub const IGNORES_CYCLE: Self = Self(1 << 6);
    pub const TRANSIENT: Self = Self(1 << 3);
    pub const FULL_SCREEN_AUXILIARY: Self = Self(1 << 8);
    pub const CAN_JOIN_ALL_APPLICATIONS: Self = Self(1 << 9);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ApplicationActivationPolicy {
    #[default]
    Regular,
    Accessory,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    NsObject,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryMediaType {
    Unknown,
    Audio,
    Video,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoWindowKind {
    BorderlessWallpaper,
    BorderlessExtra,
    MainLibrary,
    Detached,
}

// ---------------------------------------------------------------------------
// Window configuration, vout view, and window handles
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindowHandle {
    pub id: u64,
    pub window_type: Option<VlcWindowType>,
    pub has_nsobject: bool,
    pub vout_id: Option<u64>,
    pub video_splitter: String,
    pub float_on_top_callback_registered: bool,
}

impl VlcWindowHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            window_type: None,
            has_nsobject: false,
            vout_id: Some(id),
            video_splitter: String::from("none"),
            float_on_top_callback_registered: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutViewHandle {
    pub vout_window_key: u64,
    pub vout_thread_id: Option<u64>,
    pub display_library_controls: bool,
    pub autoresizing_mask: u32,
    pub frame: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VideoWindow {
    pub id: u64,
    pub kind: VideoWindowKind,
    pub is_library_window: bool,
    pub is_aspect_ratio_retaining: bool,
    pub frame: Rect,
    pub screen_frame: Rect,
    pub min_size: Size,
    pub content_min_size: Size,
    pub native_video_size: Size,
    pub style_mask: WindowStyleMask,
    pub level: isize,
    pub collection_behavior: WindowCollectionBehavior,
    pub alpha_value: f32,
    pub background_black: bool,
    pub can_become_key_window: bool,
    pub can_become_main_window: bool,
    pub accepts_mouse_moved_events: bool,
    pub movable_by_window_background: bool,
    pub titlebar_appears_transparent: bool,
    pub video_title_bar_mode: bool,
    pub released_when_closed: bool,
    pub frame_autosave_name: String,
    pub has_active_video: bool,
    pub fullscreen: bool,
    pub in_fullscreen_transition: bool,
    pub window_should_exit_fullscreen_when_finished: bool,
    pub embedded_video_playback_active: bool,
    pub nonembedded: bool,
    pub ordered_back: bool,
    pub ordered_front: bool,
    pub closed: bool,
    pub end_view_displayed: bool,
    pub vout_view: VoutViewHandle,
}

impl VideoWindow {
    fn new_base(id: u64, kind: VideoWindowKind, frame: Rect, screen_frame: Rect) -> Self {
        Self {
            id,
            kind,
            is_library_window: kind == VideoWindowKind::MainLibrary,
            is_aspect_ratio_retaining: kind != VideoWindowKind::MainLibrary,
            frame,
            screen_frame,
            min_size: Size::ZERO,
            content_min_size: Size::ZERO,
            native_video_size: Size::ZERO,
            style_mask: WindowStyleMask::BORDERLESS,
            level: NS_NORMAL_WINDOW_LEVEL,
            collection_behavior: WindowCollectionBehavior::DEFAULT,
            alpha_value: 1.0,
            background_black: false,
            can_become_key_window: true,
            can_become_main_window: true,
            accepts_mouse_moved_events: true,
            movable_by_window_background: true,
            titlebar_appears_transparent: false,
            video_title_bar_mode: false,
            released_when_closed: false,
            frame_autosave_name: String::new(),
            has_active_video: false,
            fullscreen: false,
            in_fullscreen_transition: false,
            window_should_exit_fullscreen_when_finished: false,
            embedded_video_playback_active: false,
            nonembedded: true,
            ordered_back: false,
            ordered_front: false,
            closed: false,
            end_view_displayed: false,
            vout_view: VoutViewHandle::default(),
        }
    }

    /// Mirrors `-[NSWindow setFrameTopLeftPoint:]`.
    pub fn set_frame_top_left_point(&mut self, top_left: Point) {
        self.frame.origin = Point::new(top_left.x, top_left.y - self.frame.size.height);
    }

    /// Mirrors `-[NSWindow cascadeTopLeftFromPoint:]`.
    pub fn cascade_top_left_from_point(&self, point: Point) -> Point {
        if point == Point::ZERO {
            Point::new(
                self.screen_frame.min_x() + CASCADE_STEP_X,
                self.screen_frame.max_y() - CASCADE_STEP_Y,
            )
        } else {
            Point::new(point.x + CASCADE_STEP_X, point.y - CASCADE_STEP_Y)
        }
    }

    /// Mirrors `-[NSWindow center]` within `screen_frame`.
    pub fn center(&mut self) {
        let x = self.screen_frame.origin.x
            + (self.screen_frame.size.width - self.frame.size.width) * 0.5;
        let y = self.screen_frame.origin.y
            + (self.screen_frame.size.height - self.frame.size.height) * 0.5;
        self.frame.origin = Point::new(x, y);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowNotification {
    WindowShouldUpdateLevel { level: isize },
    WindowFloatOnTopChanged { window_id: u64, enabled: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProviderEnvironment {
    pub intf_available: bool,
    pub macosx_nativefullscreenmode: bool,
    pub video_deco: bool,
    pub video_wallpaper: bool,
    pub embedded_video: bool,
    pub fullscreen: bool,
    pub macosx_dim_keyboard: bool,
    pub macosx_vdev: i64,
    pub macosx_opaqueness: f32,
    pub playback_end_view_enabled: bool,
    pub macos_13_or_later: bool,
    pub screens: HashMap<i64, Rect>,
    pub library_window_screen_frame: Rect,
    pub library_window_frame: Rect,
    pub player_state: VlcPlayerState,
    pub player_fullscreen: bool,
    pub player_active_video_playback: bool,
    pub current_media_type: Option<VlcMediaLibraryMediaType>,
    pub keyboard_backlight_lit: bool,
    pub keyboard_backlight_instant_switch_count: usize,
    pub keyboard_backlight_async_switch_count: usize,
    pub app_activation_policy: ApplicationActivationPolicy,
    pub app_activated_ignoring_other_apps: bool,
    pub helper_window_level: isize,
    pub library_window_level: isize,
    pub library_window_nonembedded: bool,
    pub notifications: Vec<WindowNotification>,
    pub logs: Vec<String>,
}

impl Default for ProviderEnvironment {
    fn default() -> Self {
        let default_screen = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let mut screens = HashMap::new();
        screens.insert(0, default_screen);

        Self {
            intf_available: true,
            macosx_nativefullscreenmode: false,
            video_deco: true,
            video_wallpaper: false,
            embedded_video: false,
            fullscreen: false,
            macosx_dim_keyboard: false,
            macosx_vdev: 0,
            macosx_opaqueness: 1.0,
            playback_end_view_enabled: false,
            macos_13_or_later: true,
            screens,
            library_window_screen_frame: default_screen,
            library_window_frame: Rect::new(100.0, 100.0, 960.0, 600.0),
            player_state: VlcPlayerState::Stopped,
            player_fullscreen: false,
            player_active_video_playback: false,
            current_media_type: None,
            keyboard_backlight_lit: true,
            keyboard_backlight_instant_switch_count: 0,
            keyboard_backlight_async_switch_count: 0,
            app_activation_policy: ApplicationActivationPolicy::Regular,
            app_activated_ignoring_other_apps: false,
            helper_window_level: NS_NORMAL_WINDOW_LEVEL,
            library_window_level: NS_NORMAL_WINDOW_LEVEL,
            library_window_nonembedded: false,
            notifications: Vec::new(),
            logs: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// VLC window callback entry points (WindowOpen, WindowEnable, ...)
// ---------------------------------------------------------------------------

/// Mirrors `WindowOpen(vlc_window_t *p_wnd)`.
pub fn window_open(wnd: &mut VlcWindowHandle) -> VlcResult<()> {
    if !is_intf_starting() {
        return Err(VlcError::Generic(
            "Cannot create vout as Mac OS X interface was not found".to_string(),
        ));
    }

    wnd.window_type = Some(VlcWindowType::NsObject);
    Ok(())
}

/// Mirrors `WindowEnable(vlc_window_t *p_wnd, const vlc_window_cfg_t *cfg)`.
pub fn window_enable(
    provider: Option<&mut VlcVideoOutputProvider>,
    wnd: &mut VlcWindowHandle,
    cfg: &VlcWindowCfg,
) -> VlcResult<VoutViewHandle> {
    let provider = provider.ok_or_else(|| {
        VlcError::Generic("Interface is closed: no VLCVideoOutputProvider".to_string())
    })?;
    provider
        .env
        .logs
        .push("Opening video window".to_string());

    let proposed = Rect::new(
        cfg.x as f64,
        cfg.y as f64,
        cfg.width as f64,
        cfg.height as f64,
    );

    let video_view = provider.setup_vout_for_window(wnd, proposed)?;
    provider.env.logs.push(format!(
        "returning videoview with proposed position x={}, y={}, width={}, height={}",
        cfg.x, cfg.y, cfg.width, cfg.height
    ));
    wnd.has_nsobject = true;

    if cfg.is_fullscreen {
        provider.set_fullscreen(1, Some(wnd.id), true);
    }

    Ok(video_view)
}

/// Mirrors `WindowDisable(vlc_window_t *p_wnd)`.
pub fn window_disable(provider: &mut VlcVideoOutputProvider, wnd_id: u64) {
    provider.remove_vout_for_display(wnd_id);
}

/// Mirrors `WindowResize(vlc_window_t *p_wnd, unsigned i_width, unsigned i_height)`.
pub fn window_resize(provider: &mut VlcVideoOutputProvider, wnd_id: u64, width: u32, height: u32) {
    provider.set_native_video_size(Size::new(width as f64, height as f64), wnd_id);
}

/// Mirrors `WindowSetState(vlc_window_t *p_wnd, unsigned i_state)`.
pub fn window_set_state(provider: &mut VlcVideoOutputProvider, wnd_id: u64, state: u32) {
    if (state & VLC_WINDOW_STATE_BELOW) != 0 {
        provider
            .env
            .logs
            .push("Ignore change to VLC_WINDOW_STATE_BELOW".to_string());
    }

    let cocoa_level = if (state & VLC_WINDOW_STATE_ABOVE) != 0 {
        NS_STATUS_WINDOW_LEVEL
    } else {
        NS_NORMAL_WINDOW_LEVEL
    };
    provider.set_window_level(cocoa_level, wnd_id);
}

/// Sentinel tag equivalent to `static const char windowed;`.
pub const WINDOWED_SENTINEL: &str = "__vlc_windowed__";

/// Mirrors `WindowSetFullscreen(vlc_window_t *p_wnd, const char *psz_id)`.
pub fn window_set_fullscreen(
    provider: &mut VlcVideoOutputProvider,
    wnd_id: u64,
    fullscreen_id: Option<&str>,
) {
    if provider.env.video_wallpaper {
        provider
            .env
            .logs
            .push("Ignore fullscreen event as video-wallpaper is on".to_string());
        return;
    }

    let is_full = match fullscreen_id {
        Some(id) => id != WINDOWED_SENTINEL,
        None => true,
    };
    provider.set_fullscreen(if is_full { 1 } else { 0 }, Some(wnd_id), true);
}

/// Mirrors `WindowUnsetFullscreen(vlc_window_t *wnd)`.
pub fn window_unset_fullscreen(provider: &mut VlcVideoOutputProvider, wnd_id: u64) {
    window_set_fullscreen(provider, wnd_id, Some(WINDOWED_SENTINEL));
}

/// Mirrors `WindowFloatOnTop(...)`.
pub fn window_float_on_top(
    provider: &mut VlcVideoOutputProvider,
    video_window_id: u64,
    new_val: &VlcValue,
) -> VlcResult<()> {
    let enabled = match *new_val {
        VlcValue::Bool(b) => b,
        VlcValue::Int(i) => i != 0,
        _ => return Err(VlcError::BadVar),
    };

    provider
        .env
        .notifications
        .push(WindowNotification::WindowFloatOnTopChanged {
            window_id: video_window_id,
            enabled,
        });
    Ok(())
}

// ---------------------------------------------------------------------------
// VLCVideoOutputProvider
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VlcVideoOutputProvider {
    vout_windows: BTreeMap<u64, VideoWindow>,
    top_left_point: Point,
    status_level_window_counter: usize,
    current_window_level: isize,
    current_status_window_level: isize,
    main_window_has_video: bool,
    next_window_id: u64,
    pending_end_view_keys: Vec<u64>,
    pub env: ProviderEnvironment,
}

impl Default for VlcVideoOutputProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVideoOutputProvider {
    /// Mirrors `-[VLCVideoOutputProvider init]`.
    pub fn new() -> Self {
        Self::with_environment(ProviderEnvironment::default())
    }

    pub fn with_environment(env: ProviderEnvironment) -> Self {
        set_intf_starting(true);
        Self {
            vout_windows: BTreeMap::new(),
            top_left_point: Point::ZERO,
            status_level_window_counter: 0,
            current_window_level: NS_NORMAL_WINDOW_LEVEL,
            current_status_window_level: NS_FLOATING_WINDOW_LEVEL,
            main_window_has_video: false,
            next_window_id: 1,
            pending_end_view_keys: Vec::new(),
            env,
        }
    }

    /// Mirrors `-[VLCVideoOutputProvider dealloc]`.
    pub fn shutdown(&mut self) {
        let keys: Vec<u64> = self.vout_windows.keys().copied().collect();
        for key in keys {
            self.remove_vout_for_display(key);
        }

        if self.env.macosx_dim_keyboard {
            self.env.keyboard_backlight_lit = true;
            self.env.keyboard_backlight_instant_switch_count += 1;
        }
    }

    pub fn current_status_window_level(&self) -> isize {
        self.current_status_window_level
    }

    pub fn vout_windows(&self) -> &BTreeMap<u64, VideoWindow> {
        &self.vout_windows
    }

    pub fn main_window_has_video(&self) -> bool {
        self.main_window_has_video
    }

    pub fn status_level_window_counter(&self) -> usize {
        self.status_level_window_counter
    }

    pub fn pending_end_view_keys(&self) -> &[u64] {
        &self.pending_end_view_keys
    }

    fn alloc_window_id(&mut self) -> u64 {
        let id = self.next_window_id;
        self.next_window_id += 1;
        id
    }

    /// Mirrors `-[VLCVideoOutputProvider borderlessVideoWindowAsVideoWallpaper:withWindowDecorations:]`.
    pub fn borderless_video_window(
        &mut self,
        as_video_wallpaper: bool,
        with_window_decorations: bool,
    ) -> VideoWindow {
        self.env
            .logs
            .push("Creating background / blank window".to_string());

        let screen_frame = self
            .env
            .screens
            .get(&self.env.macosx_vdev)
            .copied()
            .unwrap_or(self.env.library_window_screen_frame);

        let window_rect = if as_video_wallpaper {
            screen_frame
        } else {
            self.env.library_window_frame
        };

        let mask = if with_window_decorations {
            WindowStyleMask::BORDERLESS.union(WindowStyleMask::RESIZABLE)
        } else {
            WindowStyleMask::BORDERLESS
        };

        let kind = if as_video_wallpaper {
            VideoWindowKind::BorderlessWallpaper
        } else {
            VideoWindowKind::BorderlessExtra
        };

        let id = self.alloc_window_id();
        let mut new_video_window = VideoWindow::new_base(id, kind, window_rect, screen_frame);
        new_video_window.style_mask = mask;
        new_video_window.released_when_closed = false;
        new_video_window.background_black = true;
        new_video_window.can_become_key_window = !as_video_wallpaper;
        new_video_window.can_become_main_window = !as_video_wallpaper;
        new_video_window.accepts_mouse_moved_events = !as_video_wallpaper;
        new_video_window.movable_by_window_background = !as_video_wallpaper;

        new_video_window.vout_view.display_library_controls = false;
        new_video_window.vout_view.autoresizing_mask =
            NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE;
        new_video_window.vout_view.frame = Rect::new(
            0.0,
            0.0,
            window_rect.size.width,
            window_rect.size.height,
        );

        if as_video_wallpaper {
            new_video_window.level = CG_DESKTOP_WINDOW_LEVEL + 1;
            new_video_window.ordered_back = true;
        } else {
            let multiple_vout_windows = !self.vout_windows.is_empty();
            if !multiple_vout_windows {
                new_video_window.center();
                new_video_window.frame_autosave_name = "extra-videowindow".to_string();
            }
            new_video_window.content_min_size = Size::new(
                VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT,
                VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT,
            );
        }

        new_video_window
    }

    /// Mirrors `-[VLCVideoOutputProvider setupMainLibraryVideoWindow]`.
    pub fn setup_main_library_video_window(&mut self) -> VideoWindow {
        self.main_window_has_video = true;
        let id = self.alloc_window_id();
        let mut win = VideoWindow::new_base(
            id,
            VideoWindowKind::MainLibrary,
            self.env.library_window_frame,
            self.env.library_window_screen_frame,
        );
        win.embedded_video_playback_active = true;
        win
    }

    /// Mirrors `-[VLCVideoOutputProvider setupDetachedVideoWindow]`.
    pub fn setup_detached_video_window(&mut self) -> VideoWindow {
        let multiple_vout_windows = !self.vout_windows.is_empty();
        let mask = WindowStyleMask::CLOSABLE
            .union(WindowStyleMask::MINIATURIZABLE)
            .union(WindowStyleMask::RESIZABLE)
            .union(WindowStyleMask::TITLED)
            .union(WindowStyleMask::FULL_SIZE_CONTENT_VIEW);

        let initial_rect = Rect::new(0.0, 0.0, 300.0, 300.0);
        let id = self.alloc_window_id();
        let mut new_video_window = VideoWindow::new_base(
            id,
            VideoWindowKind::Detached,
            initial_rect,
            self.env.library_window_screen_frame,
        );
        new_video_window.style_mask = mask;
        new_video_window.background_black = true;
        new_video_window.can_become_key_window = true;
        new_video_window.can_become_main_window = true;
        new_video_window.accepts_mouse_moved_events = true;
        new_video_window.movable_by_window_background = true;
        new_video_window.min_size = Size::new(
            VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT,
            VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT,
        );
        new_video_window.titlebar_appears_transparent = true;
        new_video_window.video_title_bar_mode = true;

        new_video_window.vout_view.display_library_controls = false;
        new_video_window.vout_view.autoresizing_mask =
            NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE;
        new_video_window.vout_view.frame = initial_rect;

        if multiple_vout_windows {
            new_video_window.frame_autosave_name.clear();
        }

        new_video_window.released_when_closed = false;
        new_video_window.level = NS_NORMAL_WINDOW_LEVEL;
        new_video_window.center();
        new_video_window
    }

    /// Mirrors `-[VLCVideoOutputProvider setupVideoWindow]`.
    pub fn setup_video_window(&mut self) -> VideoWindow {
        let is_native_fullscreen = self.env.macosx_nativefullscreenmode;
        let window_decorations = self.env.video_deco;
        let video_wallpaper = self.env.video_wallpaper;

        if (video_wallpaper || !window_decorations) && !is_native_fullscreen {
            return self.borderless_video_window(video_wallpaper, window_decorations);
        }

        let is_embedded = self.env.embedded_video && !self.main_window_has_video;
        if is_embedded {
            return self.setup_main_library_video_window();
        }

        self.setup_detached_video_window()
    }

    /// Mirrors `-[VLCVideoOutputProvider setupWindowOriginForVideoWindow:atPosition:]`.
    pub fn setup_window_origin_for_video_window(
        &self,
        video_window: &mut VideoWindow,
        video_view_position: Rect,
    ) {
        if video_view_position.origin.x == 0.0 && video_view_position.origin.y == 0.0 {
            return;
        }

        let screen_frame = video_window.screen_frame;
        video_window.set_frame_top_left_point(Point::new(
            screen_frame.min_x() + video_view_position.origin.x,
            screen_frame.max_y() - video_view_position.origin.y,
        ));
    }

    /// Mirrors `-[VLCVideoOutputProvider cascadeVoutWindowsForVideoWindow:]`.
    pub fn cascade_vout_windows_for_video_window(&mut self, video_window: &mut VideoWindow) {
        if self.vout_windows.len() == 1 {
            if let Some(first_window) = self.vout_windows.values().next() {
                self.top_left_point = Point::new(
                    first_window.frame.origin.x,
                    first_window.frame.origin.y + first_window.frame.size.height,
                );
            }
        }

        self.top_left_point = video_window.cascade_top_left_from_point(self.top_left_point);
        video_window.set_frame_top_left_point(self.top_left_point);
    }

    /// Mirrors `-[VLCVideoOutputProvider setupPositionAndSizeForVideoWindow:atPosition:]`.
    pub fn setup_position_and_size_for_video_window(
        &mut self,
        video_window: &mut VideoWindow,
        video_view_position: Rect,
    ) {
        let is_embedded = video_window.is_library_window;
        let multiple_vout_windows = !self.vout_windows.is_empty();
        let video_view_size = video_view_position.size;

        if !is_embedded {
            self.setup_window_origin_for_video_window(video_window, video_view_position);
            if video_window.is_aspect_ratio_retaining {
                video_window.native_video_size = video_view_size;
            }
        }

        if multiple_vout_windows {
            self.cascade_vout_windows_for_video_window(video_window);
        }

        video_window.ordered_front = true;
    }

    /// Mirrors `-[VLCVideoOutputProvider setupVideoOutputForVideoWindow:withVlcWindow:]`.
    pub fn setup_video_output_for_video_window(
        &mut self,
        mut video_window: VideoWindow,
        wnd: &mut VlcWindowHandle,
    ) {
        video_window.alpha_value = self.env.macosx_opaqueness;
        wnd.float_on_top_callback_registered = wnd.vout_id.is_some();

        video_window.vout_view.vout_thread_id = wnd.vout_id;
        video_window.vout_view.vout_window_key = wnd.id;
        video_window.has_active_video = true;

        if video_window.is_library_window {
            video_window.embedded_video_playback_active = true;
        }

        self.env.player_active_video_playback = true;
        self.env.library_window_nonembedded = !self.main_window_has_video;

        self.vout_windows.insert(wnd.id, video_window);
    }

    /// Mirrors `-[VLCVideoOutputProvider setupFullscreenStartIfNeededForVout:withVlcWindow:]`.
    pub fn setup_fullscreen_start_if_needed_for_vout(
        &mut self,
        wnd: &VlcWindowHandle,
    ) {
        let have_splitter = !wnd.video_splitter.is_empty() && wnd.video_splitter != "none";
        let multiple_vout_windows = !self.vout_windows.is_empty();
        let video_wallpaper = self.env.video_wallpaper && !multiple_vout_windows;

        if !video_wallpaper
            && !have_splitter
            && (self.env.fullscreen || self.env.player_fullscreen)
        {
            self.set_fullscreen(1, Some(wnd.id), false);
        }
    }

    /// Mirrors `-[VLCVideoOutputProvider setupVoutForWindow:withProposedVideoViewPosition:]`.
    pub fn setup_vout_for_window(
        &mut self,
        wnd: &mut VlcWindowHandle,
        video_view_position: Rect,
    ) -> VlcResult<VoutViewHandle> {
        if !self.env.intf_available {
            return Err(VlcError::Generic(
                "No VLCMain interface instance available".to_string(),
            ));
        }

        let mut new_video_window = self.setup_video_window();
        let multiple_vout_windows = !self.vout_windows.is_empty();
        let video_wallpaper = self.env.video_wallpaper && !multiple_vout_windows;

        if !video_wallpaper {
            self.setup_position_and_size_for_video_window(
                &mut new_video_window,
                video_view_position,
            );
        }

        self.setup_video_output_for_video_window(new_video_window, wnd);
        self.setup_fullscreen_start_if_needed_for_vout(wnd);

        let view = self
            .vout_windows
            .get(&wnd.id)
            .map(|w| w.vout_view.clone())
            .ok_or_else(|| VlcError::NotFound("vout window missing after setup".to_string()))?;

        Ok(view)
    }

    /// Mirrors `-[VLCVideoOutputProvider removeVoutForDisplay:]`.
    pub fn remove_vout_for_display(&mut self, key: u64) {
        let is_library_window = match self.vout_windows.get_mut(&key) {
            Some(video_window) => {
                video_window.vout_view.vout_thread_id = None;
                // Set active video to false BEFORE closing window / exiting fullscreen.
                video_window.has_active_video = false;
                video_window.is_library_window
            }
            None => {
                self.env
                    .logs
                    .push("Cannot close nonexisting window".to_string());
                return;
            }
        };

        let decorative_view_visible =
            self.env.current_media_type == Some(VlcMediaLibraryMediaType::Audio);
        let end_of_playback_screen_enabled = self.env.playback_end_view_enabled;

        if !decorative_view_visible
            && end_of_playback_screen_enabled
            && self.env.player_state == VlcPlayerState::Stopped
        {
            if let Some(video_window) = self.vout_windows.get_mut(&key) {
                video_window.end_view_displayed = true;
            }
            if !self.pending_end_view_keys.contains(&key) {
                self.pending_end_view_keys.push(key);
            }
            if is_library_window {
                self.main_window_has_video = false;
            }
        } else if !decorative_view_visible {
            self.handle_video_close_for_display(key);
        }
    }

    /// Invokes the deferred `endViewDismissHandler` registered by `removeVoutForDisplay:`.
    pub fn dismiss_playback_end_view(&mut self, key: u64) {
        self.pending_end_view_keys.retain(|&k| k != key);
        self.handle_video_close_for_display(key);
    }

    /// Mirrors `-[VLCVideoOutputProvider handleVideoCloseForDisplay:]`.
    pub fn handle_video_close_for_display(&mut self, key: u64) {
        let Some(mut video_window) = self.vout_windows.remove(&key) else {
            self.env
                .logs
                .push("Cannot handle close for nonexistent window".to_string());
            return;
        };

        let b_native = self.env.macosx_nativefullscreenmode;

        if !b_native && (video_window.fullscreen || video_window.in_fullscreen_transition) {
            video_window.fullscreen = false;
            video_window.in_fullscreen_transition = false;
        }

        if b_native
            && video_window.is_library_window
            && video_window.fullscreen
            && video_window.window_should_exit_fullscreen_when_finished
        {
            video_window.fullscreen = !video_window.fullscreen;
        }

        if video_window.is_library_window {
            if video_window.embedded_video_playback_active {
                video_window.embedded_video_playback_active = false;
            }
        } else {
            video_window.closed = true;
        }

        if self.vout_windows.is_empty() {
            self.env.player_active_video_playback = false;
            self.status_level_window_counter = 0;
        }

        if video_window.is_library_window {
            self.main_window_has_video = false;
            if !self.vout_windows.is_empty() {
                self.env.library_window_nonembedded = true;
            }
        }
    }

    /// Mirrors `-[VLCVideoOutputProvider setNativeVideoSize:forWindow:]`.
    pub fn set_native_video_size(&mut self, size: Size, window_key: u64) {
        let Some(window) = self.vout_windows.get_mut(&window_key) else {
            self.env
                .logs
                .push("Cannot set size for nonexisting window".to_string());
            return;
        };
        if !window.is_aspect_ratio_retaining {
            return;
        }

        window.native_video_size = size;
    }

    /// Mirrors `-[VLCVideoOutputProvider setWindowLevel:forWindow:]`.
    pub fn set_window_level(&mut self, level: isize, window_key: u64) {
        let (is_fullscreen, in_transition) = match self.vout_windows.get(&window_key) {
            Some(window) => (window.fullscreen, window.in_fullscreen_transition),
            None => {
                self.env
                    .logs
                    .push("Cannot set level for nonexisting window".to_string());
                return;
            }
        };

        if level == NS_STATUS_WINDOW_LEVEL {
            self.status_level_window_counter += 1;
            if !is_fullscreen && !in_transition {
                self.update_window_level_for_helper_windows(level);

                let mut behavior = WindowCollectionBehavior::CAN_JOIN_ALL_SPACES
                    .union(WindowCollectionBehavior::IGNORES_CYCLE)
                    .union(WindowCollectionBehavior::TRANSIENT)
                    .union(WindowCollectionBehavior::FULL_SCREEN_AUXILIARY);

                if self.env.macos_13_or_later {
                    behavior = behavior.union(WindowCollectionBehavior::CAN_JOIN_ALL_APPLICATIONS);
                } else {
                    self.env.app_activation_policy = ApplicationActivationPolicy::Accessory;
                }

                if let Some(window) = self.vout_windows.get_mut(&window_key) {
                    window.collection_behavior = behavior;
                }
            }
        } else {
            if self.status_level_window_counter > 0 {
                self.status_level_window_counter -= 1;
            }
            if self.status_level_window_counter == 0 {
                if !self.env.macos_13_or_later {
                    self.env.app_activation_policy = ApplicationActivationPolicy::Regular;
                }
                self.update_window_level_for_helper_windows(level);
            }
            if let Some(window) = self.vout_windows.get_mut(&window_key) {
                window.collection_behavior = WindowCollectionBehavior::DEFAULT;
            }
        }

        if let Some(window) = self.vout_windows.get_mut(&window_key) {
            window.level = level;
        }
    }

    /// Mirrors `-[VLCVideoOutputProvider setFullscreen:forWindow:withAnimation:]`.
    pub fn set_fullscreen(&mut self, full: i32, window_key: Option<u64>, _animation: bool) {
        let native_fullscreen_mode = self.env.macosx_nativefullscreenmode;
        let fullscreen = full != 0;

        if self.env.macosx_dim_keyboard {
            self.env.keyboard_backlight_lit = !fullscreen;
            self.env.keyboard_backlight_async_switch_count += 1;
        }

        if !self.env.intf_available || (!native_fullscreen_mode && window_key.is_none()) {
            return;
        }

        if self.env.player_fullscreen != fullscreen {
            self.env.player_fullscreen = fullscreen;
        }

        if native_fullscreen_mode {
            if let Some(key) = window_key.filter(|k| self.vout_windows.contains_key(k)) {
                if let Some(window) = self.vout_windows.get_mut(&key) {
                    if (fullscreen && !(window.fullscreen || window.in_fullscreen_transition))
                        || (!fullscreen && window.fullscreen)
                    {
                        window.fullscreen = !window.fullscreen;
                    }
                }
            } else {
                // Fallback to libraryWindow when no vout window is present.
                let any_library = self
                    .vout_windows
                    .values_mut()
                    .find(|w| w.is_library_window);
                if let Some(lib_win) = any_library {
                    if (fullscreen && !(lib_win.fullscreen || lib_win.in_fullscreen_transition))
                        || (!fullscreen && lib_win.fullscreen)
                    {
                        lib_win.fullscreen = !lib_win.fullscreen;
                    }
                }
            }
        } else if let Some(key) = window_key {
            if let Some(window) = self.vout_windows.get_mut(&key) {
                if fullscreen {
                    if self.env.player_state != VlcPlayerState::Stopped
                        && self.env.player_active_video_playback
                    {
                        self.env.app_activated_ignoring_other_apps = true;
                        window.fullscreen = true;
                    }
                } else {
                    window.fullscreen = false;
                }
            }
        }
    }

    /// Mirrors `-[VLCVideoOutputProvider updateWindowLevelForHelperWindows:]`.
    pub fn update_window_level_for_helper_windows(&mut self, level: isize) {
        if self.env.video_wallpaper {
            return;
        }

        self.current_window_level = level;
        if level == NS_NORMAL_WINDOW_LEVEL {
            self.current_status_window_level = NS_FLOATING_WINDOW_LEVEL;
        } else {
            self.current_status_window_level = level + 1;
        }

        self.env.helper_window_level = level;
        self.env.library_window_level = level;
        self.env
            .notifications
            .push(WindowNotification::WindowShouldUpdateLevel {
                level: self.current_window_level,
            });
    }

    /// Mirrors `-[VLCVideoOutputProvider videoWindowForVoutView:]`.
    pub fn video_window_for_vout_view(&self, vout_view: &VoutViewHandle) -> Option<&VideoWindow> {
        self.vout_windows.get(&vout_view.vout_window_key)
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_detached_and_cascade_windows() {
        let mut provider = VlcVideoOutputProvider::new();
        let mut wnd1 = VlcWindowHandle::new(101);
        let mut wnd2 = VlcWindowHandle::new(102);

        assert!(window_open(&mut wnd1).is_ok());
        assert_eq!(wnd1.window_type, Some(VlcWindowType::NsObject));

        let view1 = window_enable(
            Some(&mut provider),
            &mut wnd1,
            &VlcWindowCfg {
                x: 50,
                y: 80,
                width: 640,
                height: 360,
                is_fullscreen: false,
            },
        )
        .expect("first vout setup succeeds");
        assert!(wnd1.has_nsobject);
        assert_eq!(provider.vout_windows().len(), 1);

        let win1 = provider
            .video_window_for_vout_view(&view1)
            .expect("first window lookup");
        assert_eq!(win1.native_video_size, Size::new(640.0, 360.0));
        assert_eq!(win1.frame.origin, Point::new(50.0, 1080.0 - 80.0 - 300.0));

        // Second detached window must cascade and clear autosave name.
        let view2 = provider
            .setup_vout_for_window(&mut wnd2, Rect::new(0.0, 0.0, 800.0, 600.0))
            .expect("second vout setup succeeds");
        assert_eq!(provider.vout_windows().len(), 2);

        let win2 = provider
            .video_window_for_vout_view(&view2)
            .expect("second window lookup");
        assert!(win2.frame_autosave_name.is_empty());
        assert_eq!(
            win2.frame.origin,
            Point::new(50.0 + CASCADE_STEP_X, 1080.0 - 80.0 - CASCADE_STEP_Y - 300.0)
        );
    }

    #[test]
    fn window_level_and_pre_ventura_activation_policy() {
        let mut env = ProviderEnvironment::default();
        env.macos_13_or_later = false;
        let mut provider = VlcVideoOutputProvider::with_environment(env);

        let mut wnd = VlcWindowHandle::new(1);
        provider
            .setup_vout_for_window(&mut wnd, Rect::new(0.0, 0.0, 400.0, 300.0))
            .expect("setup succeeds");

        window_set_state(&mut provider, wnd.id, VLC_WINDOW_STATE_ABOVE);
        assert_eq!(provider.status_level_window_counter(), 1);
        assert_eq!(
            provider.env.app_activation_policy,
            ApplicationActivationPolicy::Accessory
        );
        assert_eq!(
            provider.current_status_window_level(),
            NS_STATUS_WINDOW_LEVEL + 1
        );
        let win = provider.vout_windows().get(&wnd.id).unwrap();
        assert_eq!(win.level, NS_STATUS_WINDOW_LEVEL);
        assert!(win
            .collection_behavior
            .contains(WindowCollectionBehavior::CAN_JOIN_ALL_SPACES));

        window_set_state(&mut provider, wnd.id, VLC_WINDOW_STATE_NORMAL);
        assert_eq!(provider.status_level_window_counter(), 0);
        assert_eq!(
            provider.env.app_activation_policy,
            ApplicationActivationPolicy::Regular
        );
        assert_eq!(
            provider.current_status_window_level(),
            NS_FLOATING_WINDOW_LEVEL
        );
    }

    #[test]
    fn embedded_library_end_of_playback_deferral_and_close() {
        let mut env = ProviderEnvironment::default();
        env.embedded_video = true;
        env.playback_end_view_enabled = true;
        env.player_state = VlcPlayerState::Stopped;
        let mut provider = VlcVideoOutputProvider::with_environment(env);

        let mut wnd = VlcWindowHandle::new(77);
        provider
            .setup_vout_for_window(&mut wnd, Rect::new(0.0, 0.0, 640.0, 480.0))
            .expect("embedded setup succeeds");
        assert!(provider.main_window_has_video());

        window_disable(&mut provider, wnd.id);
        assert_eq!(provider.pending_end_view_keys(), &[wnd.id]);
        assert!(!provider.main_window_has_video());
        assert_eq!(provider.vout_windows().len(), 1);
        assert!(provider.vout_windows().get(&wnd.id).unwrap().end_view_displayed);

        provider.dismiss_playback_end_view(wnd.id);
        assert!(provider.vout_windows().is_empty());
        assert!(!provider.env.player_active_video_playback);
    }

    #[test]
    fn wallpaper_and_fullscreen_behavior() {
        let mut env = ProviderEnvironment::default();
        env.video_wallpaper = true;
        env.macosx_dim_keyboard = true;
        env.player_state = VlcPlayerState::Playing;
        let mut provider = VlcVideoOutputProvider::with_environment(env);

        let mut wnd = VlcWindowHandle::new(9);
        provider
            .setup_vout_for_window(&mut wnd, Rect::new(0.0, 0.0, 1280.0, 720.0))
            .expect("wallpaper setup succeeds");

        let win = provider.vout_windows().get(&wnd.id).unwrap();
        assert_eq!(win.kind, VideoWindowKind::BorderlessWallpaper);
        assert_eq!(win.level, CG_DESKTOP_WINDOW_LEVEL + 1);
        assert!(win.ordered_back);
        assert!(!win.can_become_key_window);

        // Fullscreen events are ignored when video-wallpaper is enabled.
        window_set_fullscreen(&mut provider, wnd.id, None);
        assert!(!provider.env.player_fullscreen);

        // Float-on-top variable callback posts notification.
        window_float_on_top(&mut provider, wnd.id, &VlcValue::Bool(true))
            .expect("float on top notification");
        assert!(provider
            .env
            .notifications
            .contains(&WindowNotification::WindowFloatOnTopChanged {
                window_id: wnd.id,
                enabled: true,
            }));

        provider.shutdown();
        assert!(provider.env.keyboard_backlight_lit);
        assert_eq!(provider.env.keyboard_backlight_instant_switch_count, 1);
    }
}
