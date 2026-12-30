//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/views/VLCCarouselView.h`.
//!
//! Upstream copyright and license provenance:
//! - File: `modules/gui/macosx/views/VLCCarouselView.h` (MacOS X interface module)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Defines the `VLCCarouselView` interface (horizontal item carousel extending
//! `NSCollectionView` with leading item inset, directional scrollability checks,
//! single-item stepping, item activation, and context-menu request hooks).

use std::fmt;

use crate::prelude::*;

/// Sub-point threshold ignored when evaluating scrollability or stepping between items.
pub const VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE: f64 = 1.0;

/// Pure-Rust representation of `NSIndexPath` (`section` + `item`) used by `VLCCarouselView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct CarouselIndexPath {
    pub section: usize,
    pub item: usize,
}

impl CarouselIndexPath {
    /// Creates a new index path for the given `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust representation of pointer/input event metadata (`NSEvent`) passed
/// to [`VLCCarouselView::request_context_menu_for_item_at_index_path`].
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselPointerEvent {
    /// Horizontal pointer coordinate in view/window points.
    pub location_x: f64,
    /// Vertical pointer coordinate in view/window points.
    pub location_y: f64,
    /// Raw platform modifier bitmask (`NSEventModifierFlags`).
    pub modifier_flags: u64,
    /// Event timestamp as a VLC tick (`VlcTick`, microsecond precision).
    pub timestamp: VlcTick,
}

impl CarouselPointerEvent {
    /// Creates a new pointer event descriptor.
    pub const fn new(
        location_x: f64,
        location_y: f64,
        modifier_flags: u64,
        timestamp: VlcTick,
    ) -> Self {
        Self {
            location_x,
            location_y,
            modifier_flags,
            timestamp,
        }
    }
}

/// Horizontal layout geometry for a single collection item inside the carousel.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselItemLayout {
    pub index_path: CarouselIndexPath,
    pub min_x: f64,
    pub width: f64,
}

impl CarouselItemLayout {
    /// Creates a new item layout record.
    pub const fn new(index_path: CarouselIndexPath, min_x: f64, width: f64) -> Self {
        Self {
            index_path,
            min_x,
            width,
        }
    }

    /// Returns the trailing X coordinate (`min_x + width`).
    pub fn max_x(&self) -> f64 {
        self.min_x + self.width
    }
}

/// Scroll viewport and document bounds state modeling the enclosing `NSScrollView`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselScrollMetrics {
    pub visible_origin_x: f64,
    pub viewport_width: f64,
    pub content_min_x: f64,
    pub content_max_x: f64,
    pub content_inset_left: f64,
    pub content_inset_right: f64,
}

impl CarouselScrollMetrics {
    /// Minimum constrained horizontal scroll offset.
    pub fn min_scroll_x(&self) -> f64 {
        self.content_min_x - self.content_inset_left.abs()
    }

    /// Maximum constrained horizontal scroll offset.
    pub fn max_scroll_x(&self) -> f64 {
        let min_x = self.min_scroll_x();
        (self.content_max_x + self.content_inset_right.abs() - self.viewport_width).max(min_x)
    }

    /// Constrains a proposed horizontal offset to the valid scroll bounds.
    pub fn clamp_offset_x(&self, proposed_x: f64) -> f64 {
        if !proposed_x.is_finite() {
            return self.visible_origin_x;
        }
        proposed_x.clamp(self.min_scroll_x(), self.max_scroll_x())
    }
}

/// Subclass / delegate hooks declared on `VLCCarouselView`.
pub trait VLCCarouselViewDelegate {
    /// Called when an item at `index_path` is activated (`activateItemAtIndexPath:`).
    fn activate_item_at_index_path(&mut self, _index_path: CarouselIndexPath) {}

    /// Called when a context menu is requested for `index_path` (`requestContextMenuForItemAtIndexPath:event:`).
    /// Returns `true` if handled, `false` otherwise.
    fn request_context_menu_for_item_at_index_path(
        &mut self,
        _index_path: CarouselIndexPath,
        _event: &CarouselPointerEvent,
    ) -> bool {
        false
    }
}

/// Pure-Rust model of `@interface VLCCarouselView : NSCollectionView`.
pub struct VLCCarouselView {
    /// `@property (nonatomic) CGFloat leadingItemInset;`
    pub leading_item_inset: f64,
    /// Enclosing scroll viewport metrics.
    pub scroll_metrics: CarouselScrollMetrics,
    /// Ordered or unordered item frames in the carousel's collection layout.
    pub items: Vec<CarouselItemLayout>,
    /// Most recently activated index path, if any.
    pub last_activated_index_path: Option<CarouselIndexPath>,
    /// Optional subclass/delegate hook handler.
    delegate: Option<Box<dyn VLCCarouselViewDelegate>>,
}

impl Default for VLCCarouselView {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VLCCarouselView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCCarouselView")
            .field("leading_item_inset", &self.leading_item_inset)
            .field("scroll_metrics", &self.scroll_metrics)
            .field("items_len", &self.items.len())
            .field("last_activated_index_path", &self.last_activated_index_path)
            .field("has_delegate", &self.delegate.is_some())
            .finish()
    }
}

impl VLCCarouselView {
    /// Creates an empty `VLCCarouselView` with default inset and scroll state.
    pub fn new() -> Self {
        Self {
            leading_item_inset: 0.0,
            scroll_metrics: CarouselScrollMetrics::default(),
            items: Vec::new(),
            last_activated_index_path: None,
            delegate: None,
        }
    }

    /// Attaches a subclass/delegate hook implementation.
    pub fn with_delegate(mut self, delegate: Box<dyn VLCCarouselViewDelegate>) -> Self {
        self.delegate = Some(delegate);
        self
    }

    /// Replaces or clears the subclass/delegate hook implementation.
    pub fn set_delegate(&mut self, delegate: Option<Box<dyn VLCCarouselViewDelegate>>) {
        self.delegate = delegate;
    }

    /// Returns `leadingItemInset`.
    pub const fn leading_item_inset(&self) -> f64 {
        self.leading_item_inset
    }

    /// Sets `leadingItemInset`, validating that the value is finite.
    pub fn set_leading_item_inset(&mut self, inset: f64) -> VlcResult<()> {
        if !inset.is_finite() {
            return Err(VlcError::InvalidArg(
                "leading_item_inset must be finite".to_owned(),
            ));
        }
        self.leading_item_inset = inset;
        Ok(())
    }

    /// `@property (nonatomic, readonly) BOOL canScrollBackward;`
    pub fn can_scroll_backward(&self) -> bool {
        self.can_scroll_in_direction(false)
    }

    /// `@property (nonatomic, readonly) BOOL canScrollForward;`
    pub fn can_scroll_forward(&self) -> bool {
        self.can_scroll_in_direction(true)
    }

    /// Checks whether the carousel can scroll in the requested direction (`forward`).
    pub fn can_scroll_in_direction(&self, forward: bool) -> bool {
        if self.items.is_empty()
            || !self.scroll_metrics.viewport_width.is_finite()
            || self.scroll_metrics.viewport_width <= 0.0
            || !self.scroll_metrics.visible_origin_x.is_finite()
        {
            return false;
        }

        let endpoint = if forward {
            self.scroll_metrics.max_scroll_x()
        } else {
            self.scroll_metrics.min_scroll_x()
        };
        let distance = if forward {
            endpoint - self.scroll_metrics.visible_origin_x
        } else {
            self.scroll_metrics.visible_origin_x - endpoint
        };
        distance > VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE
    }

    /// `- (void)scrollByOneItemForward:(BOOL)forward;`
    ///
    /// Advances or rewinds `scroll_metrics.visible_origin_x` by one item alignment
    /// step, or to the scroll edge if remaining content contains no further item starts.
    /// Returns `true` if the visible offset changed.
    pub fn scroll_by_one_item_forward(&mut self, forward: bool) -> bool {
        let Some(target) = self.next_item_scroll_offset(forward) else {
            return false;
        };
        let clamped = self.scroll_metrics.clamp_offset_x(target);
        if (clamped - self.scroll_metrics.visible_origin_x).abs() <= f64::EPSILON {
            return false;
        }
        self.scroll_metrics.visible_origin_x = clamped;
        true
    }

    /// Computes the target horizontal offset for stepping one item in `forward` direction.
    pub fn next_item_scroll_offset(&self, forward: bool) -> Option<f64> {
        if self.scroll_metrics.viewport_width <= 0.0 {
            return None;
        }

        let visible_offset = self.scroll_metrics.visible_origin_x;
        let leading_inset = self.leading_item_inset + self.scroll_metrics.content_inset_left;

        let mut sorted: Vec<CarouselItemLayout> = self.items.clone();
        sorted.sort_by(|a, b| a.min_x.total_cmp(&b.min_x));

        let target_item_offset = if forward {
            sorted.iter().find_map(|item| {
                let item_offset = item.min_x - leading_inset;
                if item_offset > visible_offset + VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE {
                    Some(item_offset)
                } else {
                    None
                }
            })
        } else {
            sorted.iter().rev().find_map(|item| {
                let item_offset = item.min_x - leading_inset;
                if item_offset < visible_offset - VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE {
                    Some(item_offset)
                } else {
                    None
                }
            })
        };

        if let Some(offset) = target_item_offset {
            Some(self.scroll_metrics.clamp_offset_x(offset))
        } else if self.can_scroll_in_direction(forward) {
            let edge = if forward {
                self.scroll_metrics.max_scroll_x()
            } else {
                self.scroll_metrics.min_scroll_x()
            };
            Some(edge)
        } else {
            None
        }
    }

    /// `- (void)activateItemAtIndexPath:(NSIndexPath *)indexPath;`
    pub fn activate_item_at_index_path(&mut self, index_path: CarouselIndexPath) {
        self.last_activated_index_path = Some(index_path);
        if let Some(delegate) = self.delegate.as_mut() {
            delegate.activate_item_at_index_path(index_path);
        }
    }

    /// `- (BOOL)requestContextMenuForItemAtIndexPath:(NSIndexPath *)indexPath event:(NSEvent *)event;`
    pub fn request_context_menu_for_item_at_index_path(
        &mut self,
        index_path: CarouselIndexPath,
        event: &CarouselPointerEvent,
    ) -> bool {
        if let Some(delegate) = self.delegate.as_mut() {
            delegate.request_context_menu_for_item_at_index_path(index_path, event)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingDelegate {
        activated: Vec<CarouselIndexPath>,
        context_requests: Vec<(CarouselIndexPath, f64, f64)>,
        handle_context_menu: bool,
    }

    impl VLCCarouselViewDelegate for RecordingDelegate {
        fn activate_item_at_index_path(&mut self, index_path: CarouselIndexPath) {
            self.activated.push(index_path);
        }

        fn request_context_menu_for_item_at_index_path(
            &mut self,
            index_path: CarouselIndexPath,
            event: &CarouselPointerEvent,
        ) -> bool {
            self.context_requests
                .push((index_path, event.location_x, event.location_y));
            self.handle_context_menu
        }
    }

    fn sample_carousel() -> VLCCarouselView {
        let mut view = VLCCarouselView::new();
        view.leading_item_inset = 16.0;
        view.scroll_metrics = CarouselScrollMetrics {
            visible_origin_x: 0.0,
            viewport_width: 300.0,
            content_min_x: 0.0,
            content_max_x: 680.0,
            content_inset_left: 0.0,
            content_inset_right: 0.0,
        };
        view.items = vec![
            CarouselItemLayout::new(CarouselIndexPath::new(0, 0), 16.0, 200.0),
            CarouselItemLayout::new(CarouselIndexPath::new(0, 1), 232.0, 200.0),
            CarouselItemLayout::new(CarouselIndexPath::new(0, 2), 448.0, 200.0),
        ];
        view
    }

    #[test]
    fn scroll_bounds_and_directional_flags() {
        let mut view = sample_carousel();
        assert!(!view.can_scroll_backward());
        assert!(view.can_scroll_forward());

        view.scroll_metrics.visible_origin_x = 380.0;
        assert!(view.can_scroll_backward());
        assert!(!view.can_scroll_forward());

        view.items.clear();
        assert!(!view.can_scroll_backward());
        assert!(!view.can_scroll_forward());
    }

    #[test]
    fn step_forward_and_backward_by_one_item() {
        let mut view = sample_carousel();

        // First item starts at min_x=16 with leading_item_inset=16 => offset 0.
        // Next item starts at min_x=232 => offset 216.
        assert!(view.scroll_by_one_item_forward(true));
        assert_eq!(view.scroll_metrics.visible_origin_x, 216.0);

        // Next item starts at min_x=448 => offset 432, clamped to max_scroll_x (380).
        assert!(view.scroll_by_one_item_forward(true));
        assert_eq!(view.scroll_metrics.visible_origin_x, 380.0);
        assert!(!view.scroll_by_one_item_forward(true));

        // Step backward from 380 => item 1 at offset 216, then item 0 at offset 0.
        assert!(view.scroll_by_one_item_forward(false));
        assert_eq!(view.scroll_metrics.visible_origin_x, 216.0);
        assert!(view.scroll_by_one_item_forward(false));
        assert_eq!(view.scroll_metrics.visible_origin_x, 0.0);
        assert!(!view.scroll_by_one_item_forward(false));
    }

    #[test]
    fn activate_and_context_menu_hooks_and_inset_validation() {
        let mut view = sample_carousel();
        let target = CarouselIndexPath::new(0, 1);
        let event = CarouselPointerEvent::new(120.0, 48.0, 0, vlc_tick_from_ms(500));

        // Default base behavior returns false for context menu.
        assert!(!view.request_context_menu_for_item_at_index_path(target, &event));
        view.activate_item_at_index_path(target);
        assert_eq!(view.last_activated_index_path, Some(target));

        // With delegate attached, context menu and activation forward properly.
        view.set_delegate(Some(Box::new(RecordingDelegate {
            activated: Vec::new(),
            context_requests: Vec::new(),
            handle_context_menu: true,
        })));
        assert!(view.request_context_menu_for_item_at_index_path(target, &event));
        view.activate_item_at_index_path(CarouselIndexPath::new(0, 2));
        assert_eq!(
            view.last_activated_index_path,
            Some(CarouselIndexPath::new(0, 2))
        );

        assert!(view.set_leading_item_inset(24.0).is_ok());
        assert_eq!(view.leading_item_inset(), 24.0);
        assert!(view.set_leading_item_inset(f64::NAN).is_err());
    }
}
