//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdbuttonmodel.cpp`
//! (and companion interface declarations in `modules/gui/qt/util/csdbuttonmodel.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2022 the VideoLAN team
//! - Author: Prince Gupta <guptaprince8832@gmail.com>
//! - License: GPL-2.0-or-later
//!
//! Provides `CSDButton` and `CSDButtonModel` for Client-Side Decoration (CSD)
//! window action buttons (minimize, maximize/restore, close, system menu),
//! tracking UI hitboxes, external press/hover states, registered visual items,
//! and dispatching button activations to the main interface context.

use crate::prelude::*;

/// Top caption resize gap in logical pixels reserved inside `CSDButton::contains_scene_pos`.
pub const CSD_TOP_RESIZE_GAP_PX: i32 = 2;

/// Integer 2D point mirroring `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CsdPoint {
    pub x: i32,
    pub y: i32,
}

impl CsdPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D scene position mirroring `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CsdPointF {
    pub x: f64,
    pub y: f64,
}

impl CsdPointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Converts to integer `CsdPoint` by rounding half away from zero,
    /// matching `QPointF::toPoint()`.
    pub fn to_point(self) -> CsdPoint {
        CsdPoint {
            x: self.x.round() as i32,
            y: self.y.round() as i32,
        }
    }
}

/// Integer axis-aligned rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CsdRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CsdRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when the rectangle has non-positive width or height.
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Sets the top coordinate while keeping the bottom edge fixed,
    /// matching `QRect::setY(int)`.
    pub fn set_y(&mut self, new_y: i32) {
        let bottom = self.y.saturating_add(self.height);
        self.y = new_y;
        self.height = bottom.saturating_sub(new_y);
    }

    /// Returns `true` if `point` lies within `[x, x + width) x [y, y + height)`
    /// for a non-empty rectangle, matching `QRect::contains(const QPoint&)`.
    pub const fn contains(&self, point: CsdPoint) -> bool {
        if self.is_empty() {
            return false;
        }
        let right = self.x.saturating_add(self.width);
        let bottom = self.y.saturating_add(self.height);
        point.x >= self.x && point.x < right && point.y >= self.y && point.y < bottom
    }
}

/// Window visibility state mirroring `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    Hidden,
    #[default]
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Client-side decoration button kind (`CSDButton::ButtonType`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonType {
    Minimize = 0,
    MaximizeRestore = 1,
    Close = 2,
    SystemMenu = 3,
}

impl ButtonType {
    /// Number of button types (`CSDButton::TypeCount`).
    pub const TYPE_COUNT: usize = 4;

    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

/// Signals emitted by `CSDButton` mirroring Qt's `signals:` section.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CSDButtonSignal {
    ShowHoveredChanged,
    RectChanged,
    Clicked,
    DoubleClicked,
    ExternalPressedChanged,
}

/// Lightweight descriptor representing a registered `QQuickItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CsdQuickItem {
    pub id: u64,
    pub visible: bool,
    pub enabled: bool,
}

impl CsdQuickItem {
    pub const fn new(id: u64, visible: bool, enabled: bool) -> Self {
        Self {
            id,
            visible,
            enabled,
        }
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// State and interaction controller for a single CSD window button (`CSDButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct CSDButton {
    button_type: ButtonType,
    show_hovered: bool,
    rect: CsdRect,
    external_pressed: bool,
    items: Vec<CsdQuickItem>,
    signal_log: Vec<CSDButtonSignal>,
    pending_clicks: usize,
}

impl CSDButton {
    /// Constructs a new `CSDButton` of the given `ButtonType`.
    pub fn new(button_type: ButtonType) -> Self {
        Self {
            button_type,
            show_hovered: false,
            rect: CsdRect::default(),
            external_pressed: false,
            items: Vec::new(),
            signal_log: Vec::new(),
            pending_clicks: 0,
        }
    }

    fn emit_signal(&mut self, signal: CSDButtonSignal) {
        self.signal_log.push(signal);
        if signal == CSDButtonSignal::Clicked {
            self.pending_clicks = self.pending_clicks.saturating_add(1);
        }
    }

    /// Returns the signal history emitted by this button.
    pub fn signals(&self) -> &[CSDButtonSignal] {
        &self.signal_log
    }

    /// Clears the recorded signal history (does not discard pending model clicks).
    pub fn clear_signals(&mut self) {
        self.signal_log.clear();
    }

    /// Drains pending `Clicked` count for signal-slot dispatch by `CSDButtonModel`.
    fn take_pending_clicks(&mut self) -> usize {
        let count = self.pending_clicks;
        self.pending_clicks = 0;
        count
    }

    /// Returns whether the UI should render this button in a hovered state.
    pub const fn show_hovered(&self) -> bool {
        self.show_hovered
    }

    /// Updates `show_hovered`, emitting `ShowHoveredChanged` only on change.
    pub fn set_show_hovered(&mut self, new_show_hovered: bool) {
        if self.show_hovered == new_show_hovered {
            return;
        }
        self.show_hovered = new_show_hovered;
        self.emit_signal(CSDButtonSignal::ShowHoveredChanged);
    }

    /// Returns the button's `ButtonType` (`CSDButton::type()`).
    pub const fn button_type(&self) -> ButtonType {
        self.button_type
    }

    /// Returns the button's UI rectangle in scene coordinates.
    pub const fn rect(&self) -> &CsdRect {
        &self.rect
    }

    /// Updates the button's UI rectangle, emitting `RectChanged` only on change.
    pub fn set_rect(&mut self, new_rect: CsdRect) {
        if self.rect == new_rect {
            return;
        }
        self.rect = new_rect;
        self.emit_signal(CSDButtonSignal::RectChanged);
    }

    /// Returns whether the button is currently pressed externally.
    pub const fn external_pressed(&self) -> bool {
        self.external_pressed
    }

    /// Sets `external_pressed` to `true`, emitting `ExternalPressedChanged` if changed.
    pub fn set_external_pressed(&mut self) {
        if self.external_pressed {
            return;
        }
        self.external_pressed = true;
        self.emit_signal(CSDButtonSignal::ExternalPressedChanged);
    }

    /// Sets `external_pressed` to `false`, emitting `ExternalPressedChanged` if changed.
    pub fn unset_external_pressed(&mut self) {
        if !self.external_pressed {
            return;
        }
        self.external_pressed = false;
        self.emit_signal(CSDButtonSignal::ExternalPressedChanged);
    }

    /// Handles an external press event (`CSDButton::externalPress`).
    pub fn external_press(&mut self) {
        self.set_external_pressed();
    }

    /// Handles an external release event (`CSDButton::externalRelease`):
    /// clears `external_pressed` and triggers `click()` only if it was pressed.
    pub fn external_release(&mut self) {
        if !self.external_pressed {
            return;
        }
        self.unset_external_pressed();
        self.click();
    }

    /// Emits `Clicked` (`CSDButton::click`).
    pub fn click(&mut self) {
        self.emit_signal(CSDButtonSignal::Clicked);
    }

    /// Emits `DoubleClicked` (`CSDButton::doubleClick`).
    pub fn double_click(&mut self) {
        self.emit_signal(CSDButtonSignal::DoubleClicked);
    }

    /// Returns the currently registered visual items.
    pub fn registered_items(&self) -> &[CsdQuickItem] {
        &self.items
    }

    /// Registers a `QQuickItem` visualizing this button (`CSDButton::registerItem`).
    ///
    /// Ignores `None`, zero-ID items, or items already registered.
    pub fn register_item(&mut self, item: Option<CsdQuickItem>) -> bool {
        let Some(item) = item else {
            return false;
        };
        if item.id == 0 || self.items.iter().any(|existing| existing.id == item.id) {
            return false;
        }
        self.items.push(item);
        true
    }

    /// Updates `visible` and `enabled` flags of a registered item.
    pub fn set_item_state(&mut self, item_id: u64, visible: bool, enabled: bool) -> bool {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == item_id) {
            item.visible = visible;
            item.enabled = enabled;
            true
        } else {
            false
        }
    }

    /// Unregisters a destroyed item and resets interaction state if no items remain,
    /// mirroring the `QObject::destroyed` connection in `CSDButton::registerItem`.
    pub fn unregister_item(&mut self, item_id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != item_id);
        let removed = self.items.len() != before;
        if removed {
            self.reset_interaction_state_if_unused();
        }
        removed
    }

    // Hide contract: the hit-test sees only each registered item's own
    // visible/enabled flags plus the rect written by QML's updateRect().
    // Hides must therefore make those flags false on the items; Qt
    // propagates an ancestor's hidden or disabled state into each child's
    // own flags. Opacity-only hides are not detected; Qt does not block
    // input for transparent items either.
    pub fn contains_scene_pos(&self, scene_pos: CsdPointF) -> bool {
        if self.items.is_empty() {
            return false;
        }

        let usable = self
            .items
            .iter()
            .any(|item| item.is_visible() && item.is_enabled());
        if !usable {
            return false;
        }

        let mut rect = self.rect;
        // Leave a small gap for top resize which is always within the caption area.
        rect.set_y(rect.y.saturating_add(CSD_TOP_RESIZE_GAP_PX));
        rect.contains(scene_pos.to_point())
    }

    fn reset_interaction_state_if_unused(&mut self) {
        if !self.items.is_empty() {
            return;
        }
        // A destroyed set must not leave a stale hitbox.
        self.set_rect(CsdRect::default());
        self.unset_external_pressed();
        self.set_show_hovered(false);
    }
}

/// Interface requests emitted by `MainCtx` when CSD window buttons are clicked.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InterfaceWindowRequest {
    Minimized,
    Normal,
    Maximized,
    Close,
}

/// Backend trait abstracting `MainCtx` and `intfMainWindow()` for `CSDButtonModel`.
pub trait MainCtxBackend {
    fn request_interface_minimized(&mut self);
    fn request_interface_normal(&mut self);
    fn request_interface_maximized(&mut self);
    fn main_window_visibility(&self) -> WindowVisibility;
    fn close_main_window(&mut self);
}

/// Pure-Rust default `MainCtx` state recording interface window requests and visibility.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtxState {
    pub visibility: WindowVisibility,
    pub closed: bool,
    pub requests: Vec<InterfaceWindowRequest>,
}

impl MainCtxState {
    pub fn new(visibility: WindowVisibility) -> Self {
        Self {
            visibility,
            closed: false,
            requests: Vec::new(),
        }
    }
}

impl MainCtxBackend for MainCtxState {
    fn request_interface_minimized(&mut self) {
        self.visibility = WindowVisibility::Minimized;
        self.requests.push(InterfaceWindowRequest::Minimized);
    }

    fn request_interface_normal(&mut self) {
        self.visibility = WindowVisibility::Windowed;
        self.requests.push(InterfaceWindowRequest::Normal);
    }

    fn request_interface_maximized(&mut self) {
        self.visibility = WindowVisibility::Maximized;
        self.requests.push(InterfaceWindowRequest::Maximized);
    }

    fn main_window_visibility(&self) -> WindowVisibility {
        self.visibility
    }

    fn close_main_window(&mut self) {
        self.closed = true;
        self.requests.push(InterfaceWindowRequest::Close);
    }
}

/// Model managing the window CSD action buttons (`Minimize`, `MaximizeRestore`, `Close`)
/// and bridging button click signals to `MainCtx`.
#[derive(Debug, Clone, PartialEq)]
pub struct CSDButtonModel<C: MainCtxBackend = MainCtxState> {
    main_ctx: C,
    window_csd_buttons: Vec<CSDButton>,
}

impl<C: MainCtxBackend + Default> Default for CSDButtonModel<C> {
    fn default() -> Self {
        Self::new(C::default())
    }
}

impl<C: MainCtxBackend> CSDButtonModel<C> {
    /// Constructs a `CSDButtonModel` with `Minimize`, `MaximizeRestore`, and `Close` buttons.
    pub fn new(main_ctx: C) -> Self {
        let window_csd_buttons = vec![
            CSDButton::new(ButtonType::Minimize),
            CSDButton::new(ButtonType::MaximizeRestore),
            CSDButton::new(ButtonType::Close),
        ];
        Self {
            main_ctx,
            window_csd_buttons,
        }
    }

    /// Returns a reference to the backing `MainCtx`.
    pub const fn main_ctx(&self) -> &C {
        &self.main_ctx
    }

    /// Returns a mutable reference to the backing `MainCtx`.
    pub fn main_ctx_mut(&mut self) -> &mut C {
        &mut self.main_ctx
    }

    /// Returns the CSD window action buttons (`CSDButtonModel::windowCSDButtons`).
    pub fn window_csd_buttons(&self) -> &[CSDButton] {
        &self.window_csd_buttons
    }

    /// Returns mutable access to the CSD window action buttons.
    pub fn window_csd_buttons_mut(&mut self) -> &mut [CSDButton] {
        &mut self.window_csd_buttons
    }

    /// Returns the first button whose visible/enabled registered item and hitbox
    /// contain `scene_pos`, or `None` (`CSDButtonModel::buttonAt`).
    pub fn button_at(&self, scene_pos: CsdPointF) -> Option<&CSDButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.contains_scene_pos(scene_pos))
    }

    /// Mutable counterpart to `button_at`.
    pub fn button_at_mut(&mut self, scene_pos: CsdPointF) -> Option<&mut CSDButton> {
        self.window_csd_buttons
            .iter_mut()
            .find(|b| b.contains_scene_pos(scene_pos))
    }

    /// Looks up a button by its `ButtonType`.
    pub fn button_by_type(&self, button_type: ButtonType) -> Option<&CSDButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.button_type() == button_type)
    }

    /// Mutable lookup of a button by its `ButtonType`.
    pub fn button_by_type_mut(&mut self, button_type: ButtonType) -> Option<&mut CSDButton> {
        self.window_csd_buttons
            .iter_mut()
            .find(|b| b.button_type() == button_type)
    }

    /// Processes any pending `Clicked` signals emitted directly on `window_csd_buttons`
    /// and dispatches them to the corresponding `CSDButtonModel` slots.
    pub fn process_pending_signals(&mut self) -> usize {
        let mut dispatched = 0usize;
        for idx in 0..self.window_csd_buttons.len() {
            let clicks = self.window_csd_buttons[idx].take_pending_clicks();
            if clicks == 0 {
                continue;
            }
            let button_type = self.window_csd_buttons[idx].button_type();
            for _ in 0..clicks {
                self.dispatch_click(button_type);
                dispatched = dispatched.saturating_add(1);
            }
        }
        dispatched
    }

    /// Clicks the button matching `button_type` and immediately dispatches its slot.
    pub fn click_button(&mut self, button_type: ButtonType) -> bool {
        let Some(button) = self.button_by_type_mut(button_type) else {
            return false;
        };
        button.click();
        self.process_pending_signals();
        true
    }

    /// Releases an external press on the button matching `button_type` and
    /// dispatches any resulting click to `MainCtx`.
    pub fn external_release_button(&mut self, button_type: ButtonType) -> bool {
        let Some(button) = self.button_by_type_mut(button_type) else {
            return false;
        };
        button.external_release();
        self.process_pending_signals() > 0
    }

    /// Clicks the button at `scene_pos` (if any) and dispatches its slot.
    pub fn click_at(&mut self, scene_pos: CsdPointF) -> Option<ButtonType> {
        let button_type = self.button_at(scene_pos)?.button_type();
        self.click_button(button_type);
        Some(button_type)
    }

    fn dispatch_click(&mut self, button_type: ButtonType) {
        match button_type {
            ButtonType::Minimize => self.minimize_button_clicked(),
            ButtonType::MaximizeRestore => self.maximize_restore_button_clicked(),
            ButtonType::Close => self.close_button_clicked(),
            ButtonType::SystemMenu => {}
        }
    }

    fn minimize_button_clicked(&mut self) {
        self.main_ctx.request_interface_minimized();
    }

    fn maximize_restore_button_clicked(&mut self) {
        let visibility = self.main_ctx.main_window_visibility();
        if visibility == WindowVisibility::Maximized {
            self.main_ctx.request_interface_normal();
        } else {
            self.main_ctx.request_interface_maximized();
        }
    }

    fn close_button_clicked(&mut self) {
        self.main_ctx.close_main_window();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_properties_deduplicate_signals_and_external_press_release() {
        let mut btn = CSDButton::new(ButtonType::Minimize);
        assert_eq!(btn.button_type(), ButtonType::Minimize);
        assert!(!btn.show_hovered());
        assert!(!btn.external_pressed());

        // Redundant setters must not emit duplicate signals.
        btn.set_show_hovered(false);
        btn.set_show_hovered(true);
        btn.set_show_hovered(true);
        btn.set_rect(CsdRect::new(10, 0, 30, 24));
        btn.set_rect(CsdRect::new(10, 0, 30, 24));

        // external_release without prior external_press must not click.
        btn.external_release();
        assert_eq!(
            btn.signals(),
            &[
                CSDButtonSignal::ShowHoveredChanged,
                CSDButtonSignal::RectChanged
            ]
        );

        // external_press followed by external_release clears pressed and clicks.
        btn.clear_signals();
        btn.external_press();
        assert!(btn.external_pressed());
        btn.external_release();
        assert!(!btn.external_pressed());
        btn.double_click();

        assert_eq!(
            btn.signals(),
            &[
                CSDButtonSignal::ExternalPressedChanged,
                CSDButtonSignal::ExternalPressedChanged,
                CSDButtonSignal::Clicked,
                CSDButtonSignal::DoubleClicked,
            ]
        );
    }

    #[test]
    fn contains_scene_pos_respects_item_visibility_and_top_resize_gap() {
        let mut btn = CSDButton::new(ButtonType::Close);
        btn.set_rect(CsdRect::new(100, 0, 40, 20));

        // No registered items -> false.
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 10.0)));

        // Hidden or disabled items -> false.
        assert!(btn.register_item(Some(CsdQuickItem::new(1, false, true))));
        assert!(btn.register_item(Some(CsdQuickItem::new(2, true, false))));
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 10.0)));

        // Enabling item 2 makes the button usable.
        assert!(btn.set_item_state(2, true, true));

        // Top 2 pixels (y = 0, 1) are reserved for window top resize.
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 0.0)));
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 1.4)));
        assert!(btn.contains_scene_pos(CsdPointF::new(110.0, 1.6))); // rounds to 2
        assert!(btn.contains_scene_pos(CsdPointF::new(110.0, 2.0)));
        assert!(btn.contains_scene_pos(CsdPointF::new(139.0, 19.0)));
        assert!(!btn.contains_scene_pos(CsdPointF::new(140.0, 19.0)));
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 20.0)));
    }

    #[test]
    fn register_and_unregister_resets_interaction_state_when_last_item_removed() {
        let mut btn = CSDButton::new(ButtonType::MaximizeRestore);
        assert!(!btn.register_item(None));
        assert!(btn.register_item(Some(CsdQuickItem::new(10, true, true))));
        assert!(!btn.register_item(Some(CsdQuickItem::new(10, true, true))));
        assert!(btn.register_item(Some(CsdQuickItem::new(20, true, true))));

        btn.set_rect(CsdRect::new(50, 0, 32, 24));
        btn.external_press();
        btn.set_show_hovered(true);

        // Removing one of two items keeps interaction state intact.
        assert!(btn.unregister_item(10));
        assert_eq!(btn.registered_items().len(), 1);
        assert_eq!(*btn.rect(), CsdRect::new(50, 0, 32, 24));
        assert!(btn.external_pressed());
        assert!(btn.show_hovered());

        // Removing the last item clears hitbox, external_pressed, and show_hovered.
        assert!(btn.unregister_item(20));
        assert!(btn.registered_items().is_empty());
        assert_eq!(*btn.rect(), CsdRect::default());
        assert!(!btn.external_pressed());
        assert!(!btn.show_hovered());
    }

    #[test]
    fn button_model_hit_test_and_window_slot_dispatch() {
        let mut model = CSDButtonModel::new(MainCtxState::new(WindowVisibility::Windowed));
        assert_eq!(model.window_csd_buttons().len(), 3);
        assert_eq!(
            model.window_csd_buttons()[0].button_type(),
            ButtonType::Minimize
        );
        assert_eq!(
            model.window_csd_buttons()[1].button_type(),
            ButtonType::MaximizeRestore
        );
        assert_eq!(model.window_csd_buttons()[2].button_type(), ButtonType::Close);

        for (idx, x) in [(0usize, 0), (1, 40), (2, 80)] {
            let btn = &mut model.window_csd_buttons_mut()[idx];
            btn.register_item(Some(CsdQuickItem::new((idx + 1) as u64, true, true)));
            btn.set_rect(CsdRect::new(x, 0, 40, 24));
        }

        assert_eq!(
            model.click_at(CsdPointF::new(50.0, 10.0)),
            Some(ButtonType::MaximizeRestore)
        );
        assert_eq!(model.main_ctx().visibility, WindowVisibility::Maximized);

        // Clicking MaximizeRestore while Maximized restores to Normal.
        assert!(model.click_button(ButtonType::MaximizeRestore));
        assert_eq!(model.main_ctx().visibility, WindowVisibility::Windowed);

        assert!(model.click_button(ButtonType::Minimize));
        assert_eq!(model.main_ctx().visibility, WindowVisibility::Minimized);

        assert!(model.click_button(ButtonType::Close));
        assert!(model.main_ctx().closed);
        assert_eq!(
            model.main_ctx().requests,
            vec![
                InterfaceWindowRequest::Maximized,
                InterfaceWindowRequest::Normal,
                InterfaceWindowRequest::Minimized,
                InterfaceWindowRequest::Close,
            ]
        );
    }
}
