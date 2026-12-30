//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/qvlcframe.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/qvlcframe.hpp` (paired with `qvlcframe.cpp`)
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides window/widget geometry persistence helpers (`QVLCTools`),
//! the base floating/dockable frame state (`QVLCFrame`), and the dialog
//! wrapper with transient parent binding (`QVLCDialog`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::*;

/// Magic number used by `QVLCTools::save_window_position` / `restore_window_position`
/// (`0x1D94200` in upstream `qvlcframe.cpp`).
pub const QVLC_WINDOW_GEOMETRY_MAGIC: u32 = 0x01D9_4200;

/// Serialization format major version for window geometry blobs.
pub const QVLC_WINDOW_GEOMETRY_VERSION_MAJOR: u8 = 1;

/// Serialization format minor version for window geometry blobs.
pub const QVLC_WINDOW_GEOMETRY_VERSION_MINOR: u8 = 0;

/// Magic number used for pure-Rust widget geometry blobs (`"QVLC"`).
pub const QVLC_WIDGET_GEOMETRY_MAGIC: u32 = 0x5156_4C43;

/// Default size passed by `QVLCFrame::restore_widget_position` (`QSize(1, 1)`).
pub const QVLC_FRAME_DEFAULT_SIZE: QSize = QSize::new(1, 1);

/// Default size passed by `QVLCTools` (`QSize(0, 0)`).
pub const QVLC_TOOLS_DEFAULT_SIZE: QSize = QSize::new(0, 0);

/// Default position passed by `QVLCTools` and `QVLCFrame` (`QPoint(0, 0)`).
pub const QVLC_DEFAULT_POS: QPoint = QPoint::new(0, 0);

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QSize {
    pub width: i32,
    pub height: i32,
}

impl QSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }
}

/// 2D integer point mirroring `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPoint {
    pub x: i32,
    pub y: i32,
}

impl QPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

/// 2D integer rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl QRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    pub const fn top_left(self) -> QPoint {
        QPoint::new(self.x, self.y)
    }

    pub const fn size(self) -> QSize {
        QSize::new(self.width, self.height)
    }

    /// Centers `size` within `bounds`, mirroring `QStyle::alignedRect(Qt::LeftToRight, Qt::AlignCenter, ...)`.
    pub const fn aligned_center(size: QSize, bounds: QRect) -> Self {
        let x = bounds.x.saturating_add((bounds.width.saturating_sub(size.width)) / 2);
        let y = bounds.y.saturating_add((bounds.height.saturating_sub(size.height)) / 2);
        Self::new(x, y, size.width, size.height)
    }
}

/// Window state bitflags mirroring `Qt::WindowStates`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const FULL_SCREEN: Self = Self(1 << 2);
    pub const ACTIVE: Self = Self(1 << 3);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Window flags mirroring `Qt::WindowFlags` used by `QVLCDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const WIDGET: Self = Self(0);
    pub const DIALOG: Self = Self(1 << 0);
    pub const WINDOW_MIN_MAX_BUTTONS_HINT: Self = Self(1 << 1);
    pub const WINDOW_SYSTEM_MENU_HINT: Self = Self(1 << 2);
    pub const WINDOW_CLOSE_BUTTON_HINT: Self = Self(1 << 3);

    pub const DEFAULT_VLC_DIALOG: Self = Self(
        Self::DIALOG.0
            | Self::WINDOW_MIN_MAX_BUTTONS_HINT.0
            | Self::WINDOW_SYSTEM_MENU_HINT.0
            | Self::WINDOW_CLOSE_BUTTON_HINT.0,
    );

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Key codes handled by `QVLCFrame::key_press_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtKey {
    Escape,
    Return,
    Enter,
    Other(u32),
}

/// Key press event mirroring `QKeyEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QKeyEvent {
    pub key: QtKey,
    pub accepted: bool,
}

impl QKeyEvent {
    pub const fn new(key: QtKey) -> Self {
        Self {
            key,
            accepted: false,
        }
    }
}

/// Screen descriptor mirroring `QScreen`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub name: String,
    pub device_pixel_ratio: f64,
    pub geometry: QRect,
    pub available_geometry: QRect,
}

impl Default for ScreenInfo {
    fn default() -> Self {
        let geom = QRect::new(0, 0, 1920, 1080);
        Self {
            name: "primary".to_string(),
            device_pixel_ratio: 1.0,
            geometry: geom,
            available_geometry: geom,
        }
    }
}

/// Stored value inside [`QSettings`].
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsValue {
    Bytes(Vec<u8>),
    String(String),
    Int(i64),
    Bool(bool),
}

impl SettingsValue {
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(b) => Some(b.as_slice()),
            Self::String(s) => Some(s.as_bytes()),
            _ => None,
        }
    }
}

/// Hierarchical key/value settings store mirroring `QSettings`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QSettings {
    groups: Vec<String>,
    entries: HashMap<String, SettingsValue>,
}

impl QSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_group(&mut self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if !prefix.is_empty() {
            self.groups.push(prefix);
        }
    }

    pub fn end_group(&mut self) {
        self.groups.pop();
    }

    pub fn active_group(&self) -> String {
        self.groups.join("/")
    }

    fn resolve_key(&self, key: &str) -> String {
        if self.groups.is_empty() {
            key.to_string()
        } else {
            format!("{}/{}", self.groups.join("/"), key)
        }
    }

    pub fn set_value(&mut self, key: &str, value: SettingsValue) {
        let full_key = self.resolve_key(key);
        self.entries.insert(full_key, value);
    }

    pub fn value(&self, key: &str) -> Option<&SettingsValue> {
        let full_key = self.resolve_key(key);
        self.entries.get(&full_key)
    }

    pub fn value_bytes(&self, key: &str) -> Option<&[u8]> {
        self.value(key).and_then(SettingsValue::as_bytes)
    }
}

/// Native window representation mirroring `QWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct QWindow {
    pub id: u64,
    pub screen: ScreenInfo,
    pub position: QPoint,
    pub geometry: QRect,
    pub window_states: WindowStates,
    pub transient_parent: Option<u64>,
}

impl Default for QWindow {
    fn default() -> Self {
        Self {
            id: 1,
            screen: ScreenInfo::default(),
            position: QPoint::new(0, 0),
            geometry: QRect::new(0, 0, 640, 480),
            window_states: WindowStates::NONE,
            transient_parent: None,
        }
    }
}

impl QWindow {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    pub fn resize(&mut self, size: QSize) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub fn set_position(&mut self, pos: QPoint) {
        self.position = pos;
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
    }

    pub fn set_geometry(&mut self, rect: QRect) {
        self.geometry = rect;
        self.position = rect.top_left();
    }

    pub fn set_screen(&mut self, screen: ScreenInfo) {
        self.screen = screen;
    }

    pub fn set_window_states(&mut self, states: WindowStates) {
        self.window_states = states;
    }

    pub fn set_transient_parent(&mut self, parent: Option<u64>) {
        self.transient_parent = parent;
    }
}

/// Widget representation mirroring `QWidget` state needed by `qvlcframe.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct QWidgetState {
    pub id: u64,
    pub visible: bool,
    pub is_window: bool,
    pub polished: bool,
    pub win_id_created: bool,
    pub geometry: QRect,
    pub window_flags: WindowFlags,
    pub window_handle: Option<QWindow>,
}

impl Default for QWidgetState {
    fn default() -> Self {
        Self {
            id: 1,
            visible: false,
            is_window: true,
            polished: false,
            win_id_created: false,
            geometry: QRect::new(0, 0, 320, 240),
            window_flags: WindowFlags::WIDGET,
            window_handle: None,
        }
    }
}

impl QWidgetState {
    pub fn new(id: u64, is_window: bool) -> Self {
        Self {
            id,
            is_window,
            ..Self::default()
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn move_to(&mut self, pos: QPoint) {
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
        if let Some(handle) = self.window_handle.as_mut() {
            handle.set_position(pos);
        }
    }

    pub fn resize(&mut self, size: QSize) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
        if let Some(handle) = self.window_handle.as_mut() {
            handle.resize(size);
        }
    }

    pub fn set_geometry(&mut self, rect: QRect) {
        self.geometry = rect;
        if let Some(handle) = self.window_handle.as_mut() {
            handle.set_geometry(rect);
        }
    }

    pub fn ensure_polished(&mut self) {
        self.polished = true;
    }

    pub fn create_win_id(&mut self) {
        self.win_id_created = true;
        if self.window_handle.is_none() {
            let mut win = QWindow::new(self.id);
            win.set_geometry(self.geometry);
            self.window_handle = Some(win);
        }
    }

    /// Serializes widget geometry (`x, y, width, height`) with magic/version framing.
    pub fn save_geometry(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(22);
        out.extend_from_slice(&QVLC_WIDGET_GEOMETRY_MAGIC.to_be_bytes());
        out.push(1); // version major
        out.push(0); // version minor
        out.extend_from_slice(&self.geometry.x.to_be_bytes());
        out.extend_from_slice(&self.geometry.y.to_be_bytes());
        out.extend_from_slice(&self.geometry.width.to_be_bytes());
        out.extend_from_slice(&self.geometry.height.to_be_bytes());
        out
    }

    /// Restores widget geometry from bytes produced by [`Self::save_geometry`].
    pub fn restore_geometry(&mut self, raw: &[u8]) -> bool {
        if raw.len() != 22 {
            return false;
        }
        let magic = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let version_major = raw[4];
        if magic != QVLC_WIDGET_GEOMETRY_MAGIC || version_major != 1 {
            return false;
        }
        let x = i32::from_be_bytes([raw[6], raw[7], raw[8], raw[9]]);
        let y = i32::from_be_bytes([raw[10], raw[11], raw[12], raw[13]]);
        let width = i32::from_be_bytes([raw[14], raw[15], raw[16], raw[17]]);
        let height = i32::from_be_bytes([raw[18], raw[19], raw[20], raw[21]]);
        if width < 0 || height < 0 {
            return false;
        }
        self.set_geometry(QRect::new(x, y, width, height));
        true
    }
}

/// Pure-Rust representation of `qt_intf_t` state referenced by `qvlcframe.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntf {
    pub is_dialog_provider: bool,
    pub has_compositor: bool,
    pub main_window_id: Option<u64>,
    pub settings: QSettings,
    pub screens: Vec<ScreenInfo>,
    pub primary_screen_index: usize,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            is_dialog_provider: false,
            has_compositor: true,
            main_window_id: Some(100),
            settings: QSettings::new(),
            screens: vec![ScreenInfo::default()],
            primary_screen_index: 0,
        }
    }
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn interface_main_window(&self) -> Option<u64> {
        if self.has_compositor {
            self.main_window_id
        } else {
            None
        }
    }

    pub fn primary_available_geometry(&self) -> QRect {
        self.screens
            .get(self.primary_screen_index)
            .or_else(|| self.screens.first())
            .map(|s| s.available_geometry)
            .unwrap_or_else(|| ScreenInfo::default().available_geometry)
    }
}

/// Static geometry persistence helpers mirroring `QVLCTools`.
pub struct QVLCTools;

impl QVLCTools {
    /// Saves floating widget geometry into `settings` under `"geometry"`.
    ///
    /// Note: as documented in upstream `qvlcframe.hpp`, call this only for
    /// floating windows/dialogs, not widgets docked into another container.
    pub fn save_widget_position(settings: &mut QSettings, widget: &QWidgetState) {
        settings.set_value("geometry", SettingsValue::Bytes(widget.save_geometry()));
    }

    /// Saves floating widget geometry into `p_intf.settings` under group `config_name`.
    pub fn save_widget_position_with_intf(
        p_intf: &mut QtIntf,
        config_name: &str,
        widget: &QWidgetState,
    ) {
        p_intf.settings.begin_group(config_name);
        Self::save_widget_position(&mut p_intf.settings, widget);
        p_intf.settings.end_group();
    }

    /// Restores floating widget geometry from `settings`.
    ///
    /// Returns `true` if default geometry (`def_size` / `def_pos` or primary
    /// screen centering when `def_pos` is `(0, 0)`) had to be applied, and
    /// `false` if saved geometry was restored successfully (matching upstream
    /// `defaultUsed` semantics in `qvlcframe.cpp`).
    pub fn restore_widget_position(
        settings: &QSettings,
        widget: &mut QWidgetState,
        def_size: QSize,
        def_pos: QPoint,
        available_geometry: QRect,
    ) -> bool {
        let restored = settings
            .value_bytes("geometry")
            .is_some_and(|raw| widget.restore_geometry(raw));

        if !restored {
            widget.move_to(def_pos);
            widget.resize(def_size);
            if def_pos.is_null() {
                widget.set_geometry(QRect::aligned_center(widget.geometry.size(), available_geometry));
            }
            return true;
        }
        false
    }

    /// Restores floating widget geometry from `p_intf.settings` under group `config_name`.
    ///
    /// Returns `true` when defaults were used, `false` when saved geometry was restored.
    pub fn restore_widget_position_with_intf(
        p_intf: &mut QtIntf,
        config_name: &str,
        widget: &mut QWidgetState,
        def_size: QSize,
        def_pos: QPoint,
    ) -> bool {
        let available_geometry = p_intf.primary_available_geometry();
        p_intf.settings.begin_group(config_name);
        let default_used = Self::restore_widget_position(
            &p_intf.settings,
            widget,
            def_size,
            def_pos,
            available_geometry,
        );
        p_intf.settings.end_group();
        default_used
    }

    /// Serializes a `QWindow`'s screen, geometry, position, and states into `settings`.
    pub fn save_window_position(settings: &mut QSettings, window: &QWindow) {
        let name_bytes = window.screen.name.as_bytes();
        let name_len = u32::try_from(name_bytes.len()).unwrap_or(u32::MAX);
        let capped_len = name_len as usize;

        let mut buf = Vec::with_capacity(64 + capped_len);
        buf.extend_from_slice(&QVLC_WINDOW_GEOMETRY_MAGIC.to_be_bytes());
        buf.push(QVLC_WINDOW_GEOMETRY_VERSION_MAJOR);
        buf.push(QVLC_WINDOW_GEOMETRY_VERSION_MINOR);
        buf.extend_from_slice(&name_len.to_be_bytes());
        buf.extend_from_slice(&name_bytes[..capped_len]);
        buf.extend_from_slice(&window.screen.device_pixel_ratio.to_be_bytes());
        write_rect(&mut buf, window.screen.geometry);
        write_point(&mut buf, window.position);
        write_rect(&mut buf, window.geometry);
        buf.push(u8::from(window.window_states.contains(WindowStates::MAXIMIZED)));
        buf.push(u8::from(window.window_states.contains(WindowStates::FULL_SCREEN)));

        settings.set_value("geometry", SettingsValue::Bytes(buf));
    }

    /// Restores a `QWindow`'s geometry and window states from `settings`,
    /// falling back to `def_size` and `def_pos` (or centering if `def_pos.is_null()`).
    ///
    /// Returns `true` if saved state was restored, `false` if defaults were applied.
    pub fn restore_window_position(
        settings: &QSettings,
        window: &mut QWindow,
        screens: &[ScreenInfo],
        primary_available_geometry: QRect,
        def_size: QSize,
        def_pos: QPoint,
    ) -> bool {
        if restore_window_position_impl(settings, window, screens) {
            return true;
        }

        window.resize(def_size);
        if def_pos.is_null() {
            window.set_geometry(QRect::aligned_center(
                window.geometry.size(),
                primary_available_geometry,
            ));
        } else {
            window.set_position(def_pos);
        }
        false
    }
}

fn restore_window_position_impl(
    settings: &QSettings,
    window: &mut QWindow,
    screens: &[ScreenInfo],
) -> bool {
    let Some(raw) = settings.value_bytes("geometry") else {
        return false;
    };
    let mut cursor = ByteReader::new(raw);
    let Some(magic) = cursor.read_u32() else {
        return false;
    };
    let Some(version_major) = cursor.read_u8() else {
        return false;
    };
    let Some(_version_minor) = cursor.read_u8() else {
        return false;
    };

    if magic != QVLC_WINDOW_GEOMETRY_MAGIC || version_major != QVLC_WINDOW_GEOMETRY_VERSION_MAJOR {
        return false;
    }

    let Some(screen_name) = cursor.read_string() else {
        return false;
    };
    let Some(screen_dpr) = cursor.read_f64() else {
        return false;
    };
    let Some(screen_geometry) = cursor.read_rect() else {
        return false;
    };
    let Some(position) = cursor.read_point() else {
        return false;
    };
    let Some(geometry) = cursor.read_rect() else {
        return false;
    };
    let Some(maximized) = cursor.read_u8() else {
        return false;
    };
    let Some(fullscreen) = cursor.read_u8() else {
        return false;
    };

    if screen_name.is_empty() || screen_geometry.is_null() || geometry.is_null() {
        return false;
    }

    let mut matched_screen: Option<ScreenInfo> = None;
    for screen in screens {
        if screen.name == screen_name {
            if screen.geometry != screen_geometry
                || screen.device_pixel_ratio.to_bits() != screen_dpr.to_bits()
            {
                // Same screen name, but its geometry or DPR changed; do not restore.
                break;
            }
            matched_screen = Some(screen.clone());
            break;
        }
    }

    let Some(screen) = matched_screen else {
        return false;
    };

    window.set_screen(screen);
    window.set_position(position);
    window.set_geometry(geometry);

    if maximized != 0 || fullscreen != 0 {
        let mut state = window.window_states;
        if maximized != 0 {
            state = state.union(WindowStates::MAXIMIZED);
        }
        if fullscreen != 0 {
            state = state.union(WindowStates::FULL_SCREEN);
        }
        window.set_window_states(state);
    } else {
        let cleared = window
            .window_states
            .difference(WindowStates::MAXIMIZED.union(WindowStates::FULL_SCREEN));
        window.set_window_states(cleared);
    }

    true
}

/// Optional virtual-dispatch trait mirroring `QVLCFrame`'s overridable `cancel()` / `close()` hooks.
pub trait VlcFrameLifecycle {
    fn on_cancel(&mut self, widget: &mut QWidgetState) {
        widget.hide();
    }

    fn on_close(&mut self, widget: &mut QWidgetState) {
        widget.hide();
    }
}

/// Default lifecycle implementation for [`QVLCFrame`].
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultFrameLifecycle;

impl VlcFrameLifecycle for DefaultFrameLifecycle {}

/// Base floating/dockable VLC widget frame mirroring `QVLCFrame`.
#[derive(Debug, Clone)]
pub struct QVLCFrame {
    pub widget: QWidgetState,
    pub p_intf: Rc<RefCell<QtIntf>>,
    pub last_cancel_count: u32,
    pub last_close_count: u32,
}

impl QVLCFrame {
    /// Creates a new `QVLCFrame` bound to `p_intf`.
    ///
    /// When `is_window` is `true`, sets the transient parent via
    /// [`QVLCDialog::set_window_transient_parent`].
    pub fn new(p_intf: Rc<RefCell<QtIntf>>, is_window: bool) -> VlcResult<Self> {
        let mut widget = QWidgetState::new(1, is_window);
        if is_window {
            let intf = p_intf.borrow();
            QVLCDialog::set_window_transient_parent(&mut widget, None, &intf)?;
        }
        Ok(Self {
            widget,
            p_intf,
            last_cancel_count: 0,
            last_close_count: 0,
        })
    }

    pub fn is_visible(&self) -> bool {
        self.widget.is_visible()
    }

    pub fn show(&mut self) {
        self.widget.show();
    }

    pub fn hide(&mut self) {
        self.widget.hide();
    }

    /// Toggles widget visibility (`if isVisible() hide() else show()`).
    pub fn toggle_visible(&mut self) {
        if self.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Restores widget position with explicit fallback size and position.
    pub fn restore_widget_position(
        &mut self,
        name: &str,
        def_size: QSize,
        def_pos: QPoint,
    ) -> bool {
        let mut intf = self.p_intf.borrow_mut();
        QVLCTools::restore_widget_position_with_intf(
            &mut intf,
            name,
            &mut self.widget,
            def_size,
            def_pos,
        )
    }

    /// Restores widget position using upstream `QVLCFrame` defaults (`QSize(1, 1)`, `QPoint(0, 0)`).
    pub fn restore_widget_position_default(&mut self, name: &str) -> bool {
        self.restore_widget_position(name, QVLC_FRAME_DEFAULT_SIZE, QVLC_DEFAULT_POS)
    }

    /// Saves widget position into `p_intf.settings` under group `name`.
    pub fn save_widget_position(&self, name: &str) {
        let mut intf = self.p_intf.borrow_mut();
        QVLCTools::save_widget_position_with_intf(&mut intf, name, &self.widget);
    }

    /// Default `cancel()` handler: hides the frame.
    pub fn cancel(&mut self) {
        self.last_cancel_count = self.last_cancel_count.saturating_add(1);
        self.hide();
    }

    /// Default `close()` handler: hides the frame.
    pub fn close(&mut self) {
        self.last_close_count = self.last_close_count.saturating_add(1);
        self.hide();
    }

    /// Handles `Escape` -> `cancel()` and `Return`/`Enter` -> `close()`.
    pub fn key_press_event(&mut self, key_event: &mut QKeyEvent) {
        match key_event.key {
            QtKey::Escape => {
                self.cancel();
                key_event.accepted = true;
            }
            QtKey::Return | QtKey::Enter => {
                self.close();
                key_event.accepted = true;
            }
            QtKey::Other(_) => {}
        }
    }

    /// Handles `key_press_event` delegating `cancel` / `close` to a custom [`VlcFrameLifecycle`].
    pub fn key_press_event_with<L: VlcFrameLifecycle>(
        &mut self,
        key_event: &mut QKeyEvent,
        lifecycle: &mut L,
    ) {
        match key_event.key {
            QtKey::Escape => {
                self.last_cancel_count = self.last_cancel_count.saturating_add(1);
                lifecycle.on_cancel(&mut self.widget);
                key_event.accepted = true;
            }
            QtKey::Return | QtKey::Enter => {
                self.last_close_count = self.last_close_count.saturating_add(1);
                lifecycle.on_close(&mut self.widget);
                key_event.accepted = true;
            }
            QtKey::Other(_) => {}
        }
    }
}

/// Dialog wrapper mirroring `QVLCDialog`.
#[derive(Debug, Clone)]
pub struct QVLCDialog {
    pub widget: QWidgetState,
    pub p_intf: Rc<RefCell<QtIntf>>,
}

impl QVLCDialog {
    /// Constructs a `QVLCDialog` with standard VLC dialog window flags and
    /// attaches its transient parent.
    pub fn new(parent: Option<u64>, p_intf: Rc<RefCell<QtIntf>>) -> VlcResult<Self> {
        let mut widget = QWidgetState::new(2, true);
        widget.window_flags = WindowFlags::DEFAULT_VLC_DIALOG;
        {
            let intf = p_intf.borrow();
            Self::set_window_transient_parent(&mut widget, parent, &intf)?;
        }
        Ok(Self { widget, p_intf })
    }

    pub fn is_visible(&self) -> bool {
        self.widget.is_visible()
    }

    pub fn show(&mut self) {
        self.widget.show();
    }

    pub fn hide(&mut self) {
        self.widget.hide();
    }

    /// Toggles dialog visibility (`if isVisible() hide() else show()`).
    pub fn toggle_visible(&mut self) {
        if self.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Binds a window widget's transient parent to `parent`, or falls back to
    /// `p_intf.interface_main_window()` when `!p_intf.is_dialog_provider`.
    pub fn set_window_transient_parent(
        widget: &mut QWidgetState,
        mut parent: Option<u64>,
        p_intf: &QtIntf,
    ) -> VlcResult<()> {
        if !widget.is_window {
            return Err(VlcError::InvalidArg(
                "set_window_transient_parent requires widget.is_window == true".to_string(),
            ));
        }

        if parent.is_none() && !p_intf.is_dialog_provider {
            if !p_intf.has_compositor {
                return Err(VlcError::NoObj);
            }
            parent = p_intf.interface_main_window();
        }

        let Some(parent_id) = parent else {
            return Ok(());
        };

        widget.ensure_polished();
        widget.create_win_id();
        if let Some(handle) = widget.window_handle.as_mut() {
            handle.set_transient_parent(Some(parent_id));
        }
        Ok(())
    }
}

fn write_point(buf: &mut Vec<u8>, pt: QPoint) {
    buf.extend_from_slice(&pt.x.to_be_bytes());
    buf.extend_from_slice(&pt.y.to_be_bytes());
}

fn write_rect(buf: &mut Vec<u8>, rect: QRect) {
    buf.extend_from_slice(&rect.x.to_be_bytes());
    buf.extend_from_slice(&rect.y.to_be_bytes());
    buf.extend_from_slice(&rect.width.to_be_bytes());
    buf.extend_from_slice(&rect.height.to_be_bytes());
}

struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        if end > self.data.len() {
            return None;
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Some(slice)
    }

    fn read_u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }

    fn read_u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let b = self.take(4)?;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f64(&mut self) -> Option<f64> {
        let b = self.take(8)?;
        Some(f64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_string(&mut self) -> Option<String> {
        let len = self.read_u32()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).ok()
    }

    fn read_point(&mut self) -> Option<QPoint> {
        let x = self.read_i32()?;
        let y = self.read_i32()?;
        Some(QPoint::new(x, y))
    }

    fn read_rect(&mut self) -> Option<QRect> {
        let x = self.read_i32()?;
        let y = self.read_i32()?;
        let width = self.read_i32()?;
        let height = self.read_i32()?;
        Some(QRect::new(x, y, width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_widget_position_save_restore_and_default_centering() {
        let intf = Rc::new(RefCell::new(QtIntf::new()));
        let mut widget = QWidgetState::new(10, true);

        // No saved geometry yet: centers default size on primary available geometry.
        let default_used = QVLCTools::restore_widget_position_with_intf(
            &mut intf.borrow_mut(),
            "Playlist",
            &mut widget,
            QSize::new(400, 200),
            QPoint::new(0, 0),
        );
        assert!(default_used);
        assert_eq!(widget.geometry, QRect::new(760, 440, 400, 200));

        // Move and save geometry, then mutate and restore.
        widget.set_geometry(QRect::new(120, 80, 640, 360));
        QVLCTools::save_widget_position_with_intf(&mut intf.borrow_mut(), "Playlist", &widget);

        widget.set_geometry(QRect::new(0, 0, 10, 10));
        let default_used_after = QVLCTools::restore_widget_position_with_intf(
            &mut intf.borrow_mut(),
            "Playlist",
            &mut widget,
            QSize::new(400, 200),
            QPoint::new(0, 0),
        );
        assert!(!default_used_after);
        assert_eq!(widget.geometry, QRect::new(120, 80, 640, 360));
    }

    #[test]
    fn test_window_position_roundtrip_and_screen_invalidation() {
        let screen = ScreenInfo {
            name: "DP-1".to_string(),
            device_pixel_ratio: 2.0,
            geometry: QRect::new(0, 0, 3840, 2160),
            available_geometry: QRect::new(0, 40, 3840, 2120),
        };
        let mut settings = QSettings::new();
        let mut win = QWindow::new(7);
        win.set_screen(screen.clone());
        win.set_geometry(QRect::new(200, 150, 1280, 720));
        win.set_window_states(WindowStates::MAXIMIZED);

        QVLCTools::save_window_position(&mut settings, &win);

        let mut restored = QWindow::new(8);
        let ok = QVLCTools::restore_window_position(
            &settings,
            &mut restored,
            std::slice::from_ref(&screen),
            screen.available_geometry,
            QSize::new(800, 600),
            QPoint::new(0, 0),
        );
        assert!(ok);
        assert_eq!(restored.geometry, QRect::new(200, 150, 1280, 720));
        assert!(restored.window_states.contains(WindowStates::MAXIMIZED));
        assert!(!restored.window_states.contains(WindowStates::FULL_SCREEN));

        // Changing DPR invalidates the saved screen match and falls back to defaults.
        let mut changed_screen = screen.clone();
        changed_screen.device_pixel_ratio = 1.0;
        let mut fallback = QWindow::new(9);
        let ok_changed = QVLCTools::restore_window_position(
            &settings,
            &mut fallback,
            &[changed_screen.clone()],
            changed_screen.available_geometry,
            QSize::new(800, 600),
            QPoint::new(50, 60),
        );
        assert!(!ok_changed);
        assert_eq!(fallback.geometry.size(), QSize::new(800, 600));
        assert_eq!(fallback.position, QPoint::new(50, 60));
    }

    #[test]
    fn test_qvlcframe_visibility_and_key_events() {
        let intf = Rc::new(RefCell::new(QtIntf::new()));
        let mut frame = QVLCFrame::new(intf, true).expect("frame creation");
        assert!(!frame.is_visible());

        frame.toggle_visible();
        assert!(frame.is_visible());

        let mut esc = QKeyEvent::new(QtKey::Escape);
        frame.key_press_event(&mut esc);
        assert!(esc.accepted);
        assert!(!frame.is_visible());
        assert_eq!(frame.last_cancel_count, 1);

        frame.show();
        let mut ret = QKeyEvent::new(QtKey::Return);
        frame.key_press_event(&mut ret);
        assert!(ret.accepted);
        assert!(!frame.is_visible());
        assert_eq!(frame.last_close_count, 1);

        frame.show();
        let mut other = QKeyEvent::new(QtKey::Other(65));
        frame.key_press_event(&mut other);
        assert!(!other.accepted);
        assert!(frame.is_visible());
    }

    #[test]
    fn test_qvlcdialog_flags_and_transient_parent() {
        let intf = Rc::new(RefCell::new(QtIntf::new()));
        let mut dlg = QVLCDialog::new(None, Rc::clone(&intf)).expect("dialog creation");
        assert!(dlg.widget.window_flags.contains(WindowFlags::DIALOG));
        assert!(dlg
            .widget
            .window_flags
            .contains(WindowFlags::WINDOW_CLOSE_BUTTON_HINT));
        assert_eq!(
            dlg.widget
                .window_handle
                .as_ref()
                .and_then(|h| h.transient_parent),
            Some(100)
        );

        dlg.toggle_visible();
        assert!(dlg.is_visible());
        dlg.toggle_visible();
        assert!(!dlg.is_visible());

        // Non-window widget must fail transient parent binding.
        let mut non_window = QWidgetState::new(3, false);
        let err = QVLCDialog::set_window_transient_parent(&mut non_window, Some(10), &intf.borrow())
            .expect_err("non-window must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
