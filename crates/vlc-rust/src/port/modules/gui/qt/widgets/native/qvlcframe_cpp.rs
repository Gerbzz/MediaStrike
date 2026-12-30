//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/qvlcframe.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/widgets/native/qvlcframe.cpp` (with declarations from `qvlcframe.hpp`)
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Author: Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance)
//!
//! Provides pure-Rust models and logic for `QVLCTools` (widget and window geometry
//! persistence/restoration), `QVLCFrame` (base framed widget with Escape/Enter
//! handling and transient parent setup), and `QVLCDialog` (dialog flags and
//! transient window parenting).

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult};

/// Custom magic number used by `QVLCTools::saveWindowPosition` instead of Qt's internal magic.
pub const QVLC_WINDOW_GEOMETRY_MAGIC: u32 = 0x01D9_4200;

/// Binary format major version written by `QVLCTools::saveWindowPosition`.
pub const QVLC_WINDOW_GEOMETRY_VERSION_MAJOR: u8 = 1;

/// Binary format minor version written by `QVLCTools::saveWindowPosition`.
pub const QVLC_WINDOW_GEOMETRY_VERSION_MINOR: u8 = 0;

/// Key name used in `QSettings` groups for serialized geometry blobs.
pub const GEOMETRY_SETTINGS_KEY: &str = "geometry";

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Mirrors `QPoint::isNull()` (`x == 0 && y == 0`).
    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Mirrors `QSize::isNull()` (`width == 0 && height == 0`).
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }
}

/// 2D integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::isNull()` (zero width and zero height).
    pub const fn is_null(self) -> bool {
        self.width == 0 && self.height == 0
    }

    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
    }

    pub const fn top_left(self) -> Point {
        Point::new(self.x, self.y)
    }
}

/// Mirrors `QStyle::alignedRect(Qt::LeftToRight, Qt::AlignCenter, size, rectangle)`.
pub const fn aligned_rect_center(size: Size, bounds: Rect) -> Rect {
    let x = bounds.x + (bounds.width - size.width) / 2;
    let y = bounds.y + (bounds.height - size.height) / 2;
    Rect::new(x, y, size.width, size.height)
}

/// Window state flags mirroring `Qt::WindowStates`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const NONE: Self = Self(0);
    pub const MINIMIZED: Self = Self(0x01);
    pub const MAXIMIZED: Self = Self(0x02);
    pub const FULLSCREEN: Self = Self(0x04);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Window flags mirroring `Qt::WindowFlags` used by `QVLCDialog`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const DIALOG: Self = Self(0x0000_0002);
    pub const WINDOW_SYSTEM_MENU_HINT: Self = Self(0x0000_2000);
    pub const WINDOW_MINIMIZE_BUTTON_HINT: Self = Self(0x0000_4000);
    pub const WINDOW_MAXIMIZE_BUTTON_HINT: Self = Self(0x0000_8000);
    pub const WINDOW_MIN_MAX_BUTTONS_HINT: Self = Self(0x0000_4000 | 0x0000_8000);
    pub const WINDOW_CLOSE_BUTTON_HINT: Self = Self(0x0800_0000);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Keyboard key variants handled by `QVLCFrame::keyPressEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Key {
    Escape,
    Return,
    Enter,
    Other(u32),
}

/// Keyboard event passed to `QVLCFrame::keyPressEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct KeyEvent {
    pub key: Key,
}

impl KeyEvent {
    pub const fn new(key: Key) -> Self {
        Self { key }
    }
}

/// Display screen description mirroring `QScreen`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub name: String,
    pub device_pixel_ratio: f64,
    pub geometry: Rect,
    pub available_geometry: Rect,
}

impl ScreenInfo {
    pub fn new(
        name: impl Into<String>,
        device_pixel_ratio: f64,
        geometry: Rect,
        available_geometry: Rect,
    ) -> Self {
        Self {
            name: name.into(),
            device_pixel_ratio,
            geometry,
            available_geometry,
        }
    }
}

/// Application display environment mirroring `QGuiApplication` screen queries.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayEnvironment {
    pub screens: Vec<ScreenInfo>,
    pub primary_index: usize,
}

impl DisplayEnvironment {
    pub fn new(screens: Vec<ScreenInfo>, primary_index: usize) -> Self {
        Self {
            screens,
            primary_index,
        }
    }

    pub fn primary_screen(&self) -> Option<&ScreenInfo> {
        self.screens.get(self.primary_index).or_else(|| self.screens.first())
    }
}

/// Native window state mirroring `QWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    pub id: u64,
    pub screen: Option<ScreenInfo>,
    pub position: Point,
    pub geometry: Rect,
    pub window_states: WindowStates,
    pub transient_parent_id: Option<u64>,
}

impl WindowState {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            screen: None,
            position: Point::default(),
            geometry: Rect::default(),
            window_states: WindowStates::NONE,
            transient_parent_id: None,
        }
    }

    pub fn set_screen(&mut self, screen: ScreenInfo) {
        self.screen = Some(screen);
    }

    pub fn set_position(&mut self, pos: Point) {
        self.position = pos;
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
    }

    pub fn resize(&mut self, size: Size) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub fn set_geometry(&mut self, geometry: Rect) {
        self.geometry = geometry;
        self.position = geometry.top_left();
    }

    pub fn size(&self) -> Size {
        self.geometry.size()
    }

    pub fn set_window_states(&mut self, states: WindowStates) {
        self.window_states = states;
    }

    pub fn set_transient_parent(&mut self, parent_id: Option<u64>) {
        self.transient_parent_id = parent_id;
    }
}

const WIDGET_GEOMETRY_MAGIC: u32 = 0x564C_4357; // "VLCW"
const WIDGET_GEOMETRY_VERSION: u8 = 1;

/// Widget state mirroring `QWidget` geometry and visibility operations.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetState {
    pub is_window: bool,
    pub visible: bool,
    pub polished: bool,
    pub win_id_created: bool,
    pub geometry: Rect,
    pub window_flags: WindowFlags,
    pub window_handle: Option<WindowState>,
}

impl WidgetState {
    pub fn new(is_window: bool) -> Self {
        Self {
            is_window,
            visible: false,
            polished: false,
            win_id_created: false,
            geometry: Rect::default(),
            window_flags: WindowFlags::NONE,
            window_handle: if is_window {
                Some(WindowState::new(1))
            } else {
                None
            },
        }
    }

    pub fn move_pos(&mut self, pos: Point) {
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
        if let Some(handle) = &mut self.window_handle {
            handle.set_position(pos);
        }
    }

    pub fn resize(&mut self, size: Size) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
        if let Some(handle) = &mut self.window_handle {
            handle.resize(size);
        }
    }

    pub fn set_geometry(&mut self, rect: Rect) {
        self.geometry = rect;
        if let Some(handle) = &mut self.window_handle {
            handle.set_geometry(rect);
        }
    }

    pub fn size(&self) -> Size {
        self.geometry.size()
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn ensure_polished(&mut self) {
        self.polished = true;
    }

    pub fn create_win_id(&mut self, default_id: u64) {
        self.win_id_created = true;
        if self.window_handle.is_none() {
            self.window_handle = Some(WindowState::new(default_id));
        }
    }

    /// Serializes widget geometry (mirrors `QWidget::saveGeometry`).
    pub fn save_geometry(&self) -> Vec<u8> {
        let mut writer = BigEndianWriter::new();
        writer.write_u32(WIDGET_GEOMETRY_MAGIC);
        writer.write_u8(WIDGET_GEOMETRY_VERSION);
        writer.write_rect(self.geometry);
        writer.into_bytes()
    }

    /// Restores widget geometry (mirrors `QWidget::restoreGeometry`).
    pub fn restore_geometry(&mut self, data: &[u8]) -> bool {
        let mut reader = BigEndianReader::new(data);
        let Some(magic) = reader.read_u32() else {
            return false;
        };
        let Some(version) = reader.read_u8() else {
            return false;
        };
        if magic != WIDGET_GEOMETRY_MAGIC || version != WIDGET_GEOMETRY_VERSION {
            return false;
        }
        let Some(rect) = reader.read_rect() else {
            return false;
        };
        if rect.is_null() {
            return false;
        }
        self.set_geometry(rect);
        true
    }
}

/// Hierarchical key/value settings store mirroring `QSettings` groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsStore {
    group_stack: Vec<String>,
    values: HashMap<String, Vec<u8>>,
}

impl SettingsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_group(&mut self, prefix: impl Into<String>) {
        self.group_stack.push(prefix.into());
    }

    pub fn end_group(&mut self) {
        self.group_stack.pop();
    }

    fn scoped_key(&self, key: &str) -> String {
        if self.group_stack.is_empty() {
            key.to_owned()
        } else {
            format!("{}/{}", self.group_stack.join("/"), key)
        }
    }

    pub fn set_value(&mut self, key: &str, bytes: Vec<u8>) {
        let full_key = self.scoped_key(key);
        self.values.insert(full_key, bytes);
    }

    pub fn value(&self, key: &str) -> Option<&[u8]> {
        let full_key = self.scoped_key(key);
        self.values.get(&full_key).map(Vec::as_slice)
    }
}

/// Compositor interface handle providing the main interface window (`Compositor::interfaceMainWindow`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompositorRef {
    pub main_window_id: Option<u64>,
}

impl CompositorRef {
    pub const fn new(main_window_id: Option<u64>) -> Self {
        Self { main_window_id }
    }

    pub const fn interface_main_window(&self) -> Option<u64> {
        self.main_window_id
    }
}

/// Qt interface context mirroring `qt_intf_t` fields referenced by `qvlcframe.cpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QtIntfContext {
    pub is_dialog_provider: bool,
    pub compositor: Option<CompositorRef>,
    pub settings: SettingsStore,
}

impl QtIntfContext {
    pub fn new(is_dialog_provider: bool, compositor: Option<CompositorRef>) -> Self {
        Self {
            is_dialog_provider,
            compositor,
            settings: SettingsStore::new(),
        }
    }
}

/// Big-endian binary stream writer matching `QDataStream` (`Qt_4_0`).
struct BigEndianWriter {
    buf: Vec<u8>,
}

impl BigEndianWriter {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_string(&mut self, s: &str) -> VlcResult<()> {
        let len = u32::try_from(s.len())
            .map_err(|_| VlcError::InvalidArg("string exceeds u32 length".to_owned()))?;
        self.write_u32(len);
        self.buf.extend_from_slice(s.as_bytes());
        Ok(())
    }

    fn write_point(&mut self, p: Point) {
        self.write_i32(p.x);
        self.write_i32(p.y);
    }

    fn write_rect(&mut self, r: Rect) {
        self.write_i32(r.x);
        self.write_i32(r.y);
        self.write_i32(r.width);
        self.write_i32(r.height);
    }

    fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Big-endian binary stream reader matching `QDataStream` (`Qt_4_0`).
struct BigEndianReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> BigEndianReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn read_exact(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn read_u8(&mut self) -> Option<u8> {
        self.read_exact(1).map(|b| b[0])
    }

    fn read_u32(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.read_exact(4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let bytes: [u8; 4] = self.read_exact(4)?.try_into().ok()?;
        Some(i32::from_be_bytes(bytes))
    }

    fn read_f64(&mut self) -> Option<f64> {
        let bytes: [u8; 8] = self.read_exact(8)?.try_into().ok()?;
        Some(f64::from_be_bytes(bytes))
    }

    fn read_string(&mut self) -> Option<String> {
        let len = self.read_u32()?;
        if len == u32::MAX {
            return None;
        }
        let bytes = self.read_exact(len as usize)?;
        std::str::from_utf8(bytes).ok().map(str::to_owned)
    }

    fn read_point(&mut self) -> Option<Point> {
        let x = self.read_i32()?;
        let y = self.read_i32()?;
        Some(Point::new(x, y))
    }

    fn read_rect(&mut self) -> Option<Rect> {
        let x = self.read_i32()?;
        let y = self.read_i32()?;
        let width = self.read_i32()?;
        let height = self.read_i32()?;
        Some(Rect::new(x, y, width, height))
    }
}

/// Static helper methods ported from `QVLCTools`.
pub struct QvlcTools;

impl QvlcTools {
    /// Mirrors `QVLCTools::saveWidgetPosition(QSettings*, QWidget*)`.
    pub fn save_widget_position(settings: &mut SettingsStore, widget: &WidgetState) {
        settings.set_value(GEOMETRY_SETTINGS_KEY, widget.save_geometry());
    }

    /// Mirrors `QVLCTools::saveWidgetPosition(qt_intf_t*, const QString&, QWidget*)`.
    pub fn save_widget_position_for_intf(
        p_intf: &mut QtIntfContext,
        config_name: &str,
        widget: &WidgetState,
    ) {
        p_intf.settings.begin_group(config_name);
        Self::save_widget_position(&mut p_intf.settings, widget);
        p_intf.settings.end_group();
    }

    /// Mirrors `QVLCTools::saveWindowPosition(QSettings*, QWindow*)`.
    pub fn save_window_position(
        settings: &mut SettingsStore,
        window: &WindowState,
    ) -> VlcResult<()> {
        let screen = window.screen.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("window has no associated screen".to_owned())
        })?;

        let mut serialized = BigEndianWriter::new();
        serialized.write_u32(QVLC_WINDOW_GEOMETRY_MAGIC);
        serialized.write_u8(QVLC_WINDOW_GEOMETRY_VERSION_MAJOR);
        serialized.write_u8(QVLC_WINDOW_GEOMETRY_VERSION_MINOR);
        serialized.write_string(&screen.name)?;
        serialized.write_f64(screen.device_pixel_ratio);
        serialized.write_rect(screen.geometry);
        serialized.write_point(window.position);
        serialized.write_rect(window.geometry);

        let maximized = u8::from(window.window_states.contains(WindowStates::MAXIMIZED))
            * (WindowStates::MAXIMIZED.0 as u8);
        let fullscreen = u8::from(window.window_states.contains(WindowStates::FULLSCREEN))
            * (WindowStates::FULLSCREEN.0 as u8);
        serialized.write_u8(maximized);
        serialized.write_u8(fullscreen);

        settings.set_value(GEOMETRY_SETTINGS_KEY, serialized.into_bytes());
        Ok(())
    }

    /// Mirrors static `restoreWindowPositionImpl(QSettings*, QWindow*)`.
    fn restore_window_position_impl(
        settings: &SettingsStore,
        window: &mut WindowState,
        display: &DisplayEnvironment,
    ) -> bool {
        let Some(raw) = settings.value(GEOMETRY_SETTINGS_KEY) else {
            return false;
        };
        if raw.len() < 4 {
            return false;
        }

        let mut serialized = BigEndianReader::new(raw);
        let Some(magic_number) = serialized.read_u32() else {
            return false;
        };
        let Some(version_major) = serialized.read_u8() else {
            return false;
        };
        let Some(_version_minor) = serialized.read_u8() else {
            return false;
        };

        if magic_number != QVLC_WINDOW_GEOMETRY_MAGIC
            || version_major != QVLC_WINDOW_GEOMETRY_VERSION_MAJOR
        {
            return false;
        }

        let Some(screen_name) = serialized.read_string() else {
            return false;
        };
        let Some(screen_dpr) = serialized.read_f64() else {
            return false;
        };
        let Some(screen_geometry) = serialized.read_rect() else {
            return false;
        };
        let Some(position) = serialized.read_point() else {
            return false;
        };
        let Some(geometry) = serialized.read_rect() else {
            return false;
        };
        let Some(maximized) = serialized.read_u8() else {
            return false;
        };
        let Some(fullscreen) = serialized.read_u8() else {
            return false;
        };

        if screen_name.is_empty() || screen_geometry.is_null() {
            return false;
        }
        if geometry.is_null() {
            return false;
        }

        let mut screen_found = false;
        for screen in &display.screens {
            if screen.name == screen_name {
                if screen.geometry != screen_geometry
                    || (screen.device_pixel_ratio - screen_dpr).abs() > f64::EPSILON
                {
                    // Same screen, but its geometry or DPR changed; do not restore position.
                    break;
                }
                window.set_screen(screen.clone());
                screen_found = true;
                break;
            }
        }
        if !screen_found {
            return false;
        }

        window.set_position(position);
        window.set_geometry(geometry);

        if maximized != 0 || fullscreen != 0 {
            let mut state = window.window_states;
            if maximized != 0 {
                state = state.union(WindowStates::MAXIMIZED);
            }
            if fullscreen != 0 {
                state = state.union(WindowStates::FULLSCREEN);
            }
            window.set_window_states(state);
        } else {
            let cleared = window
                .window_states
                .difference(WindowStates::MAXIMIZED.union(WindowStates::FULLSCREEN));
            window.set_window_states(cleared);
        }

        true
    }

    /// Mirrors `QVLCTools::restoreWindowPosition(QSettings*, QWindow*, QSize, QPoint)`.
    pub fn restore_window_position(
        settings: &SettingsStore,
        window: &mut WindowState,
        display: &DisplayEnvironment,
        def_size: Size,
        def_pos: Point,
    ) {
        if Self::restore_window_position_impl(settings, window, display) {
            return;
        }

        window.resize(def_size);
        if def_pos.is_null() {
            if let Some(primary) = display.primary_screen() {
                window.set_geometry(aligned_rect_center(
                    window.size(),
                    primary.available_geometry,
                ));
            }
        } else {
            window.set_position(def_pos);
        }
    }

    /// Mirrors `QVLCTools::restoreWidgetPosition(QSettings*, QWidget*, QSize, QPoint)`.
    ///
    /// Returns `true` when the default size/position fallback was applied (matching upstream VLC).
    pub fn restore_widget_position(
        settings: &SettingsStore,
        widget: &mut WidgetState,
        display: &DisplayEnvironment,
        def_size: Size,
        def_pos: Point,
    ) -> bool {
        let restored = settings
            .value(GEOMETRY_SETTINGS_KEY)
            .is_some_and(|raw| widget.restore_geometry(raw));
        if !restored {
            widget.move_pos(def_pos);
            widget.resize(def_size);
            if def_pos.x == 0 && def_pos.y == 0 {
                if let Some(primary) = display.primary_screen() {
                    widget.set_geometry(aligned_rect_center(
                        widget.size(),
                        primary.available_geometry,
                    ));
                }
            }
            return true;
        }
        false
    }

    /// Mirrors `QVLCTools::restoreWidgetPosition(qt_intf_t*, const QString&, QWidget*, QSize, QPoint)`.
    pub fn restore_widget_position_for_intf(
        p_intf: &mut QtIntfContext,
        config_name: &str,
        widget: &mut WidgetState,
        display: &DisplayEnvironment,
        def_size: Size,
        def_pos: Point,
    ) -> bool {
        p_intf.settings.begin_group(config_name);
        let default_used =
            Self::restore_widget_position(&p_intf.settings, widget, display, def_size, def_pos);
        p_intf.settings.end_group();
        default_used
    }
}

/// Optional handler trait for `QVLCFrame` subclasses overriding `cancel` or `close`.
pub trait FrameCallbacks {
    fn on_cancel(&mut self, widget: &mut WidgetState) {
        widget.hide();
    }

    fn on_close(&mut self, widget: &mut WidgetState) {
        widget.hide();
    }
}

/// Default frame callbacks that hide the widget on `cancel()` and `close()`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct DefaultFrameCallbacks;

impl FrameCallbacks for DefaultFrameCallbacks {}

/// Port of `QVLCFrame`.
#[derive(Debug, Clone, PartialEq)]
pub struct QvlcFrame {
    pub widget: WidgetState,
    pub was_cancelled: bool,
    pub was_closed: bool,
}

impl QvlcFrame {
    /// Mirrors `QVLCFrame::QVLCFrame(qt_intf_t*)`.
    pub fn new(p_intf: &QtIntfContext, is_window: bool) -> VlcResult<Self> {
        let mut widget = WidgetState::new(is_window);
        if widget.is_window {
            QvlcDialog::set_window_transient_parent(&mut widget, None, Some(p_intf))?;
        }
        Ok(Self {
            widget,
            was_cancelled: false,
            was_closed: false,
        })
    }

    /// Mirrors `QVLCFrame::toggleVisible()`.
    pub fn toggle_visible(&mut self) {
        if self.widget.visible {
            self.widget.hide();
        } else {
            self.widget.show();
        }
    }

    /// Mirrors `QVLCFrame::restoreWidgetPosition`.
    pub fn restore_widget_position(
        &mut self,
        p_intf: &mut QtIntfContext,
        name: &str,
        display: &DisplayEnvironment,
        def_size: Size,
        def_pos: Point,
    ) -> bool {
        QvlcTools::restore_widget_position_for_intf(
            p_intf,
            name,
            &mut self.widget,
            display,
            def_size,
            def_pos,
        )
    }

    /// Mirrors `QVLCFrame::saveWidgetPosition`.
    pub fn save_widget_position(&self, p_intf: &mut QtIntfContext, name: &str) {
        QvlcTools::save_widget_position_for_intf(p_intf, name, &self.widget);
    }

    /// Mirrors `QVLCFrame::cancel()`.
    pub fn cancel(&mut self) {
        self.was_cancelled = true;
        self.widget.hide();
    }

    /// Mirrors `QVLCFrame::close()`.
    pub fn close(&mut self) {
        self.was_closed = true;
        self.widget.hide();
    }

    /// Mirrors `QVLCFrame::keyPressEvent(QKeyEvent*)`.
    pub fn key_press_event(&mut self, key_event: &KeyEvent) {
        match key_event.key {
            Key::Escape => self.cancel(),
            Key::Return | Key::Enter => self.close(),
            Key::Other(_) => {}
        }
    }

    /// Variant of `key_press_event` allowing custom `FrameCallbacks` overrides.
    pub fn key_press_event_with<C: FrameCallbacks>(
        &mut self,
        key_event: &KeyEvent,
        callbacks: &mut C,
    ) {
        match key_event.key {
            Key::Escape => {
                self.was_cancelled = true;
                callbacks.on_cancel(&mut self.widget);
            }
            Key::Return | Key::Enter => {
                self.was_closed = true;
                callbacks.on_close(&mut self.widget);
            }
            Key::Other(_) => {}
        }
    }
}

/// Port of `QVLCDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct QvlcDialog {
    pub widget: WidgetState,
}

impl QvlcDialog {
    /// Default dialog window flags set by `QVLCDialog::QVLCDialog`.
    pub const DEFAULT_FLAGS: WindowFlags = WindowFlags::DIALOG
        .union(WindowFlags::WINDOW_MIN_MAX_BUTTONS_HINT)
        .union(WindowFlags::WINDOW_SYSTEM_MENU_HINT)
        .union(WindowFlags::WINDOW_CLOSE_BUTTON_HINT);

    /// Mirrors `QVLCDialog::setWindowTransientParent(QWidget*, QWindow*, qt_intf_t*)`.
    pub fn set_window_transient_parent(
        widget: &mut WidgetState,
        parent: Option<u64>,
        p_intf: Option<&QtIntfContext>,
    ) -> VlcResult<()> {
        if !widget.is_window {
            return Err(VlcError::InvalidArg(
                "set_window_transient_parent requires a top-level window widget".to_owned(),
            ));
        }

        let resolved_parent = match parent {
            Some(id) => Some(id),
            None => match p_intf {
                Some(intf) if !intf.is_dialog_provider => {
                    let compositor = intf.compositor.as_ref().ok_or_else(|| {
                        VlcError::NoObj
                    })?;
                    compositor.interface_main_window()
                }
                _ => None,
            },
        };

        let Some(parent_id) = resolved_parent else {
            return Ok(());
        };

        widget.ensure_polished();
        widget.create_win_id(1);
        if let Some(handle) = &mut widget.window_handle {
            handle.set_transient_parent(Some(parent_id));
        }
        Ok(())
    }

    /// Mirrors `QVLCDialog::QVLCDialog(QWindow*, qt_intf_t*)`.
    pub fn new(parent: Option<u64>, p_intf: Option<&QtIntfContext>) -> VlcResult<Self> {
        let mut widget = WidgetState::new(true);
        widget.window_flags = Self::DEFAULT_FLAGS;
        Self::set_window_transient_parent(&mut widget, parent, p_intf)?;
        Ok(Self { widget })
    }

    /// Mirrors `QVLCDialog::toggleVisible()`.
    pub fn toggle_visible(&mut self) {
        if self.widget.visible {
            self.widget.hide();
        } else {
            self.widget.show();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_display() -> DisplayEnvironment {
        DisplayEnvironment::new(
            vec![
                ScreenInfo::new(
                    "DP-1",
                    2.0,
                    Rect::new(0, 0, 3840, 2160),
                    Rect::new(0, 32, 3840, 2128),
                ),
                ScreenInfo::new(
                    "HDMI-1",
                    1.0,
                    Rect::new(3840, 0, 1920, 1080),
                    Rect::new(3840, 0, 1920, 1040),
                ),
            ],
            0,
        )
    }

    #[test]
    fn save_and_restore_window_position_roundtrip() {
        let display = test_display();
        let mut settings = SettingsStore::new();

        let mut src = WindowState::new(10);
        src.set_screen(display.screens[1].clone());
        src.set_geometry(Rect::new(4000, 100, 800, 600));
        src.set_window_states(WindowStates::MAXIMIZED);

        QvlcTools::save_window_position(&mut settings, &src).expect("save window position");

        let mut dst = WindowState::new(11);
        QvlcTools::restore_window_position(
            &settings,
            &mut dst,
            &display,
            Size::new(640, 480),
            Point::new(0, 0),
        );

        assert_eq!(dst.geometry, Rect::new(4000, 100, 800, 600));
        assert_eq!(dst.position, Point::new(4000, 100));
        assert!(dst.window_states.contains(WindowStates::MAXIMIZED));
        assert!(!dst.window_states.contains(WindowStates::FULLSCREEN));
        assert_eq!(dst.screen.as_ref().map(|s| s.name.as_str()), Some("HDMI-1"));
    }

    #[test]
    fn restore_window_position_falls_back_when_screen_dpr_changes() {
        let display = test_display();
        let mut settings = SettingsStore::new();

        let mut src = WindowState::new(1);
        src.set_screen(display.screens[0].clone());
        src.set_geometry(Rect::new(100, 120, 900, 500));
        QvlcTools::save_window_position(&mut settings, &src).expect("save");

        let mut modified_display = display;
        modified_display.screens[0].device_pixel_ratio = 1.5;

        let mut dst = WindowState::new(2);
        QvlcTools::restore_window_position(
            &settings,
            &mut dst,
            &modified_display,
            Size::new(800, 400),
            Point::new(0, 0),
        );

        // Centered in primary available_geometry (0, 32, 3840, 2128):
        // x = 0 + (3840 - 800) / 2 = 1520, y = 32 + (2128 - 400) / 2 = 896
        assert_eq!(dst.geometry, Rect::new(1520, 896, 800, 400));
    }

    #[test]
    fn widget_position_save_restore_with_group_and_fallback() {
        let display = test_display();
        let mut intf = QtIntfContext::new(false, Some(CompositorRef::new(Some(99))));

        let mut widget = WidgetState::new(false);
        let default_used = QvlcTools::restore_widget_position_for_intf(
            &mut intf,
            "PlaylistDialog",
            &mut widget,
            &display,
            Size::new(500, 300),
            Point::new(0, 0),
        );
        assert!(default_used);
        assert_eq!(widget.geometry, Rect::new(1670, 946, 500, 300));

        widget.set_geometry(Rect::new(50, 80, 720, 480));
        QvlcTools::save_widget_position_for_intf(&mut intf, "PlaylistDialog", &widget);

        let mut restored_widget = WidgetState::new(false);
        let default_used_again = QvlcTools::restore_widget_position_for_intf(
            &mut intf,
            "PlaylistDialog",
            &mut restored_widget,
            &display,
            Size::new(500, 300),
            Point::new(0, 0),
        );
        assert!(!default_used_again);
        assert_eq!(restored_widget.geometry, Rect::new(50, 80, 720, 480));
    }

    #[test]
    fn frame_keypress_and_dialog_transient_parent() {
        let intf = QtIntfContext::new(false, Some(CompositorRef::new(Some(42))));
        let mut frame = QvlcFrame::new(&intf, true).expect("create frame");
        assert_eq!(
            frame
                .widget
                .window_handle
                .as_ref()
                .and_then(|h| h.transient_parent_id),
            Some(42)
        );

        frame.toggle_visible();
        assert!(frame.widget.visible);

        frame.key_press_event(&KeyEvent::new(Key::Escape));
        assert!(!frame.widget.visible);
        assert!(frame.was_cancelled);

        frame.toggle_visible();
        frame.key_press_event(&KeyEvent::new(Key::Return));
        assert!(!frame.widget.visible);
        assert!(frame.was_closed);

        let dialog = QvlcDialog::new(None, Some(&intf)).expect("create dialog");
        assert!(dialog.widget.window_flags.contains(QvlcDialog::DEFAULT_FLAGS));
        assert!(dialog.widget.polished);
        assert!(dialog.widget.win_id_created);
        assert_eq!(
            dialog
                .widget
                .window_handle
                .as_ref()
                .and_then(|h| h.transient_parent_id),
            Some(42)
        );

        let mut non_window = WidgetState::new(false);
        let err = QvlcDialog::set_window_transient_parent(&mut non_window, Some(1), Some(&intf));
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
