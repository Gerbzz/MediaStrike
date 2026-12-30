//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdbuttonmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/csdbuttonmodel.hpp` (and companion `csdbuttonmodel.cpp` contract)
//! - Copyright (C) 2022 the VideoLAN team
//! - Authors: Prince Gupta <guptaprince8832@gmail.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Provides client-side decoration (CSD) window button state (`CsdButton`) and
//! the window button controller model (`CsdButtonModel`) for hit-testing,
//! external press/hover relays, item lifecycle cleanup, and window action routing.

#[allow(unused_imports)]
use crate::prelude::*;

/// Top margin (in logical pixels) reserved inside a CSD button rect for the
/// top window resize handle within the caption area.
pub const CSD_TOP_RESIZE_HANDLE_MARGIN_PX: i32 = 2;

/// Number of distinct [`ButtonType`] variants (mirrors `CSDButton::TypeCount`).
pub const CSD_BUTTON_TYPE_COUNT: usize = 4;

/// Client-side decoration button roles (`CSDButton::ButtonType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum ButtonType {
    Minimize = 0,
    MaximizeRestore = 1,
    Close = 2,
    SystemMenu = 3,
}

impl ButtonType {
    /// Total number of button type variants (`CSDButton::TypeCount`).
    pub const TYPE_COUNT: usize = CSD_BUTTON_TYPE_COUNT;

    /// Returns all button type variants in declaration order.
    pub const fn all() -> [Self; Self::TYPE_COUNT] {
        [
            Self::Minimize,
            Self::MaximizeRestore,
            Self::Close,
            Self::SystemMenu,
        ]
    }
}

impl TryFrom<u8> for ButtonType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Minimize),
            1 => Ok(Self::MaximizeRestore),
            2 => Ok(Self::Close),
            3 => Ok(Self::SystemMenu),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid CSDButton::ButtonType ordinal: {value}"
            ))),
        }
    }
}

impl TryFrom<usize> for ButtonType {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        u8::try_from(value)
            .map_err(|_| {
                VlcError::InvalidArg(format!("CSDButton::ButtonType out of range: {value}"))
            })
            .and_then(Self::try_from)
    }
}

/// Integer 2D point in logical window coordinates (mirrors `QPoint`).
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

/// Floating-point 2D scene position (mirrors `QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CsdPointF {
    pub x: f64,
    pub y: f64,
}

impl CsdPointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Converts to integer [`CsdPoint`] using nearest-integer rounding (`QPointF::toPoint`).
    pub fn to_point(self) -> CsdPoint {
        let rx = if self.x.is_finite() {
            self.x.round() as i32
        } else {
            0
        };
        let ry = if self.y.is_finite() {
            self.y.round() as i32
        } else {
            0
        };
        CsdPoint::new(rx, ry)
    }
}

/// Axis-aligned rectangle in logical pixels (mirrors `QRect`).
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

    /// Returns `true` when the rectangle has non-positive width or height (`QRect::isEmpty`).
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Moves the top edge to `new_y` while keeping the bottom edge fixed (`QRect::setY`).
    pub fn set_y(&mut self, new_y: i32) {
        let delta = i64::from(new_y) - i64::from(self.y);
        self.y = new_y;
        self.height = (i64::from(self.height) - delta)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    }

    /// Returns `true` if `point` lies inside this non-empty rectangle (`QRect::contains(QPoint)`).
    pub fn contains_point(&self, point: CsdPoint) -> bool {
        if self.is_empty() {
            return false;
        }
        let px = i64::from(point.x);
        let py = i64::from(point.y);
        let x0 = i64::from(self.x);
        let y0 = i64::from(self.y);
        let x1 = x0 + i64::from(self.width);
        let y1 = y0 + i64::from(self.height);
        px >= x0 && px < x1 && py >= y0 && py < y1
    }
}

/// Snapshot of a registered visual item backing a [`CsdButton`] (mirrors `QQuickItem *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CsdRegisteredItem {
    pub id: u64,
    pub visible: bool,
    pub enabled: bool,
}

impl CsdRegisteredItem {
    pub const fn new(id: u64, visible: bool, enabled: bool) -> Self {
        Self {
            id,
            visible,
            enabled,
        }
    }

    /// Returns `true` when the item is both visible and enabled.
    pub const fn is_usable(&self) -> bool {
        self.visible && self.enabled
    }
}

/// Signals emitted by [`CsdButton`] (mirrors Qt `signals:` on `CSDButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CsdButtonSignal {
    ShowHoveredChanged(bool),
    RectChanged(CsdRect),
    Clicked,
    DoubleClicked,
    ExternalPressedChanged(bool),
}

/// Client-side decoration button state and hit-testing controller (`CSDButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CsdButton {
    button_type: ButtonType,
    show_hovered: bool,
    rect: CsdRect,
    external_pressed: bool,
    items: Vec<CsdRegisteredItem>,
    emitted_signals: Vec<CsdButtonSignal>,
    pending_clicks: usize,
}

impl CsdButton {
    /// Creates a new CSD button for the given [`ButtonType`].
    pub fn new(button_type: ButtonType) -> Self {
        Self {
            button_type,
            show_hovered: false,
            rect: CsdRect::default(),
            external_pressed: false,
            items: Vec::new(),
            emitted_signals: Vec::new(),
            pending_clicks: 0,
        }
    }

    /// Returns the immutable [`ButtonType`] of this button (`CSDButton::type()`).
    pub const fn button_type(&self) -> ButtonType {
        self.button_type
    }

    /// Hint for UI to show this button in hovered state (`CSDButton::showHovered()`).
    pub const fn show_hovered(&self) -> bool {
        self.show_hovered
    }

    /// Updates `show_hovered` and emits [`CsdButtonSignal::ShowHoveredChanged`] on change.
    pub fn set_show_hovered(&mut self, new_show_hovered: bool) {
        if self.show_hovered == new_show_hovered {
            return;
        }
        self.show_hovered = new_show_hovered;
        self.emitted_signals
            .push(CsdButtonSignal::ShowHoveredChanged(new_show_hovered));
    }

    /// Location of the button in UI coordinates (`CSDButton::rect()`).
    pub const fn rect(&self) -> &CsdRect {
        &self.rect
    }

    /// Sets the button rect and emits [`CsdButtonSignal::RectChanged`] on change.
    pub fn set_rect(&mut self, new_rect: CsdRect) {
        if self.rect == new_rect {
            return;
        }
        self.rect = new_rect;
        self.emitted_signals
            .push(CsdButtonSignal::RectChanged(new_rect));
    }

    /// Whether an external press (e.g., native non-client hit-test) is active.
    pub const fn external_pressed(&self) -> bool {
        self.external_pressed
    }

    /// Marks `external_pressed = true`, emitting [`CsdButtonSignal::ExternalPressedChanged`] if changed.
    pub fn set_external_pressed(&mut self) {
        if self.external_pressed {
            return;
        }
        self.external_pressed = true;
        self.emitted_signals
            .push(CsdButtonSignal::ExternalPressedChanged(true));
    }

    /// Marks `external_pressed = false`, emitting [`CsdButtonSignal::ExternalPressedChanged`] if changed.
    pub fn unset_external_pressed(&mut self) {
        if !self.external_pressed {
            return;
        }
        self.external_pressed = false;
        self.emitted_signals
            .push(CsdButtonSignal::ExternalPressedChanged(false));
    }

    /// Handles an external mouse press on this button (`CSDButton::externalPress()`).
    pub fn external_press(&mut self) {
        self.set_external_pressed();
    }

    /// Handles an external mouse release; if pressed, clears state and triggers [`Self::click`].
    pub fn external_release(&mut self) {
        if !self.external_pressed {
            return;
        }
        self.unset_external_pressed();
        self.click();
    }

    /// Registers a UI item visualizing this button; duplicate IDs are ignored.
    pub fn register_item(&mut self, item: CsdRegisteredItem) {
        if self.items.iter().any(|existing| existing.id == item.id) {
            return;
        }
        self.items.push(item);
    }

    /// Unregisters a destroyed UI item by ID and resets interaction state if no items remain.
    pub fn unregister_item(&mut self, item_id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != item_id);
        let removed = self.items.len() != before;
        if removed {
            self.reset_interaction_state_if_unused();
        }
        removed
    }

    /// Updates visibility and enabled state of a registered item.
    pub fn set_item_state(&mut self, item_id: u64, visible: bool, enabled: bool) -> bool {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == item_id) {
            item.visible = visible;
            item.enabled = enabled;
            true
        } else {
            false
        }
    }

    /// Returns the currently registered UI items.
    pub fn registered_items(&self) -> &[CsdRegisteredItem] {
        &self.items
    }

    /// Returns `true` when at least one registered item is visible and enabled, and `rect`
    /// (with the top 2px resize-handle margin excluded) contains `scene_pos`.
    pub fn contains_scene_pos(&self, scene_pos: CsdPointF) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let usable = self.items.iter().any(CsdRegisteredItem::is_usable);
        if !usable {
            return false;
        }

        let mut hitbox = self.rect;
        hitbox.set_y(hitbox.y.saturating_add(CSD_TOP_RESIZE_HANDLE_MARGIN_PX));
        hitbox.contains_point(scene_pos.to_point())
    }

    /// Emits [`CsdButtonSignal::Clicked`] (`CSDButton::click()`).
    pub fn click(&mut self) {
        self.emitted_signals.push(CsdButtonSignal::Clicked);
        self.pending_clicks = self.pending_clicks.saturating_add(1);
    }

    /// Emits [`CsdButtonSignal::DoubleClicked`] (`CSDButton::doubleClick()`).
    pub fn double_click(&mut self) {
        self.emitted_signals.push(CsdButtonSignal::DoubleClicked);
    }

    /// Inspects accumulated signals without draining them.
    pub fn signals(&self) -> &[CsdButtonSignal] {
        &self.emitted_signals
    }

    /// Drains all accumulated signals in emission order.
    pub fn take_signals(&mut self) -> Vec<CsdButtonSignal> {
        self.pending_clicks = 0;
        std::mem::take(&mut self.emitted_signals)
    }

    fn consume_one_pending_click(&mut self) {
        self.pending_clicks = self.pending_clicks.saturating_sub(1);
    }

    fn take_pending_clicks(&mut self) -> usize {
        let count = self.pending_clicks;
        self.pending_clicks = 0;
        self.emitted_signals.clear();
        count
    }

    /// Clears stale hitbox and interaction flags when the last registered item is removed.
    fn reset_interaction_state_if_unused(&mut self) {
        if !self.items.is_empty() {
            return;
        }
        self.set_rect(CsdRect::default());
        self.unset_external_pressed();
        self.set_show_hovered(false);
    }
}

/// Window visibility state queried by [`CsdButtonModel`] (mirrors `QWindow::Visibility`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
    Hidden,
}

/// Window actions emitted by [`CsdButtonModel`] toward `MainCtx` / main window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CsdWindowRequest {
    RequestInterfaceMinimized,
    RequestInterfaceNormal,
    RequestInterfaceMaximized,
    CloseMainWindow,
}

/// Manages window CSD action buttons (`Minimize`, `MaximizeRestore`, `Close`) and
/// routes UI events to backend window requests (`CSDButtonModel`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CsdButtonModel {
    window_visibility: WindowVisibility,
    window_csd_buttons: Vec<CsdButton>,
    pending_requests: Vec<CsdWindowRequest>,
}

impl Default for CsdButtonModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CsdButtonModel {
    /// Creates a model populated with `Minimize`, `MaximizeRestore`, and `Close` buttons.
    pub fn new() -> Self {
        Self::with_visibility(WindowVisibility::Windowed)
    }

    /// Creates a model with an explicit initial [`WindowVisibility`].
    pub fn with_visibility(window_visibility: WindowVisibility) -> Self {
        Self {
            window_visibility,
            window_csd_buttons: vec![
                CsdButton::new(ButtonType::Minimize),
                CsdButton::new(ButtonType::MaximizeRestore),
                CsdButton::new(ButtonType::Close),
            ],
            pending_requests: Vec::new(),
        }
    }

    /// Returns the current main window visibility used for maximize/restore toggling.
    pub const fn window_visibility(&self) -> WindowVisibility {
        self.window_visibility
    }

    /// Updates the tracked main window visibility.
    pub fn set_window_visibility(&mut self, window_visibility: WindowVisibility) {
        self.window_visibility = window_visibility;
    }

    /// Returns a slice of the managed CSD buttons (`CSDButtonModel::windowCSDButtons()`).
    pub fn window_csd_buttons(&self) -> &[CsdButton] {
        &self.window_csd_buttons
    }

    /// Returns a mutable slice of the managed CSD buttons.
    pub fn window_csd_buttons_mut(&mut self) -> &mut [CsdButton] {
        &mut self.window_csd_buttons
    }

    /// Returns the first button with a visible/enabled registered item whose rect contains
    /// `scene_pos`, or `None` (`CSDButtonModel::buttonAt()`).
    pub fn button_at(&self, scene_pos: CsdPointF) -> Option<&CsdButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.contains_scene_pos(scene_pos))
    }

    /// Mutable counterpart to [`Self::button_at`].
    pub fn button_at_mut(&mut self, scene_pos: CsdPointF) -> Option<&mut CsdButton> {
        self.window_csd_buttons
            .iter_mut()
            .find(|b| b.contains_scene_pos(scene_pos))
    }

    /// Looks up a managed button by its [`ButtonType`].
    pub fn button(&self, button_type: ButtonType) -> Option<&CsdButton> {
        self.window_csd_buttons
            .iter()
            .find(|b| b.button_type() == button_type)
    }

    /// Mutable lookup of a managed button by its [`ButtonType`].
    pub fn button_mut(&mut self, button_type: ButtonType) -> Option<&mut CsdButton> {
        self.window_csd_buttons
            .iter_mut()
            .find(|b| b.button_type() == button_type)
    }

    /// Triggers `click()` on the button of `button_type` and routes the resulting
    /// click signal to the corresponding window action request.
    pub fn click_button(&mut self, button_type: ButtonType) -> Option<CsdWindowRequest> {
        let idx = self
            .window_csd_buttons
            .iter()
            .position(|b| b.button_type() == button_type)?;
        self.window_csd_buttons[idx].click();
        self.window_csd_buttons[idx].consume_one_pending_click();
        self.dispatch_click_for_type(button_type)
    }

    /// Drains pending [`CsdButtonSignal::Clicked`] signals from all managed buttons
    /// and translates them into queued [`CsdWindowRequest`] actions.
    pub fn process_button_events(&mut self) -> Vec<CsdWindowRequest> {
        let mut generated = Vec::new();
        for idx in 0..self.window_csd_buttons.len() {
            let btype = self.window_csd_buttons[idx].button_type();
            let pending_clicks = self.window_csd_buttons[idx].take_pending_clicks();
            for _ in 0..pending_clicks {
                if let Some(req) = self.dispatch_click_for_type(btype) {
                    generated.push(req);
                }
            }
        }
        generated
    }

    /// Drains all queued [`CsdWindowRequest`] values emitted by this model.
    pub fn drain_requests(&mut self) -> Vec<CsdWindowRequest> {
        std::mem::take(&mut self.pending_requests)
    }

    fn dispatch_click_for_type(&mut self, button_type: ButtonType) -> Option<CsdWindowRequest> {
        match button_type {
            ButtonType::Minimize => Some(self.minimize_button_clicked()),
            ButtonType::MaximizeRestore => Some(self.maximize_restore_button_clicked()),
            ButtonType::Close => Some(self.close_button_clicked()),
            ButtonType::SystemMenu => None,
        }
    }

    fn minimize_button_clicked(&mut self) -> CsdWindowRequest {
        let req = CsdWindowRequest::RequestInterfaceMinimized;
        self.pending_requests.push(req);
        req
    }

    fn maximize_restore_button_clicked(&mut self) -> CsdWindowRequest {
        let req = if self.window_visibility == WindowVisibility::Maximized {
            CsdWindowRequest::RequestInterfaceNormal
        } else {
            CsdWindowRequest::RequestInterfaceMaximized
        };
        self.pending_requests.push(req);
        req
    }

    fn close_button_clicked(&mut self) -> CsdWindowRequest {
        let req = CsdWindowRequest::CloseMainWindow;
        self.pending_requests.push(req);
        req
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_type_enum_and_conversions() {
        assert_eq!(ButtonType::TYPE_COUNT, 4);
        assert_eq!(ButtonType::try_from(0u8), Ok(ButtonType::Minimize));
        assert_eq!(ButtonType::try_from(1u8), Ok(ButtonType::MaximizeRestore));
        assert_eq!(ButtonType::try_from(2u8), Ok(ButtonType::Close));
        assert_eq!(ButtonType::try_from(3u8), Ok(ButtonType::SystemMenu));
        assert!(ButtonType::try_from(4u8).is_err());
        assert!(ButtonType::try_from(usize::MAX).is_err());
    }

    #[test]
    fn hit_test_respects_item_usability_and_top_2px_resize_margin() {
        let mut btn = CsdButton::new(ButtonType::Close);
        btn.set_rect(CsdRect::new(100, 0, 40, 30));

        // No registered items => hit-test always returns false.
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 10.0)));

        // Disabled or hidden item => still false.
        btn.register_item(CsdRegisteredItem::new(1, true, false));
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 10.0)));

        // Second item is visible and enabled => usable.
        btn.register_item(CsdRegisteredItem::new(2, true, true));
        // Duplicate ID is ignored.
        btn.register_item(CsdRegisteredItem::new(2, false, false));
        assert_eq!(btn.registered_items().len(), 2);

        // Top 2px (y = 0, 1) reserved for window resize handle.
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 0.0)));
        assert!(!btn.contains_scene_pos(CsdPointF::new(110.0, 1.4)));
        // y = 1.6 rounds to 2, which is inside [2, 30).
        assert!(btn.contains_scene_pos(CsdPointF::new(110.0, 1.6)));
        assert!(btn.contains_scene_pos(CsdPointF::new(139.0, 29.0)));
        assert!(!btn.contains_scene_pos(CsdPointF::new(140.0, 15.0)));
    }

    #[test]
    fn unregistering_last_item_resets_interaction_state() {
        let mut btn = CsdButton::new(ButtonType::Minimize);
        btn.register_item(CsdRegisteredItem::new(42, true, true));
        btn.set_rect(CsdRect::new(10, 0, 24, 24));
        btn.set_show_hovered(true);
        btn.external_press();
        let _ = btn.take_signals();

        assert!(btn.unregister_item(42));
        assert_eq!(*btn.rect(), CsdRect::default());
        assert!(!btn.external_pressed());
        assert!(!btn.show_hovered());
        assert_eq!(
            btn.take_signals(),
            vec![
                CsdButtonSignal::RectChanged(CsdRect::default()),
                CsdButtonSignal::ExternalPressedChanged(false),
                CsdButtonSignal::ShowHoveredChanged(false),
            ]
        );
    }

    #[test]
    fn external_release_triggers_click_only_when_pressed() {
        let mut btn = CsdButton::new(ButtonType::MaximizeRestore);
        btn.external_release();
        assert!(btn.signals().is_empty());

        btn.external_press();
        btn.external_press(); // idempotent
        btn.external_release();
        assert_eq!(
            btn.take_signals(),
            vec![
                CsdButtonSignal::ExternalPressedChanged(true),
                CsdButtonSignal::ExternalPressedChanged(false),
                CsdButtonSignal::Clicked,
            ]
        );
    }

    #[test]
    fn model_button_at_and_window_action_routing() {
        let mut model = CsdButtonModel::new();
        assert_eq!(model.window_csd_buttons().len(), 3);

        if let Some(min_btn) = model.button_mut(ButtonType::Minimize) {
            min_btn.register_item(CsdRegisteredItem::new(1, true, true));
            min_btn.set_rect(CsdRect::new(0, 0, 30, 24));
        }
        if let Some(max_btn) = model.button_mut(ButtonType::MaximizeRestore) {
            max_btn.register_item(CsdRegisteredItem::new(2, true, true));
            max_btn.set_rect(CsdRect::new(30, 0, 30, 24));
        }
        if let Some(close_btn) = model.button_mut(ButtonType::Close) {
            close_btn.register_item(CsdRegisteredItem::new(3, true, true));
            close_btn.set_rect(CsdRect::new(60, 0, 30, 24));
        }

        assert_eq!(
            model
                .button_at(CsdPointF::new(45.0, 12.0))
                .map(CsdButton::button_type),
            Some(ButtonType::MaximizeRestore)
        );
        assert!(model.button_at(CsdPointF::new(45.0, 1.0)).is_none());

        assert_eq!(
            model.click_button(ButtonType::Minimize),
            Some(CsdWindowRequest::RequestInterfaceMinimized)
        );
        assert_eq!(
            model.click_button(ButtonType::MaximizeRestore),
            Some(CsdWindowRequest::RequestInterfaceMaximized)
        );
        model.set_window_visibility(WindowVisibility::Maximized);
        assert_eq!(
            model.click_button(ButtonType::MaximizeRestore),
            Some(CsdWindowRequest::RequestInterfaceNormal)
        );

        // Also verify external press/release routed via process_button_events.
        if let Some(close_btn) = model.button_at_mut(CsdPointF::new(75.0, 10.0)) {
            close_btn.external_press();
            close_btn.external_release();
        }
        assert_eq!(
            model.process_button_events(),
            vec![CsdWindowRequest::CloseMainWindow]
        );
        assert_eq!(
            model.drain_requests(),
            vec![
                CsdWindowRequest::RequestInterfaceMinimized,
                CsdWindowRequest::RequestInterfaceMaximized,
                CsdWindowRequest::RequestInterfaceNormal,
                CsdWindowRequest::CloseMainWindow,
            ]
        );
    }
}
