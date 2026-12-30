//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/systray/systray.cpp`
//! (with declarations from `modules/gui/qt/dialogs/systray/systray.hpp` and
//! notification constants from `modules/gui/qt/qt.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later
//! - Crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Implements the VLC Qt system tray controller (`VLCSystray`): icon/menu
//! initialization, show/hide/toggle interface visibility actions, tray click
//! activation handling, now-playing tooltip and balloon notification dispatch
//! with square-artwork aspect-ratio filtering, and context menu rebuilding.

use crate::prelude::*;

/// Default systray tooltip and notification title.
pub const DEFAULT_TOOLTIP: &str = "VLC media player";

/// VLC config variable name controlling systray notifications (`qt-notification`).
pub const NOTIFICATION_SETTING_VAR: &str = "qt-notification";

/// Balloon notification timeout in milliseconds (`3000` ms in upstream `showMessage`).
pub const NOTIFICATION_TIMEOUT_MS: u32 = 3_000;

/// Balloon notification timeout converted to `VlcTick`.
pub const NOTIFICATION_TIMEOUT_TICK: VlcTick = vlc_tick_from_ms(NOTIFICATION_TIMEOUT_MS as i64);

/// Maximum deviation from a 1:1 aspect ratio for artwork shown in tray notifications.
pub const ARTWORK_SQUARE_RATIO_TOLERANCE: f64 = 0.2;

/// Theme icon names and fallback resource paths.
pub const ICON_THEME_VLC: &str = "vlc";
pub const ICON_THEME_VLC_XMAS: &str = "vlc-xmas";
pub const ICON_RES_VLC_256: &str = ":/logo/vlc256.png";
pub const ICON_RES_VLC_128_XMAS: &str = ":/logo/vlc128-xmas.png";
pub const ICON_RES_VLC_16: &str = ":/logo/vlc16.png";
pub const ICON_RES_MENU_FILE: &str = ":/menu/file.svg";
pub const ICON_RES_MENU_EXIT: &str = ":/menu/exit.svg";

/// Upstream menu action labels.
pub const LABEL_HIDE_INTERFACE: &str = "&Hide VLC media player in taskbar";
pub const LABEL_SHOW_INTERFACE: &str = "Sho&w VLC media player";
pub const LABEL_OPEN_MEDIA: &str = "&Open Media";
pub const LABEL_QUIT: &str = "&Quit";

/// Notification policy matching `NOTIFICATION_*` in `modules/gui/qt/qt.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum NotificationSetting {
    #[default]
    Never = 0,
    Minimized = 1,
    Always = 2,
}

impl NotificationSetting {
    /// Converts the integer value returned by `var_InheritInteger(m_intf, "qt-notification")`.
    pub const fn from_int(value: i64) -> Self {
        match value {
            1 => Self::Minimized,
            2 => Self::Always,
            _ => Self::Never,
        }
    }

    /// Converts this setting to a `VlcValue`.
    pub const fn to_vlc_value(self) -> VlcValue {
        VlcValue::Int(self as i64)
    }
}

/// Main window visibility state matching `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    Automatic,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
    Hidden,
}

impl WindowVisibility {
    /// Returns `true` when the interface is hidden or minimized.
    pub const fn is_hidden_or_minimized(self) -> bool {
        matches!(self, Self::Hidden | Self::Minimized)
    }
}

/// Tray icon activation reasons matching `QSystemTrayIcon::ActivationReason`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActivationReason {
    Unknown,
    Context,
    DoubleClick,
    Trigger,
    MiddleClick,
}

/// Icon descriptor used by the tray icon, context menu, and notifications.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum TrayIcon {
    #[default]
    NoIcon,
    Theme {
        name: String,
        fallback_path: String,
    },
    Resource(String),
    File(String),
}

/// Pixel dimensions reported by `QImageReader::size()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ArtworkSize {
    pub width: u32,
    pub height: u32,
}

impl ArtworkSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Matches `QSize::isEmpty()` (`width <= 0 || height <= 0`).
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Checks `std::abs(static_cast<double>(width) / height - 1.0) < 0.2`.
    pub fn is_nearly_square(self) -> bool {
        if self.is_empty() {
            return false;
        }
        let ratio = self.width as f64 / self.height as f64;
        (ratio - 1.0).abs() < ARTWORK_SQUARE_RATIO_TOLERANCE
    }
}

/// Artwork metadata retrieved from `PlayerController::getArtwork()`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ArtworkInfo {
    pub uri: String,
    pub local_file: Option<String>,
    pub readable: bool,
    pub size: Option<ArtworkSize>,
}

impl ArtworkInfo {
    /// Resolves the notification icon following `VLCSystray::updateTooltipName`:
    /// uses the artwork file only when URI and local file are valid, readable,
    /// non-empty, and nearly square (`|w/h - 1.0| < 0.2`).
    pub fn resolve_notification_icon(&self) -> Option<TrayIcon> {
        if self.uri.is_empty() {
            return None;
        }
        let local = self.local_file.as_deref()?;
        if local.is_empty() || !self.readable {
            return None;
        }
        let size = self.size?;
        if size.is_nearly_square() {
            Some(TrayIcon::File(local.to_string()))
        } else {
            None
        }
    }
}

/// Emitted system tray balloon message (`QSystemTrayIcon::showMessage`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SystrayNotification {
    pub title: String,
    pub message: String,
    pub icon: TrayIcon,
    pub timeout_ms: u32,
    pub timeout_tick: VlcTick,
}

/// Identifiers for actions populated inside `VLCSystray::update()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SystrayActionId {
    HideInterface,
    ShowInterface,
    PlaylistEntries,
    ControlEntries,
    VolumeEntries,
    OpenMedia,
    Quit,
}

/// Submenu attached to a menu action (tracked for explicit cleanup, per `QTBUG-11070`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SystraySubmenu {
    pub title: String,
    pub entries: Vec<SystrayMenuEntry>,
}

/// Item inside `VLCMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SystrayMenuEntry {
    Action {
        id: SystrayActionId,
        icon: Option<TrayIcon>,
        label: String,
        submenu: Option<SystraySubmenu>,
    },
    Separator,
}

/// Representation of `VLCMenu` (`m_menu`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SystrayMenu {
    pub title: String,
    pub icon: TrayIcon,
    pub entries: Vec<SystrayMenuEntry>,
}

impl SystrayMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            icon: TrayIcon::NoIcon,
            entries: Vec::new(),
        }
    }

    pub fn set_icon(&mut self, icon: TrayIcon) {
        self.icon = icon;
    }

    pub fn add_action(
        &mut self,
        id: SystrayActionId,
        icon: Option<TrayIcon>,
        label: impl Into<String>,
    ) {
        self.entries.push(SystrayMenuEntry::Action {
            id,
            icon,
            label: label.into(),
            submenu: None,
        });
    }

    pub fn add_submenu_action(
        &mut self,
        id: SystrayActionId,
        icon: Option<TrayIcon>,
        label: impl Into<String>,
        submenu: SystraySubmenu,
    ) {
        self.entries.push(SystrayMenuEntry::Action {
            id,
            icon,
            label: label.into(),
            submenu: Some(submenu),
        });
    }

    pub fn add_separator(&mut self) {
        self.entries.push(SystrayMenuEntry::Separator);
    }

    /// Mirrors `QTBUG-11070`: explicitly clears any attached submenus before
    /// clearing the top-level menu entries, returning the number of submenus cleared.
    pub fn clear_with_submenus(&mut self) -> usize {
        let mut cleared_submenus = 0usize;
        for entry in &mut self.entries {
            if let SystrayMenuEntry::Action { submenu, .. } = entry {
                if let Some(sub) = submenu.take() {
                    drop(sub);
                    cleared_submenus += 1;
                }
            }
        }
        self.entries.clear();
        cleared_submenus
    }
}

/// Host/Qt-bridge contract required by `VlcSystray`.
pub trait SystrayHost {
    fn has_context(&self) -> bool {
        true
    }

    fn has_intf(&self) -> bool {
        true
    }

    fn var_inherit_integer(&self, name: &str) -> VlcResult<i64>;
    fn use_xmas_cone(&self) -> bool;
    fn interface_visibility(&self) -> WindowVisibility;
    fn toggle_window_visibility(&mut self, bring_to_front: bool);
    fn set_interface_visible(&mut self, visible: bool, focus: bool);
    fn has_playlist_controller(&self) -> bool;
    fn toggle_play_pause(&mut self);
    fn player_artwork(&self) -> Option<ArtworkInfo>;
    fn populate_playlist_entries(&self, menu: &mut SystrayMenu);
    fn populate_control_entries(&self, menu: &mut SystrayMenu, show_title: bool);
    fn populate_volume_entries(&self, menu: &mut SystrayMenu);
    fn open_file_dialog(&mut self);
    fn quit(&mut self);

    fn is_macos(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn is_tray_available(&self) -> bool {
        true
    }
}

/// Concrete in-memory `SystrayHost` implementation for standalone pure-Rust execution.
#[derive(Debug, Clone, PartialEq)]
pub struct StandaloneSystrayHost {
    pub has_ctx: bool,
    pub has_interface: bool,
    pub notification_setting: i64,
    pub xmas_cone: bool,
    pub visibility: WindowVisibility,
    pub visible_before_hide: WindowVisibility,
    pub playlist_controller_present: bool,
    pub playing: bool,
    pub artwork: Option<ArtworkInfo>,
    pub macos: bool,
    pub tray_available: bool,
    pub open_file_dialog_calls: u32,
    pub quit_calls: u32,
    pub last_focus_flag: bool,
    pub meta: VlcMeta,
}

impl Default for StandaloneSystrayHost {
    fn default() -> Self {
        Self {
            has_ctx: true,
            has_interface: true,
            notification_setting: NotificationSetting::Never as i64,
            xmas_cone: false,
            visibility: WindowVisibility::Windowed,
            visible_before_hide: WindowVisibility::Windowed,
            playlist_controller_present: true,
            playing: false,
            artwork: None,
            macos: cfg!(target_os = "macos"),
            tray_available: true,
            open_file_dialog_calls: 0,
            quit_calls: 0,
            last_focus_flag: false,
            meta: VlcMeta::new(),
        }
    }
}

impl SystrayHost for StandaloneSystrayHost {
    fn has_context(&self) -> bool {
        self.has_ctx
    }

    fn has_intf(&self) -> bool {
        self.has_interface
    }

    fn var_inherit_integer(&self, name: &str) -> VlcResult<i64> {
        if name == NOTIFICATION_SETTING_VAR {
            Ok(self.notification_setting)
        } else {
            Err(VlcError::NoVar)
        }
    }

    fn use_xmas_cone(&self) -> bool {
        self.xmas_cone
    }

    fn interface_visibility(&self) -> WindowVisibility {
        self.visibility
    }

    fn toggle_window_visibility(&mut self, bring_to_front: bool) {
        self.last_focus_flag = bring_to_front;
        if self.visibility == WindowVisibility::Hidden {
            self.visibility = self.visible_before_hide;
        } else {
            self.visible_before_hide = self.visibility;
            self.visibility = WindowVisibility::Hidden;
        }
    }

    fn set_interface_visible(&mut self, visible: bool, focus: bool) {
        self.last_focus_flag = focus;
        if visible {
            if self.visibility == WindowVisibility::Hidden {
                self.visibility = self.visible_before_hide;
            }
        } else {
            if self.visibility != WindowVisibility::Hidden {
                self.visible_before_hide = self.visibility;
            }
            self.visibility = WindowVisibility::Hidden;
        }
    }

    fn has_playlist_controller(&self) -> bool {
        self.playlist_controller_present
    }

    fn toggle_play_pause(&mut self) {
        self.playing = !self.playing;
    }

    fn player_artwork(&self) -> Option<ArtworkInfo> {
        self.artwork.clone()
    }

    fn populate_playlist_entries(&self, menu: &mut SystrayMenu) {
        menu.add_action(SystrayActionId::PlaylistEntries, None, "Playlist");
    }

    fn populate_control_entries(&self, menu: &mut SystrayMenu, _show_title: bool) {
        let label = if self.playing { "Pause" } else { "Play" };
        menu.add_action(SystrayActionId::ControlEntries, None, label);
    }

    fn populate_volume_entries(&self, menu: &mut SystrayMenu) {
        menu.add_submenu_action(
            SystrayActionId::VolumeEntries,
            None,
            "Audio",
            SystraySubmenu {
                title: "Audio".to_string(),
                entries: Vec::new(),
            },
        );
    }

    fn open_file_dialog(&mut self) {
        self.open_file_dialog_calls = self.open_file_dialog_calls.saturating_add(1);
    }

    fn quit(&mut self) {
        self.quit_calls = self.quit_calls.saturating_add(1);
    }

    fn is_macos(&self) -> bool {
        self.macos
    }

    fn is_tray_available(&self) -> bool {
        self.tray_available
    }
}

/// Pure-Rust port of `VLCSystray`.
#[derive(Debug, Clone)]
pub struct VlcSystray<H: SystrayHost> {
    host: H,
    notification_setting: NotificationSetting,
    icon: TrayIcon,
    tooltip: String,
    menu: SystrayMenu,
    context_menu_revision: u64,
    visible: bool,
    notifications: Vec<SystrayNotification>,
    last_cleared_submenus: usize,
}

impl<H: SystrayHost> VlcSystray<H> {
    /// Mirrors `VLCSystray::VLCSystray(MainCtx* ctx, QObject* parent)`.
    pub fn new(host: H) -> VlcResult<Self> {
        if !host.has_context() || !host.has_intf() {
            return Err(VlcError::NoObj);
        }

        let raw_setting = host
            .var_inherit_integer(NOTIFICATION_SETTING_VAR)
            .unwrap_or(0);
        let notification_setting = NotificationSetting::from_int(raw_setting);

        let icon = if host.use_xmas_cone() {
            TrayIcon::Theme {
                name: ICON_THEME_VLC_XMAS.to_string(),
                fallback_path: ICON_RES_VLC_128_XMAS.to_string(),
            }
        } else {
            TrayIcon::Theme {
                name: ICON_THEME_VLC.to_string(),
                fallback_path: ICON_RES_VLC_256.to_string(),
            }
        };

        let mut menu = SystrayMenu::new(DEFAULT_TOOLTIP);
        menu.set_icon(icon.clone());

        let mut systray = Self {
            host,
            notification_setting,
            icon,
            tooltip: DEFAULT_TOOLTIP.to_string(),
            menu,
            context_menu_revision: 1,
            visible: false,
            notifications: Vec::new(),
            last_cleared_submenus: 0,
        };

        systray.update();
        systray.show();
        Ok(systray)
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub const fn notification_setting(&self) -> NotificationSetting {
        self.notification_setting
    }

    pub fn icon(&self) -> &TrayIcon {
        &self.icon
    }

    pub fn tooltip(&self) -> &str {
        &self.tooltip
    }

    pub fn menu(&self) -> &SystrayMenu {
        &self.menu
    }

    pub const fn context_menu_revision(&self) -> u64 {
        self.context_menu_revision
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Mirrors `VLCSystray::isAvailableAndVisible() const`.
    pub fn is_available_and_visible(&self) -> bool {
        self.host.is_tray_available() && self.visible
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn notifications(&self) -> &[SystrayNotification] {
        &self.notifications
    }

    pub fn take_notifications(&mut self) -> Vec<SystrayNotification> {
        std::mem::take(&mut self.notifications)
    }

    pub const fn last_cleared_submenus(&self) -> usize {
        self.last_cleared_submenus
    }

    /// Mirrors `VLCSystray::toggleUpdateMenu()`.
    pub fn toggle_update_menu(&mut self) {
        self.host.toggle_window_visibility(true);
        self.update();
    }

    /// Mirrors `VLCSystray::showUpdateMenu()`.
    pub fn show_update_menu(&mut self) {
        self.host.set_interface_visible(true, true);
        self.update();
    }

    /// Mirrors `VLCSystray::hideUpdateMenu()`.
    pub fn hide_update_menu(&mut self) {
        self.host.set_interface_visible(false, false);
        self.update();
    }

    /// Mirrors `VLCSystray::handleClick(QSystemTrayIcon::ActivationReason reason)`.
    pub fn handle_click(&mut self, reason: ActivationReason) {
        match reason {
            ActivationReason::Trigger | ActivationReason::DoubleClick => {
                self.toggle_update_menu();
            }
            ActivationReason::MiddleClick => {
                if self.host.has_playlist_controller() {
                    self.host.toggle_play_pause();
                }
            }
            ActivationReason::Unknown | ActivationReason::Context => {}
        }
    }

    /// Mirrors `VLCSystray::updateTooltipName(const QString& name)`.
    pub fn update_tooltip_name(&mut self, name: &str) {
        if name.is_empty() {
            self.tooltip = DEFAULT_TOOLTIP.to_string();
        } else {
            self.tooltip = name.to_string();
            let window_visibility = self.host.interface_visibility();
            let should_notify = self.notification_setting == NotificationSetting::Always
                || (self.notification_setting == NotificationSetting::Minimized
                    && window_visibility.is_hidden_or_minimized());

            if should_notify {
                if let Some(artwork) = self.host.player_artwork() {
                    if let Some(art_icon) = artwork.resolve_notification_icon() {
                        self.push_notification(name, art_icon);
                        return;
                    }
                }
                self.push_notification(name, TrayIcon::NoIcon);
            }
        }
        self.update();
    }

    /// Mirrors `VLCSystray::update()`.
    pub fn update(&mut self) {
        self.last_cleared_submenus = self.menu.clear_with_submenus();

        if !self.host.is_macos() {
            if self.host.interface_visibility() != WindowVisibility::Hidden {
                self.menu.add_action(
                    SystrayActionId::HideInterface,
                    Some(TrayIcon::Resource(ICON_RES_VLC_16.to_string())),
                    LABEL_HIDE_INTERFACE,
                );
            } else {
                self.menu.add_action(
                    SystrayActionId::ShowInterface,
                    Some(TrayIcon::Resource(ICON_RES_VLC_16.to_string())),
                    LABEL_SHOW_INTERFACE,
                );
            }
            self.menu.add_separator();
        }

        self.host.populate_playlist_entries(&mut self.menu);
        self.host.populate_control_entries(&mut self.menu, false);
        self.host.populate_volume_entries(&mut self.menu);

        self.menu.add_separator();
        self.menu.add_action(
            SystrayActionId::OpenMedia,
            Some(TrayIcon::Resource(ICON_RES_MENU_FILE.to_string())),
            LABEL_OPEN_MEDIA,
        );
        self.menu.add_action(
            SystrayActionId::Quit,
            Some(TrayIcon::Resource(ICON_RES_MENU_EXIT.to_string())),
            LABEL_QUIT,
        );

        self.context_menu_revision = self.context_menu_revision.saturating_add(1);
    }

    /// Invokes the handler bound to a top-level systray menu action.
    pub fn trigger_menu_action(&mut self, action_id: SystrayActionId) -> bool {
        let present = self.menu.entries.iter().any(|entry| {
            matches!(
                entry,
                SystrayMenuEntry::Action { id, .. } if *id == action_id
            )
        });
        if !present {
            return false;
        }

        match action_id {
            SystrayActionId::HideInterface => self.hide_update_menu(),
            SystrayActionId::ShowInterface => self.show_update_menu(),
            SystrayActionId::OpenMedia => self.host.open_file_dialog(),
            SystrayActionId::Quit => self.host.quit(),
            SystrayActionId::PlaylistEntries
            | SystrayActionId::ControlEntries
            | SystrayActionId::VolumeEntries => {}
        }
        true
    }

    fn push_notification(&mut self, message: &str, icon: TrayIcon) {
        self.notifications.push(SystrayNotification {
            title: DEFAULT_TOOLTIP.to_string(),
            message: message.to_string(),
            icon,
            timeout_ms: NOTIFICATION_TIMEOUT_MS,
            timeout_tick: NOTIFICATION_TIMEOUT_TICK,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_cone_icon_tooltip_and_menu_state() {
        let host = StandaloneSystrayHost {
            xmas_cone: true,
            notification_setting: 2,
            macos: false,
            ..Default::default()
        };

        let mut tray = VlcSystray::new(host).expect("valid host must initialize systray");
        assert!(tray.is_available_and_visible());
        assert_eq!(tray.tooltip(), DEFAULT_TOOLTIP);
        assert_eq!(tray.notification_setting(), NotificationSetting::Always);
        assert_eq!(
            tray.icon(),
            &TrayIcon::Theme {
                name: ICON_THEME_VLC_XMAS.to_string(),
                fallback_path: ICON_RES_VLC_128_XMAS.to_string(),
            }
        );

        assert!(matches!(
            tray.menu().entries.first(),
            Some(SystrayMenuEntry::Action {
                id: SystrayActionId::HideInterface,
                label,
                ..
            }) if label == LABEL_HIDE_INTERFACE
        ));

        assert!(tray.trigger_menu_action(SystrayActionId::HideInterface));
        assert_eq!(tray.host().interface_visibility(), WindowVisibility::Hidden);
        assert_eq!(tray.last_cleared_submenus(), 1);
        assert!(matches!(
            tray.menu().entries.first(),
            Some(SystrayMenuEntry::Action {
                id: SystrayActionId::ShowInterface,
                label,
                ..
            }) if label == LABEL_SHOW_INTERFACE
        ));
    }

    #[test]
    fn rejects_missing_context_or_interface() {
        let no_ctx = StandaloneSystrayHost {
            has_ctx: false,
            ..Default::default()
        };
        assert_eq!(VlcSystray::new(no_ctx).unwrap_err(), VlcError::NoObj);

        let no_intf = StandaloneSystrayHost {
            has_interface: false,
            ..Default::default()
        };
        assert_eq!(VlcSystray::new(no_intf).unwrap_err(), VlcError::NoObj);
    }

    #[test]
    fn handles_tray_clicks_and_menu_actions() {
        let host = StandaloneSystrayHost {
            macos: false,
            ..Default::default()
        };
        let mut tray = VlcSystray::new(host).unwrap();

        tray.handle_click(ActivationReason::Trigger);
        assert_eq!(tray.host().interface_visibility(), WindowVisibility::Hidden);

        tray.handle_click(ActivationReason::DoubleClick);
        assert_eq!(
            tray.host().interface_visibility(),
            WindowVisibility::Windowed
        );

        assert!(!tray.host().playing);
        tray.handle_click(ActivationReason::MiddleClick);
        assert!(tray.host().playing);

        assert!(tray.trigger_menu_action(SystrayActionId::OpenMedia));
        assert!(tray.trigger_menu_action(SystrayActionId::Quit));
        assert_eq!(tray.host().open_file_dialog_calls, 1);
        assert_eq!(tray.host().quit_calls, 1);
    }

    #[test]
    fn tooltip_notifications_filter_square_artwork_and_visibility() {
        let host = StandaloneSystrayHost {
            notification_setting: NotificationSetting::Minimized as i64,
            visibility: WindowVisibility::Windowed,
            artwork: Some(ArtworkInfo {
                uri: "file:///tmp/cover.png".to_string(),
                local_file: Some("/tmp/cover.png".to_string()),
                readable: true,
                size: Some(ArtworkSize::new(500, 480)),
            }),
            ..Default::default()
        };
        let mut tray = VlcSystray::new(host).unwrap();

        // Visible windowed state suppresses Minimized-only notification.
        tray.update_tooltip_name("Track One");
        assert_eq!(tray.tooltip(), "Track One");
        assert!(tray.notifications().is_empty());

        // Minimized state triggers notification with nearly-square artwork (500/480 = 1.0417).
        tray.host_mut().visibility = WindowVisibility::Minimized;
        tray.update_tooltip_name("Track Two");
        let notes = tray.take_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].message, "Track Two");
        assert_eq!(notes[0].timeout_ms, 3_000);
        assert_eq!(notes[0].timeout_tick, vlc_tick_from_ms(3_000));
        assert_eq!(notes[0].icon, TrayIcon::File("/tmp/cover.png".to_string()));

        // Wide banner artwork (400/200 = 2.0) falls back to NoIcon.
        tray.host_mut().artwork = Some(ArtworkInfo {
            uri: "file:///tmp/banner.png".to_string(),
            local_file: Some("/tmp/banner.png".to_string()),
            readable: true,
            size: Some(ArtworkSize::new(400, 200)),
        });
        tray.update_tooltip_name("Track Three");
        let notes = tray.take_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].icon, TrayIcon::NoIcon);

        // Empty name resets tooltip back to default.
        tray.update_tooltip_name("");
        assert_eq!(tray.tooltip(), DEFAULT_TOOLTIP);
    }
}
