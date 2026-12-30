//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/mainctx_win32.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/maininterface/mainctx_win32.hpp`
//! - Copyright (C) 2006-2010 VideoLAN and AUTHORS
//! - Authors: Jean-Baptiste Kempf <jb@videolan.org>, Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Provides Win32-specific Qt main interface abstractions:
//! - [`WinTaskbarWidget`] and [`ComHolder`] for Windows taskbar thumbnail toolbar buttons
//! - [`MainCtxWin32`] for Win32 CSD capabilities, volume-key preferences, and DirectComposition
//!   redirection-surface suppression
//! - [`InterfaceWindowHandlerWin32`] for Win32 window visibility toggling, Aero-snap tiling
//!   detection, CSD frame handling, and `WM_APPCOMMAND` media-key routing.

use crate::prelude::*;

/// Windows COM initialization flags used by [`ComHolder`].
pub const COINIT_APARTMENTTHREADED: u32 = 0x2;
pub const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

/// Extended window style bit disabling the GDI redirection bitmap (`WS_EX_NOREDIRECTIONBITMAP`).
pub const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;
/// Extended window style bit for windows that should not be activated (`WS_EX_NOACTIVATE`).
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
/// Extended window style bit for always-on-top windows (`WS_EX_TOPMOST`).
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;

/// Win32 window message constants relevant to [`WinTaskbarWidget`] and
/// [`InterfaceWindowHandlerWin32`].
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_APPCOMMAND: u32 = 0x0319;
pub const THBN_CLICKED: u16 = 0x1800;

/// Win32 `THUMBBUTTON` mask & flag bits (`shobjidl.h`).
pub const THB_BITMAP: u32 = 0x0001;
pub const THB_FLAGS: u32 = 0x0008;
pub const THBF_ENABLED: u32 = 0x0000;
pub const THBF_DISABLED: u32 = 0x0001;

/// Win32 `WM_APPCOMMAND` codes handled by [`InterfaceWindowHandlerWin32`].
pub const APPCOMMAND_VOLUME_MUTE: i16 = 8;
pub const APPCOMMAND_VOLUME_DOWN: i16 = 9;
pub const APPCOMMAND_VOLUME_UP: i16 = 10;
pub const APPCOMMAND_MEDIA_NEXTTRACK: i16 = 11;
pub const APPCOMMAND_MEDIA_PREVIOUSTRACK: i16 = 12;
pub const APPCOMMAND_MEDIA_STOP: i16 = 13;
pub const APPCOMMAND_MEDIA_PLAY_PAUSE: i16 = 14;
pub const APPCOMMAND_HELP: i16 = 27;
pub const APPCOMMAND_OPEN: i16 = 30;
pub const APPCOMMAND_MEDIA_PLAY: i16 = 46;
pub const APPCOMMAND_MEDIA_PAUSE: i16 = 47;
pub const APPCOMMAND_MEDIA_RECORD: i16 = 48;
pub const APPCOMMAND_MEDIA_FAST_FORWARD: i16 = 49;
pub const APPCOMMAND_MEDIA_REWIND: i16 = 50;
pub const APPCOMMAND_MEDIA_CHANNEL_UP: i16 = 51;
pub const APPCOMMAND_MEDIA_CHANNEL_DOWN: i16 = 52;
pub const FAPPCOMMAND_MASK: u16 = 0xF000;

/// Registered Win32 taskbar message name.
pub const TASKBAR_BUTTON_CREATED_MSG: &str = "TaskbarButtonCreated";
/// Environment variable controlling Qt QPA redirection surface creation.
pub const QT_QPA_DISABLE_REDIRECTION_SURFACE: &str = "QT_QPA_DISABLE_REDIRECTION_SURFACE";

/// Extracts the `APPCOMMAND_*` identifier from a `WM_APPCOMMAND` `lParam`.
#[inline]
pub const fn get_appcommand_lparam(l_param: isize) -> i16 {
    let hi = ((l_param as usize) >> 16) as u16;
    (hi & !FAPPCOMMAND_MASK) as i16
}

/// Extracts the low 16-bit word (`LOWORD`) from a Win32 `wParam` or `lParam`.
#[inline]
pub const fn loword(param: usize) -> u16 {
    (param & 0xFFFF) as u16
}

/// Extracts the high 16-bit word (`HIWORD`) from a Win32 `wParam` or `lParam`.
#[inline]
pub const fn hiword(param: usize) -> u16 {
    ((param >> 16) & 0xFFFF) as u16
}

/// Compositor backend type mirroring `vlc::Compositor::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositorType {
    #[default]
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    PlatformCompositor,
    WaylandCompositor,
    X11Compositor,
}

/// Operating system version descriptor mirroring `QOperatingSystemVersion`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OperatingSystemVersion {
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
}

impl OperatingSystemVersion {
    pub const WINDOWS_7: Self = Self::new(6, 1, 0);
    pub const WINDOWS_8: Self = Self::new(6, 2, 0);
    pub const WINDOWS_8_1: Self = Self::new(6, 3, 0);
    pub const WINDOWS_10: Self = Self::new(10, 0, 10240);
    pub const WINDOWS_11: Self = Self::new(10, 0, 22000);

    pub const fn new(major: u32, minor: u32, micro: u32) -> Self {
        Self { major, minor, micro }
    }

    /// Returns the modeled current host OS version (defaults to Windows 10 on Windows targets
    /// or a modern baseline in pure-Rust headless tests).
    pub const fn current() -> Self {
        Self::WINDOWS_10
    }
}

impl Default for OperatingSystemVersion {
    fn default() -> Self {
        Self::current()
    }
}

/// Qt window visibility state mirroring `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
    Hidden,
}

/// Player playback state mirroring `PlayerController::PlayingState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Minimal pure-Rust model of `qt_intf_t` state referenced by the Win32 main interface.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QtIntfContext {
    pub compositor_type: CompositorType,
    pub disable_volume_keys: bool,
    pub use_client_side_decoration: bool,
}

/// Minimal pure-Rust handle representing a `QWindow*` for Win32 window operations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QtWindowHandle {
    pub hwnd: Option<u64>,
    pub visibility: WindowVisibility,
    pub extended_style: u32,
    pub redirection_surface_disabled: bool,
    /// Optional test/override value simulating `QT_QPA_DISABLE_REDIRECTION_SURFACE`.
    pub redirection_surface_env_override: Option<String>,
}

impl QtWindowHandle {
    pub fn new(hwnd: Option<u64>) -> Self {
        Self {
            hwnd,
            ..Self::default()
        }
    }

    /// Equivalent to `window->handle() != nullptr`.
    pub fn has_handle(&self) -> bool {
        self.hwnd.is_some()
    }

    /// Returns the Win32 `HWND` value if created.
    pub fn win_id(&self) -> Option<u64> {
        self.hwnd
    }

    /// Materializes a native window handle (equivalent to `QWindow::create()`).
    pub fn create(&mut self) -> u64 {
        if let Some(id) = self.hwnd {
            return id;
        }
        let id = 1;
        self.hwnd = Some(id);
        id
    }
}

/// Pure-Rust representation of a Win32 `MSG` passed to `nativeEventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NativeMessage {
    pub hwnd: u64,
    pub message: u32,
    pub w_param: usize,
    pub l_param: isize,
}

/// Pure-Rust representation of a Qt event passed to `InterfaceWindowHandlerWin32::event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowEvent {
    Resize {
        width: i32,
        height: i32,
        is_snapped_or_tiled: bool,
    },
    Show,
    Hide,
    Other,
}

/// Trait mirroring `QAbstractNativeEventFilter`.
pub trait NativeEventFilter {
    fn native_event_filter(
        &mut self,
        event_type: &[u8],
        message: &NativeMessage,
        result: Option<&mut isize>,
    ) -> bool;
}

/// Pure-Rust representation of a Win32 `HIMAGELIST` for taskbar thumbbar icons.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImageListHandle {
    pub icon_width: i32,
    pub icon_height: i32,
    pub icons: Vec<String>,
}

/// Pure-Rust representation of a Win32 `THUMBBUTTON` (`shobjidl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ThumbButton {
    pub dw_mask: u32,
    pub id: u32,
    pub bitmap: u32,
    pub flags: u32,
}

/// Pure-Rust model of `ITaskbarList3` COM interface state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TaskbarList3 {
    pub initialized: bool,
    pub image_list: Option<ImageListHandle>,
    pub buttons: Option<[ThumbButton; 3]>,
    pub thumbnail_clip_reset: bool,
}

impl TaskbarList3 {
    pub fn hr_init(&mut self) {
        self.initialized = true;
    }

    pub fn thumb_bar_set_image_list(&mut self, himl: ImageListHandle) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("ITaskbarList3 not initialized".into()));
        }
        self.image_list = Some(himl);
        Ok(())
    }

    pub fn thumb_bar_add_buttons(&mut self, buttons: [ThumbButton; 3]) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("ITaskbarList3 not initialized".into()));
        }
        self.buttons = Some(buttons);
        Ok(())
    }

    pub fn thumb_bar_update_buttons(&mut self, buttons: [ThumbButton; 3]) -> VlcResult<()> {
        if self.buttons.is_none() {
            return Err(VlcError::Generic("ThumbBar buttons not added".into()));
        }
        self.buttons = Some(buttons);
        Ok(())
    }

    pub fn set_thumbnail_clip_null(&mut self) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("ITaskbarList3 not initialized".into()));
        }
        self.thumbnail_clip_reset = true;
        Ok(())
    }
}

/// RAII guard mirroring `WinTaskbarWidget::ComHolder` (`CoInitializeEx` / `CoUninitialize`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ComHolder {
    pub coinit_flags: u32,
    pub initialized: bool,
}

impl ComHolder {
    /// Initializes apartment-threaded COM (`COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE`).
    pub fn new() -> VlcResult<Self> {
        Self::with_result(true)
    }

    /// Fallible constructor allowing callers/tests to model `CoInitializeEx` failure.
    pub fn with_result(succeed: bool) -> VlcResult<Self> {
        if !succeed {
            return Err(VlcError::Generic("CoInitializeEx failed".into()));
        }
        Ok(Self {
            coinit_flags: COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            initialized: true,
        })
    }
}

impl Drop for ComHolder {
    fn drop(&mut self) {
        self.initialized = false;
    }
}

/// Actions triggered by taskbar thumbbar clicks or `WM_COMMAND` / `WM_APPCOMMAND` events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaControlAction {
    TogglePlayPause,
    Play,
    Pause,
    Prev,
    Next,
    Stop,
    ToggleRecord,
    VolumeDown,
    VolumeUp,
    ToggleMuted,
    Faster,
    Slower,
    MediaInfoDialog,
    SimpleOpenDialog,
}

/// Pure-Rust port of `WinTaskbarWidget` from `modules/gui/qt/maininterface/mainctx_win32.hpp`.
#[derive(Debug)]
pub struct WinTaskbarWidget {
    p_intf: QtIntfContext,
    himl: Option<ImageListHandle>,
    p_taskbl: Option<TaskbarList3>,
    taskbar_wmsg: u32,
    m_window: Option<QtWindowHandle>,
    m_com_holder: Option<ComHolder>,
    playlist_count: usize,
    has_prev: bool,
    has_next: bool,
    playing_state: PlayingState,
    has_video_output: bool,
    dispatched_actions: Vec<MediaControlAction>,
}

impl WinTaskbarWidget {
    /// Constructs a new `WinTaskbarWidget` and registers `TaskbarButtonCreated`.
    pub fn new(p_intf: QtIntfContext, window_handle: Option<QtWindowHandle>) -> Self {
        Self {
            p_intf,
            himl: None,
            p_taskbl: None,
            taskbar_wmsg: 0xC001, // Non-zero registered window message token for TaskbarButtonCreated
            m_window: window_handle,
            m_com_holder: None,
            playlist_count: 0,
            has_prev: false,
            has_next: false,
            playing_state: PlayingState::Stopped,
            has_video_output: false,
            dispatched_actions: Vec::new(),
        }
    }

    pub fn intf(&self) -> &QtIntfContext {
        &self.p_intf
    }

    pub fn taskbar_message_id(&self) -> u32 {
        self.taskbar_wmsg
    }

    pub fn set_taskbar_message_id(&mut self, msg_id: u32) {
        self.taskbar_wmsg = msg_id;
    }

    pub fn set_playlist_state(&mut self, count: usize, has_prev: bool, has_next: bool) {
        self.playlist_count = count;
        self.has_prev = has_prev;
        self.has_next = has_next;
    }

    pub fn set_playing_state(&mut self, state: PlayingState) {
        self.playing_state = state;
    }

    pub fn set_has_video_output(&mut self, has_video: bool) {
        self.has_video_output = has_video;
    }

    pub fn taskbar_list(&self) -> Option<&TaskbarList3> {
        self.p_taskbl.as_ref()
    }

    pub fn image_list(&self) -> Option<&ImageListHandle> {
        self.himl.as_ref()
    }

    pub fn com_holder(&self) -> Option<&ComHolder> {
        self.m_com_holder.as_ref()
    }

    pub fn take_dispatched_actions(&mut self) -> Vec<MediaControlAction> {
        std::mem::take(&mut self.dispatched_actions)
    }

    /// Creates the Windows 7+ taskbar thumbbar image list and 3 playback buttons.
    pub fn create_task_bar_buttons(&mut self) -> VlcResult<()> {
        self.himl = None;

        let Some(ref window) = self.m_window else {
            return Ok(());
        };
        if window.win_id().is_none() {
            return Ok(());
        }

        let com = ComHolder::new()?;
        self.m_com_holder = Some(com);

        let mut taskbl = TaskbarList3::default();
        taskbl.hr_init();

        let himl = ImageListHandle {
            icon_width: 16,
            icon_height: 16,
            icons: vec![
                ":/win7/prev.svg".to_string(),
                ":/win7/pause.svg".to_string(),
                ":/win7/play.svg".to_string(),
                ":/win7/next.svg".to_string(),
            ],
        };

        let dw_mask = THB_BITMAP | THB_FLAGS;
        let thb_buttons = [
            ThumbButton {
                dw_mask,
                id: 0,
                bitmap: 0,
                flags: if self.has_prev { THBF_ENABLED } else { THBF_DISABLED },
            },
            ThumbButton {
                dw_mask,
                id: 1,
                bitmap: 2,
                flags: if self.playlist_count > 0 { THBF_ENABLED } else { THBF_DISABLED },
            },
            ThumbButton {
                dw_mask,
                id: 2,
                bitmap: 3,
                flags: if self.has_next { THBF_ENABLED } else { THBF_DISABLED },
            },
        ];

        taskbl.thumb_bar_set_image_list(himl.clone())?;
        taskbl.thumb_bar_add_buttons(thb_buttons)?;

        self.himl = Some(himl);
        self.p_taskbl = Some(taskbl);

        if self.playing_state == PlayingState::Playing {
            self.change_thumbbar_buttons();
        }
        Ok(())
    }

    /// Updates thumbbar button icons and enabled states based on current playback/playlist state.
    pub fn change_thumbbar_buttons(&mut self) {
        let Some(ref mut taskbl) = self.p_taskbl else {
            return;
        };

        let play_pause_bitmap = match self.playing_state {
            PlayingState::Playing => 1,
            PlayingState::Started
            | PlayingState::Paused
            | PlayingState::Stopping
            | PlayingState::Stopped => 2,
        };

        let dw_mask = THB_BITMAP | THB_FLAGS;
        let thb_buttons = [
            ThumbButton {
                dw_mask,
                id: 0,
                bitmap: 0,
                flags: if self.has_prev { THBF_ENABLED } else { THBF_DISABLED },
            },
            ThumbButton {
                dw_mask,
                id: 1,
                bitmap: play_pause_bitmap,
                flags: THBF_ENABLED,
            },
            ThumbButton {
                dw_mask,
                id: 2,
                bitmap: 3,
                flags: if self.has_next { THBF_ENABLED } else { THBF_DISABLED },
            },
        ];

        let has_win_id = self.m_window.as_ref().and_then(QtWindowHandle::win_id).is_some();
        if !has_win_id {
            return;
        }

        let _ = taskbl.thumb_bar_update_buttons(thb_buttons);
        if !self.has_video_output {
            let _ = taskbl.set_thumbnail_clip_null();
        }
    }

    /// Slot invoked when playlist item count changes.
    pub fn playlist_item_count_changed(&mut self, item_id: usize) {
        self.playlist_count = item_id;
        self.change_thumbbar_buttons();
    }

    /// Slot invoked when video fullscreen state changes; refreshes thumbbar on exit.
    pub fn on_video_fullscreen_changed(&mut self, fs: bool) {
        if !fs {
            self.change_thumbbar_buttons();
        }
    }
}

impl NativeEventFilter for WinTaskbarWidget {
    fn native_event_filter(
        &mut self,
        _event_type: &[u8],
        message: &NativeMessage,
        _result: Option<&mut isize>,
    ) -> bool {
        let Some(win_id) = self.m_window.as_ref().and_then(QtWindowHandle::win_id) else {
            return false;
        };
        if message.hwnd != win_id {
            return false;
        }

        if message.message == self.taskbar_wmsg && self.taskbar_wmsg != 0 {
            let _ = self.create_task_bar_buttons();
        }

        if message.message == WM_COMMAND && hiword(message.w_param) == THBN_CLICKED {
            match loword(message.w_param) {
                0 => self.dispatched_actions.push(MediaControlAction::Prev),
                1 => self.dispatched_actions.push(MediaControlAction::TogglePlayPause),
                2 => self.dispatched_actions.push(MediaControlAction::Next),
                _ => {}
            }
        }

        false
    }
}

impl Drop for WinTaskbarWidget {
    fn drop(&mut self) {
        self.himl = None;
        self.p_taskbl = None;
        self.m_com_holder = None;
    }
}

/// Pure-Rust port of `MainCtxWin32` from `modules/gui/qt/maininterface/mainctx_win32.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainCtxWin32 {
    intf: QtIntfContext,
    os_version: OperatingSystemVersion,
    m_disable_volume_keys: bool,
    disable_volume_keys_signals: Vec<bool>,
}

impl MainCtxWin32 {
    /// Constructs a `MainCtxWin32` from the interface context using the current OS version.
    pub fn new(intf: QtIntfContext) -> Self {
        Self::with_os_version(intf, OperatingSystemVersion::current())
    }

    /// Constructs a `MainCtxWin32` with an explicit [`OperatingSystemVersion`].
    pub fn with_os_version(intf: QtIntfContext, os_version: OperatingSystemVersion) -> Self {
        let m_disable_volume_keys = intf.disable_volume_keys;
        Self {
            intf,
            os_version,
            m_disable_volume_keys,
            disable_volume_keys_signals: Vec::new(),
        }
    }

    /// Property getter `MainCtxWin32::getDisableVolumeKeys()`.
    pub fn get_disable_volume_keys(&self) -> bool {
        self.m_disable_volume_keys
    }

    /// Returns true if the platform handles window shadows with CSD (Windows 8+).
    pub fn platform_handles_shadows_with_csd(&self) -> bool {
        self.os_version >= OperatingSystemVersion::WINDOWS_8
    }

    /// Returns true if the platform handles window resize borders with CSD (Windows 8+).
    pub fn platform_handles_resize_with_csd(&self) -> bool {
        self.os_version >= OperatingSystemVersion::WINDOWS_8
    }

    /// Pure-Rust port of `MainCtxWin32::createWindowWithoutRedirectionSurfaceImpl(QWindow*)`.
    pub fn create_window_without_redirection_surface_impl(
        window: &mut QtWindowHandle,
    ) -> VlcResult<bool> {
        if window.has_handle() {
            let already_has_no_redirection_bitmap =
                (window.extended_style & WS_EX_NOREDIRECTIONBITMAP) != 0;
            return Ok(already_has_no_redirection_bitmap);
        }

        let env_val = window
            .redirection_surface_env_override
            .clone()
            .or_else(|| std::env::var(QT_QPA_DISABLE_REDIRECTION_SURFACE).ok());

        let redirection_surface_is_explicitly_wanted = match env_val {
            Some(ref s) if !s.is_empty() => s.trim().parse::<i32>().unwrap_or(0) == 0,
            _ => false,
        };

        if redirection_surface_is_explicitly_wanted {
            return Ok(false);
        }

        window.redirection_surface_disabled = true;
        window.extended_style |= WS_EX_NOREDIRECTIONBITMAP;
        window.create();
        Ok(true)
    }

    /// Pure-Rust port of `MainCtxWin32::createWindowWithoutRedirectionSurface(QWindow*)`.
    ///
    /// Only applicable when `p_compositor->type() == DirectCompositionCompositor`.
    pub fn create_window_without_redirection_surface(
        &self,
        window: &mut QtWindowHandle,
    ) -> VlcResult<bool> {
        if self.intf.compositor_type != CompositorType::DirectCompositionCompositor {
            return Ok(false);
        }
        Self::create_window_without_redirection_surface_impl(window)
    }

    /// Updates the underlying preference value and calls [`Self::reload_prefs`].
    pub fn set_pref_disable_volume_keys(&mut self, disable: bool) {
        self.intf.disable_volume_keys = disable;
        self.reload_prefs();
    }

    /// Reloads preferences from `intf` and records `disableVolumeKeysChanged` if changed.
    pub fn reload_prefs(&mut self) {
        let disable_volume_keys = self.intf.disable_volume_keys;
        if disable_volume_keys != self.m_disable_volume_keys {
            self.m_disable_volume_keys = disable_volume_keys;
            self.disable_volume_keys_signals.push(disable_volume_keys);
        }
    }

    /// Drains recorded `disableVolumeKeysChanged` signal emissions.
    pub fn take_disable_volume_keys_signals(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.disable_volume_keys_signals)
    }

    pub fn intf(&self) -> &QtIntfContext {
        &self.intf
    }
}

/// Internal CSD Win32 event handler state held by [`InterfaceWindowHandlerWin32`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsdWin32EventHandler {
    pub use_client_side_decoration: bool,
    pub platform_handles_resize: bool,
    pub tracking_mouse: bool,
}

impl CsdWin32EventHandler {
    pub fn new(use_client_side_decoration: bool, platform_handles_resize: bool) -> Self {
        Self {
            use_client_side_decoration,
            platform_handles_resize,
            tracking_mouse: false,
        }
    }

    pub fn set_use_client_side_decoration(&mut self, use_csd: bool) {
        self.use_client_side_decoration = use_csd;
    }
}

/// Visibility transition requested by [`InterfaceWindowHandlerWin32::toggle_window_visibility`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VisibilityTransition {
    Show { activate: bool },
    RestoreFromMinimized { activate: bool },
    Hide,
    Activate,
    NoOp,
}

/// Pure-Rust port of `InterfaceWindowHandlerWin32` from
/// `modules/gui/qt/maininterface/mainctx_win32.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceWindowHandlerWin32 {
    intf: QtIntfContext,
    window: QtWindowHandle,
    m_csd_window_event_handler: Option<CsdWin32EventHandler>,
    m_disable_volume_keys: bool,
    m_is_window_tiled: bool,
    use_client_side_decoration: bool,
    last_visibility_transition: Option<VisibilityTransition>,
    dispatched_commands: Vec<MediaControlAction>,
}

impl InterfaceWindowHandlerWin32 {
    /// Constructs an `InterfaceWindowHandlerWin32` bound to `main_ctx` and `window`.
    pub fn new(intf: QtIntfContext, main_ctx: &MainCtxWin32, window: QtWindowHandle) -> Self {
        let csd_handler = if main_ctx.platform_handles_resize_with_csd()
            || main_ctx.platform_handles_shadows_with_csd()
        {
            Some(CsdWin32EventHandler::new(
                intf.use_client_side_decoration,
                main_ctx.platform_handles_resize_with_csd(),
            ))
        } else {
            None
        };

        Self {
            use_client_side_decoration: intf.use_client_side_decoration,
            intf,
            window,
            m_csd_window_event_handler: csd_handler,
            m_disable_volume_keys: main_ctx.get_disable_volume_keys(),
            m_is_window_tiled: false,
            last_visibility_transition: None,
            dispatched_commands: Vec::new(),
        }
    }

    pub fn window(&self) -> &QtWindowHandle {
        &self.window
    }

    pub fn window_mut(&mut self) -> &mut QtWindowHandle {
        &mut self.window
    }

    pub fn intf(&self) -> &QtIntfContext {
        &self.intf
    }

    pub fn use_client_side_decoration(&self) -> bool {
        self.use_client_side_decoration
    }

    pub fn set_disable_volume_keys(&mut self, disable: bool) {
        self.m_disable_volume_keys = disable;
    }

    pub fn disable_volume_keys(&self) -> bool {
        self.m_disable_volume_keys
    }

    pub fn is_window_tiled(&self) -> bool {
        self.m_is_window_tiled
    }

    pub fn csd_event_handler(&self) -> Option<&CsdWin32EventHandler> {
        self.m_csd_window_event_handler.as_ref()
    }

    pub fn last_visibility_transition(&self) -> Option<VisibilityTransition> {
        self.last_visibility_transition
    }

    pub fn take_dispatched_commands(&mut self) -> Vec<MediaControlAction> {
        std::mem::take(&mut self.dispatched_commands)
    }

    /// Toggles window visibility according to current state and optional window occlusion.
    pub fn toggle_window_visibility(&mut self, request_activate: bool) {
        self.toggle_window_visibility_with_occlusion(request_activate, false, false);
    }

    /// Toggles window visibility given whether an activating non-topmost window sits above it.
    pub fn toggle_window_visibility_with_occlusion(
        &mut self,
        request_activate: bool,
        has_occluding_window: bool,
        occluding_is_topmost: bool,
    ) {
        let transition = match self.window.visibility {
            WindowVisibility::Hidden => {
                self.window.visibility = WindowVisibility::Windowed;
                VisibilityTransition::Show {
                    activate: request_activate,
                }
            }
            WindowVisibility::Minimized => {
                self.window.visibility = WindowVisibility::Windowed;
                VisibilityTransition::RestoreFromMinimized {
                    activate: request_activate,
                }
            }
            _ => {
                if self.window.win_id().is_none() {
                    VisibilityTransition::NoOp
                } else if !has_occluding_window || occluding_is_topmost {
                    self.window.visibility = WindowVisibility::Hidden;
                    VisibilityTransition::Hide
                } else if request_activate {
                    VisibilityTransition::Activate
                } else {
                    VisibilityTransition::NoOp
                }
            }
        };
        self.last_visibility_transition = Some(transition);
    }

    /// Handles Qt window events (updates `m_is_window_tiled` on `WindowEvent::Resize`).
    pub fn event_filter(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::Resize {
            is_snapped_or_tiled,
            ..
        } = event
        {
            self.m_is_window_tiled = self.window.win_id().is_some() && *is_snapped_or_tiled;
        }
        false
    }

    /// Updates client-side decoration settings on the window / CSD handler.
    pub fn update_csd_window_settings(&mut self, use_client_side_decoration: bool) {
        self.use_client_side_decoration = use_client_side_decoration;
        if let Some(ref mut handler) = self.m_csd_window_event_handler {
            handler.set_use_client_side_decoration(use_client_side_decoration);
        }
    }
}

impl NativeEventFilter for InterfaceWindowHandlerWin32 {
    fn native_event_filter(
        &mut self,
        _event_type: &[u8],
        message: &NativeMessage,
        mut result: Option<&mut isize>,
    ) -> bool {
        if message.message != WM_APPCOMMAND {
            return false;
        }

        let cmd = get_appcommand_lparam(message.l_param);
        if self.m_disable_volume_keys
            && matches!(
                cmd,
                APPCOMMAND_VOLUME_DOWN | APPCOMMAND_VOLUME_UP | APPCOMMAND_VOLUME_MUTE
            )
        {
            return false;
        }

        let action = match cmd {
            APPCOMMAND_MEDIA_PLAY_PAUSE => Some(MediaControlAction::TogglePlayPause),
            APPCOMMAND_MEDIA_PLAY => Some(MediaControlAction::Play),
            APPCOMMAND_MEDIA_PAUSE => Some(MediaControlAction::Pause),
            APPCOMMAND_MEDIA_CHANNEL_DOWN | APPCOMMAND_MEDIA_PREVIOUSTRACK => {
                Some(MediaControlAction::Prev)
            }
            APPCOMMAND_MEDIA_CHANNEL_UP | APPCOMMAND_MEDIA_NEXTTRACK => {
                Some(MediaControlAction::Next)
            }
            APPCOMMAND_MEDIA_STOP => Some(MediaControlAction::Stop),
            APPCOMMAND_MEDIA_RECORD => Some(MediaControlAction::ToggleRecord),
            APPCOMMAND_VOLUME_DOWN => Some(MediaControlAction::VolumeDown),
            APPCOMMAND_VOLUME_UP => Some(MediaControlAction::VolumeUp),
            APPCOMMAND_VOLUME_MUTE => Some(MediaControlAction::ToggleMuted),
            APPCOMMAND_MEDIA_FAST_FORWARD => Some(MediaControlAction::Faster),
            APPCOMMAND_MEDIA_REWIND => Some(MediaControlAction::Slower),
            APPCOMMAND_HELP => Some(MediaControlAction::MediaInfoDialog),
            APPCOMMAND_OPEN => Some(MediaControlAction::SimpleOpenDialog),
            _ => None,
        };

        let handled = if let Some(act) = action {
            self.dispatched_commands.push(act);
            true
        } else {
            false
        };

        if let Some(res) = result.as_deref_mut() {
            *res = if handled { 1 } else { 0 };
        }
        handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_ctx_win32_csd_and_redirection_surface() {
        let intf_dcomp = QtIntfContext {
            compositor_type: CompositorType::DirectCompositionCompositor,
            disable_volume_keys: false,
            use_client_side_decoration: true,
        };
        let win7_ctx = MainCtxWin32::with_os_version(intf_dcomp.clone(), OperatingSystemVersion::WINDOWS_7);
        assert!(!win7_ctx.platform_handles_shadows_with_csd());
        assert!(!win7_ctx.platform_handles_resize_with_csd());

        let mut win8_ctx = MainCtxWin32::with_os_version(intf_dcomp, OperatingSystemVersion::WINDOWS_8);
        assert!(win8_ctx.platform_handles_shadows_with_csd());
        assert!(win8_ctx.platform_handles_resize_with_csd());

        // DirectComposition creates window without redirection surface
        let mut window = QtWindowHandle::new(None);
        assert!(win8_ctx.create_window_without_redirection_surface(&mut window).unwrap());
        assert!(window.has_handle());
        assert_ne!(window.extended_style & WS_EX_NOREDIRECTIONBITMAP, 0);

        // Non-DirectComposition compositor skips redirection surface removal
        let intf_win7_comp = QtIntfContext {
            compositor_type: CompositorType::Win7Compositor,
            ..Default::default()
        };
        let non_dcomp_ctx = MainCtxWin32::new(intf_win7_comp);
        let mut window2 = QtWindowHandle::new(None);
        assert!(!non_dcomp_ctx.create_window_without_redirection_surface(&mut window2).unwrap());
        assert!(!window2.has_handle());

        // Explicit env opt-out ("0") preserves redirection surface
        let mut window3 = QtWindowHandle {
            redirection_surface_env_override: Some("0".to_string()),
            ..Default::default()
        };
        assert!(!win8_ctx.create_window_without_redirection_surface(&mut window3).unwrap());

        // Volume keys preference signal emission on change only
        win8_ctx.set_pref_disable_volume_keys(true);
        win8_ctx.reload_prefs();
        assert!(win8_ctx.get_disable_volume_keys());
        assert_eq!(win8_ctx.take_disable_volume_keys_signals(), vec![true]);
    }

    #[test]
    fn win_taskbar_widget_creates_and_updates_thumbbar_buttons() {
        let mut widget = WinTaskbarWidget::new(QtIntfContext::default(), Some(QtWindowHandle::new(Some(42))));
        widget.set_playlist_state(3, true, false);
        widget.set_playing_state(PlayingState::Playing);

        let wmsg = widget.taskbar_message_id();
        let created_msg = NativeMessage {
            hwnd: 42,
            message: wmsg,
            w_param: 0,
            l_param: 0,
        };
        assert!(!widget.native_event_filter(b"windows_generic_MSG", &created_msg, None));

        let taskbl = widget.taskbar_list().expect("taskbar list initialized");
        let btns = taskbl.buttons.expect("thumb buttons created");
        assert_eq!(btns[0].flags, THBF_ENABLED);
        assert_eq!(btns[1].bitmap, 1); // Pause icon when Playing
        assert_eq!(btns[2].flags, THBF_DISABLED);
        assert!(taskbl.thumbnail_clip_reset);

        let click_next = NativeMessage {
            hwnd: 42,
            message: WM_COMMAND,
            w_param: ((THBN_CLICKED as usize) << 16) | 1,
            l_param: 0,
        };
        widget.native_event_filter(b"windows_generic_MSG", &click_next, None);
        assert_eq!(
            widget.take_dispatched_actions(),
            vec![MediaControlAction::TogglePlayPause]
        );
    }

    #[test]
    fn interface_window_handler_appcommand_and_visibility() {
        let intf = QtIntfContext {
            compositor_type: CompositorType::DirectCompositionCompositor,
            disable_volume_keys: true,
            use_client_side_decoration: true,
        };
        let main_ctx = MainCtxWin32::new(intf.clone());
        let mut handler = InterfaceWindowHandlerWin32::new(intf, &main_ctx, QtWindowHandle::new(Some(99)));
        assert!(handler.csd_event_handler().is_some());

        // Volume keys disabled -> WM_APPCOMMAND volume up is ignored
        let mut res = 0isize;
        let vol_up = NativeMessage {
            hwnd: 99,
            message: WM_APPCOMMAND,
            w_param: 0,
            l_param: (((APPCOMMAND_VOLUME_UP as u16) as usize | 0x8000) << 16) as isize,
        };
        assert!(!handler.native_event_filter(b"windows_generic_MSG", &vol_up, Some(&mut res)));

        // Play/pause appcommand is handled and sets result = 1
        let play_pause = NativeMessage {
            hwnd: 99,
            message: WM_APPCOMMAND,
            w_param: 0,
            l_param: (((APPCOMMAND_MEDIA_PLAY_PAUSE as u16) as usize) << 16) as isize,
        };
        assert!(handler.native_event_filter(b"windows_generic_MSG", &play_pause, Some(&mut res)));
        assert_eq!(res, 1);
        assert_eq!(
            handler.take_dispatched_commands(),
            vec![MediaControlAction::TogglePlayPause]
        );

        // Window visibility toggle & resize tiling detection
        handler.toggle_window_visibility(true);
        assert_eq!(handler.window().visibility, WindowVisibility::Hidden);
        assert_eq!(handler.last_visibility_transition(), Some(VisibilityTransition::Hide));

        handler.toggle_window_visibility(true);
        assert_eq!(handler.window().visibility, WindowVisibility::Windowed);
        assert_eq!(
            handler.last_visibility_transition(),
            Some(VisibilityTransition::Show { activate: true })
        );

        handler.event_filter(&WindowEvent::Resize {
            width: 960,
            height: 1040,
            is_snapped_or_tiled: true,
        });
        assert!(handler.is_window_tiled());
    }
}
