//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_layout.hpp`
//! (with layout mechanics from `modules/gui/skins2/src/generic_layout.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/generic_layout.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

#[allow(unused_imports)]
use crate::prelude::*;

/// Minimal rectangular region `(x, y, width, height)` matching skins2 `rect`
/// from `modules/gui/skins2/utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LayoutRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl LayoutRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn are_disjunct(rect1: Self, rect2: Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    pub fn intersect(rect1: Self, rect2: Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Rectangle defined by `(left, top, right, bottom)` matching `SkinsRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn right(&self) -> i32 {
        self.right
    }

    pub const fn bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Control position within its root layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }
}

/// Boolean variable representing the active state of a layout (`VarBoolImpl`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarBoolImpl {
    value: bool,
}

impl VarBoolImpl {
    pub const fn new(value: bool) -> Self {
        Self { value }
    }

    pub const fn is_set(&self) -> bool {
        self.value
    }

    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Anchor attached to a layout (`Anchor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
    pub range: i32,
    pub priority: i32,
    pub tag: String,
}

impl Anchor {
    pub fn new(x: i32, y: i32, range: i32, priority: i32, tag: impl Into<String>) -> Self {
        Self {
            x,
            y,
            range,
            priority,
            tag: tag.into(),
        }
    }
}

/// Offscreen graphics surface interface (`OSGraphics`).
pub trait OsGraphics {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn clear(&mut self, x: i32, y: i32, width: i32, height: i32);
    fn recreate(&mut self, width: i32, height: i32);
}

/// Default in-memory offscreen graphics buffer for `GenericLayout`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LayoutGraphics {
    width: i32,
    height: i32,
    cleared_rects: Vec<LayoutRect>,
}

impl LayoutGraphics {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            cleared_rects: Vec::new(),
        }
    }

    pub fn cleared_rects(&self) -> &[LayoutRect] {
        &self.cleared_rects
    }
}

impl OsGraphics for LayoutGraphics {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn clear(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.cleared_rects.push(LayoutRect::new(x, y, width, height));
    }

    fn recreate(&mut self, width: i32, height: i32) {
        self.width = width.max(0);
        self.height = height.max(0);
        self.cleared_rects.clear();
    }
}

/// Parent window interface (`TopWindow`).
pub trait TopWindow {
    fn left(&self) -> i32;
    fn top(&self) -> i32;
    fn on_control_capture(&mut self, control_id: usize);
    fn on_control_release(&mut self, control_id: usize);
    fn update_shape(&mut self);
    fn invalidate_rect(&mut self, x: i32, y: i32, width: i32, height: i32);
}

/// Control interface (`CtrlGeneric`) managed by a `GenericLayout`.
pub trait SkinControl {
    fn id(&self) -> usize;
    fn control_type(&self) -> &str;
    fn is_visible(&self) -> bool;
    fn position(&self) -> Option<Position>;
    fn set_layout(&mut self, position: Position);
    fn unset_layout(&mut self);
    fn on_resize(&mut self);
    fn draw(&self, graphics: &mut dyn OsGraphics, x: i32, y: i32, width: i32, height: i32);
}

/// Control and its associated layer (`LayeredControl`).
#[derive(Clone)]
pub struct LayeredControl {
    /// Handle to the control.
    pub control: Rc<RefCell<dyn SkinControl>>,
    /// Layer number (controls are kept sorted ascending by layer).
    pub layer: i32,
}

impl LayeredControl {
    pub fn new(control: Rc<RefCell<dyn SkinControl>>, layer: i32) -> Self {
        Self { control, layer }
    }
}

impl fmt::Debug for LayeredControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ctrl = self.control.borrow();
        f.debug_struct("LayeredControl")
            .field("control_id", &ctrl.id())
            .field("control_type", &ctrl.control_type())
            .field("layer", &self.layer)
            .finish()
    }
}

/// Base class for skin layouts (`GenericLayout`).
pub struct GenericLayout {
    window: Option<Rc<RefCell<dyn TopWindow>>>,
    original_width: i32,
    original_height: i32,
    rect: SkinsRect,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    image: Box<dyn OsGraphics>,
    control_list: Vec<LayeredControl>,
    video_controls: Vec<Rc<RefCell<dyn SkinControl>>>,
    anchor_list: Vec<Anchor>,
    visible: bool,
    var_active: VarBoolImpl,
}

impl fmt::Debug for GenericLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GenericLayout")
            .field("has_window", &self.window.is_some())
            .field("original_width", &self.original_width)
            .field("original_height", &self.original_height)
            .field("rect", &self.rect)
            .field("min_width", &self.min_width)
            .field("max_width", &self.max_width)
            .field("min_height", &self.min_height)
            .field("max_height", &self.max_height)
            .field("controls", &self.control_list.len())
            .field("video_controls", &self.video_controls.len())
            .field("anchors", &self.anchor_list.len())
            .field("visible", &self.visible)
            .field("var_active", &self.var_active)
            .finish()
    }
}

impl GenericLayout {
    /// Construct a new `GenericLayout`.
    pub fn new(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> Self {
        Self::with_graphics(
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            Box::new(LayoutGraphics::new(width, height)),
        )
    }

    /// Validated constructor checking layout size bounds.
    pub fn try_new(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> VlcResult<Self> {
        if width < 0 || height < 0 || min_width < 0 || min_height < 0 {
            return Err(VlcError::InvalidArg(
                "layout dimensions and minimums must be non-negative".to_string(),
            ));
        }
        if (max_width >= 0 && min_width > max_width)
            || (max_height >= 0 && min_height > max_height)
        {
            return Err(VlcError::InvalidArg(
                "minimum layout size exceeds maximum".to_string(),
            ));
        }
        Ok(Self::new(
            width, height, min_width, max_width, min_height, max_height,
        ))
    }

    /// Construct a `GenericLayout` with a custom `OsGraphics` implementation.
    pub fn with_graphics(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
        image: Box<dyn OsGraphics>,
    ) -> Self {
        Self {
            window: None,
            original_width: width,
            original_height: height,
            rect: SkinsRect::new(0, 0, width, height),
            min_width,
            max_width,
            min_height,
            max_height,
            image,
            control_list: Vec::new(),
            video_controls: Vec::new(),
            anchor_list: Vec::new(),
            visible: false,
            var_active: VarBoolImpl::new(false),
        }
    }

    /// Attach the layout to a window.
    pub fn set_window(&mut self, window: Option<Rc<RefCell<dyn TopWindow>>>) {
        self.window = window;
    }

    /// Get the associated window, if any.
    pub fn window(&self) -> Option<&Rc<RefCell<dyn TopWindow>>> {
        self.window.as_ref()
    }

    /// Forward mouse capture from a control to the parent window.
    pub fn on_control_capture(&self, control: &dyn SkinControl) {
        if let Some(window) = &self.window {
            window.borrow_mut().on_control_capture(control.id());
        }
    }

    /// Forward mouse release from a control to the parent window.
    pub fn on_control_release(&self, control: &dyn SkinControl) {
        if let Some(window) = &self.window {
            window.borrow_mut().on_control_release(control.id());
        }
    }

    /// Refresh the entire layout.
    pub fn refresh_all(&mut self) {
        self.refresh_rect(0, 0, self.rect.width(), self.rect.height());
    }

    /// Refresh a rectangular portion of the layout.
    pub fn refresh_rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.refresh_rect_with_active(x, y, width, height, None);
    }

    fn refresh_rect_with_active(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        active_control: Option<&dyn SkinControl>,
    ) {
        if !self.visible {
            return;
        }

        self.image.clear(x, y, width, height);

        for layered in &self.control_list {
            if let Ok(ctrl) = layered.control.try_borrow() {
                if ctrl.is_visible() {
                    ctrl.draw(self.image.as_mut(), x, y, width, height);
                }
            } else if let Some(ctrl) = active_control {
                if ctrl.is_visible() {
                    ctrl.draw(self.image.as_mut(), x, y, width, height);
                }
            }
        }

        if let Some(window) = &self.window {
            let mut win = window.borrow_mut();
            win.update_shape();
            win.invalidate_rect(x, y, width, height);
        }
    }

    /// Get the image of the layout.
    pub fn image(&self) -> &dyn OsGraphics {
        self.image.as_ref()
    }

    /// Get a mutable reference to the image of the layout.
    pub fn image_mut(&mut self) -> &mut dyn OsGraphics {
        self.image.as_mut()
    }

    /// Screen-relative left coordinate of the associated window (0 if unattached).
    pub fn left(&self) -> i32 {
        self.window.as_ref().map_or(0, |w| w.borrow().left())
    }

    /// Screen-relative top coordinate of the associated window (0 if unattached).
    pub fn top(&self) -> i32 {
        self.window.as_ref().map_or(0, |w| w.borrow().top())
    }

    pub const fn original_width(&self) -> i32 {
        self.original_width
    }

    pub const fn original_height(&self) -> i32 {
        self.original_height
    }

    pub const fn width(&self) -> i32 {
        self.rect.width()
    }

    pub const fn height(&self) -> i32 {
        self.rect.height()
    }

    pub const fn rect(&self) -> &SkinsRect {
        &self.rect
    }

    pub const fn min_width(&self) -> i32 {
        self.min_width
    }

    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    pub const fn min_height(&self) -> i32 {
        self.min_height
    }

    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Resize the layout, recreating its backing image and notifying controls.
    pub fn resize(&mut self, width: i32, height: i32) {
        if width == self.rect.width() && height == self.rect.height() {
            return;
        }

        self.rect = SkinsRect::new(0, 0, width, height);
        self.image.recreate(width, height);

        for layered in &self.control_list {
            layered.control.borrow_mut().on_resize();
        }
    }

    /// Determine whether two layouts share identical original and min/max size constraints.
    pub const fn is_tightly_coupled_with(&self, other: &GenericLayout) -> bool {
        self.original_width == other.original_width
            && self.original_height == other.original_height
            && self.min_width == other.min_width
            && self.max_width == other.max_width
            && self.min_height == other.min_height
            && self.max_height == other.max_height
    }

    /// Getter for layout visibility.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Add a control to the layout at the given position and layer, keeping
    /// controls sorted in ascending layer order (preserving insertion order within a layer).
    pub fn add_control(
        &mut self,
        control: Rc<RefCell<dyn SkinControl>>,
        position: Position,
        layer: i32,
    ) {
        let is_video = {
            let mut ctrl = control.borrow_mut();
            ctrl.set_layout(position);
            ctrl.control_type() == "video"
        };

        let insert_idx = self
            .control_list
            .iter()
            .position(|existing| layer < existing.layer)
            .unwrap_or(self.control_list.len());
        self.control_list
            .insert(insert_idx, LayeredControl::new(Rc::clone(&control), layer));

        if is_video
            && !self
                .video_controls
                .iter()
                .any(|existing| Rc::ptr_eq(existing, &control))
        {
            self.video_controls.push(control);
        }
    }

    /// Get the list of controls in this layout, ordered by layer.
    pub fn control_list(&self) -> &[LayeredControl] {
        &self.control_list
    }

    /// Get the registered video controls in this layout.
    pub fn video_controls(&self) -> &[Rc<RefCell<dyn SkinControl>>] {
        &self.video_controls
    }

    /// Called by a control when its image has changed.
    pub fn on_control_update(
        &mut self,
        control: &dyn SkinControl,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        if !self.visible {
            return;
        }

        if width > 0 && height > 0 {
            if let Some(pos) = control.position() {
                let region = LayoutRect::new(
                    pos.left() + x_offset,
                    pos.top() + y_offset,
                    width,
                    height,
                );
                let layout = LayoutRect::new(0, 0, self.rect.width(), self.rect.height());
                if let Some(inter) = LayoutRect::intersect(layout, region) {
                    self.refresh_rect_with_active(
                        inter.x,
                        inter.y,
                        inter.width,
                        inter.height,
                        Some(control),
                    );
                }
            }
        }
    }

    /// Get the list of anchors of this layout.
    pub fn anchor_list(&self) -> &[Anchor] {
        &self.anchor_list
    }

    /// Add an anchor to this layout.
    pub fn add_anchor(&mut self, anchor: Anchor) {
        self.anchor_list.push(anchor);
    }

    /// Called when the layout is shown.
    pub fn on_show(&mut self) {
        self.visible = true;
        self.refresh_all();
    }

    /// Called when the layout is hidden.
    pub fn on_hide(&mut self) {
        self.visible = false;
    }

    /// Access the "active layout" boolean variable.
    pub const fn active_var(&self) -> &VarBoolImpl {
        &self.var_active
    }

    /// Mutably access the "active layout" boolean variable.
    pub fn active_var_mut(&mut self) -> &mut VarBoolImpl {
        &mut self.var_active
    }
}

impl Drop for GenericLayout {
    fn drop(&mut self) {
        for layered in &self.control_list {
            layered.control.borrow_mut().unset_layout();
        }
    }
}

/// Reference-counted pointer to a `GenericLayout` (`GenericLayoutPtr`).
pub type GenericLayoutPtr = Rc<RefCell<GenericLayout>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWindow {
        left: i32,
        top: i32,
        captured: Vec<usize>,
        released: Vec<usize>,
        shape_updates: usize,
        invalidated: Vec<LayoutRect>,
    }

    impl TopWindow for MockWindow {
        fn left(&self) -> i32 {
            self.left
        }

        fn top(&self) -> i32 {
            self.top
        }

        fn on_control_capture(&mut self, control_id: usize) {
            self.captured.push(control_id);
        }

        fn on_control_release(&mut self, control_id: usize) {
            self.released.push(control_id);
        }

        fn update_shape(&mut self) {
            self.shape_updates += 1;
        }

        fn invalidate_rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
            self.invalidated
                .push(LayoutRect::new(x, y, width, height));
        }
    }

    struct MockControl {
        id: usize,
        kind: &'static str,
        visible: bool,
        position: Option<Position>,
        resize_count: usize,
        drawn: RefCell<Vec<LayoutRect>>,
        unset_count: usize,
    }

    impl MockControl {
        fn new(id: usize, kind: &'static str, visible: bool) -> Rc<RefCell<Self>> {
            Rc::new(RefCell::new(Self {
                id,
                kind,
                visible,
                position: None,
                resize_count: 0,
                drawn: RefCell::new(Vec::new()),
                unset_count: 0,
            }))
        }
    }

    impl SkinControl for MockControl {
        fn id(&self) -> usize {
            self.id
        }

        fn control_type(&self) -> &str {
            self.kind
        }

        fn is_visible(&self) -> bool {
            self.visible
        }

        fn position(&self) -> Option<Position> {
            self.position
        }

        fn set_layout(&mut self, position: Position) {
            self.position = Some(position);
        }

        fn unset_layout(&mut self) {
            self.position = None;
            self.unset_count += 1;
        }

        fn on_resize(&mut self) {
            self.resize_count += 1;
        }

        fn draw(
            &self,
            _graphics: &mut dyn OsGraphics,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
        ) {
            self.drawn.borrow_mut().push(LayoutRect::new(x, y, width, height));
        }
    }

    #[test]
    fn control_layer_ordering_and_video_tracking() {
        let mut layout = GenericLayout::new(400, 300, 200, 800, 150, 600);
        let c1 = MockControl::new(1, "button", true);
        let c2 = MockControl::new(2, "video", true);
        let c3 = MockControl::new(3, "text", true);
        let c4 = MockControl::new(4, "slider", false);

        layout.add_control(c1.clone(), Position::new(10, 10, 20, 20), 5);
        layout.add_control(c2.clone(), Position::new(0, 0, 100, 100), 1);
        layout.add_control(c3.clone(), Position::new(20, 20, 50, 15), 5);
        layout.add_control(c4.clone(), Position::new(5, 5, 30, 10), 2);

        let order: Vec<(usize, i32)> = layout
            .control_list()
            .iter()
            .map(|lc| (lc.control.borrow().id(), lc.layer))
            .collect();
        assert_eq!(order, vec![(2, 1), (4, 2), (1, 5), (3, 5)]);
        assert_eq!(layout.video_controls().len(), 1);
        assert_eq!(layout.video_controls()[0].borrow().id(), 2);
    }

    #[test]
    fn show_refresh_and_clipped_control_update() {
        let win = Rc::new(RefCell::new(MockWindow {
            left: 50,
            top: 80,
            ..Default::default()
        }));
        let mut layout = GenericLayout::new(200, 100, 100, 400, 50, 200);
        layout.set_window(Some(win.clone()));
        assert_eq!(layout.left(), 50);
        assert_eq!(layout.top(), 80);

        let ctrl = MockControl::new(7, "button", true);
        layout.add_control(ctrl.clone(), Position::new(180, 90, 40, 20), 0);

        // Hidden layout ignores updates and refreshes.
        layout.on_control_update(&*ctrl.borrow(), 30, 20, 0, 0);
        assert!(win.borrow().invalidated.is_empty());

        // Showing layout refreshes entire rect.
        layout.on_show();
        assert!(layout.is_visible());
        assert_eq!(win.borrow().shape_updates, 1);
        assert_eq!(
            win.borrow().invalidated,
            vec![LayoutRect::new(0, 0, 200, 100)]
        );
        assert_eq!(
            *ctrl.borrow().drawn.borrow(),
            vec![LayoutRect::new(0, 0, 200, 100)]
        );

        // Partial control update extending outside layout is clipped to (180, 90, 20, 10).
        layout.on_control_update(&*ctrl.borrow(), 30, 20, 0, 0);
        assert_eq!(
            win.borrow().invalidated.last().copied(),
            Some(LayoutRect::new(180, 90, 20, 10))
        );

        layout.on_hide();
        assert!(!layout.is_visible());
    }

    #[test]
    fn resize_and_tight_coupling_and_drop_cleanup() {
        let ctrl = MockControl::new(9, "panel", true);
        let a = GenericLayout::new(320, 240, 160, 640, 120, 480);
        let b = GenericLayout::new(320, 240, 160, 640, 120, 480);
        let c = GenericLayout::new(320, 240, 160, 800, 120, 480);
        assert!(a.is_tightly_coupled_with(&b));
        assert!(!a.is_tightly_coupled_with(&c));

        {
            let mut layout = GenericLayout::try_new(320, 240, 160, 640, 120, 480).unwrap();
            layout.add_control(ctrl.clone(), Position::new(0, 0, 320, 240), 0);

            // Same size resize is a no-op.
            layout.resize(320, 240);
            assert_eq!(ctrl.borrow().resize_count, 0);

            // Real resize updates rect, backing image, and notifies controls.
            layout.resize(500, 360);
            assert_eq!(layout.width(), 500);
            assert_eq!(layout.height(), 360);
            assert_eq!(layout.image().width(), 500);
            assert_eq!(layout.image().height(), 360);
            assert_eq!(ctrl.borrow().resize_count, 1);
        }

        // Dropping layout unsets layout on all attached controls.
        assert_eq!(ctrl.borrow().unset_count, 1);
        assert!(ctrl.borrow().position().is_none());
    }

    #[test]
    fn try_new_rejects_invalid_bounds() {
        assert!(GenericLayout::try_new(-1, 100, 0, 200, 0, 200).is_err());
        assert!(GenericLayout::try_new(100, 100, 150, 100, 0, 200).is_err());
    }
}
