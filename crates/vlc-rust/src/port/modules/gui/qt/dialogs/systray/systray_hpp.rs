//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/systray/systray.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/systray/systray.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Models the `VLCSystray` system tray controller, menu structure, activation
//! handling, tooltip/notification dispatch, and interface visibility toggles
//! in safe, self-contained pure Rust.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC notification setting: never display track-change tray popups.
pub const NOTIFICATION_NEVER: i32 = 0;
/// Upstream VLC notification setting: notify only when the window is hidden or minimized.
pub const NOTIFICATION_MINIMIZED: i32 = 1;
/// Upstream VLC notification setting: always display track-change tray popups.
pub const NOTIFICATION_ALWAYS: i32 = 2;

/// Default systray tooltip and popup title used by VLC's Qt interface.
pub const DEFAULT_SYSTRAY_TITLE: &str = "VLC media player";

/// Default notification popup duration in milliseconds (`showMessage(..., 3000)`).
pub const DEFAULT_NOTIFICATION_TIMEOUT_MS: i32 = 3000;

/// Typed representation of the `"qt-notification"` integer setting.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum NotificationSetting {
    #[default]
    Never = NOTIFICATION_NEVER,
    Minimized = NOTIFICATION_MINIMIZED,
    Always = NOTIFICATION_ALWAYS,
}

impl NotificationSetting {
    /// Converts a raw VLC integer variable value into a [`NotificationSetting`].
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            NOTIFICATION_NEVER => Ok(Self::Never),
            NOTIFICATION_MINIMIZED => Ok(Self::Minimized),
            NOTIFICATION_ALWAYS => Ok(Self::Always),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid qt-notification setting: {value}"
            ))),
        }
    }

    /// Returns the raw integer representation expected by `var_InheritInteger`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Mirrors `QSystemTrayIcon::ActivationReason`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ActivationReason {
    #[default]
    Unknown,
    Context,
    DoubleClick,
    Trigger,
    MiddleClick,
}

/// Mirrors `QSystemTrayIcon::MessageIcon` (plus custom artwork path support).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub enum TrayMessageIcon {
    #[default]
    NoIcon,
    Information,
    Warning,
    Critical,
    Artwork(String),
}

/// Mirrors `QWindow::Visibility` states tracked by `MainCtx`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InterfaceVisibility {
    Hidden,
    #[default]
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Menu entries populated by `VLCSystray::update()` in `m_menu`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum SystrayMenuAction {
    HideInterface,
    ShowInterface,
    PlaylistEntries,
    ControlEntries,
    VolumeEntries,
    OpenMedia,
    Quit,
    Separator,
    Custom(String),
}

/// Pure-Rust representation of `std::unique_ptr<QMenu> m_menu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SystrayMenu {
    pub title: String,
    pub icon_name: String,
    pub actions: Vec<SystrayMenuAction>,
}

impl SystrayMenu {
    /// Creates a new tray context menu with a title and icon identifier.
    pub fn new(title: impl Into<String>, icon_name: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            icon_name: icon_name.into(),
            actions: Vec::new(),
        }
    }

    /// Removes all menu actions (`QMenu::clear()`).
    pub fn clear(&mut self) {
        self.actions.clear();
    }

    /// Appends an action to the tray context menu.
    pub fn add_action(&mut self, action: SystrayMenuAction) {
        self.actions.push(action);
    }

    /// Appends a visual separator (`QMenu::addSeparator()`).
    pub fn add_separator(&mut self) {
        self.actions.push(SystrayMenuAction::Separator);
    }

    /// Returns the ordered list of menu actions.
    pub fn actions(&self) -> &[SystrayMenuAction] {
        &self.actions
    }
}

/// Artwork metadata associated with the active player item for tray popups.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TrayArtwork {
    pub local_path: String,
    pub width: u32,
    pub height: u32,
}

impl TrayArtwork {
    /// Returns `true` when the artwork dimensions are non-empty and nearly square
    /// (`|width / height - 1.0| < 0.2`), matching upstream `VLCSystray::updateTooltipName`.
    pub fn is_valid_square(&self) -> bool {
        if self.local_path.is_empty() || self.width == 0 || self.height == 0 {
            return false;
        }
        let ratio = self.width as f64 / self.height as f64;
        (ratio - 1.0).abs() < 0.2
    }
}

/// Recorded tray balloon notification emitted via `QSystemTrayIcon::showMessage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrayNotification {
    pub title: String,
    pub message: String,
    pub icon: TrayMessageIcon,
    pub timeout: VlcTick,
}

/// Pure-Rust representation of `MainCtx* m_ctx`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MainCtx {
    pub use_xmas_cone: bool,
    pub interface_visibility: InterfaceVisibility,
    pub window_raised: bool,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            use_xmas_cone: false,
            interface_visibility: InterfaceVisibility::Windowed,
            window_raised: false,
        }
    }
}

impl MainCtx {
    /// Mirrors `MainCtx::toggleWindowVisibility(bool raise)`.
    pub fn toggle_window_visibility(&mut self, raise: bool) {
        if self.interface_visibility == InterfaceVisibility::Hidden {
            self.interface_visibility = InterfaceVisibility::Windowed;
            self.window_raised = raise;
        } else {
            self.interface_visibility = InterfaceVisibility::Hidden;
            self.window_raised = false;
        }
    }

    /// Mirrors `MainCtx::setInterfaceVisibible(bool visible, bool raise)`.
    pub fn set_interface_visible(&mut self, visible: bool, raise: bool) {
        if visible {
            if self.interface_visibility == InterfaceVisibility::Hidden {
                self.interface_visibility = InterfaceVisibility::Windowed;
            }
            self.window_raised = raise;
        } else {
            self.interface_visibility = InterfaceVisibility::Hidden;
            self.window_raised = false;
        }
    }
}

/// Pure-Rust representation of `qt_intf_t* m_intf`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntf {
    pub notification_setting: i32,
    pub is_playing: bool,
    pub has_playlist_controller: bool,
    pub artwork: Option<TrayArtwork>,
    pub play_pause_toggles: u64,
}

impl QtIntf {
    /// Mirrors `m_intf->p_mainPlaylistController->togglePlayPause()`.
    pub fn toggle_play_pause(&mut self) -> bool {
        if !self.has_playlist_controller {
            return false;
        }
        self.is_playing = !self.is_playing;
        self.play_pause_toggles += 1;
        true
    }
}

/// Pure-Rust port of `class VLCSystray : public QSystemTrayIcon` from `systray.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCSystray {
    m_ctx: MainCtx,
    m_intf: QtIntf,
    m_notification_setting: i32,
    m_menu: Option<SystrayMenu>,
    system_tray_available: bool,
    visible: bool,
    include_visibility_toggle: bool,
    icon_name: String,
    tooltip: String,
    notifications: Vec<TrayNotification>,
}

impl VLCSystray {
    /// Constructs a new [`VLCSystray`] mirroring `VLCSystray::VLCSystray(MainCtx*, QObject*)`.
    ///
    /// Selects the standard or Xmas cone icon, sets the initial `"VLC media player"`
    /// tooltip, allocates `m_menu`, builds the initial menu via [`Self::update`], and
    /// marks the tray icon visible.
    pub fn new(ctx: MainCtx, intf: QtIntf) -> Self {
        let notification_setting = intf.notification_setting;
        let icon_name = if ctx.use_xmas_cone {
            "vlc-xmas"
        } else {
            "vlc"
        }
        .to_owned();

        let menu = SystrayMenu::new(DEFAULT_SYSTRAY_TITLE, icon_name.clone());

        let mut tray = Self {
            m_ctx: ctx,
            m_intf: intf,
            m_notification_setting: notification_setting,
            m_menu: Some(menu),
            system_tray_available: true,
            visible: true,
            include_visibility_toggle: true,
            icon_name,
            tooltip: DEFAULT_SYSTRAY_TITLE.to_owned(),
            notifications: Vec::new(),
        };
        tray.update();
        tray
    }

    /// Mirrors `bool VLCSystray::isAvailableAndVisible() const`.
    pub const fn is_available_and_visible(&self) -> bool {
        self.system_tray_available && self.visible
    }

    /// Updates whether the host environment reports a system tray.
    pub fn set_system_tray_available(&mut self, available: bool) {
        self.system_tray_available = available;
    }

    /// Shows or hides the tray icon (`QSystemTrayIcon::setVisible`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Configures whether `update()` prepends the hide/show window menu item
    /// (enabled on non-macOS targets, omitted on `Q_OS_MAC`).
    pub fn set_include_visibility_toggle(&mut self, include: bool) {
        self.include_visibility_toggle = include;
        self.update();
    }

    /// Rebuilds the tray context menu (`void VLCSystray::update()`).
    pub fn update(&mut self) {
        let visibility = self.m_ctx.interface_visibility;
        let include_toggle = self.include_visibility_toggle;
        let menu = self.m_menu.get_or_insert_with(|| {
            SystrayMenu::new(DEFAULT_SYSTRAY_TITLE, self.icon_name.clone())
        });
        menu.clear();

        if include_toggle {
            if visibility != InterfaceVisibility::Hidden {
                menu.add_action(SystrayMenuAction::HideInterface);
            } else {
                menu.add_action(SystrayMenuAction::ShowInterface);
            }
            menu.add_separator();
        }

        menu.add_action(SystrayMenuAction::PlaylistEntries);
        menu.add_action(SystrayMenuAction::ControlEntries);
        menu.add_action(SystrayMenuAction::VolumeEntries);
        menu.add_separator();
        menu.add_action(SystrayMenuAction::OpenMedia);
        menu.add_action(SystrayMenuAction::Quit);
    }

    /// Hides the main interface and refreshes the tray menu (`void hideUpdateMenu()`).
    pub fn hide_update_menu(&mut self) {
        self.m_ctx.set_interface_visible(false, false);
        self.update();
    }

    /// Toggles main interface visibility and refreshes the tray menu (`void toggleUpdateMenu()`).
    pub fn toggle_update_menu(&mut self) {
        self.m_ctx.toggle_window_visibility(true);
        self.update();
    }

    /// Shows and raises the main interface and refreshes the tray menu (`void showUpdateMenu()`).
    pub fn show_update_menu(&mut self) {
        self.m_ctx.set_interface_visible(true, true);
        self.update();
    }

    /// Updates the tooltip and optionally emits a track-change popup notification
    /// (`void updateTooltipName(const QString&)`).
    pub fn update_tooltip_name(&mut self, name: &str) {
        if name.is_empty() {
            self.tooltip = DEFAULT_SYSTRAY_TITLE.to_owned();
        } else {
            self.tooltip = name.to_owned();
            let window_visibility = self.m_ctx.interface_visibility;
            let should_notify = self.m_notification_setting == NOTIFICATION_ALWAYS
                || (self.m_notification_setting == NOTIFICATION_MINIMIZED
                    && matches!(
                        window_visibility,
                        InterfaceVisibility::Hidden | InterfaceVisibility::Minimized
                    ));

            if should_notify {
                let icon = match &self.m_intf.artwork {
                    Some(art) if art.is_valid_square() => {
                        TrayMessageIcon::Artwork(art.local_path.clone())
                    }
                    _ => TrayMessageIcon::NoIcon,
                };
                self.notifications.push(TrayNotification {
                    title: DEFAULT_SYSTRAY_TITLE.to_owned(),
                    message: name.to_owned(),
                    icon,
                    timeout: vlc_tick_from_ms(i64::from(DEFAULT_NOTIFICATION_TIMEOUT_MS)),
                });
            }
        }
        self.update();
    }

    /// Handles a click/activation event on the tray icon
    /// (`void handleClick(QSystemTrayIcon::ActivationReason)`).
    pub fn handle_click(&mut self, reason: ActivationReason) {
        match reason {
            ActivationReason::Trigger | ActivationReason::DoubleClick => {
                self.toggle_update_menu();
            }
            ActivationReason::MiddleClick => {
                self.m_intf.toggle_play_pause();
            }
            ActivationReason::Unknown | ActivationReason::Context => {}
        }
    }

    /// Returns the active tray icon identifier.
    pub fn icon_name(&self) -> &str {
        &self.icon_name
    }

    /// Returns the active tray tooltip string.
    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }

    /// Returns the cached `qt-notification` setting (`m_notificationSetting`).
    pub const fn notification_setting(&self) -> i32 {
        self.m_notification_setting
    }

    /// Updates `m_notificationSetting`, validating it against known VLC constants.
    pub fn set_notification_setting(&mut self, setting: NotificationSetting) {
        self.m_notification_setting = setting.as_raw();
        self.m_intf.notification_setting = setting.as_raw();
    }

    /// Returns a reference to the tray context menu (`m_menu`).
    pub fn menu(&self) -> Option<&SystrayMenu> {
        self.m_menu.as_ref()
    }

    /// Returns recorded notifications emitted by [`Self::update_tooltip_name`].
    pub fn notifications(&self) -> &[TrayNotification] {
        &self.notifications
    }

    /// Clears recorded notifications.
    pub fn clear_notifications(&mut self) {
        self.notifications.clear();
    }

    /// Returns a reference to the underlying `MainCtx`.
    pub const fn ctx(&self) -> &MainCtx {
        &self.m_ctx
    }

    /// Returns a mutable reference to the underlying `MainCtx`.
    pub fn ctx_mut(&mut self) -> &mut MainCtx {
        &mut self.m_ctx
    }

    /// Returns a reference to the underlying `qt_intf_t` state.
    pub const fn intf(&self) -> &QtIntf {
        &self.m_intf
    }

    /// Returns a mutable reference to the underlying `qt_intf_t` state.
    pub fn intf_mut(&mut self) -> &mut QtIntf {
        &mut self.m_intf
    }
}

impl fmt::Display for VLCSystray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCSystray(icon={}, tooltip={:?}, available_and_visible={})",
            self.icon_name,
            self.tooltip,
            self.is_available_and_visible()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_setting_constants_and_conversion() {
        assert_eq!(NotificationSetting::from_raw(NOTIFICATION_NEVER), Ok(NotificationSetting::Never));
        assert_eq!(
            NotificationSetting::from_raw(NOTIFICATION_MINIMIZED),
            Ok(NotificationSetting::Minimized)
        );
        assert_eq!(
            NotificationSetting::from_raw(NOTIFICATION_ALWAYS),
            Ok(NotificationSetting::Always)
        );
        assert_eq!(NotificationSetting::Always.as_raw(), 2);
        assert!(matches!(
            NotificationSetting::from_raw(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn systray_construction_and_visibility_menu_updates() {
        let ctx = MainCtx {
            use_xmas_cone: true,
            interface_visibility: InterfaceVisibility::Windowed,
            window_raised: false,
        };
        let mut tray = VLCSystray::new(ctx, QtIntf::default());

        assert_eq!(tray.icon_name(), "vlc-xmas");
        assert_eq!(tray.tooltip(), DEFAULT_SYSTRAY_TITLE);
        assert!(tray.is_available_and_visible());
        assert_eq!(
            tray.menu().and_then(|m| m.actions().first()),
            Some(&SystrayMenuAction::HideInterface)
        );

        tray.hide_update_menu();
        assert_eq!(tray.ctx().interface_visibility, InterfaceVisibility::Hidden);
        assert_eq!(
            tray.menu().and_then(|m| m.actions().first()),
            Some(&SystrayMenuAction::ShowInterface)
        );

        tray.show_update_menu();
        assert_eq!(tray.ctx().interface_visibility, InterfaceVisibility::Windowed);
        assert!(tray.ctx().window_raised);
        assert_eq!(
            tray.menu().and_then(|m| m.actions().first()),
            Some(&SystrayMenuAction::HideInterface)
        );

        tray.set_system_tray_available(false);
        assert!(!tray.is_available_and_visible());
    }

    #[test]
    fn handle_click_activation_reasons() {
        let intf = QtIntf {
            has_playlist_controller: true,
            ..QtIntf::default()
        };
        let mut tray = VLCSystray::new(MainCtx::default(), intf);

        tray.handle_click(ActivationReason::Trigger);
        assert_eq!(tray.ctx().interface_visibility, InterfaceVisibility::Hidden);

        tray.handle_click(ActivationReason::DoubleClick);
        assert_eq!(tray.ctx().interface_visibility, InterfaceVisibility::Windowed);
        assert!(tray.ctx().window_raised);

        tray.handle_click(ActivationReason::MiddleClick);
        assert!(tray.intf().is_playing);
        assert_eq!(tray.intf().play_pause_toggles, 1);

        tray.handle_click(ActivationReason::Context);
        tray.handle_click(ActivationReason::Unknown);
        assert!(tray.intf().is_playing);
        assert_eq!(tray.ctx().interface_visibility, InterfaceVisibility::Windowed);
    }

    #[test]
    fn update_tooltip_name_and_artwork_notifications() {
        let intf = QtIntf {
            notification_setting: NOTIFICATION_MINIMIZED,
            artwork: Some(TrayArtwork {
                local_path: "/tmp/cover.png".to_owned(),
                width: 256,
                height: 240,
            }),
            ..QtIntf::default()
        };
        let mut tray = VLCSystray::new(MainCtx::default(), intf);

        // Window is visible, so NOTIFICATION_MINIMIZED must not emit a popup.
        tray.update_tooltip_name("Track 1");
        assert_eq!(tray.tooltip(), "Track 1");
        assert!(tray.notifications().is_empty());

        // Hide window and use non-square artwork -> falls back to NoIcon.
        tray.hide_update_menu();
        tray.intf_mut().artwork = Some(TrayArtwork {
            local_path: "/tmp/wide.png".to_owned(),
            width: 400,
            height: 200,
        });
        tray.update_tooltip_name("Track 2");
        assert_eq!(tray.notifications().len(), 1);
        assert_eq!(tray.notifications()[0].icon, TrayMessageIcon::NoIcon);
        assert_eq!(
            ms_from_vlc_tick(tray.notifications()[0].timeout),
            i64::from(DEFAULT_NOTIFICATION_TIMEOUT_MS)
        );

        // Square artwork within 20% aspect ratio tolerance -> uses Artwork icon.
        tray.intf_mut().artwork = Some(TrayArtwork {
            local_path: "/tmp/square.png".to_owned(),
            width: 256,
            height: 240,
        });
        tray.set_notification_setting(NotificationSetting::Always);
        tray.show_update_menu();
        tray.update_tooltip_name("Track 3");
        assert_eq!(tray.notifications().len(), 2);
        assert_eq!(
            tray.notifications()[1].icon,
            TrayMessageIcon::Artwork("/tmp/square.png".to_owned())
        );

        // Empty track name resets tooltip to default without emitting a notification.
        tray.update_tooltip_name("");
        assert_eq!(tray.tooltip(), DEFAULT_SYSTRAY_TITLE);
        assert_eq!(tray.notifications().len(), 2);
    }
}
