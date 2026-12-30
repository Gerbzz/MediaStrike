//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_accessibility.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_accessibility.hpp`
//! - Copyright (C) 2023 the VideoLAN team
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) / LGPL-2.1-or-later
//!
//! Declares the `AccessibleRenderWindow` interface for compositor render windows
//! backed by an offscreen Qt Quick window, together with the
//! `composition_accessible_factory` entry point (`compositionAccessibleFactory`)
//! and supporting Qt accessibility descriptor types.

use crate::prelude::*;

/// Upstream header guard identifier (`#define COMPOSITOR_ACCESSIBLITY_H`).
pub const COMPOSITOR_ACCESSIBILITY_HEADER_GUARD: &str = "COMPOSITOR_ACCESSIBLITY_H";

/// Upstream Qt class name for the X11 compositor render window.
pub const CLASS_COMPOSITOR_X11_RENDER_WINDOW: &str = "vlc::CompositorX11RenderWindow";
/// Upstream Qt class name for the generic compositor offscreen window.
pub const CLASS_COMPOSITOR_OFFSCREEN_WINDOW: &str = "vlc::CompositorOffscreenWindow";
/// Upstream Qt class name for the DirectComposition offscreen window.
pub const CLASS_DCOMP_OFFSCREEN_WINDOW: &str = "vlc::DCompOffscreenWindow";

/// Returns `true` when Qt accessibility support and private Quick headers are
/// enabled, matching `#if !defined(QT_NO_ACCESSIBILITY) && defined(QT_QUICK_PRIVATE)`.
pub const fn is_accessibility_factory_enabled(
    qt_no_accessibility: bool,
    qt_quick_private: bool,
) -> bool {
    !qt_no_accessibility && qt_quick_private
}

/// Axis-aligned 2D screen rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AccessibleRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl AccessibleRect {
    /// Creates a new rectangle from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if point `(px, py)` lies inside the half-open rectangle
    /// `[x, x + width) x [y, y + height)`.
    pub const fn contains(&self, px: i32, py: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        px >= self.x
            && px < self.x.saturating_add(self.width)
            && py >= self.y
            && py < self.y.saturating_add(self.height)
    }
}

/// Accessibility role mirroring `QAccessible::Role`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AccessibleRole {
    #[default]
    Window,
    Pane,
    Client,
    Button,
    Custom(u32),
}

/// Accessibility text query selector mirroring `QAccessible::Text`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AccessibleText {
    #[default]
    Name,
    Description,
    Value,
    Help,
    Accelerator,
}

/// Accessibility state flags mirroring `QAccessible::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AccessibleState {
    pub active: bool,
    pub invisible: bool,
    pub focusable: bool,
    pub focused: bool,
}

/// Descriptor for an accessible `QQuickItem` within an offscreen `QQuickWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AccessibleItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rect: AccessibleRect,
    pub role: AccessibleRole,
    pub state: AccessibleState,
    pub children: Vec<AccessibleItem>,
}

impl AccessibleItem {
    /// Creates a new accessible item descriptor.
    pub fn new(id: impl Into<String>, name: impl Into<String>, rect: AccessibleRect) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            rect,
            role: AccessibleRole::Client,
            state: AccessibleState::default(),
            children: Vec::new(),
        }
    }
}

/// Pure-Rust descriptor for the forward-declared Qt `QQuickWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QuickWindow {
    pub title: String,
    pub rect: AccessibleRect,
    pub visible: bool,
    pub active: bool,
    pub items: Vec<AccessibleItem>,
}

impl QuickWindow {
    /// Creates a new offscreen `QuickWindow` descriptor.
    pub fn new(title: impl Into<String>, rect: AccessibleRect) -> Self {
        Self {
            title: title.into(),
            rect,
            visible: true,
            active: false,
            items: Vec::new(),
        }
    }

    /// Attaches top-level accessible Quick items to this window.
    pub fn with_items(mut self, items: Vec<AccessibleItem>) -> Self {
        self.items = items;
        self
    }
}

/// Pure-Rust counterpart of `vlc::AccessibleRenderWindow`.
///
/// Implemented by compositor render windows that expose an offscreen
/// `QQuickWindow` whose scene graph provides accessibility nodes.
pub trait AccessibleRenderWindow {
    /// Returns the offscreen Qt Quick window (`AccessibleRenderWindow::getOffscreenWindow`).
    fn get_offscreen_window(&self) -> Option<&QuickWindow>;
}

/// Pure-Rust counterpart of `QAccessibleInterface`.
pub trait AccessibleInterface {
    /// Returns `true` when the underlying window/object reference is still valid.
    fn is_valid(&self) -> bool;

    /// Returns the number of direct accessible children.
    fn child_count(&self) -> usize;

    /// Returns the accessible child at `index`, if present.
    fn child(&self, index: usize) -> Option<&dyn AccessibleInterface>;

    /// Returns the zero-based index of the child with matching `id`, if present.
    fn index_of_child_id(&self, id: &str) -> Option<usize>;

    /// Performs top-to-bottom hit testing at `(x, y)` among visible children.
    fn child_at(&self, x: i32, y: i32) -> Option<&dyn AccessibleInterface>;

    /// Returns the requested accessibility string (`QAccessible::Text`).
    fn text(&self, which: AccessibleText) -> &str;

    /// Returns the global bounding rectangle (`QAccessibleInterface::rect`).
    fn rect(&self) -> AccessibleRect;

    /// Returns the accessibility role (`QAccessibleInterface::role`).
    fn role(&self) -> AccessibleRole;

    /// Returns the current accessibility state (`QAccessibleInterface::state`).
    fn state(&self) -> AccessibleState;

    /// Returns the unique identifier of the backing object.
    fn object_id(&self) -> &str;
}

/// Concrete accessible node for a `QQuickItem` child inside an offscreen window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibleNode {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rect: AccessibleRect,
    pub role: AccessibleRole,
    pub state: AccessibleState,
    pub children: Vec<AccessibleNode>,
}

impl AccessibleNode {
    /// Builds an `AccessibleNode` tree from an [`AccessibleItem`].
    pub fn from_item(item: &AccessibleItem) -> Self {
        Self {
            id: item.id.clone(),
            name: item.name.clone(),
            description: item.description.clone(),
            rect: item.rect,
            role: item.role,
            state: item.state,
            children: item.children.iter().map(Self::from_item).collect(),
        }
    }
}

impl AccessibleInterface for AccessibleNode {
    fn is_valid(&self) -> bool {
        true
    }

    fn child_count(&self) -> usize {
        self.children.len()
    }

    fn child(&self, index: usize) -> Option<&dyn AccessibleInterface> {
        self.children
            .get(index)
            .map(|node| node as &dyn AccessibleInterface)
    }

    fn index_of_child_id(&self, id: &str) -> Option<usize> {
        self.children.iter().position(|node| node.id == id)
    }

    fn child_at(&self, x: i32, y: i32) -> Option<&dyn AccessibleInterface> {
        hit_test_children(&self.children, x, y)
    }

    fn text(&self, which: AccessibleText) -> &str {
        match which {
            AccessibleText::Name => &self.name,
            AccessibleText::Description => &self.description,
            AccessibleText::Value | AccessibleText::Help | AccessibleText::Accelerator => "",
        }
    }

    fn rect(&self) -> AccessibleRect {
        self.rect
    }

    fn role(&self) -> AccessibleRole {
        self.role
    }

    fn state(&self) -> AccessibleState {
        self.state
    }

    fn object_id(&self) -> &str {
        &self.id
    }
}

fn hit_test_children<'a>(
    children: &'a [AccessibleNode],
    x: i32,
    y: i32,
) -> Option<&'a dyn AccessibleInterface> {
    for child in children.iter().rev() {
        if child.state.invisible {
            continue;
        }
        if let Some(nested) = child.child_at(x, y) {
            return Some(nested);
        }
        if child.rect.contains(x, y) {
            return Some(child as &dyn AccessibleInterface);
        }
    }
    None
}

/// Accessibility adapter for an `AccessibleRenderWindow` exposing the offscreen
/// Quick scene's root accessible children.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibleRenderWindowBridge {
    pub window_id: String,
    pub title: String,
    pub rect: AccessibleRect,
    pub visible: bool,
    pub active: bool,
    pub has_offscreen_window: bool,
    pub children: Vec<AccessibleNode>,
}

impl AccessibleRenderWindowBridge {
    /// Constructs a bridge from window metadata and an [`AccessibleRenderWindow`].
    pub fn from_render_window(
        window_id: impl Into<String>,
        title: impl Into<String>,
        rect: AccessibleRect,
        visible: bool,
        active: bool,
        render_window: &dyn AccessibleRenderWindow,
    ) -> Self {
        let offscreen = render_window.get_offscreen_window();
        let children = offscreen
            .map(|win| win.items.iter().map(AccessibleNode::from_item).collect())
            .unwrap_or_default();
        Self {
            window_id: window_id.into(),
            title: title.into(),
            rect,
            visible,
            active,
            has_offscreen_window: offscreen.is_some(),
            children,
        }
    }
}

impl AccessibleInterface for AccessibleRenderWindowBridge {
    fn is_valid(&self) -> bool {
        self.has_offscreen_window
    }

    fn child_count(&self) -> usize {
        self.children.len()
    }

    fn child(&self, index: usize) -> Option<&dyn AccessibleInterface> {
        self.children
            .get(index)
            .map(|node| node as &dyn AccessibleInterface)
    }

    fn index_of_child_id(&self, id: &str) -> Option<usize> {
        self.children.iter().position(|node| node.id == id)
    }

    fn child_at(&self, x: i32, y: i32) -> Option<&dyn AccessibleInterface> {
        hit_test_children(&self.children, x, y)
    }

    fn text(&self, _which: AccessibleText) -> &str {
        &self.title
    }

    fn rect(&self) -> AccessibleRect {
        self.rect
    }

    fn role(&self) -> AccessibleRole {
        AccessibleRole::Window
    }

    fn state(&self) -> AccessibleState {
        AccessibleState {
            active: self.active,
            invisible: !self.visible,
            focusable: false,
            focused: false,
        }
    }

    fn object_id(&self) -> &str {
        &self.window_id
    }
}

/// Accessibility adapter for offscreen compositor windows
/// (`CompositorOffscreenWindow` / `DCompOffscreenWindow`) that intentionally
/// suppress child scene introspection so the scene is exposed only through the
/// primary render window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessibleOffscreenWindowBridge {
    pub window_id: String,
    pub title: String,
    pub rect: AccessibleRect,
    pub visible: bool,
    pub active: bool,
}

impl AccessibleInterface for AccessibleOffscreenWindowBridge {
    fn is_valid(&self) -> bool {
        true
    }

    fn child_count(&self) -> usize {
        0
    }

    fn child(&self, _index: usize) -> Option<&dyn AccessibleInterface> {
        None
    }

    fn index_of_child_id(&self, _id: &str) -> Option<usize> {
        None
    }

    fn child_at(&self, _x: i32, _y: i32) -> Option<&dyn AccessibleInterface> {
        None
    }

    fn text(&self, _which: AccessibleText) -> &str {
        &self.title
    }

    fn rect(&self) -> AccessibleRect {
        self.rect
    }

    fn role(&self) -> AccessibleRole {
        AccessibleRole::Window
    }

    fn state(&self) -> AccessibleState {
        AccessibleState {
            active: self.active,
            invisible: !self.visible,
            focusable: false,
            focused: false,
        }
    }

    fn object_id(&self) -> &str {
        &self.window_id
    }
}

/// Pure-Rust representation of the `QObject *object` passed to
/// `compositionAccessibleFactory`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CompositorObject {
    pub id: String,
    pub class_name: String,
    pub window_title: String,
    pub rect: AccessibleRect,
    pub visible: bool,
    pub active: bool,
    pub offscreen_window: Option<QuickWindow>,
}

impl CompositorObject {
    /// Creates a new compositor object descriptor.
    pub fn new(
        id: impl Into<String>,
        class_name: impl Into<String>,
        window_title: impl Into<String>,
        rect: AccessibleRect,
    ) -> Self {
        Self {
            id: id.into(),
            class_name: class_name.into(),
            window_title: window_title.into(),
            rect,
            visible: true,
            active: false,
            offscreen_window: None,
        }
    }

    /// Attaches an offscreen `QuickWindow` to this compositor object.
    pub fn with_offscreen_window(mut self, window: QuickWindow) -> Self {
        self.offscreen_window = Some(window);
        self
    }
}

impl AccessibleRenderWindow for CompositorObject {
    fn get_offscreen_window(&self) -> Option<&QuickWindow> {
        self.offscreen_window.as_ref()
    }
}

/// Pure-Rust port of `vlc::compositionAccessibleFactory(const QString &classname, QObject *object)`.
///
/// Returns an [`AccessibleInterface`] implementation for recognized VLC
/// compositor window classes, or `None` when `object` is `None` or
/// `classname` is not handled by this factory.
pub fn composition_accessible_factory(
    classname: &str,
    object: Option<&CompositorObject>,
) -> Option<Box<dyn AccessibleInterface>> {
    let obj = object?;
    match classname {
        CLASS_COMPOSITOR_X11_RENDER_WINDOW => {
            Some(Box::new(AccessibleRenderWindowBridge::from_render_window(
                obj.id.clone(),
                obj.window_title.clone(),
                obj.rect,
                obj.visible,
                obj.active,
                obj,
            )))
        }
        CLASS_COMPOSITOR_OFFSCREEN_WINDOW | CLASS_DCOMP_OFFSCREEN_WINDOW => {
            Some(Box::new(AccessibleOffscreenWindowBridge {
                window_id: obj.id.clone(),
                title: obj.window_title.clone(),
                rect: obj.rect,
                visible: obj.visible,
                active: obj.active,
            }))
        }
        _ => None,
    }
}

/// Validated wrapper around [`composition_accessible_factory`] returning a [`VlcResult`].
pub fn try_composition_accessible_factory(
    classname: &str,
    object: Option<&CompositorObject>,
) -> VlcResult<Box<dyn AccessibleInterface>> {
    if object.is_none() {
        return Err(VlcError::InvalidArg(
            "composition_accessible_factory requires a non-null object".to_string(),
        ));
    }
    composition_accessible_factory(classname, object).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported compositor class: {classname}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessible_factory_returns_none_for_null_or_unknown_class() {
        let obj = CompositorObject::new(
            "win-0",
            "QMainWindow",
            "VLC",
            AccessibleRect::new(0, 0, 1280, 720),
        );
        assert!(composition_accessible_factory(CLASS_COMPOSITOR_OFFSCREEN_WINDOW, None).is_none());
        assert!(composition_accessible_factory("QMainWindow", Some(&obj)).is_none());
    }

    #[test]
    fn accessible_factory_builds_offscreen_windows_as_childless() {
        for class in [
            CLASS_COMPOSITOR_OFFSCREEN_WINDOW,
            CLASS_DCOMP_OFFSCREEN_WINDOW,
        ] {
            let mut obj = CompositorObject::new(
                "offscreen-1",
                class,
                "VLC Offscreen",
                AccessibleRect::new(10, 20, 800, 600),
            );
            obj.visible = false;
            obj.active = true;

            let iface = composition_accessible_factory(class, Some(&obj))
                .expect("offscreen window class should be supported");
            assert!(iface.is_valid());
            assert_eq!(iface.child_count(), 0);
            assert!(iface.child(0).is_none());
            assert_eq!(iface.index_of_child_id("any"), None);
            assert!(iface.child_at(50, 50).is_none());
            assert_eq!(iface.role(), AccessibleRole::Window);
            assert_eq!(iface.text(AccessibleText::Name), "VLC Offscreen");
            assert_eq!(iface.rect(), AccessibleRect::new(10, 20, 800, 600));
            assert_eq!(
                iface.state(),
                AccessibleState {
                    active: true,
                    invisible: true,
                    focusable: false,
                    focused: false,
                }
            );
        }
    }

    #[test]
    fn accessible_render_window_exposes_offscreen_children_and_hit_testing() {
        let mut hidden_btn =
            AccessibleItem::new("btn-hidden", "Hidden", AccessibleRect::new(0, 0, 100, 40));
        hidden_btn.role = AccessibleRole::Button;
        hidden_btn.state.invisible = true;

        let mut play_btn =
            AccessibleItem::new("btn-play", "Play", AccessibleRect::new(10, 10, 80, 30));
        play_btn.role = AccessibleRole::Button;

        let offscreen = QuickWindow::new("Scene", AccessibleRect::new(0, 0, 800, 600))
            .with_items(vec![play_btn, hidden_btn]);

        let obj_valid = CompositorObject::new(
            "x11-render",
            CLASS_COMPOSITOR_X11_RENDER_WINDOW,
            "VLC Player",
            AccessibleRect::new(100, 50, 800, 600),
        )
        .with_offscreen_window(offscreen);

        assert!(obj_valid.get_offscreen_window().is_some());
        let iface =
            composition_accessible_factory(CLASS_COMPOSITOR_X11_RENDER_WINDOW, Some(&obj_valid))
                .expect("X11 render window should construct accessible bridge");
        assert!(iface.is_valid());
        assert_eq!(iface.child_count(), 2);
        assert_eq!(iface.index_of_child_id("btn-play"), Some(0));
        assert_eq!(iface.index_of_child_id("btn-hidden"), Some(1));

        // Hit testing at (20, 20) overlaps both buttons; the invisible top button
        // must be skipped so `btn-play` is returned.
        let hit = iface.child_at(20, 20).expect("visible child should match");
        assert_eq!(hit.object_id(), "btn-play");
        assert_eq!(hit.text(AccessibleText::Name), "Play");
        assert_eq!(hit.role(), AccessibleRole::Button);
        assert!(iface.child_at(500, 500).is_none());

        // Without an offscreen window, the bridge reports invalid.
        let obj_empty = CompositorObject::new(
            "x11-empty",
            CLASS_COMPOSITOR_X11_RENDER_WINDOW,
            "Empty",
            AccessibleRect::default(),
        );
        let invalid =
            composition_accessible_factory(CLASS_COMPOSITOR_X11_RENDER_WINDOW, Some(&obj_empty))
                .expect("bridge still constructs for null offscreen window");
        assert!(!invalid.is_valid());
        assert_eq!(invalid.child_count(), 0);
    }

    #[test]
    fn compile_guard_and_try_factory_errors_work() {
        assert!(!is_accessibility_factory_enabled(true, true));
        assert!(!is_accessibility_factory_enabled(false, false));
        assert!(is_accessibility_factory_enabled(false, true));

        assert!(matches!(
            try_composition_accessible_factory(CLASS_COMPOSITOR_OFFSCREEN_WINDOW, None),
            Err(VlcError::InvalidArg(_))
        ));

        let obj = CompositorObject::new(
            "unknown",
            "UnknownClass",
            "Unknown",
            AccessibleRect::default(),
        );
        assert!(matches!(
            try_composition_accessible_factory("UnknownClass", Some(&obj)),
            Err(VlcError::Unsupported(_))
        ));
    }
}
