//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_accessibility.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_accessibility.cpp`
//! - Copyright (C) 2023 the VideoLAN team
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides Qt accessibility tree adapters for VLC's compositor render and
//! offscreen windows (`QAccessibleRenderWindow`, `QAccessibleOffscreenWindow`),
//! recursive unignored-child flattening for Qt Quick item trees, and the
//! `composition_accessible_factory` entry point.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, Weak};

use crate::prelude::*;

/// Qt class name for the X11 compositor render window.
pub const CLASS_COMPOSITOR_X11_RENDER_WINDOW: &str = "vlc::CompositorX11RenderWindow";
/// Qt class name for the generic compositor offscreen window.
pub const CLASS_COMPOSITOR_OFFSCREEN_WINDOW: &str = "vlc::CompositorOffscreenWindow";
/// Qt class name for the DirectComposition offscreen window.
pub const CLASS_DCOMP_OFFSCREEN_WINDOW: &str = "vlc::DCompOffscreenWindow";

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Axis-aligned integer rectangle matching `QRect(x, y, width, height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccessibleRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl AccessibleRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `(px, py)` lies inside this rectangle (matching `QRect::contains`).
    pub const fn contains(self, px: i32, py: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let right = self.x.saturating_add(self.width);
        let bottom = self.y.saturating_add(self.height);
        px >= self.x && px < right && py >= self.y && py < bottom
    }
}

/// Accessibility text categories matching `QAccessible::Text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccessibleText {
    Name,
    Description,
    Value,
    Help,
    Accelerator,
    UserText,
}

/// Accessibility roles matching `QAccessible::Role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AccessibleRole {
    #[default]
    NoRole,
    Application,
    Window,
    Client,
    Pane,
    Grouping,
    Button,
    StaticText,
    EditableText,
    Slider,
}

/// Accessibility state flags matching `QAccessible::State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccessibleState {
    pub active: bool,
    pub invisible: bool,
    pub disabled: bool,
    pub focused: bool,
    pub focusable: bool,
}

/// Abstract accessibility interface mirroring `QAccessibleInterface`.
pub trait AccessibleInterface: Send + Sync {
    /// Returns `true` if the underlying object and resources are still alive.
    fn is_valid(&self) -> bool;

    /// Unique identifier of the underlying object (analogous to `QAccessibleInterface::object()`).
    fn object_id(&self) -> u64;

    /// Parent accessible node in the accessibility hierarchy.
    fn parent(&self) -> Option<Arc<dyn AccessibleInterface>>;

    /// Child accessible node at `index`.
    fn child(&self, index: usize) -> Option<Arc<dyn AccessibleInterface>>;

    /// Number of direct accessible children.
    fn child_count(&self) -> usize;

    /// Returns the index of `iface` among this node's children, or `None` (Qt `-1`).
    fn index_of_child(&self, iface: Option<&dyn AccessibleInterface>) -> Option<usize>;

    /// Returns the deepest visible child accessible node containing `(x, y)`.
    fn child_at(&self, x: i32, y: i32) -> Option<Arc<dyn AccessibleInterface>>;

    /// Returns the currently focused descendant accessible node, if any.
    fn focus_child(&self) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    /// Returns the accessible text for the requested category.
    fn text(&self, text_type: AccessibleText) -> String;

    /// Returns the bounding rectangle in global/screen coordinates.
    fn rect(&self) -> AccessibleRect;

    /// Returns the semantic accessibility role.
    fn role(&self) -> AccessibleRole;

    /// Returns the current accessibility state flags.
    fn state(&self) -> AccessibleState;

    /// Returns the associated `Window`, if any.
    fn window(&self) -> Option<Arc<Window>> {
        None
    }
}

/// Pure-Rust representation of `QGuiApplication` focus & top-level accessibility host.
#[derive(Debug)]
pub struct GuiApplication {
    id: u64,
    app_name: String,
    focus_window_id: RwLock<Option<u64>>,
}

impl GuiApplication {
    pub fn new(app_name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            app_name: app_name.into(),
            focus_window_id: RwLock::new(None),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn app_name(&self) -> &str {
        &self.app_name
    }

    pub fn set_focus_window(&self, window: Option<&Window>) {
        let mut guard = self.focus_window_id.write().unwrap_or_else(|e| e.into_inner());
        *guard = window.map(Window::id);
    }

    pub fn focus_window_id(&self) -> Option<u64> {
        *self.focus_window_id.read().unwrap_or_else(|e| e.into_inner())
    }

    /// Mirrors `QAccessible::queryAccessibleInterface(qApp)`.
    pub fn accessible_interface(self: &Arc<Self>) -> Arc<dyn AccessibleInterface> {
        Arc::new(GuiApplicationAccessible {
            app: Arc::downgrade(self),
            id: self.id,
        })
    }
}

struct GuiApplicationAccessible {
    app: Weak<GuiApplication>,
    id: u64,
}

impl AccessibleInterface for GuiApplicationAccessible {
    fn is_valid(&self) -> bool {
        self.app.upgrade().is_some()
    }

    fn object_id(&self) -> u64 {
        self.id
    }

    fn parent(&self) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn child(&self, _index: usize) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn child_count(&self) -> usize {
        0
    }

    fn index_of_child(&self, _iface: Option<&dyn AccessibleInterface>) -> Option<usize> {
        None
    }

    fn child_at(&self, _x: i32, _y: i32) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn text(&self, _text_type: AccessibleText) -> String {
        self.app
            .upgrade()
            .map(|a| a.app_name().to_string())
            .unwrap_or_default()
    }

    fn rect(&self) -> AccessibleRect {
        AccessibleRect::default()
    }

    fn role(&self) -> AccessibleRole {
        AccessibleRole::Application
    }

    fn state(&self) -> AccessibleState {
        AccessibleState::default()
    }
}

#[derive(Debug, Clone)]
struct WindowInner {
    title: String,
    rect: AccessibleRect,
    visible: bool,
}

/// Pure-Rust representation of `QWindow`.
#[derive(Debug)]
pub struct Window {
    id: u64,
    app: Option<Weak<GuiApplication>>,
    inner: RwLock<WindowInner>,
}

impl Window {
    pub fn new(title: impl Into<String>, rect: AccessibleRect, visible: bool) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            app: None,
            inner: RwLock::new(WindowInner {
                title: title.into(),
                rect,
                visible,
            }),
        })
    }

    pub fn with_app(
        title: impl Into<String>,
        rect: AccessibleRect,
        visible: bool,
        app: &Arc<GuiApplication>,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            app: Some(Arc::downgrade(app)),
            inner: RwLock::new(WindowInner {
                title: title.into(),
                rect,
                visible,
            }),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn title(&self) -> String {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .title
            .clone()
    }

    pub fn set_title(&self, title: impl Into<String>) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .title = title.into();
    }

    pub fn rect(&self) -> AccessibleRect {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .rect
    }

    pub fn x(&self) -> i32 {
        self.rect().x
    }

    pub fn y(&self) -> i32 {
        self.rect().y
    }

    pub fn width(&self) -> i32 {
        self.rect().width
    }

    pub fn height(&self) -> i32 {
        self.rect().height
    }

    pub fn set_rect(&self, rect: AccessibleRect) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .rect = rect;
    }

    pub fn is_visible(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .visible
    }

    pub fn set_visible(&self, visible: bool) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .visible = visible;
    }

    pub fn is_focused(&self) -> bool {
        self.app
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|app| app.focus_window_id() == Some(self.id))
    }

    pub fn app_accessible(&self) -> Option<Arc<dyn AccessibleInterface>> {
        self.app
            .as_ref()
            .and_then(Weak::upgrade)
            .map(|app| app.accessible_interface())
    }
}

#[derive(Debug, Clone)]
struct QuickItemInner {
    name: String,
    rect: AccessibleRect,
    role: AccessibleRole,
    is_accessible: bool,
    visible: bool,
    active: bool,
    children: Vec<Arc<QuickItem>>,
}

/// Pure-Rust representation of `QQuickItem` with `QQuickItemPrivate::isAccessible`.
#[derive(Debug)]
pub struct QuickItem {
    id: u64,
    inner: RwLock<QuickItemInner>,
}

impl QuickItem {
    pub fn new(
        name: impl Into<String>,
        rect: AccessibleRect,
        role: AccessibleRole,
        is_accessible: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            inner: RwLock::new(QuickItemInner {
                name: name.into(),
                rect,
                role,
                is_accessible,
                visible: true,
                active: false,
                children: Vec::new(),
            }),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_accessible(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_accessible
    }

    pub fn set_accessible(&self, accessible: bool) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .is_accessible = accessible;
    }

    pub fn is_visible(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .visible
    }

    pub fn set_visible(&self, visible: bool) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .visible = visible;
    }

    pub fn set_active(&self, active: bool) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .active = active;
    }

    pub fn add_child(&self, child: Arc<QuickItem>) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .children
            .push(child);
    }

    pub fn child_items(&self) -> Vec<Arc<QuickItem>> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .children
            .clone()
    }

    fn snapshot(&self) -> QuickItemInner {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

/// Pure-Rust representation of `QQuickWindow`.
#[derive(Debug)]
pub struct QuickWindow {
    window: Arc<Window>,
    content_item: RwLock<Option<Arc<QuickItem>>>,
}

impl QuickWindow {
    pub fn new(window: Arc<Window>, content_item: Option<Arc<QuickItem>>) -> Arc<Self> {
        Arc::new(Self {
            window,
            content_item: RwLock::new(content_item),
        })
    }

    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    pub fn content_item(&self) -> Option<Arc<QuickItem>> {
        self.content_item
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_content_item(&self, item: Option<Arc<QuickItem>>) {
        *self
            .content_item
            .write()
            .unwrap_or_else(|e| e.into_inner()) = item;
    }
}

/// Interface implemented by compositor render windows exposing an offscreen `QQuickWindow`
/// (from `compositor_accessibility.hpp`).
pub trait AccessibleRenderWindow: Send + Sync {
    fn get_offscreen_window(&self) -> Option<Arc<QuickWindow>>;
}

/// Pure-Rust representation of `vlc::CompositorX11RenderWindow`.
#[derive(Debug)]
pub struct CompositorX11RenderWindow {
    window: Arc<Window>,
    offscreen_window: RwLock<Weak<QuickWindow>>,
}

impl CompositorX11RenderWindow {
    pub fn new(window: Arc<Window>, offscreen_window: Option<&Arc<QuickWindow>>) -> Arc<Self> {
        let weak = offscreen_window.map(Arc::downgrade).unwrap_or_default();
        Arc::new(Self {
            window,
            offscreen_window: RwLock::new(weak),
        })
    }

    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    pub fn set_offscreen_window(&self, offscreen_window: Option<&Arc<QuickWindow>>) {
        let weak = offscreen_window.map(Arc::downgrade).unwrap_or_default();
        *self
            .offscreen_window
            .write()
            .unwrap_or_else(|e| e.into_inner()) = weak;
    }
}

impl AccessibleRenderWindow for CompositorX11RenderWindow {
    fn get_offscreen_window(&self) -> Option<Arc<QuickWindow>> {
        self.offscreen_window
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .upgrade()
    }
}

/// Recursively collects accessible child items, flattening through unaccessible containers
/// (mirrors `unignoredChildren` in `compositor_accessibility.cpp`).
pub fn unignored_children(item: &QuickItem, items: &mut Vec<Arc<QuickItem>>) {
    let mut visited = HashSet::new();
    visited.insert(item.id());
    unignored_children_inner(item, items, &mut visited);
}

fn unignored_children_inner(
    item: &QuickItem,
    items: &mut Vec<Arc<QuickItem>>,
    visited: &mut HashSet<u64>,
) {
    for child in item.child_items() {
        if !visited.insert(child.id()) {
            continue;
        }
        if child.is_accessible() {
            items.push(child);
        } else {
            unignored_children_inner(&child, items, visited);
        }
    }
}

/// Returns all unignored accessible descendants of `item`
/// (mirrors `accessibleUnignoredChildren` in `compositor_accessibility.cpp`).
pub fn accessible_unignored_children(item: &QuickItem) -> Vec<Arc<QuickItem>> {
    let mut items = Vec::new();
    unignored_children(item, &mut items);
    items
}

/// Accessibility adapter for an individual `QuickItem`, mirroring `QAccessible::queryAccessibleInterface`
/// for Qt Quick items.
pub struct QuickItemAccessible {
    item: Weak<QuickItem>,
    id: u64,
}

impl QuickItemAccessible {
    pub fn for_item(item: &Arc<QuickItem>) -> Arc<dyn AccessibleInterface> {
        Arc::new(Self {
            item: Arc::downgrade(item),
            id: item.id(),
        })
    }

    fn child_items(&self) -> Vec<Arc<QuickItem>> {
        match self.item.upgrade() {
            Some(item) => accessible_unignored_children(&item),
            None => Vec::new(),
        }
    }
}

impl AccessibleInterface for QuickItemAccessible {
    fn is_valid(&self) -> bool {
        self.item.upgrade().is_some()
    }

    fn object_id(&self) -> u64 {
        self.id
    }

    fn parent(&self) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn child(&self, index: usize) -> Option<Arc<dyn AccessibleInterface>> {
        let kids = self.child_items();
        kids.get(index).map(QuickItemAccessible::for_item)
    }

    fn child_count(&self) -> usize {
        self.child_items().len()
    }

    fn index_of_child(&self, iface: Option<&dyn AccessibleInterface>) -> Option<usize> {
        let target_id = iface?.object_id();
        let kids = self.child_items();
        kids.iter().rposition(|kid| kid.id() == target_id)
    }

    fn child_at(&self, x: i32, y: i32) -> Option<Arc<dyn AccessibleInterface>> {
        find_accessible_child_at(self, x, y)
    }

    fn text(&self, _text_type: AccessibleText) -> String {
        self.item
            .upgrade()
            .map(|item| item.snapshot().name)
            .unwrap_or_default()
    }

    fn rect(&self) -> AccessibleRect {
        self.item
            .upgrade()
            .map(|item| item.snapshot().rect)
            .unwrap_or_default()
    }

    fn role(&self) -> AccessibleRole {
        self.item
            .upgrade()
            .map(|item| item.snapshot().role)
            .unwrap_or(AccessibleRole::NoRole)
    }

    fn state(&self) -> AccessibleState {
        let Some(item) = self.item.upgrade() else {
            return AccessibleState {
                invisible: true,
                ..AccessibleState::default()
            };
        };
        let snap = item.snapshot();
        AccessibleState {
            active: snap.active,
            invisible: !snap.visible,
            ..AccessibleState::default()
        }
    }
}

fn find_accessible_child_at(
    parent: &dyn AccessibleInterface,
    x: i32,
    y: i32,
) -> Option<Arc<dyn AccessibleInterface>> {
    for i in (0..parent.child_count()).rev() {
        if let Some(child_iface) = parent.child(i) {
            if !child_iface.state().invisible {
                if let Some(nested) = child_iface.child_at(x, y) {
                    return Some(nested);
                }
                if child_iface.rect().contains(x, y) {
                    return Some(child_iface);
                }
            }
        }
    }
    None
}

fn window_accessibility_state(window: Option<&Window>) -> AccessibleState {
    let mut st = AccessibleState::default();
    match window {
        Some(win) => {
            if win.is_focused() {
                st.active = true;
            }
            if !win.is_visible() {
                st.invisible = true;
            }
        }
        None => {
            st.invisible = true;
        }
    }
    st
}

/// Accessibility interface for compositor render windows backed by an offscreen `QQuickWindow`.
///
/// Mirrors `vlc::QAccessibleRenderWindow` in `compositor_accessibility.cpp`.
pub struct QAccessibleRenderWindow {
    host_window: Weak<Window>,
    offscreen_window: Weak<QuickWindow>,
    host_id: u64,
}

impl QAccessibleRenderWindow {
    pub fn new(window: &Arc<Window>, render_window: &dyn AccessibleRenderWindow) -> Self {
        let offscreen_window = render_window
            .get_offscreen_window()
            .map(|qw| Arc::downgrade(&qw))
            .unwrap_or_default();
        Self {
            host_window: Arc::downgrade(window),
            offscreen_window,
            host_id: window.id(),
        }
    }

    /// Returns the direct unignored accessible `QuickItem` roots of the offscreen window.
    pub fn root_items(&self) -> Vec<Arc<QuickItem>> {
        let Some(offscreen) = self.offscreen_window.upgrade() else {
            return Vec::new();
        };
        match offscreen.content_item() {
            Some(ci) => accessible_unignored_children(&ci),
            None => Vec::new(),
        }
    }
}

impl AccessibleInterface for QAccessibleRenderWindow {
    fn is_valid(&self) -> bool {
        if self.offscreen_window.upgrade().is_none() {
            return false;
        }
        self.host_window.upgrade().is_some()
    }

    fn object_id(&self) -> u64 {
        self.host_id
    }

    fn parent(&self) -> Option<Arc<dyn AccessibleInterface>> {
        // Assume top-level window parented by QGuiApplication.
        self.host_window
            .upgrade()
            .and_then(|win| win.app_accessible())
    }

    fn child(&self, index: usize) -> Option<Arc<dyn AccessibleInterface>> {
        let kids = self.root_items();
        kids.get(index).map(QuickItemAccessible::for_item)
    }

    fn child_count(&self) -> usize {
        self.root_items().len()
    }

    fn index_of_child(&self, iface: Option<&dyn AccessibleInterface>) -> Option<usize> {
        let target_id = iface?.object_id();
        let roots = self.root_items();
        roots.iter().rposition(|item| item.id() == target_id)
    }

    fn child_at(&self, x: i32, y: i32) -> Option<Arc<dyn AccessibleInterface>> {
        find_accessible_child_at(self, x, y)
    }

    fn text(&self, _text_type: AccessibleText) -> String {
        self.host_window
            .upgrade()
            .map(|win| win.title())
            .unwrap_or_default()
    }

    fn rect(&self) -> AccessibleRect {
        self.host_window
            .upgrade()
            .map(|win| win.rect())
            .unwrap_or_default()
    }

    fn role(&self) -> AccessibleRole {
        AccessibleRole::Window
    }

    fn state(&self) -> AccessibleState {
        let win = self.host_window.upgrade();
        window_accessibility_state(win.as_deref())
    }

    fn window(&self) -> Option<Arc<Window>> {
        self.host_window.upgrade()
    }
}

/// Accessibility interface for offscreen compositor windows (`CompositorOffscreenWindow` /
/// `DCompOffscreenWindow`), marking them as childless/unintrospectable leaves so the QML
/// scene is exposed solely through `QAccessibleRenderWindow`.
///
/// Mirrors `vlc::QAccessibleOffscreenWindow` in `compositor_accessibility.cpp`.
pub struct QAccessibleOffscreenWindow {
    host_window: Weak<Window>,
    host_id: u64,
}

impl QAccessibleOffscreenWindow {
    pub fn new(window: &Arc<QuickWindow>) -> Self {
        Self {
            host_window: Arc::downgrade(window.window()),
            host_id: window.window().id(),
        }
    }
}

impl AccessibleInterface for QAccessibleOffscreenWindow {
    fn is_valid(&self) -> bool {
        self.host_window.upgrade().is_some()
    }

    fn object_id(&self) -> u64 {
        self.host_id
    }

    fn parent(&self) -> Option<Arc<dyn AccessibleInterface>> {
        // Assume top-level window parented by QGuiApplication.
        self.host_window
            .upgrade()
            .and_then(|win| win.app_accessible())
    }

    fn child(&self, _index: usize) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn child_count(&self) -> usize {
        0
    }

    fn index_of_child(&self, _iface: Option<&dyn AccessibleInterface>) -> Option<usize> {
        None
    }

    fn child_at(&self, _x: i32, _y: i32) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn focus_child(&self) -> Option<Arc<dyn AccessibleInterface>> {
        None
    }

    fn text(&self, _text_type: AccessibleText) -> String {
        self.host_window
            .upgrade()
            .map(|win| win.title())
            .unwrap_or_default()
    }

    fn rect(&self) -> AccessibleRect {
        self.host_window
            .upgrade()
            .map(|win| win.rect())
            .unwrap_or_default()
    }

    fn role(&self) -> AccessibleRole {
        AccessibleRole::Window
    }

    fn state(&self) -> AccessibleState {
        let win = self.host_window.upgrade();
        window_accessibility_state(win.as_deref())
    }

    fn window(&self) -> Option<Arc<Window>> {
        self.host_window.upgrade()
    }
}

/// Object wrapper passed to `composition_accessible_factory` (analogous to `QObject*`).
#[derive(Debug, Clone)]
pub enum CompositorAccessibleObject {
    X11RenderWindow(Arc<CompositorX11RenderWindow>),
    OffscreenWindow(Arc<QuickWindow>),
    Other,
}

/// Accessibility factory matching `vlc::compositionAccessibleFactory`.
pub fn composition_accessible_factory(
    classname: &str,
    object: &CompositorAccessibleObject,
) -> Option<Arc<dyn AccessibleInterface>> {
    match (classname, object) {
        (
            CLASS_COMPOSITOR_X11_RENDER_WINDOW,
            CompositorAccessibleObject::X11RenderWindow(render_window),
        ) => Some(Arc::new(QAccessibleRenderWindow::new(
            render_window.window(),
            render_window.as_ref(),
        ))),
        (
            CLASS_COMPOSITOR_OFFSCREEN_WINDOW | CLASS_DCOMP_OFFSCREEN_WINDOW,
            CompositorAccessibleObject::OffscreenWindow(offscreen_window),
        ) => Some(Arc::new(QAccessibleOffscreenWindow::new(offscreen_window))),
        _ => None,
    }
}

/// Checked variant of `composition_accessible_factory` returning `VlcResult`.
pub fn try_composition_accessible_factory(
    classname: &str,
    object: &CompositorAccessibleObject,
) -> VlcResult<Arc<dyn AccessibleInterface>> {
    match classname {
        CLASS_COMPOSITOR_X11_RENDER_WINDOW => match object {
            CompositorAccessibleObject::X11RenderWindow(render_window) => {
                Ok(Arc::new(QAccessibleRenderWindow::new(
                    render_window.window(),
                    render_window.as_ref(),
                )))
            }
            _ => Err(VlcError::InvalidArg(format!(
                "object does not match {CLASS_COMPOSITOR_X11_RENDER_WINDOW}"
            ))),
        },
        CLASS_COMPOSITOR_OFFSCREEN_WINDOW | CLASS_DCOMP_OFFSCREEN_WINDOW => match object {
            CompositorAccessibleObject::OffscreenWindow(offscreen_window) => {
                Ok(Arc::new(QAccessibleOffscreenWindow::new(offscreen_window)))
            }
            _ => Err(VlcError::InvalidArg(format!(
                "object does not match {classname}"
            ))),
        },
        _ => Err(VlcError::Unsupported(format!(
            "unknown compositor accessible class: {classname}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accessible_unignored_children_flattens_containers() {
        let root = QuickItem::new(
            "root",
            AccessibleRect::new(0, 0, 800, 600),
            AccessibleRole::Client,
            false,
        );
        let ignored_container = QuickItem::new(
            "container",
            AccessibleRect::new(0, 0, 400, 100),
            AccessibleRole::Grouping,
            false,
        );
        let btn_play = QuickItem::new(
            "Play",
            AccessibleRect::new(10, 10, 40, 30),
            AccessibleRole::Button,
            true,
        );
        let btn_pause = QuickItem::new(
            "Pause",
            AccessibleRect::new(60, 10, 40, 30),
            AccessibleRole::Button,
            true,
        );
        let nested_in_pause = QuickItem::new(
            "PauseIcon",
            AccessibleRect::new(65, 15, 20, 20),
            AccessibleRole::StaticText,
            true,
        );
        btn_pause.add_child(nested_in_pause);
        ignored_container.add_child(Arc::clone(&btn_play));
        ignored_container.add_child(Arc::clone(&btn_pause));

        let direct_slider = QuickItem::new(
            "Seek",
            AccessibleRect::new(10, 50, 300, 20),
            AccessibleRole::Slider,
            true,
        );

        root.add_child(ignored_container);
        root.add_child(Arc::clone(&direct_slider));

        let flattened = accessible_unignored_children(&root);
        let ids: Vec<u64> = flattened.iter().map(|it| it.id()).collect();
        assert_eq!(ids, vec![btn_play.id(), btn_pause.id(), direct_slider.id()]);
    }

    #[test]
    fn test_render_window_lifecycle_and_weak_offscreen_invalidation() {
        let app = GuiApplication::new("VLC");
        let host_win = Window::with_app(
            "VLC Media Player",
            AccessibleRect::new(100, 200, 1280, 720),
            true,
            &app,
        );
        let offscreen_win_base = Window::with_app(
            "Offscreen",
            AccessibleRect::new(0, 0, 1280, 720),
            false,
            &app,
        );

        let content = QuickItem::new(
            "content",
            AccessibleRect::new(0, 0, 1280, 720),
            AccessibleRole::Client,
            false,
        );
        let play_btn = QuickItem::new(
            "Play",
            AccessibleRect::new(20, 680, 48, 32),
            AccessibleRole::Button,
            true,
        );
        content.add_child(Arc::clone(&play_btn));

        let offscreen = QuickWindow::new(offscreen_win_base, Some(content));
        let x11_rw = CompositorX11RenderWindow::new(Arc::clone(&host_win), Some(&offscreen));

        let iface = composition_accessible_factory(
            CLASS_COMPOSITOR_X11_RENDER_WINDOW,
            &CompositorAccessibleObject::X11RenderWindow(x11_rw),
        )
        .expect("factory should build X11 render window accessible");

        assert!(iface.is_valid());
        assert_eq!(iface.role(), AccessibleRole::Window);
        assert_eq!(iface.text(AccessibleText::Name), "VLC Media Player");
        assert_eq!(iface.rect(), AccessibleRect::new(100, 200, 1280, 720));
        assert_eq!(iface.parent().expect("parent app").role(), AccessibleRole::Application);
        assert_eq!(iface.child_count(), 1);

        let child0 = iface.child(0).expect("child 0 should exist");
        assert_eq!(child0.object_id(), play_btn.id());
        assert_eq!(iface.index_of_child(Some(child0.as_ref())), Some(0));
        assert_eq!(iface.index_of_child(None), None);

        // Dropping the offscreen QQuickWindow invalidates QPointer<QQuickWindow>.
        drop(offscreen);
        assert!(!iface.is_valid());
        assert_eq!(iface.child_count(), 0);
        assert!(iface.child(0).is_none());
        assert_eq!(iface.index_of_child(Some(child0.as_ref())), None);
    }

    #[test]
    fn test_render_window_child_at_z_order_and_visibility() {
        let host_win = Window::new("Player", AccessibleRect::new(0, 0, 500, 500), true);
        let off_win = Window::new("Off", AccessibleRect::new(0, 0, 500, 500), false);
        let content = QuickItem::new(
            "content",
            AccessibleRect::new(0, 0, 500, 500),
            AccessibleRole::Client,
            false,
        );

        let bottom = QuickItem::new(
            "Bottom",
            AccessibleRect::new(10, 10, 100, 100),
            AccessibleRole::Pane,
            true,
        );
        let top = QuickItem::new(
            "Top",
            AccessibleRect::new(50, 50, 100, 100),
            AccessibleRole::Pane,
            true,
        );
        let top_nested = QuickItem::new(
            "TopNested",
            AccessibleRect::new(70, 70, 30, 30),
            AccessibleRole::Button,
            true,
        );
        top.add_child(Arc::clone(&top_nested));

        let hidden_overlay = QuickItem::new(
            "Hidden",
            AccessibleRect::new(0, 0, 500, 500),
            AccessibleRole::Pane,
            true,
        );
        hidden_overlay.set_visible(false);

        content.add_child(Arc::clone(&bottom));
        content.add_child(Arc::clone(&top));
        content.add_child(hidden_overlay);

        let offscreen = QuickWindow::new(off_win, Some(content));
        let rw = CompositorX11RenderWindow::new(host_win, Some(&offscreen));
        let iface = composition_accessible_factory(
            CLASS_COMPOSITOR_X11_RENDER_WINDOW,
            &CompositorAccessibleObject::X11RenderWindow(rw),
        )
        .unwrap();

        // Hidden overlay is skipped; (80, 80) descends into top_nested.
        assert_eq!(iface.child_at(80, 80).unwrap().object_id(), top_nested.id());
        // Overlap at (55, 55) picks `top` over `bottom` (reverse iteration).
        assert_eq!(iface.child_at(55, 55).unwrap().object_id(), top.id());
        // Non-overlapping region at (20, 20) hits `bottom`.
        assert_eq!(iface.child_at(20, 20).unwrap().object_id(), bottom.id());
        // Outside all items returns None.
        assert!(iface.child_at(450, 450).is_none());
    }

    #[test]
    fn test_offscreen_window_factory_and_state() {
        let app = GuiApplication::new("VLC");
        let win = Window::with_app(
            "DCompOffscreen",
            AccessibleRect::new(0, 0, 640, 480),
            false,
            &app,
        );
        let content = QuickItem::new(
            "content",
            AccessibleRect::new(0, 0, 640, 480),
            AccessibleRole::Client,
            true,
        );
        let qw = QuickWindow::new(Arc::clone(&win), Some(content));

        for cls in [
            CLASS_COMPOSITOR_OFFSCREEN_WINDOW,
            CLASS_DCOMP_OFFSCREEN_WINDOW,
        ] {
            let iface = composition_accessible_factory(
                cls,
                &CompositorAccessibleObject::OffscreenWindow(Arc::clone(&qw)),
            )
            .expect("offscreen classname must produce accessible interface");

            assert!(iface.is_valid());
            assert_eq!(iface.role(), AccessibleRole::Window);
            assert_eq!(iface.text(AccessibleText::Name), "DCompOffscreen");
            assert_eq!(iface.child_count(), 0);
            assert!(iface.child(0).is_none());
            assert_eq!(iface.index_of_child(None), None);
            assert!(iface.child_at(10, 10).is_none());
            assert!(iface.focus_child().is_none());

            let st = iface.state();
            assert!(!st.active);
            assert!(st.invisible);
        }

        app.set_focus_window(Some(&win));
        win.set_visible(true);
        let iface = composition_accessible_factory(
            CLASS_DCOMP_OFFSCREEN_WINDOW,
            &CompositorAccessibleObject::OffscreenWindow(qw),
        )
        .unwrap();
        let st = iface.state();
        assert!(st.active);
        assert!(!st.invisible);

        assert!(
            composition_accessible_factory("vlc::UnknownClass", &CompositorAccessibleObject::Other)
                .is_none()
        );
        assert!(
            try_composition_accessible_factory(
                CLASS_COMPOSITOR_X11_RENDER_WINDOW,
                &CompositorAccessibleObject::Other
            )
            .is_err()
        );
    }
}
