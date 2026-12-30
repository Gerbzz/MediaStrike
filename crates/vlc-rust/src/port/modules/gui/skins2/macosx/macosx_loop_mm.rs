//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_loop.mm`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/macosx/macosx_loop.mm` (and `macosx_loop.hpp`)
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides the macOS Cocoa (`AppKit`) event-loop adapter for the skins2
//! interface: application menu bar construction, menu action dispatch
//! (`VLCSkinsMenuHandler`), coordinate flipping from Cocoa bottom-left origin
//! to skins2 top-left origin, double-click detection, modifier translation,
//! and Unicode/function-key translation to VLC keycodes.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Default maximum interval between clicks for a double-click, in microseconds
/// (`MacOSXLoop::m_dblClickDelay = 400000` in upstream).
pub const DBL_CLICK_DELAY: VlcTick = 400_000;

/// VLC key modifier bitmask constants from `include/vlc_actions.h`.
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

/// VLC keycode constants from `include/vlc_actions.h`.
pub const KEY_UNSET: i32 = 0x0000_0000;
pub const KEY_BACKSPACE: i32 = 0x08;
pub const KEY_TAB: i32 = 0x09;
pub const KEY_ENTER: i32 = 0x0D;
pub const KEY_ESC: i32 = 0x1B;
pub const KEY_LEFT: i32 = 0x0020_0000;
pub const KEY_RIGHT: i32 = 0x0021_0000;
pub const KEY_UP: i32 = 0x0022_0000;
pub const KEY_DOWN: i32 = 0x0023_0000;

/// Constructs a VLC function keycode `KEY_F(n)` matching `include/vlc_actions.h`.
pub const fn key_f(n: i32) -> i32 {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: i32 = key_f(1);
pub const KEY_F2: i32 = key_f(2);
pub const KEY_F3: i32 = key_f(3);
pub const KEY_F4: i32 = key_f(4);
pub const KEY_F5: i32 = key_f(5);
pub const KEY_F6: i32 = key_f(6);
pub const KEY_F7: i32 = key_f(7);
pub const KEY_F8: i32 = key_f(8);
pub const KEY_F9: i32 = key_f(9);
pub const KEY_F10: i32 = key_f(10);
pub const KEY_F11: i32 = key_f(11);
pub const KEY_F12: i32 = key_f(12);
pub const KEY_HOME: i32 = 0x0047_0000;
pub const KEY_END: i32 = 0x0048_0000;
pub const KEY_INSERT: i32 = 0x0049_0000;
pub const KEY_DELETE: i32 = 0x004A_0000;
pub const KEY_MENU: i32 = 0x004B_0000;
pub const KEY_PAGEUP: i32 = 0x004C_0000;
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;

/// AppKit `NSEventModifierFlags` masks used in `cocoaModToMod`.
pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;

/// AppKit Unicode character and function-key constants used in `cocoaCharToVlcKey`.
pub const NS_ENTER_CHARACTER: u16 = 0x0003;
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
pub const NS_TAB_CHARACTER: u16 = 0x0009;
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
pub const NS_ESCAPE_CHARACTER: u16 = 0x001B;
pub const NS_DELETE_CHARACTER: u16 = 0x007F;

pub const NS_UP_ARROW_FUNCTION_KEY: u16 = 0xF700;
pub const NS_DOWN_ARROW_FUNCTION_KEY: u16 = 0xF701;
pub const NS_LEFT_ARROW_FUNCTION_KEY: u16 = 0xF702;
pub const NS_RIGHT_ARROW_FUNCTION_KEY: u16 = 0xF703;
pub const NS_F1_FUNCTION_KEY: u16 = 0xF704;
pub const NS_F2_FUNCTION_KEY: u16 = 0xF705;
pub const NS_F3_FUNCTION_KEY: u16 = 0xF706;
pub const NS_F4_FUNCTION_KEY: u16 = 0xF707;
pub const NS_F5_FUNCTION_KEY: u16 = 0xF708;
pub const NS_F6_FUNCTION_KEY: u16 = 0xF709;
pub const NS_F7_FUNCTION_KEY: u16 = 0xF70A;
pub const NS_F8_FUNCTION_KEY: u16 = 0xF70B;
pub const NS_F9_FUNCTION_KEY: u16 = 0xF70C;
pub const NS_F10_FUNCTION_KEY: u16 = 0xF70D;
pub const NS_F11_FUNCTION_KEY: u16 = 0xF70E;
pub const NS_F12_FUNCTION_KEY: u16 = 0xF70F;
pub const NS_INSERT_FUNCTION_KEY: u16 = 0xF727;
pub const NS_HOME_FUNCTION_KEY: u16 = 0xF729;
pub const NS_END_FUNCTION_KEY: u16 = 0xF72B;
pub const NS_PAGE_UP_FUNCTION_KEY: u16 = 0xF72C;
pub const NS_PAGE_DOWN_FUNCTION_KEY: u16 = 0xF72D;
pub const NS_MENU_FUNCTION_KEY: u16 = 0xF735;

/// Mirrors the `_NS(const char *s)` helper in `macosx_loop.mm`.
pub fn ns_localized(s: Option<&str>) -> String {
    match s {
        Some(text) => text.to_owned(),
        None => String::new(),
    }
}

/// Commands emitted by `SkinsMenuHandler` (port of `VLCSkinsMenuHandler`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SkinsMenuCommand {
    /// `Dialogs::showFileSimple(true)`
    ShowFileSimple { intf_id: usize, play: bool },
    /// `Dialogs::showDirectory(true)`
    ShowDirectory { intf_id: usize, play: bool },
    /// `CmdFullscreen` pushed to `AsyncQueue`
    ToggleFullscreen { intf_id: usize },
}

/// Port of Objective-C `VLCSkinsMenuHandler` dispatching menu actions to skins2 commands.
#[derive(Debug, Clone, Default)]
pub struct SkinsMenuHandler {
    intf_id: usize,
    dispatched: VecDeque<SkinsMenuCommand>,
}

impl SkinsMenuHandler {
    /// Creates a new handler bound to `intf_id` (`-initWithIntf:`).
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            dispatched: VecDeque::new(),
        }
    }

    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Port of `-openFile:`.
    pub fn open_file(&mut self) {
        self.dispatched.push_back(SkinsMenuCommand::ShowFileSimple {
            intf_id: self.intf_id,
            play: true,
        });
    }

    /// Port of `-openDirectory:`.
    pub fn open_directory(&mut self) {
        self.dispatched.push_back(SkinsMenuCommand::ShowDirectory {
            intf_id: self.intf_id,
            play: true,
        });
    }

    /// Port of `-toggleFullscreen:`.
    pub fn toggle_fullscreen(&mut self) {
        self.dispatched
            .push_back(SkinsMenuCommand::ToggleFullscreen {
                intf_id: self.intf_id,
            });
    }

    /// Pops the next queued skins2 command, if any.
    pub fn pop_command(&mut self) -> Option<SkinsMenuCommand> {
        self.dispatched.pop_front()
    }

    /// Returns a slice-like view of queued commands.
    pub fn pending_commands(&self) -> &VecDeque<SkinsMenuCommand> {
        &self.dispatched
    }
}

/// Selector target for an AppKit menu item created in `MacOSXLoop::run`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MenuAction {
    OrderFrontStandardAboutPanel,
    Hide,
    HideOtherApplications,
    UnhideAllApplications,
    Terminate,
    OpenFile,
    OpenDirectory,
    PerformMiniaturize,
    PerformClose,
    ToggleFullscreen,
}

/// Descriptor for an `NSMenuItem` entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MenuItemSpec {
    Separator,
    Action {
        title: String,
        action: MenuAction,
        key_equivalent: String,
        modifier_mask: Option<u32>,
        targets_menu_handler: bool,
    },
}

/// Descriptor for an `NSMenu` submenu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuSpec {
    pub title: String,
    pub items: Vec<MenuItemSpec>,
}

/// Descriptor for the application main menu bar built in `MacOSXLoop::run`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuBarSpec {
    pub app_menu: MenuSpec,
    pub file_menu: MenuSpec,
    pub window_menu: MenuSpec,
}

impl MenuBarSpec {
    /// Builds the exact menu bar layout from `MacOSXLoop::run()`.
    pub fn build_default() -> Self {
        let app_menu = MenuSpec {
            title: "VLC".to_owned(),
            items: vec![
                MenuItemSpec::Action {
                    title: ns_localized(Some("About")),
                    action: MenuAction::OrderFrontStandardAboutPanel,
                    key_equivalent: String::new(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
                MenuItemSpec::Separator,
                MenuItemSpec::Action {
                    title: ns_localized(Some("Hide")),
                    action: MenuAction::Hide,
                    key_equivalent: "h".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
                MenuItemSpec::Action {
                    title: ns_localized(Some("Hide Others")),
                    action: MenuAction::HideOtherApplications,
                    key_equivalent: "h".to_owned(),
                    modifier_mask: Some(
                        NS_EVENT_MODIFIER_FLAG_COMMAND | NS_EVENT_MODIFIER_FLAG_OPTION,
                    ),
                    targets_menu_handler: false,
                },
                MenuItemSpec::Action {
                    title: ns_localized(Some("Show All")),
                    action: MenuAction::UnhideAllApplications,
                    key_equivalent: String::new(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
                MenuItemSpec::Separator,
                MenuItemSpec::Action {
                    title: ns_localized(Some("Quit")),
                    action: MenuAction::Terminate,
                    key_equivalent: "q".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
            ],
        };

        let file_menu = MenuSpec {
            title: ns_localized(Some("File")),
            items: vec![
                MenuItemSpec::Action {
                    title: ns_localized(Some("Open File...")),
                    action: MenuAction::OpenFile,
                    key_equivalent: "o".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: true,
                },
                MenuItemSpec::Action {
                    title: ns_localized(Some("Open Folder")),
                    action: MenuAction::OpenDirectory,
                    key_equivalent: "d".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: true,
                },
            ],
        };

        let window_menu = MenuSpec {
            title: ns_localized(Some("Window")),
            items: vec![
                MenuItemSpec::Action {
                    title: ns_localized(Some("Minimize")),
                    action: MenuAction::PerformMiniaturize,
                    key_equivalent: "m".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
                MenuItemSpec::Action {
                    title: ns_localized(Some("Close")),
                    action: MenuAction::PerformClose,
                    key_equivalent: "w".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: false,
                },
                MenuItemSpec::Separator,
                MenuItemSpec::Action {
                    title: ns_localized(Some("Toggle Fullscreen mode")),
                    action: MenuAction::ToggleFullscreen,
                    key_equivalent: "f".to_owned(),
                    modifier_mask: None,
                    targets_menu_handler: true,
                },
            ],
        };

        Self {
            app_menu,
            file_menu,
            window_menu,
        }
    }
}

/// Mouse buttons corresponding to `EvtMouse::ButtonType_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse actions corresponding to `EvtMouse::ActionType_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Scroll directions corresponding to `EvtScroll::Direction_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Key actions corresponding to `EvtKey::ActionType_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum KeyAction {
    Down,
    Up,
}

/// Skins2 events dispatched by `MacOSXLoop::handle_event` to `GenericWindow::processEvent`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SkinsEvent {
    Mouse {
        intf_id: usize,
        window_id: u64,
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
        modifiers: i32,
    },
    Motion {
        intf_id: usize,
        window_id: u64,
        x_abs: i32,
        y_abs: i32,
    },
    Leave {
        intf_id: usize,
        window_id: u64,
    },
    Scroll {
        intf_id: usize,
        window_id: u64,
        x: i32,
        y: i32,
        direction: ScrollDirection,
        modifiers: i32,
    },
    Key {
        intf_id: usize,
        window_id: u64,
        key: i32,
        action: KeyAction,
        modifiers: i32,
    },
}

/// Subset of `NSEventType` handled by `MacOSXLoop::handleEvent`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CocoaEventType {
    LeftMouseDown,
    LeftMouseUp,
    RightMouseDown,
    RightMouseUp,
    OtherMouseDown,
    OtherMouseUp,
    MouseMoved,
    LeftMouseDragged,
    RightMouseDragged,
    OtherMouseDragged,
    MouseEntered,
    MouseExited,
    ScrollWheel,
    KeyDown,
    KeyUp,
    ApplicationDefined,
    Other,
}

/// Input snapshot representing an AppKit `NSEvent` together with window/screen metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct CocoaEvent {
    pub event_type: CocoaEventType,
    pub window_id: Option<u64>,
    pub location_in_window_x: f64,
    pub location_in_window_y: f64,
    pub mouse_location_x: f64,
    pub mouse_location_y: f64,
    pub main_screen_height: f64,
    pub delta_y: f64,
    pub modifier_flags: u32,
    pub characters_ignoring_modifiers: String,
    pub timestamp: VlcTick,
}

impl Default for CocoaEvent {
    fn default() -> Self {
        Self {
            event_type: CocoaEventType::Other,
            window_id: None,
            location_in_window_x: 0.0,
            location_in_window_y: 0.0,
            mouse_location_x: 0.0,
            mouse_location_y: 0.0,
            main_screen_height: 0.0,
            delta_y: 0.0,
            modifier_flags: 0,
            characters_ignoring_modifiers: String::new(),
            timestamp: VLC_TICK_INVALID,
        }
    }
}

/// Window geometry entry registered in `MacOSXFactory::m_windowMap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMetrics {
    pub content_width: f64,
    pub content_height: f64,
}

/// Main event loop for macOS skins2 (`MacOSXLoop` in `macosx_loop.mm`).
#[derive(Debug, Clone)]
pub struct MacOSXLoop {
    intf_id: usize,
    monitor_installed: bool,
    running: bool,
    exit_requested: bool,
    relaunch_on_login_disabled: bool,
    quit_always_keeps_windows: bool,
    menu_bar: Option<MenuBarSpec>,
    menu_handler: SkinsMenuHandler,
    last_click_time: VlcTick,
    last_click_pos_x: i32,
    last_click_pos_y: i32,
    dbl_click_delay: VlcTick,
    window_map: HashMap<u64, WindowMetrics>,
    posted_events: VecDeque<CocoaEvent>,
    dispatched_events: Vec<SkinsEvent>,
}

impl MacOSXLoop {
    /// Creates a new `MacOSXLoop` for `intf_id` (`MacOSXLoop::MacOSXLoop`).
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            monitor_installed: false,
            running: false,
            exit_requested: false,
            relaunch_on_login_disabled: false,
            quit_always_keeps_windows: true,
            menu_bar: None,
            menu_handler: SkinsMenuHandler::new(intf_id),
            last_click_time: 0,
            last_click_pos_x: 0,
            last_click_pos_y: 0,
            dbl_click_delay: DBL_CLICK_DELAY,
            window_map: HashMap::new(),
            posted_events: VecDeque::new(),
            dispatched_events: Vec::new(),
        }
    }

    /// Singleton accessor equivalent to `MacOSXLoop::instance(intf_thread_t *)`.
    pub fn instance<'a>(slot: &'a mut Option<Box<Self>>, intf_id: usize) -> &'a mut Self {
        slot.get_or_insert_with(|| Box::new(Self::new(intf_id)))
    }

    /// Singleton destructor equivalent to `MacOSXLoop::destroy(intf_thread_t *)`.
    pub fn destroy(slot: &mut Option<Box<Self>>) {
        *slot = None;
    }

    /// Registers or updates a skins2 window in the local `m_windowMap` equivalent.
    pub fn register_window(&mut self, window_id: u64, metrics: WindowMetrics) {
        self.window_map.insert(window_id, metrics);
    }

    /// Removes a window from the local `m_windowMap` equivalent.
    pub fn unregister_window(&mut self, window_id: u64) -> Option<WindowMetrics> {
        self.window_map.remove(&window_id)
    }

    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn is_monitor_installed(&self) -> bool {
        self.monitor_installed
    }

    pub fn is_exit_requested(&self) -> bool {
        self.exit_requested
    }

    pub fn quit_always_keeps_windows(&self) -> bool {
        self.quit_always_keeps_windows
    }

    pub fn relaunch_on_login_disabled(&self) -> bool {
        self.relaunch_on_login_disabled
    }

    pub fn menu_bar(&self) -> Option<&MenuBarSpec> {
        self.menu_bar.as_ref()
    }

    pub fn menu_handler(&mut self) -> &mut SkinsMenuHandler {
        &mut self.menu_handler
    }

    pub fn dispatched_events(&self) -> &[SkinsEvent] {
        &self.dispatched_events
    }

    pub fn drain_dispatched_events(&mut self) -> Vec<SkinsEvent> {
        std::mem::take(&mut self.dispatched_events)
    }

    pub fn set_dbl_click_delay(&mut self, delay: VlcTick) {
        self.dbl_click_delay = delay;
    }

    pub fn dbl_click_delay(&self) -> VlcTick {
        self.dbl_click_delay
    }

    /// Prepares the AppKit monitor, window-restoration suppression, and menu bar
    /// as performed at the start of `MacOSXLoop::run()`.
    pub fn begin_run(&mut self) {
        self.monitor_installed = true;
        self.relaunch_on_login_disabled = true;
        self.quit_always_keeps_windows = false;
        self.menu_handler = SkinsMenuHandler::new(self.intf_id);
        self.menu_bar = Some(MenuBarSpec::build_default());
        self.exit_requested = false;
        self.running = true;
    }

    /// Tears down the event monitor after `[NSApp run]` returns.
    pub fn end_run(&mut self) {
        self.running = false;
        self.monitor_installed = false;
    }

    /// Enters and drains a finite queue of Cocoa events, returning the number of
    /// events processed before `exit()` or queue exhaustion.
    pub fn run_with_events<I>(&mut self, events: I) -> VlcResult<usize>
    where
        I: IntoIterator<Item = CocoaEvent>,
    {
        self.begin_run();
        for ev in events {
            self.posted_events.push_back(ev);
        }

        let mut processed = 0usize;
        while !self.exit_requested {
            let Some(ev) = self.posted_events.pop_front() else {
                break;
            };
            processed += 1;
            if ev.event_type == CocoaEventType::ApplicationDefined {
                continue;
            }
            if let Some(dispatched) = self.handle_event(&ev) {
                self.dispatched_events.push(dispatched);
            }
        }

        self.end_run();
        Ok(processed)
    }

    /// Port of `MacOSXLoop::exit()`: schedules stop and posts an `ApplicationDefined`
    /// wakeup event at the front of the queue.
    pub fn exit(&mut self) {
        self.exit_requested = true;
        self.posted_events.push_front(CocoaEvent {
            event_type: CocoaEventType::ApplicationDefined,
            ..CocoaEvent::default()
        });
    }

    /// Dispatches a menu action by selector to `SkinsMenuHandler` when applicable.
    pub fn trigger_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::OpenFile => self.menu_handler.open_file(),
            MenuAction::OpenDirectory => self.menu_handler.open_directory(),
            MenuAction::ToggleFullscreen => self.menu_handler.toggle_fullscreen(),
            MenuAction::Terminate => self.exit(),
            MenuAction::OrderFrontStandardAboutPanel
            | MenuAction::Hide
            | MenuAction::HideOtherApplications
            | MenuAction::UnhideAllApplications
            | MenuAction::PerformMiniaturize
            | MenuAction::PerformClose => {}
        }
    }

    /// Port of `MacOSXLoop::handleEvent(void *pEvent)`.
    ///
    /// Translates a Cocoa `NSEvent` for a registered window into the matching
    /// skins2 `SkinsEvent`, computing flipped window-relative and screen-absolute
    /// coordinates and updating double-click state.
    pub fn handle_event(&mut self, event: &CocoaEvent) -> Option<SkinsEvent> {
        let window_id = event.window_id?;
        let metrics = *self.window_map.get(&window_id)?;

        // Compute both window-relative and screen-absolute positions.
        // EvtMouse uses window-relative coords (for hit testing),
        // EvtMotion uses screen-absolute coords (for window dragging).
        let x = event.location_in_window_x.trunc() as i32;
        let y = (metrics.content_height - event.location_in_window_y).trunc() as i32;

        let x_abs = event.mouse_location_x.trunc() as i32;
        let y_abs = (event.main_screen_height - event.mouse_location_y).trunc() as i32;

        match event.event_type {
            CocoaEventType::LeftMouseDown => {
                let time = event.timestamp;
                let x_pos = x;
                let y_pos = y;

                // Check for double-click
                let action = if time.saturating_sub(self.last_click_time) < self.dbl_click_delay
                    && x_pos == self.last_click_pos_x
                    && y_pos == self.last_click_pos_y
                {
                    self.last_click_time = 0;
                    MouseAction::DblClick
                } else {
                    self.last_click_time = time;
                    self.last_click_pos_x = x_pos;
                    self.last_click_pos_y = y_pos;
                    MouseAction::Down
                };

                Some(SkinsEvent::Mouse {
                    intf_id: self.intf_id,
                    window_id,
                    x: x_pos,
                    y: y_pos,
                    button: MouseButton::Left,
                    action,
                    modifiers: 0,
                })
            }
            CocoaEventType::LeftMouseUp => Some(SkinsEvent::Mouse {
                intf_id: self.intf_id,
                window_id,
                x,
                y,
                button: MouseButton::Left,
                action: MouseAction::Up,
                modifiers: 0,
            }),
            CocoaEventType::RightMouseDown => Some(SkinsEvent::Mouse {
                intf_id: self.intf_id,
                window_id,
                x,
                y,
                button: MouseButton::Right,
                action: MouseAction::Down,
                modifiers: 0,
            }),
            CocoaEventType::RightMouseUp => Some(SkinsEvent::Mouse {
                intf_id: self.intf_id,
                window_id,
                x,
                y,
                button: MouseButton::Right,
                action: MouseAction::Up,
                modifiers: 0,
            }),
            CocoaEventType::OtherMouseDown => Some(SkinsEvent::Mouse {
                intf_id: self.intf_id,
                window_id,
                x,
                y,
                button: MouseButton::Middle,
                action: MouseAction::Down,
                modifiers: 0,
            }),
            CocoaEventType::OtherMouseUp => Some(SkinsEvent::Mouse {
                intf_id: self.intf_id,
                window_id,
                x,
                y,
                button: MouseButton::Middle,
                action: MouseAction::Up,
                modifiers: 0,
            }),
            CocoaEventType::MouseMoved
            | CocoaEventType::LeftMouseDragged
            | CocoaEventType::RightMouseDragged
            | CocoaEventType::OtherMouseDragged
            | CocoaEventType::MouseEntered => Some(SkinsEvent::Motion {
                intf_id: self.intf_id,
                window_id,
                x_abs,
                y_abs,
            }),
            CocoaEventType::MouseExited => Some(SkinsEvent::Leave {
                intf_id: self.intf_id,
                window_id,
            }),
            CocoaEventType::ScrollWheel => {
                let direction = if event.delta_y > 0.0 {
                    ScrollDirection::Up
                } else {
                    ScrollDirection::Down
                };
                let modifiers = Self::cocoa_mod_to_mod(event.modifier_flags);
                Some(SkinsEvent::Scroll {
                    intf_id: self.intf_id,
                    window_id,
                    x,
                    y,
                    direction,
                    modifiers,
                })
            }
            CocoaEventType::KeyDown | CocoaEventType::KeyUp => {
                let modifiers = Self::cocoa_mod_to_mod(event.modifier_flags);
                let key = event
                    .characters_ignoring_modifiers
                    .encode_utf16()
                    .next()
                    .map(Self::cocoa_char_to_vlc_key)
                    .unwrap_or(0);
                let action = if event.event_type == CocoaEventType::KeyDown {
                    KeyAction::Down
                } else {
                    KeyAction::Up
                };
                Some(SkinsEvent::Key {
                    intf_id: self.intf_id,
                    window_id,
                    key,
                    action,
                    modifiers,
                })
            }
            CocoaEventType::ApplicationDefined | CocoaEventType::Other => None,
        }
    }

    /// Port of `MacOSXLoop::cocoaModToMod(unsigned int flags)`.
    pub const fn cocoa_mod_to_mod(flags: u32) -> i32 {
        let mut mod_mask: u32 = 0;

        if (flags & NS_EVENT_MODIFIER_FLAG_SHIFT) != 0 {
            mod_mask |= KEY_MODIFIER_SHIFT;
        }
        if (flags & NS_EVENT_MODIFIER_FLAG_CONTROL) != 0 {
            mod_mask |= KEY_MODIFIER_CTRL;
        }
        if (flags & NS_EVENT_MODIFIER_FLAG_OPTION) != 0 {
            mod_mask |= KEY_MODIFIER_ALT;
        }
        if (flags & NS_EVENT_MODIFIER_FLAG_COMMAND) != 0 {
            mod_mask |= KEY_MODIFIER_META;
        }

        mod_mask as i32
    }

    /// Port of `MacOSXLoop::cocoaCharToVlcKey(unichar c)`.
    /// Mirrors `CocoaKeyToVLC()` in `modules/gui/macosx/extensions/NSString+Helpers.m`.
    pub const fn cocoa_char_to_vlc_key(c: u16) -> i32 {
        if c >= 32 && c < 127 {
            return c as i32;
        }

        match c {
            NS_CARRIAGE_RETURN_CHARACTER | NS_ENTER_CHARACTER => KEY_ENTER,
            NS_TAB_CHARACTER => KEY_TAB,
            NS_BACKSPACE_CHARACTER => KEY_BACKSPACE,
            NS_DELETE_CHARACTER => KEY_DELETE,
            NS_ESCAPE_CHARACTER => KEY_ESC,

            NS_UP_ARROW_FUNCTION_KEY => KEY_UP,
            NS_DOWN_ARROW_FUNCTION_KEY => KEY_DOWN,
            NS_LEFT_ARROW_FUNCTION_KEY => KEY_LEFT,
            NS_RIGHT_ARROW_FUNCTION_KEY => KEY_RIGHT,

            NS_HOME_FUNCTION_KEY => KEY_HOME,
            NS_END_FUNCTION_KEY => KEY_END,
            NS_PAGE_UP_FUNCTION_KEY => KEY_PAGEUP,
            NS_PAGE_DOWN_FUNCTION_KEY => KEY_PAGEDOWN,
            NS_INSERT_FUNCTION_KEY => KEY_INSERT,
            NS_MENU_FUNCTION_KEY => KEY_MENU,

            NS_F1_FUNCTION_KEY => KEY_F1,
            NS_F2_FUNCTION_KEY => KEY_F2,
            NS_F3_FUNCTION_KEY => KEY_F3,
            NS_F4_FUNCTION_KEY => KEY_F4,
            NS_F5_FUNCTION_KEY => KEY_F5,
            NS_F6_FUNCTION_KEY => KEY_F6,
            NS_F7_FUNCTION_KEY => KEY_F7,
            NS_F8_FUNCTION_KEY => KEY_F8,
            NS_F9_FUNCTION_KEY => KEY_F9,
            NS_F10_FUNCTION_KEY => KEY_F10,
            NS_F11_FUNCTION_KEY => KEY_F11,
            NS_F12_FUNCTION_KEY => KEY_F12,

            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cocoa_mod_and_key_translations_match_vlc() {
        let all_cocoa = NS_EVENT_MODIFIER_FLAG_SHIFT
            | NS_EVENT_MODIFIER_FLAG_CONTROL
            | NS_EVENT_MODIFIER_FLAG_OPTION
            | NS_EVENT_MODIFIER_FLAG_COMMAND;
        let expected_vlc = (KEY_MODIFIER_SHIFT
            | KEY_MODIFIER_CTRL
            | KEY_MODIFIER_ALT
            | KEY_MODIFIER_META) as i32;
        assert_eq!(MacOSXLoop::cocoa_mod_to_mod(all_cocoa), expected_vlc);
        assert_eq!(MacOSXLoop::cocoa_mod_to_mod(0), 0);

        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(b' ' as u16), 32);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(b'a' as u16), b'a' as i32);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_CARRIAGE_RETURN_CHARACTER), KEY_ENTER);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_ENTER_CHARACTER), KEY_ENTER);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_DELETE_CHARACTER), KEY_DELETE);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_ESCAPE_CHARACTER), KEY_ESC);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_UP_ARROW_FUNCTION_KEY), KEY_UP);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(NS_F12_FUNCTION_KEY), KEY_F12);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(0x00E9), 0);
    }

    #[test]
    fn coordinate_flip_and_double_click_state_machine() {
        let mut loop_state = MacOSXLoop::new(7);
        loop_state.register_window(
            42,
            WindowMetrics {
                content_width: 800.0,
                content_height: 600.0,
            },
        );

        let first_click = CocoaEvent {
            event_type: CocoaEventType::LeftMouseDown,
            window_id: Some(42),
            location_in_window_x: 120.7,
            location_in_window_y: 100.0,
            timestamp: 1_000_000,
            ..CocoaEvent::default()
        };
        assert_eq!(
            loop_state.handle_event(&first_click),
            Some(SkinsEvent::Mouse {
                intf_id: 7,
                window_id: 42,
                x: 120,
                y: 500,
                button: MouseButton::Left,
                action: MouseAction::Down,
                modifiers: 0,
            })
        );

        // Second click within DBL_CLICK_DELAY (400_000 us) at the same coords -> DblClick
        let second_click = CocoaEvent {
            timestamp: 1_000_000 + DBL_CLICK_DELAY - 1,
            ..first_click.clone()
        };
        assert_eq!(
            loop_state.handle_event(&second_click),
            Some(SkinsEvent::Mouse {
                intf_id: 7,
                window_id: 42,
                x: 120,
                y: 500,
                button: MouseButton::Left,
                action: MouseAction::DblClick,
                modifiers: 0,
            })
        );

        // Third click resets sequence back to Down because last_click_time was cleared to 0
        let third_click = CocoaEvent {
            timestamp: 1_500_000,
            ..first_click
        };
        assert_eq!(
            loop_state.handle_event(&third_click),
            Some(SkinsEvent::Mouse {
                intf_id: 7,
                window_id: 42,
                x: 120,
                y: 500,
                button: MouseButton::Left,
                action: MouseAction::Down,
                modifiers: 0,
            })
        );
    }

    #[test]
    fn motion_scroll_key_and_menu_dispatch() {
        let mut loop_state = MacOSXLoop::new(3);
        loop_state.register_window(
            99,
            WindowMetrics {
                content_width: 400.0,
                content_height: 300.0,
            },
        );

        let motion = CocoaEvent {
            event_type: CocoaEventType::LeftMouseDragged,
            window_id: Some(99),
            mouse_location_x: 512.0,
            mouse_location_y: 280.0,
            main_screen_height: 1080.0,
            ..CocoaEvent::default()
        };
        let scroll = CocoaEvent {
            event_type: CocoaEventType::ScrollWheel,
            window_id: Some(99),
            location_in_window_x: 10.0,
            location_in_window_y: 50.0,
            delta_y: 1.5,
            modifier_flags: NS_EVENT_MODIFIER_FLAG_SHIFT,
            ..CocoaEvent::default()
        };
        let key_down = CocoaEvent {
            event_type: CocoaEventType::KeyDown,
            window_id: Some(99),
            modifier_flags: NS_EVENT_MODIFIER_FLAG_COMMAND,
            characters_ignoring_modifiers: "f".to_owned(),
            ..CocoaEvent::default()
        };

        let processed = loop_state
            .run_with_events([motion, scroll, key_down])
            .expect("run_with_events should succeed");
        assert_eq!(processed, 3);
        assert!(!loop_state.is_running());
        assert!(!loop_state.quit_always_keeps_windows());
        assert!(loop_state.relaunch_on_login_disabled());
        assert!(loop_state.menu_bar().is_some());

        let events = loop_state.dispatched_events();
        assert_eq!(events.len(), 3);
        assert_eq!(
            events[0],
            SkinsEvent::Motion {
                intf_id: 3,
                window_id: 99,
                x_abs: 512,
                y_abs: 800,
            }
        );
        assert_eq!(
            events[1],
            SkinsEvent::Scroll {
                intf_id: 3,
                window_id: 99,
                x: 10,
                y: 250,
                direction: ScrollDirection::Up,
                modifiers: KEY_MODIFIER_SHIFT as i32,
            }
        );
        assert_eq!(
            events[2],
            SkinsEvent::Key {
                intf_id: 3,
                window_id: 99,
                key: b'f' as i32,
                action: KeyAction::Down,
                modifiers: KEY_MODIFIER_META as i32,
            }
        );

        loop_state.trigger_menu_action(MenuAction::OpenFile);
        loop_state.trigger_menu_action(MenuAction::OpenDirectory);
        loop_state.trigger_menu_action(MenuAction::ToggleFullscreen);
        assert_eq!(
            loop_state.menu_handler().pop_command(),
            Some(SkinsMenuCommand::ShowFileSimple {
                intf_id: 3,
                play: true
            })
        );
        assert_eq!(
            loop_state.menu_handler().pop_command(),
            Some(SkinsMenuCommand::ShowDirectory {
                intf_id: 3,
                play: true
            })
        );
        assert_eq!(
            loop_state.menu_handler().pop_command(),
            Some(SkinsMenuCommand::ToggleFullscreen { intf_id: 3 })
        );
    }

    #[test]
    fn singleton_lifecycle_and_exit_wakeup() {
        let mut slot: Option<Box<MacOSXLoop>> = None;
        let instance = MacOSXLoop::instance(&mut slot, 11);
        assert_eq!(instance.intf_id(), 11);
        instance.begin_run();
        assert!(instance.is_running());
        assert!(instance.is_monitor_installed());
        instance.trigger_menu_action(MenuAction::Terminate);
        assert!(instance.is_exit_requested());
        instance.end_run();
        assert!(!instance.is_running());
        assert!(!instance.is_monitor_installed());
        let processed = instance
            .run_with_events(Vec::new())
            .expect("empty event loop should terminate cleanly");
        assert_eq!(processed, 1); // drains ApplicationDefined wakeup posted by exit()
        MacOSXLoop::destroy(&mut slot);
        assert!(slot.is_none());
    }
}
