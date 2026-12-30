//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_flat.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/controls/ctrl_flat.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with crate-level LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Base abstraction for skins2 "mover controls" and flat image controls (`CtrlFlat`),
//! inheriting from `CtrlGeneric` (`modules/gui/skins2/controls/ctrl_generic.hpp`).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface handle identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Shared boolean skin variable mirroring `VarBool` from `modules/gui/skins2/vars/var_bool.hpp`.
///
/// Used by `CtrlGeneric` / `CtrlFlat` to dynamically control visibility (`m_pVisible`).
#[derive(Debug, Clone)]
pub struct VarBool {
    state: Arc<AtomicBool>,
}

impl VarBool {
    /// Creates a new boolean skin variable with the given initial value.
    pub fn new(initial: bool) -> Self {
        Self {
            state: Arc::new(AtomicBool::new(initial)),
        }
    }

    /// Returns the current boolean value.
    pub fn get(&self) -> bool {
        self.state.load(Ordering::Acquire)
    }

    /// Updates the boolean value.
    pub fn set(&self, value: bool) {
        self.state.store(value, Ordering::Release);
    }
}

impl Default for VarBool {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Layout rectangle / position descriptor mirroring `Position` from
/// `modules/gui/skins2/utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CtrlPosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl CtrlPosition {
    /// Constructs a validated control position rectangle.
    ///
    /// Returns [`VlcError::InvalidArg`] if `width` or `height` is negative.
    pub fn new(left: i32, top: i32, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "control dimensions must be non-negative, got {width}x{height}"
            )));
        }
        Ok(Self {
            left,
            top,
            width,
            height,
        })
    }

    /// Returns `true` if `(x, y)` lies inside `[left, left + width) x [top, top + height)`.
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let right = self.left.saturating_add(self.width);
        let bottom = self.top.saturating_add(self.height);
        x >= self.left && x < right && y >= self.top && y < bottom
    }
}

/// Repaint region queued when a control invokes `CtrlGeneric::notifyLayout()`.
///
/// Negative `width` or `height` signals a full-layout repaint (`-1, -1` upstream default).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DirtyRegion {
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

impl Default for DirtyRegion {
    fn default() -> Self {
        Self {
            width: -1,
            height: -1,
            x_offset: 0,
            y_offset: 0,
        }
    }
}

/// Minimal graphics target abstraction corresponding to `OSGraphics` in `CtrlGeneric::draw()`.
pub trait FlatDrawTarget {
    /// Width of the destination graphics surface in pixels.
    fn width(&self) -> i32;

    /// Height of the destination graphics surface in pixels.
    fn height(&self) -> i32;

    /// Records a blit/draw operation at `(x_dest, y_dest)` of size `(w, h)`.
    fn draw_region(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32);
}

/// Base interface for skins2 controls (`CtrlGeneric` from `ctrl_generic.hpp`).
pub trait CtrlGeneric {
    /// Returns the associated interface context (`getIntf()`), if bound.
    fn get_intf(&self) -> Option<SkinIntfId>;

    /// Handles an incoming UI event on the control (`handleEvent`).
    fn handle_event(&mut self, _event_name: &str) {}

    /// Checks whether `(x, y)` coordinates are inside the control (`mouseOver`).
    fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Draws the control onto `image` at `(x_dest, y_dest, w, h)` (`draw`).
    fn draw(&mut self, image: &mut dyn FlatDrawTarget, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Associates a layout and position with the control (`setLayout`).
    fn set_layout(&mut self, layout_id: usize, position: CtrlPosition);

    /// Detaches the control from its current layout (`unsetLayout`).
    fn unset_layout(&mut self);

    /// Returns the position of the control in its layout, if any (`getPosition`).
    fn get_position(&self) -> Option<&CtrlPosition>;

    /// Returns the tooltip text for this control (`getTooltipText`).
    fn get_tooltip_text(&self) -> String {
        String::new()
    }

    /// Called when the enclosing layout is resized (`onResize`).
    fn on_resize(&mut self) {}

    /// Returns the help text associated with the control (`getHelpText`).
    fn get_help_text(&self) -> &str;

    /// Returns `true` if the control can receive focus (`isFocusable`).
    fn is_focusable(&self) -> bool {
        false
    }

    /// Returns `true` if the control is scrollable (`isScrollable`).
    fn is_scrollable(&self) -> bool {
        false
    }

    /// Returns `true` if the control is currently visible (`isVisible`).
    fn is_visible(&self) -> bool;

    /// Returns the custom RTTI control type name (`getType`).
    fn get_type(&self) -> &str {
        ""
    }
}

/// Protected base state constructed by `CtrlFlat(pIntf, rHelp, pVisible) : CtrlGeneric(pIntf, rHelp, pVisible)`.
///
/// Concrete "mover controls" and image controls embed `CtrlFlatBase` and implement [`CtrlFlat`].
#[derive(Debug, Clone)]
pub struct CtrlFlatBase {
    intf: Option<SkinIntfId>,
    help: String,
    visible: Option<VarBool>,
    layout_id: Option<usize>,
    position: Option<CtrlPosition>,
    pending_dirty: Option<DirtyRegion>,
}

impl CtrlFlatBase {
    /// Constructs a `CtrlFlatBase` mirroring the protected `CtrlFlat` constructor:
    /// `CtrlFlat( intf_thread_t *pIntf, const UString &rHelp, VarBool *pVisible )`.
    ///
    /// When `visible` is `None` (matching upstream `pVisible == NULL`), the control is
    /// unconditionally visible.
    pub fn new(
        intf: Option<SkinIntfId>,
        help: impl Into<String>,
        visible: Option<VarBool>,
    ) -> Self {
        Self {
            intf,
            help: help.into(),
            visible,
            layout_id: None,
            position: None,
            pending_dirty: None,
        }
    }

    /// Returns the owning interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Returns the control's help text (`getHelpText()`).
    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    /// Returns `true` if the control is visible (`isVisible()`).
    ///
    /// If no `VarBool` was provided (`None`), returns `true`.
    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().map_or(true, VarBool::get)
    }

    /// Returns a reference to the optional visibility variable (`m_pVisible`).
    pub const fn visible_var(&self) -> Option<&VarBool> {
        self.visible.as_ref()
    }

    /// Associates this control with a layout identifier and position (`setLayout`).
    pub fn set_layout(&mut self, layout_id: usize, position: CtrlPosition) {
        self.layout_id = Some(layout_id);
        self.position = Some(position);
    }

    /// Clears the associated layout and position (`unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.layout_id = None;
        self.position = None;
    }

    /// Returns the associated layout identifier (`m_pLayout`), if attached.
    pub const fn layout_id(&self) -> Option<usize> {
        self.layout_id
    }

    /// Returns the associated layout position (`getPosition()`).
    pub const fn get_position(&self) -> Option<&CtrlPosition> {
        self.position.as_ref()
    }

    /// Returns `true` if the control is visible, attached to a position, and `(x, y)`
    /// falls inside its layout bounds.
    pub fn hit_test(&self, x: i32, y: i32) -> bool {
        if !self.is_visible() {
            return false;
        }
        self.position.as_ref().is_some_and(|pos| pos.contains(x, y))
    }

    /// Records a layout repaint notification (`notifyLayout`).
    pub fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        self.pending_dirty = Some(DirtyRegion {
            width,
            height,
            x_offset,
            y_offset,
        });
    }

    /// Records a full-window layout repaint notification (`notifyLayout()` default arguments).
    pub fn notify_layout_full(&mut self) {
        self.pending_dirty = Some(DirtyRegion::default());
    }

    /// Takes and clears the pending dirty region, if any.
    pub fn take_dirty_region(&mut self) -> Option<DirtyRegion> {
        self.pending_dirty.take()
    }
}

impl fmt::Display for CtrlFlatBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CtrlFlat(intf={:?}, visible={}, help={:?})",
            self.intf,
            self.is_visible(),
            self.help
        )
    }
}

/// Base trait for "mover controls" and flat image controls (`class CtrlFlat : public CtrlGeneric`).
///
/// Upstream `CtrlFlat` provides the protected base constructor forwarding `(pIntf, rHelp, pVisible)`
/// to `CtrlGeneric` and a virtual destructor, serving as the common supertype for flat controls.
pub trait CtrlFlat: CtrlGeneric {
    /// Returns an immutable reference to the embedded [`CtrlFlatBase`] state.
    fn flat_base(&self) -> &CtrlFlatBase;

    /// Returns a mutable reference to the embedded [`CtrlFlatBase`] state.
    fn flat_base_mut(&mut self) -> &mut CtrlFlatBase;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGraphics {
        width: i32,
        height: i32,
        draws: Vec<(i32, i32, i32, i32)>,
    }

    impl FlatDrawTarget for MockGraphics {
        fn width(&self) -> i32 {
            self.width
        }

        fn height(&self) -> i32 {
            self.height
        }

        fn draw_region(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            self.draws.push((x_dest, y_dest, w, h));
        }
    }

    struct TestFlatControl {
        base: CtrlFlatBase,
        kind: &'static str,
    }

    impl TestFlatControl {
        fn new(intf: Option<SkinIntfId>, help: &str, visible: Option<VarBool>) -> Self {
            Self {
                base: CtrlFlatBase::new(intf, help, visible),
                kind: "flat_test",
            }
        }
    }

    impl CtrlGeneric for TestFlatControl {
        fn get_intf(&self) -> Option<SkinIntfId> {
            self.base.get_intf()
        }

        fn mouse_over(&self, x: i32, y: i32) -> bool {
            self.base.hit_test(x, y)
        }

        fn draw(
            &mut self,
            image: &mut dyn FlatDrawTarget,
            x_dest: i32,
            y_dest: i32,
            w: i32,
            h: i32,
        ) {
            if self.is_visible() {
                image.draw_region(x_dest, y_dest, w, h);
            }
        }

        fn set_layout(&mut self, layout_id: usize, position: CtrlPosition) {
            self.base.set_layout(layout_id, position);
        }

        fn unset_layout(&mut self) {
            self.base.unset_layout();
        }

        fn get_position(&self) -> Option<&CtrlPosition> {
            self.base.get_position()
        }

        fn get_help_text(&self) -> &str {
            self.base.get_help_text()
        }

        fn is_visible(&self) -> bool {
            self.base.is_visible()
        }

        fn get_type(&self) -> &str {
            self.kind
        }
    }

    impl CtrlFlat for TestFlatControl {
        fn flat_base(&self) -> &CtrlFlatBase {
            &self.base
        }

        fn flat_base_mut(&mut self) -> &mut CtrlFlatBase {
            &mut self.base
        }
    }

    #[test]
    fn ctrl_flat_constructor_forwards_intf_help_and_visibility() {
        let always_visible = TestFlatControl::new(Some(SkinIntfId::new(11)), "Move window", None);
        assert_eq!(always_visible.get_intf(), Some(SkinIntfId::new(11)));
        assert_eq!(always_visible.get_help_text(), "Move window");
        assert!(always_visible.is_visible());
        assert!(!always_visible.is_focusable());
        assert!(!always_visible.is_scrollable());
        assert_eq!(always_visible.get_type(), "flat_test");

        let var = VarBool::new(false);
        let toggled = TestFlatControl::new(None, "Image", Some(var.clone()));
        assert!(!toggled.is_visible());
        var.set(true);
        assert!(toggled.is_visible());
    }

    #[test]
    fn ctrl_flat_layout_hit_test_and_draw_contract() {
        let var = VarBool::new(true);
        let mut ctrl = TestFlatControl::new(Some(SkinIntfId::new(3)), "Banner", Some(var.clone()));
        let pos = CtrlPosition::new(10, 20, 100, 40).unwrap();
        ctrl.set_layout(5, pos);

        assert_eq!(ctrl.flat_base().layout_id(), Some(5));
        assert_eq!(ctrl.get_position(), Some(&pos));
        assert!(ctrl.mouse_over(10, 20));
        assert!(ctrl.mouse_over(109, 59));
        assert!(!ctrl.mouse_over(110, 20));
        assert!(!ctrl.mouse_over(10, 60));

        let mut gfx = MockGraphics {
            width: 320,
            height: 240,
            draws: Vec::new(),
        };
        ctrl.draw(&mut gfx, 10, 20, 100, 40);
        assert_eq!(gfx.draws, vec![(10, 20, 100, 40)]);

        var.set(false);
        assert!(!ctrl.mouse_over(15, 25));
        ctrl.draw(&mut gfx, 10, 20, 100, 40);
        assert_eq!(gfx.draws.len(), 1);

        ctrl.unset_layout();
        assert_eq!(ctrl.get_position(), None);
        assert_eq!(ctrl.flat_base().layout_id(), None);
    }

    #[test]
    fn ctrl_position_validation_and_dirty_region_tracking() {
        assert!(CtrlPosition::new(0, 0, -1, 10).is_err());
        assert!(CtrlPosition::new(0, 0, 10, -5).is_err());

        let mut base = CtrlFlatBase::new(None, "", None);
        assert_eq!(base.take_dirty_region(), None);
        base.notify_layout_full();
        assert_eq!(
            base.take_dirty_region(),
            Some(DirtyRegion {
                width: -1,
                height: -1,
                x_offset: 0,
                y_offset: 0,
            })
        );
        assert_eq!(base.take_dirty_region(), None);

        base.notify_layout(64, 32, 4, 8);
        assert_eq!(
            base.take_dirty_region(),
            Some(DirtyRegion {
                width: 64,
                height: 32,
                x_offset: 4,
                y_offset: 8,
            })
        );
    }
}
