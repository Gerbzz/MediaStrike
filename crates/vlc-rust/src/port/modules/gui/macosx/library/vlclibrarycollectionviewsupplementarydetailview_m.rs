//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryDetailView.m`
//! (and its paired declarations in `VLCLibraryCollectionViewSupplementaryDetailView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryDetailView.m`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Height (in points) of the callout arrow pointing to the selected collection item.
///
/// Upstream: `kArrowHeight = 20.`
pub const K_ARROW_HEIGHT: f64 = 20.0;

/// Width (in points) of the callout arrow base.
///
/// Upstream: `kArrowWidth = 50.`
pub const K_ARROW_WIDTH: f64 = 50.0;

/// Tip control-point offset radius (in points) for rounding the callout arrow tip.
///
/// Upstream: `kArrowTipRadius = 2.5`
pub const K_ARROW_TIP_RADIUS: f64 = 2.5;

/// Corner radius (in points) of the detail view background rounded rectangle.
///
/// Upstream: `kBackgroundCornerRadius = 10.`
pub const K_BACKGROUND_CORNER_RADIUS: f64 = 10.0;

/// Standard medium UI spacing (in points) used for content view edge constraints.
///
/// Upstream: `[VLCUIUnits mediumSpacing]` (`8.0`).
pub const MEDIUM_SPACING: f64 = 8.0;

/// Legacy template image name for the Play button prior to macOS 11 SF Symbols.
pub const VLC_PLAY_TEMPLATE_IMAGE_NAME: &str = "VLCPlayTemplateImage";

/// Legacy AppKit template image name for the Enqueue button prior to macOS 11 SF Symbols.
pub const NS_IMAGE_NAME_LIST_VIEW_TEMPLATE: &str = "NSListViewTemplate";

/// SF Symbol name for the Play button on macOS 11+.
pub const PLAY_SYSTEM_SYMBOL_NAME: &str = "play.fill";

/// SF Symbol name for the Enqueue ("Append to Play Queue") button on macOS 11+.
pub const ENQUEUE_SYSTEM_SYMBOL_NAME: &str = "text.line.last.and.arrowtriangle.forward";

/// Localized tooltip and accessibility label for the Play button.
pub const PLAY_BUTTON_TOOLTIP: &str = "Play";

/// Localized tooltip and accessibility label for the Enqueue button.
pub const ENQUEUE_BUTTON_TOOLTIP: &str = "Append to Play Queue";

/// 2D point in Cocoa view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Creates a point at `(x, y)` (`NSMakePoint`).
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Zero size (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a size (`NSMakeSize`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions match `other` (`NSEqualSizes`).
    pub fn equals(self, other: Self) -> bool {
        self == other
    }
}

/// Axis-aligned rectangle in Cocoa view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    /// Creates a rectangle (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// `NSMinX`
    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    /// `NSMaxX`
    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    /// `NSMinY`
    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    /// `NSMaxY`
    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    /// `NSWidth`
    pub const fn width(self) -> f64 {
        self.size.width
    }

    /// `NSHeight`
    pub const fn height(self) -> f64 {
        self.size.height
    }

    /// Center point of the rectangle.
    pub fn center(self) -> Point {
        Point::new(
            self.min_x() + self.width() / 2.0,
            self.min_y() + self.height() / 2.0,
        )
    }
}

/// Collection view layout scroll direction (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Individual vector path operations recorded on a `BezierPath` (`NSBezierPath`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum BezierPathOp {
    RoundedRect {
        rect: Rect,
        x_radius: f64,
        y_radius: f64,
    },
    MoveTo(Point),
    LineTo(Point),
    CurveTo {
        end: Point,
        control1: Point,
        control2: Point,
    },
    ClosePath,
}

/// Vector path builder mirroring `NSBezierPath` operations used to draw the callout background.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BezierPath {
    ops: Vec<BezierPathOp>,
}

impl BezierPath {
    /// Creates a new path initialized with a rounded rectangle
    /// (`[NSBezierPath bezierPathWithRoundedRect:xRadius:yRadius:]`).
    pub fn with_rounded_rect(rect: Rect, x_radius: f64, y_radius: f64) -> Self {
        Self {
            ops: vec![BezierPathOp::RoundedRect {
                rect,
                x_radius,
                y_radius,
            }],
        }
    }

    /// Moves the current point (`moveToPoint:`).
    pub fn move_to_point(&mut self, point: Point) {
        self.ops.push(BezierPathOp::MoveTo(point));
    }

    /// Appends a straight line segment (`lineToPoint:`).
    pub fn line_to_point(&mut self, point: Point) {
        self.ops.push(BezierPathOp::LineTo(point));
    }

    /// Appends a cubic Bezier curve segment (`curveToPoint:controlPoint1:controlPoint2:`).
    pub fn curve_to_point(&mut self, end: Point, control1: Point, control2: Point) {
        self.ops.push(BezierPathOp::CurveTo {
            end,
            control1,
            control2,
        });
    }

    /// Closes the current subpath (`closePath`).
    pub fn close_path(&mut self) {
        self.ops.push(BezierPathOp::ClosePath);
    }

    /// Returns the recorded path operations in construction order.
    pub fn ops(&self) -> &[BezierPathOp] {
        &self.ops
    }
}

/// Semantic system color role (`NSColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SystemColorRole {
    /// `NSColor.gridColor`
    GridColor,
}

/// Rendered background output produced by `colorBackground:`.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnBackground {
    pub path: BezierPath,
    pub fill_color: SystemColorRole,
    pub stroke_color: SystemColorRole,
}

/// Mutable state of an action button (`NSButton`) configured by the supplementary detail view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailButtonState {
    pub image_name: Option<String>,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
}

/// Single Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutConstraint {
    pub constant: f64,
}

impl LayoutConstraint {
    pub const fn new(constant: f64) -> Self {
        Self { constant }
    }
}

/// Edge layout constraints bounding the detail view's internal content view.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ContentViewConstraints {
    pub top: Option<LayoutConstraint>,
    pub bottom: Option<LayoutConstraint>,
    pub left: Option<LayoutConstraint>,
    pub right: Option<LayoutConstraint>,
}

impl ContentViewConstraints {
    /// Creates a complete set of all four constraints initialized to `0.0`.
    pub const fn all_present() -> Self {
        Self {
            top: Some(LayoutConstraint::new(0.0)),
            bottom: Some(LayoutConstraint::new(0.0)),
            left: Some(LayoutConstraint::new(0.0)),
            right: Some(LayoutConstraint::new(0.0)),
        }
    }

    /// Returns `true` when all four content view constraints are connected (`validConstraintProps`).
    pub const fn all_valid(&self) -> bool {
        self.top.is_some()
            && self.left.is_some()
            && self.right.is_some()
            && self.bottom.is_some()
    }
}

/// Snapshot of the selected `NSCollectionViewItem` whose frame anchors the callout arrow.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SelectedCollectionViewItem {
    pub view_frame: Rect,
}

/// Lightweight model representation assigned to `representedItem` (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryRepresentedItem {
    pub identifier: String,
    pub title: String,
    pub meta: VlcMeta,
}

impl LibraryRepresentedItem {
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Mouse event payload (`NSEvent`) passed to `mouseDown:`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct MouseEvent {
    pub location_in_window: Point,
    pub click_count: usize,
}

/// Event propagation outcome for `mouseDown:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseEventDisposition {
    /// Event was consumed locally and must not propagate to superviews/collection view.
    Consumed,
}

/// Base supplementary detail view for macOS library collection views.
///
/// Subclasses override representation updates; calling `update_representation` on the base
/// implementation without an override returns `VlcError::Unsupported`, mirroring
/// `[self doesNotRecognizeSelector:_cmd]` in upstream `VLCLibraryCollectionViewSupplementaryDetailView.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewSupplementaryDetailView {
    pub bounds: Rect,
    pub arrow_size: Size,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub selected_item: Option<SelectedCollectionViewItem>,
    pub layout_scroll_direction: CollectionViewScrollDirection,
    pub constraints: ContentViewConstraints,
    pub needs_display: bool,
    pub last_drawn_background: Option<DrawnBackground>,
    pub update_representation_count: usize,
}

impl Default for LibraryCollectionViewSupplementaryDetailView {
    fn default() -> Self {
        Self::new(Rect::default())
    }
}

impl LibraryCollectionViewSupplementaryDetailView {
    /// Creates a new supplementary detail view with the given bounds.
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            arrow_size: Size::ZERO,
            represented_item: None,
            selected_item: None,
            layout_scroll_direction: CollectionViewScrollDirection::Vertical,
            constraints: ContentViewConstraints::default(),
            needs_display: false,
            last_drawn_background: None,
            update_representation_count: 0,
        }
    }

    /// Configures the Play and Enqueue buttons with standard images, tooltips, and accessibility labels.
    ///
    /// Upstream: `configurePlayButton:enqueueButton:`.
    /// When `use_macos_11_symbols` is `true`, prefers the macOS 11+ SF Symbol names and falls back
    /// to the legacy template image names if `system_symbols_available` is `false`.
    pub fn configure_play_button_and_enqueue_button(
        &self,
        play_button: &mut DetailButtonState,
        enqueue_button: &mut DetailButtonState,
        use_macos_11_symbols: bool,
        system_symbols_available: bool,
    ) {
        let mut play_image = VLC_PLAY_TEMPLATE_IMAGE_NAME;
        let mut enqueue_image = NS_IMAGE_NAME_LIST_VIEW_TEMPLATE;

        if use_macos_11_symbols && system_symbols_available {
            play_image = PLAY_SYSTEM_SYMBOL_NAME;
            enqueue_image = ENQUEUE_SYSTEM_SYMBOL_NAME;
        }

        play_button.image_name = Some(play_image.to_string());
        play_button.tool_tip = Some(PLAY_BUTTON_TOOLTIP.to_string());
        play_button.accessibility_label = play_button.tool_tip.clone();

        enqueue_button.image_name = Some(enqueue_image.to_string());
        enqueue_button.tool_tip = Some(ENQUEUE_BUTTON_TOOLTIP.to_string());
        enqueue_button.accessibility_label = enqueue_button.tool_tip.clone();
    }

    /// Handles `mouseDown:` by absorbing the event so the collection view does not deselect
    /// the subject item.
    ///
    /// Upstream: `mouseDown:`.
    pub fn mouse_down(&mut self, _event: &MouseEvent) -> MouseEventDisposition {
        // Do not propagate the event as this will lead to subject collection view item being deselected.
        MouseEventDisposition::Consumed
    }

    /// Initializes `_arrowSize` lazily to `(kArrowWidth, kArrowHeight)` if zero and draws the
    /// callout background oriented according to `layout_scroll_direction`.
    ///
    /// Upstream: `drawRect:`.
    pub fn draw_rect(&mut self, _dirty_rect: Rect) -> DrawnBackground {
        if self.arrow_size.equals(Size::ZERO) {
            self.arrow_size = Size::new(K_ARROW_WIDTH, K_ARROW_HEIGHT);
        }

        match self.layout_scroll_direction {
            CollectionViewScrollDirection::Vertical => self.draw_background_with_top_arrow(),
            CollectionViewScrollDirection::Horizontal => self.draw_background_with_left_arrow(),
        }
    }

    /// Builds and colors the rounded background path with a top-pointing arrow centered on
    /// `selected_item` (used when `layout_scroll_direction == Vertical`).
    ///
    /// Upstream: `drawBackgroundWithTopArrow`.
    pub fn draw_background_with_top_arrow(&mut self) -> DrawnBackground {
        let selected_item_frame = self.selected_item.map(|item| item.view_frame).unwrap_or_default();
        let item_center_point = selected_item_frame.center();
        let background_rect = Rect::new(
            self.bounds.min_x(),
            self.bounds.min_y(),
            self.bounds.width() + 2.0,
            self.bounds.height() - self.arrow_size.height,
        );
        let background_top = background_rect.max_y();
        let background_left = background_rect.min_x();

        let arrow_left_point =
            Point::new(item_center_point.x - self.arrow_size.width / 2.0, background_top);
        let arrow_top_point =
            Point::new(item_center_point.x, background_top + K_ARROW_HEIGHT - 1.0);
        let arrow_right_point =
            Point::new(item_center_point.x + self.arrow_size.width / 2.0, background_top);

        let top_left_corner_after_curve =
            Point::new(background_left + K_BACKGROUND_CORNER_RADIUS, background_top);

        let mut background_path = BezierPath::with_rounded_rect(
            background_rect,
            K_BACKGROUND_CORNER_RADIUS,
            K_BACKGROUND_CORNER_RADIUS,
        );

        background_path.move_to_point(top_left_corner_after_curve);
        background_path.line_to_point(arrow_left_point);
        background_path.curve_to_point(
            arrow_top_point,
            Point::new(item_center_point.x - self.arrow_size.width / 6.0, background_top),
            Point::new(
                item_center_point.x - K_ARROW_TIP_RADIUS,
                background_top + self.arrow_size.height,
            ),
        );
        background_path.curve_to_point(
            arrow_right_point,
            Point::new(
                item_center_point.x + K_ARROW_TIP_RADIUS,
                background_top + self.arrow_size.height,
            ),
            Point::new(item_center_point.x + self.arrow_size.width / 6.0, background_top),
        );
        background_path.close_path();

        self.color_background(background_path)
    }

    /// Builds and colors the rounded background path with a left-pointing arrow centered on
    /// `selected_item` (used when `layout_scroll_direction == Horizontal`).
    ///
    /// Upstream: `drawBackgroundWithLeftArrow`.
    pub fn draw_background_with_left_arrow(&mut self) -> DrawnBackground {
        let selected_item_frame = self.selected_item.map(|item| item.view_frame).unwrap_or_default();
        let item_center_point = selected_item_frame.center();
        let background_rect = Rect::new(
            self.bounds.min_x() + self.arrow_size.height,
            self.bounds.min_y(),
            self.bounds.width() - self.arrow_size.height,
            self.bounds.height(),
        );
        let background_bottom = background_rect.min_y();
        let background_left = background_rect.min_x();

        let arrow_bottom_point =
            Point::new(background_left, item_center_point.y + self.arrow_size.width / 2.0);
        let arrow_left_most_point =
            Point::new(background_left - K_ARROW_HEIGHT + 1.0, item_center_point.y);
        let arrow_top_point =
            Point::new(background_left, item_center_point.y - self.arrow_size.width / 2.0);

        let bottom_left_corner_after_curve = Point::new(
            background_left,
            background_bottom + K_BACKGROUND_CORNER_RADIUS,
        );

        let mut background_path = BezierPath::with_rounded_rect(
            background_rect,
            K_BACKGROUND_CORNER_RADIUS,
            K_BACKGROUND_CORNER_RADIUS,
        );

        background_path.move_to_point(bottom_left_corner_after_curve);
        background_path.line_to_point(arrow_bottom_point);
        background_path.curve_to_point(
            arrow_left_most_point,
            Point::new(background_left, item_center_point.y + self.arrow_size.width / 6.0),
            Point::new(
                background_left - self.arrow_size.height,
                item_center_point.y + K_ARROW_TIP_RADIUS,
            ),
        );
        background_path.curve_to_point(
            arrow_top_point,
            Point::new(
                background_left - self.arrow_size.height,
                item_center_point.y - K_ARROW_TIP_RADIUS,
            ),
            Point::new(background_left, item_center_point.y - self.arrow_size.width / 6.0),
        );
        background_path.close_path();

        self.color_background(background_path)
    }

    /// Applies `NSColor.gridColor` fill and stroke to `background_path` and stores the draw record.
    ///
    /// Upstream: `colorBackground:`.
    pub fn color_background(&mut self, background_path: BezierPath) -> DrawnBackground {
        let drawn = DrawnBackground {
            path: background_path,
            fill_color: SystemColorRole::GridColor,
            stroke_color: SystemColorRole::GridColor,
        };
        self.last_drawn_background = Some(drawn.clone());
        drawn
    }

    /// Returns `true` if all four content view layout constraints are connected.
    ///
    /// Upstream: `validConstraintProps`.
    pub const fn valid_constraint_props(&self) -> bool {
        self.constraints.all_valid()
    }

    /// Updates `layout_scroll_direction`, adjusts the inset constraints if all four are connected,
    /// and marks the view as needing display (`needs_display = true`).
    ///
    /// Upstream: `setLayoutScrollDirection:`.
    pub fn set_layout_scroll_direction(&mut self, layout_scroll_direction: CollectionViewScrollDirection) {
        self.layout_scroll_direction = layout_scroll_direction;

        if self.valid_constraint_props() {
            match layout_scroll_direction {
                CollectionViewScrollDirection::Vertical => {
                    if let Some(c) = self.constraints.top.as_mut() {
                        c.constant = K_ARROW_HEIGHT + MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.bottom.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.left.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.right.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                }
                CollectionViewScrollDirection::Horizontal => {
                    if let Some(c) = self.constraints.top.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.bottom.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.left.as_mut() {
                        c.constant = K_ARROW_HEIGHT + MEDIUM_SPACING;
                    }
                    if let Some(c) = self.constraints.right.as_mut() {
                        c.constant = MEDIUM_SPACING;
                    }
                }
            }
        }

        self.needs_display = true;
    }

    /// Abstract method contract matching `[self doesNotRecognizeSelector:_cmd]`.
    ///
    /// Upstream: `updateRepresentation`.
    pub fn update_representation(&self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VLCLibraryCollectionViewSupplementaryDetailView::updateRepresentation must be overridden by a subclass".to_string(),
        ))
    }

    /// Assigns `represented_item` and invokes the representation update callback.
    ///
    /// Upstream: `setRepresentedItem:`. When `updater` is `None`, delegates to the base
    /// `update_representation` contract (which returns `VlcError::Unsupported`).
    pub fn set_represented_item_with<F>(
        &mut self,
        represented_item: Option<LibraryRepresentedItem>,
        updater: Option<F>,
    ) -> VlcResult<()>
    where
        F: FnOnce(&mut Self) -> VlcResult<()>,
    {
        self.represented_item = represented_item;
        match updater {
            Some(f) => {
                self.update_representation_count += 1;
                f(self)
            }
            None => self.update_representation(),
        }
    }

    /// Assigns `represented_item` and invokes the base `update_representation`.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<LibraryRepresentedItem>,
    ) -> VlcResult<()> {
        self.set_represented_item_with::<fn(&mut Self) -> VlcResult<()>>(represented_item, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configure_buttons_prefers_sf_symbols_when_available_and_falls_back_otherwise() {
        let view = LibraryCollectionViewSupplementaryDetailView::default();
        let mut play = DetailButtonState::default();
        let mut enqueue = DetailButtonState::default();

        view.configure_play_button_and_enqueue_button(&mut play, &mut enqueue, true, true);
        assert_eq!(play.image_name.as_deref(), Some(PLAY_SYSTEM_SYMBOL_NAME));
        assert_eq!(play.tool_tip.as_deref(), Some("Play"));
        assert_eq!(play.accessibility_label, play.tool_tip);
        assert_eq!(enqueue.image_name.as_deref(), Some(ENQUEUE_SYSTEM_SYMBOL_NAME));
        assert_eq!(enqueue.tool_tip.as_deref(), Some("Append to Play Queue"));
        assert_eq!(enqueue.accessibility_label, enqueue.tool_tip);

        view.configure_play_button_and_enqueue_button(&mut play, &mut enqueue, true, false);
        assert_eq!(play.image_name.as_deref(), Some(VLC_PLAY_TEMPLATE_IMAGE_NAME));
        assert_eq!(enqueue.image_name.as_deref(), Some(NS_IMAGE_NAME_LIST_VIEW_TEMPLATE));
    }

    #[test]
    fn draw_rect_initializes_arrow_size_and_builds_top_and_left_arrow_paths() {
        let mut view = LibraryCollectionViewSupplementaryDetailView::new(Rect::new(0.0, 0.0, 400.0, 200.0));
        view.selected_item = Some(SelectedCollectionViewItem {
            view_frame: Rect::new(100.0, 50.0, 80.0, 60.0),
        });

        let top_drawn = view.draw_rect(view.bounds);
        assert_eq!(view.arrow_size, Size::new(K_ARROW_WIDTH, K_ARROW_HEIGHT));
        assert_eq!(top_drawn.fill_color, SystemColorRole::GridColor);
        assert_eq!(top_drawn.stroke_color, SystemColorRole::GridColor);
        assert_eq!(
            top_drawn.path.ops(),
            &[
                BezierPathOp::RoundedRect {
                    rect: Rect::new(0.0, 0.0, 402.0, 180.0),
                    x_radius: K_BACKGROUND_CORNER_RADIUS,
                    y_radius: K_BACKGROUND_CORNER_RADIUS,
                },
                BezierPathOp::MoveTo(Point::new(10.0, 180.0)),
                BezierPathOp::LineTo(Point::new(115.0, 180.0)),
                BezierPathOp::CurveTo {
                    end: Point::new(140.0, 199.0),
                    control1: Point::new(140.0 - 50.0 / 6.0, 180.0),
                    control2: Point::new(137.5, 200.0),
                },
                BezierPathOp::CurveTo {
                    end: Point::new(165.0, 180.0),
                    control1: Point::new(142.5, 200.0),
                    control2: Point::new(140.0 + 50.0 / 6.0, 180.0),
                },
                BezierPathOp::ClosePath,
            ]
        );

        view.layout_scroll_direction = CollectionViewScrollDirection::Horizontal;
        let left_drawn = view.draw_rect(view.bounds);
        assert_eq!(
            left_drawn.path.ops(),
            &[
                BezierPathOp::RoundedRect {
                    rect: Rect::new(20.0, 0.0, 380.0, 200.0),
                    x_radius: K_BACKGROUND_CORNER_RADIUS,
                    y_radius: K_BACKGROUND_CORNER_RADIUS,
                },
                BezierPathOp::MoveTo(Point::new(20.0, 10.0)),
                BezierPathOp::LineTo(Point::new(20.0, 105.0)),
                BezierPathOp::CurveTo {
                    end: Point::new(1.0, 80.0),
                    control1: Point::new(20.0, 80.0 + 50.0 / 6.0),
                    control2: Point::new(0.0, 82.5),
                },
                BezierPathOp::CurveTo {
                    end: Point::new(20.0, 55.0),
                    control1: Point::new(0.0, 77.5),
                    control2: Point::new(20.0, 80.0 - 50.0 / 6.0),
                },
                BezierPathOp::ClosePath,
            ]
        );
    }

    #[test]
    fn set_layout_scroll_direction_updates_constraints_only_when_all_four_are_valid() {
        let mut incomplete = LibraryCollectionViewSupplementaryDetailView::default();
        incomplete.constraints.top = Some(LayoutConstraint::new(42.0));
        assert!(!incomplete.valid_constraint_props());
        incomplete.set_layout_scroll_direction(CollectionViewScrollDirection::Horizontal);
        assert!(incomplete.needs_display);
        assert_eq!(incomplete.constraints.top.map(|c| c.constant), Some(42.0));

        let mut view = LibraryCollectionViewSupplementaryDetailView::default();
        view.constraints = ContentViewConstraints::all_present();
        assert!(view.valid_constraint_props());

        view.set_layout_scroll_direction(CollectionViewScrollDirection::Vertical);
        assert_eq!(view.constraints.top.map(|c| c.constant), Some(28.0));
        assert_eq!(view.constraints.bottom.map(|c| c.constant), Some(8.0));
        assert_eq!(view.constraints.left.map(|c| c.constant), Some(8.0));
        assert_eq!(view.constraints.right.map(|c| c.constant), Some(8.0));

        view.set_layout_scroll_direction(CollectionViewScrollDirection::Horizontal);
        assert_eq!(view.constraints.top.map(|c| c.constant), Some(8.0));
        assert_eq!(view.constraints.bottom.map(|c| c.constant), Some(8.0));
        assert_eq!(view.constraints.left.map(|c| c.constant), Some(28.0));
        assert_eq!(view.constraints.right.map(|c| c.constant), Some(8.0));
    }

    #[test]
    fn mouse_down_absorbs_event_and_represented_item_enforces_subclass_contract() {
        let mut view = LibraryCollectionViewSupplementaryDetailView::default();
        assert_eq!(
            view.mouse_down(&MouseEvent {
                location_in_window: Point::new(12.0, 24.0),
                click_count: 1,
            }),
            MouseEventDisposition::Consumed
        );

        let item = LibraryRepresentedItem::new("album-1", "Test Album");
        let err = view
            .set_represented_item(Some(item.clone()))
            .expect_err("base updateRepresentation must require subclass override");
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(view.represented_item, Some(item));

        let item2 = LibraryRepresentedItem::new("album-2", "Second Album");
        let ok = view.set_represented_item_with(
            Some(item2.clone()),
            Some(|v: &mut LibraryCollectionViewSupplementaryDetailView| {
                v.needs_display = true;
                Ok(())
            }),
        );
        assert!(ok.is_ok());
        assert_eq!(view.represented_item, Some(item2));
        assert_eq!(view.update_representation_count, 1);
        assert!(view.needs_display);
    }
}
