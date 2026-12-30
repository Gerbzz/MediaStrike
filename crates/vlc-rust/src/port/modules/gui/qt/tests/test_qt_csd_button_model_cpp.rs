//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_qt_csd_button_model.cpp`.
//!
//! Provenance:
//! - Upstream file: `modules/gui/qt/tests/test_qt_csd_button_model.cpp` (~212 LOC)
//! - Related upstream contract: `modules/gui/qt/util/csdbuttonmodel.hpp`, `csdbuttonmodel.cpp`
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VideoLAN)
//!
//! Ports the Qt Quick CSD (Client-Side Decoration) button model test suite,
//! including the `MainCtx` link stubs, hierarchical scene-item visibility/enabled
//! propagation, hit-testing with the top 2px resize gap, automatic item
//! unregistration on destruction, interaction-state reset when the last item
//! is destroyed, and idempotent item registration.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::{VlcError, VlcResult};

/// Top caption-area gap in logical pixels reserved for the window resize handle.
pub const CSD_TOP_RESIZE_GAP_PX: i32 = 2;

/// Integer 2D point matching Qt `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Floating-point 2D scene coordinate matching Qt `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Converts to integer coordinates using `round()` (`QPointF::toPoint()` semantics).
    pub fn to_point(self) -> Point {
        Point {
            x: self.x.round() as i32,
            y: self.y.round() as i32,
        }
    }
}

/// Axis-aligned integer rectangle matching Qt `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Adjusts the top edge while keeping the bottom edge fixed, matching `QRect::setY`.
    pub fn set_y(&mut self, new_y: i32) {
        let bottom = self.y + self.height;
        self.y = new_y;
        self.height = bottom - new_y;
    }

    /// Returns `true` if `p` lies inside the non-empty rectangle (`QRect::contains`).
    pub fn contains(self, p: Point) -> bool {
        if self.is_empty() {
            return false;
        }
        p.x >= self.x && p.x < self.x + self.width && p.y >= self.y && p.y < self.y + self.height
    }
}

/// Window visibility state mirrored from `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowVisibility {
    #[default]
    Windowed,
    Minimized,
    Maximized,
}

/// Minimal window interface corresponding to `QWindow *MainCtx::intfMainWindow() const`.
pub trait MainWindow {
    fn visibility(&self) -> WindowVisibility;
    fn close(&mut self);
}

/// Minimal `MainCtx` interface corresponding to the link stubs in `test_qt_csd_button_model.cpp`.
pub trait MainCtx {
    fn request_interface_maximized(&mut self);
    fn request_interface_normal(&mut self);
    fn request_interface_minimized(&mut self);
    fn intf_main_window(&mut self) -> Option<&mut dyn MainWindow>;
}

/// No-op `MainCtx` stub mirroring lines 8-13 of `test_qt_csd_button_model.cpp`.
#[derive(Debug, Default, Clone)]
pub struct NullMainCtxStub;

impl MainCtx for NullMainCtxStub {
    fn request_interface_maximized(&mut self) {}
    fn request_interface_normal(&mut self) {}
    fn request_interface_minimized(&mut self) {}
    fn intf_main_window(&mut self) -> Option<&mut dyn MainWindow> {
        None
    }
}

/// Opaque handle to a scene-graph item in a [`QuickItemScene`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QuickItemId(u64);

#[derive(Debug, Clone)]
struct QuickItemNode {
    parent: Option<QuickItemId>,
    children: Vec<QuickItemId>,
    own_visible: bool,
    own_enabled: bool,
    width: f64,
    height: f64,
}

impl QuickItemNode {
    fn new(parent: Option<QuickItemId>) -> Self {
        Self {
            parent,
            children: Vec::new(),
            own_visible: true,
            own_enabled: true,
            width: 0.0,
            height: 0.0,
        }
    }
}

type DestroyCallback = Box<dyn FnMut(QuickItemId)>;

/// Lightweight pure-Rust scene graph modeling `QQuickItem` hierarchy, effective
/// `isVisible()` / `isEnabled()` flag propagation, and destruction notifications.
#[derive(Default)]
pub struct QuickItemScene {
    next_id: u64,
    nodes: HashMap<QuickItemId, QuickItemNode>,
    destroy_listeners: HashMap<QuickItemId, Vec<DestroyCallback>>,
}

impl QuickItemScene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `QQuickItem` with an optional parent (`new QQuickItem(parent)`).
    pub fn create_item(&mut self, parent: Option<QuickItemId>) -> QuickItemId {
        self.next_id += 1;
        let id = QuickItemId(self.next_id);
        let valid_parent = parent.filter(|p| self.nodes.contains_key(p));
        self.nodes.insert(id, QuickItemNode::new(valid_parent));
        if let Some(pid) = valid_parent {
            if let Some(pnode) = self.nodes.get_mut(&pid) {
                pnode.children.push(id);
            }
        }
        id
    }

    pub fn set_width(&mut self, id: QuickItemId, width: f64) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.width = width;
        }
    }

    pub fn set_height(&mut self, id: QuickItemId, height: f64) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.height = height;
        }
    }

    pub fn set_visible(&mut self, id: QuickItemId, visible: bool) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.own_visible = visible;
        }
    }

    pub fn set_enabled(&mut self, id: QuickItemId, enabled: bool) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.own_enabled = enabled;
        }
    }

    /// Mirrors `QQuickItem::isVisible()`, which reflects ancestor hidden state.
    pub fn is_visible(&self, id: QuickItemId) -> bool {
        let mut cursor = Some(id);
        while let Some(cur) = cursor {
            let Some(node) = self.nodes.get(&cur) else {
                return false;
            };
            if !node.own_visible {
                return false;
            }
            cursor = node.parent;
        }
        true
    }

    /// Mirrors `QQuickItem::isEnabled()`, which reflects ancestor disabled state.
    pub fn is_enabled(&self, id: QuickItemId) -> bool {
        let mut cursor = Some(id);
        while let Some(cur) = cursor {
            let Some(node) = self.nodes.get(&cur) else {
                return false;
            };
            if !node.own_enabled {
                return false;
            }
            cursor = node.parent;
        }
        true
    }

    /// Connects a destruction listener equivalent to `QObject::destroyed`.
    pub fn on_destroyed(&mut self, id: QuickItemId, cb: DestroyCallback) {
        if self.nodes.contains_key(&id) {
            self.destroy_listeners.entry(id).or_default().push(cb);
        }
    }

    /// Destroys `id` and its children first (`delete item` / `delete m_root`).
    pub fn destroy_item(&mut self, id: QuickItemId) {
        let Some(node) = self.nodes.get(&id).cloned() else {
            return;
        };

        // Destroy children first, mirroring QObject/QQuickItem destructor order.
        for child in node.children {
            self.destroy_item(child);
        }

        if let Some(pid) = node.parent {
            if let Some(parent) = self.nodes.get_mut(&pid) {
                parent.children.retain(|&c| c != id);
            }
        }

        self.nodes.remove(&id);
        if let Some(listeners) = self.destroy_listeners.remove(&id) {
            for mut cb in listeners {
                cb(id);
            }
        }
    }

    pub fn contains(&self, id: QuickItemId) -> bool {
        self.nodes.contains_key(&id)
    }
}

/// Shared scene reference allowing `CSDButton` to attach destruction hooks and query item flags.
pub type SharedScene = Rc<RefCell<QuickItemScene>>;

/// Button types defined in `CSDButton::ButtonType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonType {
    Minimize,
    MaximizeRestore,
    Close,
    SystemMenu,
}

#[derive(Debug, Default)]
struct ButtonInner {
    show_hovered: bool,
    rect: Rect,
    external_pressed: bool,
    items: Vec<QuickItemId>,
    clicked_count: usize,
    double_clicked_count: usize,
}

/// Client-side decoration button (`CSDButton`).
#[derive(Clone)]
pub struct CSDButton {
    button_type: ButtonType,
    inner: Rc<RefCell<ButtonInner>>,
    scene: Option<SharedScene>,
}

impl CSDButton {
    pub fn new(button_type: ButtonType, scene: Option<SharedScene>) -> Self {
        Self {
            button_type,
            inner: Rc::new(RefCell::new(ButtonInner::default())),
            scene,
        }
    }

    pub fn button_type(&self) -> ButtonType {
        self.button_type
    }

    pub fn show_hovered(&self) -> bool {
        self.inner.borrow().show_hovered
    }

    pub fn set_show_hovered(&self, new_show_hovered: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.show_hovered != new_show_hovered {
            inner.show_hovered = new_show_hovered;
        }
    }

    pub fn rect(&self) -> Rect {
        self.inner.borrow().rect
    }

    pub fn set_rect(&self, new_rect: Rect) {
        let mut inner = self.inner.borrow_mut();
        if inner.rect != new_rect {
            inner.rect = new_rect;
        }
    }

    pub fn external_pressed(&self) -> bool {
        self.inner.borrow().external_pressed
    }

    pub fn set_external_pressed(&self) {
        let mut inner = self.inner.borrow_mut();
        if !inner.external_pressed {
            inner.external_pressed = true;
        }
    }

    pub fn unset_external_pressed(&self) {
        let mut inner = self.inner.borrow_mut();
        if inner.external_pressed {
            inner.external_pressed = false;
        }
    }

    pub fn external_press(&self) {
        self.set_external_pressed();
    }

    pub fn external_release(&self) {
        if !self.external_pressed() {
            return;
        }
        self.unset_external_pressed();
        self.click();
    }

    pub fn click(&self) {
        self.inner.borrow_mut().clicked_count += 1;
    }

    pub fn double_click(&self) {
        self.inner.borrow_mut().double_clicked_count += 1;
    }

    pub fn clicked_count(&self) -> usize {
        self.inner.borrow().clicked_count
    }

    pub fn double_clicked_count(&self) -> usize {
        self.inner.borrow().double_clicked_count
    }

    /// Registers a scene item visualizing this button (`registerItem`).
    /// Passing `None` or an already-registered item is a safe no-op.
    pub fn register_item(&self, item: Option<QuickItemId>) {
        let Some(item_id) = item else {
            return;
        };
        {
            let mut inner = self.inner.borrow_mut();
            if inner.items.contains(&item_id) {
                return;
            }
            inner.items.push(item_id);
        }

        if let Some(scene) = &self.scene {
            let weak_inner = Rc::downgrade(&self.inner);
            scene.borrow_mut().on_destroyed(
                item_id,
                Box::new(move |destroyed_id| {
                    if let Some(inner_rc) = weak_inner.upgrade() {
                        let mut inner = inner_rc.borrow_mut();
                        inner.items.retain(|&id| id != destroyed_id);
                        Self::reset_interaction_state_if_unused_locked(&mut inner);
                    }
                }),
            );
        }
    }

    /// Returns `true` when at least one registered item is visible and enabled
    /// and the button rect (minus the top 2px resize handle) contains `scene_pos`.
    pub fn contains_scene_pos(&self, scene_pos: PointF) -> bool {
        let inner = self.inner.borrow();
        if inner.items.is_empty() {
            return false;
        }

        let Some(scene) = &self.scene else {
            return false;
        };
        let scene_ref = scene.borrow();
        let usable = inner
            .items
            .iter()
            .any(|&id| scene_ref.is_visible(id) && scene_ref.is_enabled(id));
        if !usable {
            return false;
        }

        let mut rect = inner.rect;
        rect.set_y(rect.y + CSD_TOP_RESIZE_GAP_PX);
        rect.contains(scene_pos.to_point())
    }

    fn reset_interaction_state_if_unused_locked(inner: &mut ButtonInner) {
        if !inner.items.is_empty() {
            return;
        }
        inner.rect = Rect::default();
        inner.external_pressed = false;
        inner.show_hovered = false;
    }
}

/// Model managing window CSD buttons (`Minimize`, `MaximizeRestore`, `Close`).
pub struct CSDButtonModel {
    main_ctx: Option<Box<dyn MainCtx>>,
    window_csd_buttons: Vec<CSDButton>,
}

impl CSDButtonModel {
    pub fn new(main_ctx: Option<Box<dyn MainCtx>>, scene: Option<SharedScene>) -> Self {
        let window_csd_buttons = vec![
            CSDButton::new(ButtonType::Minimize, scene.clone()),
            CSDButton::new(ButtonType::MaximizeRestore, scene.clone()),
            CSDButton::new(ButtonType::Close, scene),
        ];
        Self {
            main_ctx,
            window_csd_buttons,
        }
    }

    pub fn window_csd_buttons(&self) -> &[CSDButton] {
        &self.window_csd_buttons
    }

    pub fn button_of_type(&self, button_type: ButtonType) -> Option<&CSDButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.button_type() == button_type)
    }

    /// Returns the first button whose registered item is visible/enabled and
    /// whose hit rect contains `scene_pos`.
    pub fn button_at(&self, scene_pos: PointF) -> Option<&CSDButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.contains_scene_pos(scene_pos))
    }

    pub fn trigger_minimize(&mut self) {
        if let Some(ctx) = self.main_ctx.as_deref_mut() {
            ctx.request_interface_minimized();
        }
    }

    pub fn trigger_maximize_restore(&mut self) {
        if let Some(ctx) = self.main_ctx.as_deref_mut() {
            if let Some(win) = ctx.intf_main_window() {
                if win.visibility() == WindowVisibility::Maximized {
                    ctx.request_interface_normal();
                } else {
                    ctx.request_interface_maximized();
                }
            }
        }
    }

    pub fn trigger_close(&mut self) {
        if let Some(ctx) = self.main_ctx.as_deref_mut() {
            if let Some(win) = ctx.intf_main_window() {
                win.close();
            }
        }
    }
}

/// Ported Qt test harness `TestQtCSDButtonModel`.
pub struct TestQtCsdButtonModel {
    scene: SharedScene,
    model: Option<CSDButtonModel>,
    root: Option<QuickItemId>,
}

impl Default for TestQtCsdButtonModel {
    fn default() -> Self {
        Self::new()
    }
}

impl TestQtCsdButtonModel {
    pub fn new() -> Self {
        Self {
            scene: Rc::new(RefCell::new(QuickItemScene::new())),
            model: None,
            root: None,
        }
    }

    /// Mirrors `TestQtCSDButtonModel::init()`.
    pub fn init(&mut self) {
        self.scene = Rc::new(RefCell::new(QuickItemScene::new()));
        self.model = Some(CSDButtonModel::new(None, Some(self.scene.clone())));
        let root = self.scene.borrow_mut().create_item(None);
        {
            let mut s = self.scene.borrow_mut();
            s.set_width(root, 1000.0);
            s.set_height(root, 1000.0);
        }
        self.root = Some(root);
    }

    /// Mirrors `TestQtCSDButtonModel::cleanup()`.
    pub fn cleanup(&mut self) {
        if let Some(root) = self.root.take() {
            self.scene.borrow_mut().destroy_item(root);
        }
        self.model = None;
    }

    fn model(&self) -> VlcResult<&CSDButtonModel> {
        self.model
            .as_ref()
            .ok_or_else(|| VlcError::Generic("CSDButtonModel not initialized".into()))
    }

    fn button_of_type(&self, button_type: ButtonType) -> VlcResult<CSDButton> {
        self.model()?
            .button_of_type(button_type)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("missing button {:?}", button_type)))
    }

    fn root_id(&self) -> VlcResult<QuickItemId> {
        self.root
            .ok_or_else(|| VlcError::Generic("root item not initialized".into()))
    }

    fn button_type_at(&self, x: f64, y: f64) -> VlcResult<Option<ButtonType>> {
        Ok(self
            .model()?
            .button_at(PointF::new(x, y))
            .map(|b| b.button_type()))
    }

    pub fn test_hit_inside_visible_item(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let item = self.scene.borrow_mut().create_item(Some(root));
        close.register_item(Some(item));
        close.set_rect(Rect::new(960, 0, 40, 30));

        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));
        assert_eq!(self.button_type_at(999.0, 29.0)?, Some(ButtonType::Close));
        assert_eq!(self.button_type_at(980.0, 1.0)?, None);
        assert_eq!(self.button_type_at(950.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    pub fn test_item_own_visibility(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let item = self.scene.borrow_mut().create_item(Some(root));
        close.register_item(Some(item));
        close.set_rect(Rect::new(960, 0, 40, 30));

        self.scene.borrow_mut().set_visible(item, false);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);

        self.scene.borrow_mut().set_visible(item, true);
        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));

        self.scene.borrow_mut().set_enabled(item, false);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);

        self.scene.borrow_mut().set_enabled(item, true);
        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));
        self.cleanup();
        Ok(())
    }

    pub fn test_ancestor_invisible_or_disabled(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let mid = self.scene.borrow_mut().create_item(Some(root));
        let item = self.scene.borrow_mut().create_item(Some(mid));
        close.register_item(Some(item));
        close.set_rect(Rect::new(960, 0, 40, 30));

        self.scene.borrow_mut().set_visible(mid, false);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.scene.borrow_mut().set_visible(mid, true);

        self.scene.borrow_mut().set_enabled(mid, false);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.scene.borrow_mut().set_enabled(mid, true);

        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));
        self.cleanup();
        Ok(())
    }

    pub fn test_child_under_hidden_parent(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let hidden_parent = self.scene.borrow_mut().create_item(Some(root));
        self.scene.borrow_mut().set_visible(hidden_parent, false);
        let child = self.scene.borrow_mut().create_item(Some(hidden_parent));
        close.register_item(Some(child));
        close.set_rect(Rect::new(960, 0, 40, 30));

        let child_reports_visible = self.scene.borrow().is_visible(child);
        assert!(
            !child_reports_visible,
            "child under an already-hidden parent reports visible=1"
        );
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);

        self.scene.borrow_mut().set_visible(hidden_parent, true);
        assert!(self.scene.borrow().is_visible(child));
        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));
        self.cleanup();
        Ok(())
    }

    pub fn test_item_destroyed(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let item = self.scene.borrow_mut().create_item(Some(root));
        close.register_item(Some(item));
        close.set_rect(Rect::new(960, 0, 40, 30));
        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));

        self.scene.borrow_mut().destroy_item(item);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    pub fn test_flags_reset_when_last_item_destroyed(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let a = self.scene.borrow_mut().create_item(Some(root));
        let b = self.scene.borrow_mut().create_item(Some(root));
        close.register_item(Some(a));
        close.register_item(Some(b));
        close.set_rect(Rect::new(960, 0, 40, 30));

        close.external_press();
        close.set_show_hovered(true);

        self.scene.borrow_mut().destroy_item(a);
        assert!(close.external_pressed());
        assert_eq!(close.rect(), Rect::new(960, 0, 40, 30));

        self.scene.borrow_mut().destroy_item(b);
        assert!(!close.external_pressed());
        assert!(!close.show_hovered());
        assert!(close.rect().is_empty());
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    pub fn test_multiple_registered_items(&mut self) -> VlcResult<()> {
        self.init();
        let min = self.button_of_type(ButtonType::Minimize)?;
        let root = self.root_id()?;
        let hidden = self.scene.borrow_mut().create_item(Some(root));
        self.scene.borrow_mut().set_visible(hidden, false);
        let visible = self.scene.borrow_mut().create_item(Some(root));
        min.register_item(Some(hidden));
        min.register_item(Some(visible));
        min.set_rect(Rect::new(100, 0, 40, 30));

        assert_eq!(
            self.button_type_at(120.0, 15.0)?,
            Some(ButtonType::Minimize)
        );

        self.scene.borrow_mut().set_visible(visible, false);
        assert_eq!(self.button_type_at(120.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    pub fn test_no_registered_items(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        close.set_rect(Rect::new(960, 0, 40, 30));
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    pub fn test_register_item_idempotent(&mut self) -> VlcResult<()> {
        self.init();
        let close = self.button_of_type(ButtonType::Close)?;
        let root = self.root_id()?;
        let item = self.scene.borrow_mut().create_item(Some(root));
        close.register_item(Some(item));
        close.register_item(Some(item));
        close.register_item(None);
        close.set_rect(Rect::new(960, 0, 40, 30));

        assert_eq!(self.button_type_at(980.0, 15.0)?, Some(ButtonType::Close));

        self.scene.borrow_mut().destroy_item(item);
        assert_eq!(self.button_type_at(980.0, 15.0)?, None);
        self.cleanup();
        Ok(())
    }

    /// Runs all 9 test slots from `TestQtCSDButtonModel`.
    pub fn run_all(&mut self) -> VlcResult<()> {
        self.test_hit_inside_visible_item()?;
        self.test_item_own_visibility()?;
        self.test_ancestor_invisible_or_disabled()?;
        self.test_child_under_hidden_parent()?;
        self.test_item_destroyed()?;
        self.test_flags_reset_when_last_item_destroyed()?;
        self.test_multiple_registered_items()?;
        self.test_no_registered_items()?;
        self.test_register_item_idempotent()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_testing_and_top_resize_gap() {
        let mut tc = TestQtCsdButtonModel::new();
        tc.test_hit_inside_visible_item().unwrap();
        tc.test_no_registered_items().unwrap();
    }

    #[test]
    fn visibility_and_ancestor_propagation() {
        let mut tc = TestQtCsdButtonModel::new();
        tc.test_item_own_visibility().unwrap();
        tc.test_ancestor_invisible_or_disabled().unwrap();
        tc.test_child_under_hidden_parent().unwrap();
    }

    #[test]
    fn item_lifecycle_and_state_reset() {
        let mut tc = TestQtCsdButtonModel::new();
        tc.test_item_destroyed().unwrap();
        tc.test_flags_reset_when_last_item_destroyed().unwrap();
        tc.test_multiple_registered_items().unwrap();
        tc.test_register_item_idempotent().unwrap();
    }

    #[test]
    fn external_release_and_full_suite_runner() {
        let mut tc = TestQtCsdButtonModel::new();
        tc.run_all().unwrap();

        let btn = CSDButton::new(ButtonType::Close, None);
        btn.external_release();
        assert_eq!(btn.clicked_count(), 0);
        btn.external_press();
        assert!(btn.external_pressed());
        btn.external_release();
        assert!(!btn.external_pressed());
        assert_eq!(btn.clicked_count(), 1);
    }
}
