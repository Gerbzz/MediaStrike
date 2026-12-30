//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/menus/VLCStatusBarIcon.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/menus/VLCStatusBarIcon.h`
//! - Copyright (C) 2016-2019 VLC authors and VideoLAN
//! - Author: Goran Dokic
//! - License: GPL-2.0-or-later (within `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! This module provides the pure-Rust representation of the `VLCStatusBarIcon`
//! controller/delegate interface, its Cocoa-equivalent property bindings
//! (`statusItem`, `vlcStatusBarIconMenu`, `playbackInfoView`, `controlsView`),
//! the `NSMenuDelegate` protocol trait, and the declared `IBAction` methods.

use crate::prelude::*;

/// Minimal representation of a VLC interface thread (`intf_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntfThread {
    /// Numeric identifier for the interface instance.
    pub id: u64,
    /// Module name associated with this interface thread.
    pub module_name: String,
    /// Whether the interface thread is currently active.
    pub active: bool,
}

impl IntfThread {
    /// Creates a new active interface thread descriptor.
    pub fn new(id: u64, module_name: impl Into<String>) -> Self {
        Self {
            id,
            module_name: module_name.into(),
            active: true,
        }
    }
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::new(1, "macosx")
    }
}

/// Pure-Rust representation of AppKit's `NSStatusItem` (`statusItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusItem {
    /// Whether the status bar icon is currently displayed in the system menu bar.
    pub visible: bool,
    /// Optional short text label shown next to or instead of the icon.
    pub title: Option<String>,
    /// Optional tooltip string displayed on hover.
    pub tool_tip: Option<String>,
    /// Whether the icon uses template rendering for light/dark menu bar adaptation.
    pub is_template: bool,
    /// Whether `vlcStatusBarIconMenu` is currently attached to this status item.
    pub menu_attached: bool,
}

impl Default for StatusItem {
    fn default() -> Self {
        Self {
            visible: true,
            title: None,
            tool_tip: Some("VLC media player".to_string()),
            is_template: true,
            menu_attached: false,
        }
    }
}

/// Pure-Rust representation of an `NSMenuItem` inside `VLCStatusBarIcon`'s menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarMenuItem {
    /// Localized display title of the menu item.
    pub title: String,
    /// Optional action associated with this menu item.
    pub action: Option<StatusBarAction>,
    /// Whether the item is enabled.
    pub enabled: bool,
    /// Whether the item is hidden.
    pub hidden: bool,
}

impl StatusBarMenuItem {
    /// Creates an enabled, visible menu item.
    pub fn new(title: impl Into<String>, action: Option<StatusBarAction>) -> Self {
        Self {
            title: title.into(),
            action,
            enabled: true,
            hidden: false,
        }
    }
}

/// Pure-Rust representation of AppKit's `NSMenu` (`vlcStatusBarIconMenu`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarMenu {
    /// Menu title.
    pub title: String,
    /// Whether the menu is currently open on screen.
    pub is_open: bool,
    /// Number of times `menu_needs_update` has refreshed this menu.
    pub update_count: u64,
    /// Items contained in the status bar menu.
    pub items: Vec<StatusBarMenuItem>,
}

impl Default for StatusBarMenu {
    fn default() -> Self {
        Self {
            title: "VLCStatusBarIconMainMenu".to_string(),
            is_open: false,
            update_count: 0,
            items: Vec::new(),
        }
    }
}

/// Pure-Rust representation of an AppKit `NSView` outlet
/// (`playbackInfoView`, `controlsView`).
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBarView {
    /// Outlet / view identifier.
    pub identifier: String,
    /// Whether the view is currently hidden.
    pub hidden: bool,
    /// Width in points.
    pub width: f64,
    /// Height in points.
    pub height: f64,
    /// Whether the view resizes its width with its superview (`NSViewWidthSizable`).
    pub autoresizing_width: bool,
}

impl StatusBarView {
    /// Creates a visible view with the given identifier and dimensions.
    pub fn new(identifier: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            width,
            height,
            autoresizing_width: true,
        }
    }
}

/// Pure-Rust representation of an Objective-C `(id)sender` passed to `IBAction` methods.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionSender {
    /// Optional AppKit control tag (`NSControl.tag`).
    pub tag: i64,
    /// Optional descriptive label or accessibility identifier for the sender.
    pub label: Option<String>,
}

impl ActionSender {
    /// Creates a sender with an explicit tag and optional label.
    pub fn new(tag: i64, label: Option<String>) -> Self {
        Self { tag, label }
    }
}

/// Actions exposed as `IBAction` methods on `VLCStatusBarIcon`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum StatusBarAction {
    /// `- (IBAction)statusBarIconShowMainWindow:(id)sender;`
    ShowMainWindow,
    /// `- (IBAction)statusBarIconTogglePlayPause:(id)sender;`
    TogglePlayPause,
    /// `- (IBAction)statusBarIconNext:(id)sender;`
    Next,
    /// `- (IBAction)statusBarIconPrevious:(id)sender;`
    Previous,
    /// `- (IBAction)statusBarIconToggleRandom:(id)sender;`
    ToggleRandom,
    /// `- (IBAction)statusBarIconShowMiniAudioPlayer:(id)sender;`
    ShowMiniAudioPlayer,
}

/// Playback and UI state tracked by `VLCStatusBarIcon` across actions and menu updates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusBarPlaybackState {
    /// Whether the main VLC window was requested to be shown/focused.
    pub main_window_visible: bool,
    /// Whether media playback is currently active (playing vs paused/stopped).
    pub is_playing: bool,
    /// Current play queue item index manipulated by Next/Previous actions.
    pub queue_index: usize,
    /// Whether random/shuffle playback is enabled.
    pub random_enabled: bool,
    /// Whether the detached mini audio player window is visible.
    pub mini_audio_player_visible: bool,
}

/// Protocol equivalent of Cocoa's `<NSMenuDelegate>` implemented by `VLCStatusBarIcon`.
pub trait MenuDelegate {
    /// Invoked before the menu is displayed so items and view state can be updated.
    fn menu_needs_update(&mut self, menu: &mut StatusBarMenu);

    /// Invoked just before the menu opens.
    fn menu_will_open(&mut self, menu: &mut StatusBarMenu);

    /// Invoked after the menu closes.
    fn menu_did_close(&mut self, menu: &mut StatusBarMenu);
}

/// Status bar icon controller and menu delegate (`VLCStatusBarIcon`).
///
/// Mirrors `@interface VLCStatusBarIcon : NSObject <NSMenuDelegate>` from
/// `modules/gui/macosx/menus/VLCStatusBarIcon.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCStatusBarIcon {
    /// Underlying VLC interface thread (`intf_thread_t *`).
    intf: Option<IntfThread>,
    /// `@property (readwrite, strong) NSStatusItem *statusItem;`
    pub status_item: Option<StatusItem>,
    /// `@property (readwrite, strong) IBOutlet NSMenu *vlcStatusBarIconMenu;`
    pub vlc_status_bar_icon_menu: Option<StatusBarMenu>,
    /// `@property (strong) IBOutlet NSView *playbackInfoView;`
    pub playback_info_view: Option<StatusBarView>,
    /// `@property (strong) IBOutlet NSView *controlsView;`
    pub controls_view: Option<StatusBarView>,
    /// Last updated playback/window state driven by status bar actions.
    pub state: StatusBarPlaybackState,
    /// Ordered log of dispatched `IBAction` commands for verification and integration.
    pub action_history: Vec<(StatusBarAction, ActionSender)>,
}

impl VLCStatusBarIcon {
    /// Designated initializer mirroring `- (instancetype)init:(intf_thread_t *)intf;`.
    ///
    /// Returns an error if the provided interface thread is inactive (`!intf.active`),
    /// otherwise binds the default status item, status menu, and IBOutlet views.
    pub fn init(intf: IntfThread) -> VlcResult<Self> {
        if !intf.active {
            return Err(VlcError::InvalidArg(
                "cannot initialize VLCStatusBarIcon with inactive intf_thread_t".to_string(),
            ));
        }

        let mut status_item = StatusItem::default();
        status_item.menu_attached = true;

        let menu = StatusBarMenu {
            title: "VLCStatusBarIconMainMenu".to_string(),
            is_open: false,
            update_count: 0,
            items: vec![
                StatusBarMenuItem::new("Show Main Window", Some(StatusBarAction::ShowMainWindow)),
                StatusBarMenuItem::new("Play/Pause", Some(StatusBarAction::TogglePlayPause)),
                StatusBarMenuItem::new("Next", Some(StatusBarAction::Next)),
                StatusBarMenuItem::new("Previous", Some(StatusBarAction::Previous)),
                StatusBarMenuItem::new("Random", Some(StatusBarAction::ToggleRandom)),
                StatusBarMenuItem::new(
                    "Show Mini Audio Player",
                    Some(StatusBarAction::ShowMiniAudioPlayer),
                ),
            ],
        };

        Ok(Self {
            intf: Some(intf),
            status_item: Some(status_item),
            vlc_status_bar_icon_menu: Some(menu),
            playback_info_view: Some(StatusBarView::new("playbackInfoView", 240.0, 64.0)),
            controls_view: Some(StatusBarView::new("controlsView", 240.0, 36.0)),
            state: StatusBarPlaybackState::default(),
            action_history: Vec::new(),
        })
    }

    /// Creates an unbound/uninitialized controller shell (prior to `init:`).
    pub fn uninitialized() -> Self {
        Self {
            intf: None,
            status_item: None,
            vlc_status_bar_icon_menu: None,
            playback_info_view: None,
            controls_view: None,
            state: StatusBarPlaybackState::default(),
            action_history: Vec::new(),
        }
    }

    /// Returns a reference to the bound `intf_thread_t`, if initialized and active.
    pub fn intf(&self) -> Option<&IntfThread> {
        self.intf.as_ref()
    }

    fn require_intf(&self) -> VlcResult<&IntfThread> {
        match &self.intf {
            Some(intf) if intf.active => Ok(intf),
            Some(_) => Err(VlcError::InvalidArg("interface thread is inactive".to_string())),
            None => Err(VlcError::NoObj),
        }
    }

    fn record_action(&mut self, action: StatusBarAction, sender: ActionSender) {
        self.action_history.push((action, sender));
    }

    /// Action mirroring `- (IBAction)statusBarIconShowMainWindow:(id)sender;`.
    pub fn status_bar_icon_show_main_window(&mut self, sender: ActionSender) -> VlcResult<()> {
        self.require_intf()?;
        self.state.main_window_visible = true;
        self.record_action(StatusBarAction::ShowMainWindow, sender);
        Ok(())
    }

    /// Action mirroring `- (IBAction)statusBarIconTogglePlayPause:(id)sender;`.
    pub fn status_bar_icon_toggle_play_pause(&mut self, sender: ActionSender) -> VlcResult<bool> {
        self.require_intf()?;
        self.state.is_playing = !self.state.is_playing;
        self.record_action(StatusBarAction::TogglePlayPause, sender);
        Ok(self.state.is_playing)
    }

    /// Action mirroring `- (IBAction)statusBarIconNext:(id)sender;`.
    pub fn status_bar_icon_next(&mut self, sender: ActionSender) -> VlcResult<usize> {
        self.require_intf()?;
        self.state.queue_index = self.state.queue_index.saturating_add(1);
        self.record_action(StatusBarAction::Next, sender);
        Ok(self.state.queue_index)
    }

    /// Action mirroring `- (IBAction)statusBarIconPrevious:(id)sender;`.
    pub fn status_bar_icon_previous(&mut self, sender: ActionSender) -> VlcResult<usize> {
        self.require_intf()?;
        self.state.queue_index = self.state.queue_index.saturating_sub(1);
        self.record_action(StatusBarAction::Previous, sender);
        Ok(self.state.queue_index)
    }

    /// Action mirroring `- (IBAction)statusBarIconToggleRandom:(id)sender;`.
    pub fn status_bar_icon_toggle_random(&mut self, sender: ActionSender) -> VlcResult<bool> {
        self.require_intf()?;
        self.state.random_enabled = !self.state.random_enabled;
        self.record_action(StatusBarAction::ToggleRandom, sender);
        Ok(self.state.random_enabled)
    }

    /// Action mirroring `- (IBAction)statusBarIconShowMiniAudioPlayer:(id)sender;`.
    pub fn status_bar_icon_show_mini_audio_player(
        &mut self,
        sender: ActionSender,
    ) -> VlcResult<()> {
        self.require_intf()?;
        self.state.mini_audio_player_visible = true;
        self.record_action(StatusBarAction::ShowMiniAudioPlayer, sender);
        Ok(())
    }

    /// Opens the attached `vlcStatusBarIconMenu` through the `MenuDelegate` contract.
    pub fn open_attached_menu(&mut self) -> VlcResult<()> {
        self.require_intf()?;
        let mut menu = self
            .vlc_status_bar_icon_menu
            .take()
            .ok_or(VlcError::NoObj)?;
        self.menu_needs_update(&mut menu);
        self.menu_will_open(&mut menu);
        self.vlc_status_bar_icon_menu = Some(menu);
        Ok(())
    }

    /// Closes the attached `vlcStatusBarIconMenu` through the `MenuDelegate` contract.
    pub fn close_attached_menu(&mut self) -> VlcResult<()> {
        self.require_intf()?;
        let mut menu = self
            .vlc_status_bar_icon_menu
            .take()
            .ok_or(VlcError::NoObj)?;
        self.menu_did_close(&mut menu);
        self.vlc_status_bar_icon_menu = Some(menu);
        Ok(())
    }
}

impl MenuDelegate for VLCStatusBarIcon {
    fn menu_needs_update(&mut self, menu: &mut StatusBarMenu) {
        menu.update_count = menu.update_count.saturating_add(1);
        for item in &mut menu.items {
            if item.action == Some(StatusBarAction::TogglePlayPause) {
                item.title = if self.state.is_playing {
                    "Pause".to_string()
                } else {
                    "Play".to_string()
                };
            }
        }
    }

    fn menu_will_open(&mut self, menu: &mut StatusBarMenu) {
        menu.is_open = true;
    }

    fn menu_did_close(&mut self, menu: &mut StatusBarMenu) {
        menu.is_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_wires_properties_and_rejects_inactive_intf() {
        let inactive = IntfThread {
            id: 7,
            module_name: "macosx".to_string(),
            active: false,
        };
        assert!(matches!(
            VLCStatusBarIcon::init(inactive),
            Err(VlcError::InvalidArg(_))
        ));

        let controller = VLCStatusBarIcon::init(IntfThread::default()).expect("active intf");
        assert!(controller.status_item.as_ref().is_some_and(|s| s.visible && s.menu_attached));
        assert!(controller.vlc_status_bar_icon_menu.is_some());
        assert!(controller.playback_info_view.is_some());
        assert!(controller.controls_view.is_some());
    }

    #[test]
    fn ibactions_update_state_and_record_history() {
        let mut controller = VLCStatusBarIcon::init(IntfThread::default()).expect("init");
        let sender = ActionSender::new(42, Some("button".to_string()));

        assert!(controller.status_bar_icon_toggle_play_pause(sender.clone()).expect("play"));
        assert!(!controller.status_bar_icon_toggle_play_pause(sender.clone()).expect("pause"));
        assert_eq!(controller.status_bar_icon_next(sender.clone()).expect("next"), 1);
        assert_eq!(controller.status_bar_icon_previous(sender.clone()).expect("prev"), 0);
        assert_eq!(controller.status_bar_icon_previous(sender.clone()).expect("clamp"), 0);
        assert!(controller.status_bar_icon_toggle_random(sender.clone()).expect("random"));
        controller
            .status_bar_icon_show_main_window(sender.clone())
            .expect("show main");
        controller
            .status_bar_icon_show_mini_audio_player(sender)
            .expect("show mini");

        assert!(controller.state.main_window_visible);
        assert!(controller.state.random_enabled);
        assert!(controller.state.mini_audio_player_visible);
        assert_eq!(controller.action_history.len(), 8);
    }

    #[test]
    fn menu_delegate_lifecycle_updates_menu_state() {
        let mut controller = VLCStatusBarIcon::init(IntfThread::default()).expect("init");
        controller
            .status_bar_icon_toggle_play_pause(ActionSender::default())
            .expect("toggle play");
        controller.open_attached_menu().expect("open menu");

        let menu = controller.vlc_status_bar_icon_menu.as_ref().expect("menu");
        assert!(menu.is_open);
        assert_eq!(menu.update_count, 1);
        let play_pause_item = menu
            .items
            .iter()
            .find(|item| item.action == Some(StatusBarAction::TogglePlayPause))
            .expect("play/pause item");
        assert_eq!(play_pause_item.title, "Pause");

        controller.close_attached_menu().expect("close menu");
        assert!(!controller
            .vlc_status_bar_icon_menu
            .as_ref()
            .expect("menu")
            .is_open);
    }

    #[test]
    fn uninitialized_controller_returns_no_obj() {
        let mut controller = VLCStatusBarIcon::uninitialized();
        assert_eq!(
            controller.status_bar_icon_next(ActionSender::default()),
            Err(VlcError::NoObj)
        );
    }
}
