//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryDetailView.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryDetailView.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This class can be subclassed to create new supplementary detail views for
//! library views. It provides a consistent background and properties and is not
//! meant to be used directly (`updateRepresentation` must be overridden by
//! subclasses).

use crate::prelude::*;

/// Default height (points) of the pointer arrow drawn on the supplementary detail view.
pub const SUPPLEMENTARY_DETAIL_ARROW_HEIGHT: f64 = 20.0;

/// Default width (points) of the pointer arrow drawn on the supplementary detail view.
pub const SUPPLEMENTARY_DETAIL_ARROW_WIDTH: f64 = 50.0;

/// Default tip radius (points) of the pointer arrow curve.
pub const SUPPLEMENTARY_DETAIL_ARROW_TIP_RADIUS: f64 = 2.5;

/// Default corner radius (points) of the supplementary detail view background.
pub const SUPPLEMENTARY_DETAIL_BACKGROUND_CORNER_RADIUS: f64 = 10.0;

/// Default medium UI spacing (`[VLCUIUnits mediumSpacing]`) used for content inset constraints.
pub const SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING: f64 = 8.0;

/// Collection view scroll axis (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// 2D point in Cocoa view coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPoint {
    pub x: f64,
    pub y: f64,
}

impl VlcPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in Cocoa view coordinates (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_zero(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }
}

/// 2D rectangle in Cocoa view coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcRect {
    pub origin: VlcPoint,
    pub size: VlcSize,
}

impl VlcRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VlcPoint::new(x, y),
            size: VlcSize::new(width, height),
        }
    }

    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn center(self) -> VlcPoint {
        VlcPoint::new(
            self.origin.x + self.size.width * 0.5,
            self.origin.y + self.size.height * 0.5,
        )
    }
}

/// Pure-Rust representation of an Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLayoutConstraint {
    pub identifier: String,
    pub constant: f64,
    pub active: bool,
}

impl VlcLayoutConstraint {
    pub fn new(identifier: impl Into<String>, constant: f64) -> Self {
        Self {
            identifier: identifier.into(),
            constant,
            active: true,
        }
    }

    pub fn set_constant(&mut self, constant: f64) {
        self.constant = constant;
    }
}

/// Pure-Rust representation of `VLCSubScrollView` (`@class VLCSubScrollView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcSubScrollView {
    pub scroll_parent_y: bool,
    pub scroll_parent_x: bool,
    pub scroll_self: bool,
    pub bounds: VlcRect,
}

impl VlcSubScrollView {
    pub fn new() -> Self {
        Self {
            scroll_parent_y: false,
            scroll_parent_x: false,
            scroll_self: true,
            bounds: VlcRect::default(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem` (`@class VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: i64,
    pub item_kind: String,
    pub display_string: String,
    pub detail_string: String,
    pub duration: VlcTick,
    pub metadata: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    pub fn new(
        library_id: i64,
        item_kind: impl Into<String>,
        display_string: impl Into<String>,
        detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            item_kind: item_kind.into(),
            display_string: display_string.into(),
            detail_string: detail_string.into(),
            duration: VLC_TICK_INVALID,
            metadata: VlcMeta::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Pure-Rust representation of a selected collection view item (`NSCollectionViewItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCollectionViewItemHandle {
    pub item_id: u64,
    pub view_frame: VlcRect,
    pub selected: bool,
}

impl VlcCollectionViewItemHandle {
    pub const fn new(item_id: u64, view_frame: VlcRect) -> Self {
        Self {
            item_id,
            view_frame,
            selected: true,
        }
    }
}

/// Pure-Rust representation of an AppKit button configured by
/// `configurePlayButton:enqueueButton:` (`NSButton`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcButtonConfig {
    pub image_name: String,
    pub system_symbol_name: Option<String>,
    pub tool_tip: String,
    pub accessibility_label: String,
}

impl VlcButtonConfig {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Computed background rectangle and pointer-arrow anchor points for
/// vertical (top-arrow) or horizontal (left-arrow) supplementary detail views.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcSupplementaryArrowGeometry {
    pub scroll_direction: VlcCollectionViewScrollDirection,
    pub background_rect: VlcRect,
    pub corner_radius: f64,
    pub arrow_base_start: VlcPoint,
    pub arrow_tip: VlcPoint,
    pub arrow_base_end: VlcPoint,
}

/// Protocol surface corresponding to AppKit's `<NSCollectionViewElement>`.
pub trait VlcCollectionViewElement {
    fn identifier(&self) -> Option<&str>;
    fn prepare_for_reuse(&mut self);
}

/// Subclass behavior hook corresponding to `-updateRepresentation`.
pub trait VlcSupplementaryDetailViewUpdating {
    fn update_representation(
        &mut self,
        view: &VlcLibraryCollectionViewSupplementaryDetailView,
    ) -> VlcResult<()>;
}

/// Base interface for library collection view supplementary detail views
/// (`VLCLibraryCollectionViewSupplementaryDetailView`).
///
/// Mirrors the Objective-C properties and method contracts declared in
/// `VLCLibraryCollectionViewSupplementaryDetailView.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewSupplementaryDetailView {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub selected_item: Option<VlcCollectionViewItemHandle>,
    pub layout_scroll_direction: VlcCollectionViewScrollDirection,
    pub content_view_top_constraint: Option<VlcLayoutConstraint>,
    pub content_view_bottom_constraint: Option<VlcLayoutConstraint>,
    pub content_view_left_constraint: Option<VlcLayoutConstraint>,
    pub content_view_right_constraint: Option<VlcLayoutConstraint>,
    pub internal_scroll_view: Option<VlcSubScrollView>,
    pub bounds: VlcRect,
    pub arrow_size: VlcSize,
    pub medium_spacing: f64,
    pub needs_display: bool,
    pub element_identifier: Option<String>,
}

impl Default for VlcLibraryCollectionViewSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryCollectionViewSupplementaryDetailView {
    /// Creates an unconfigured supplementary detail view with default arrow
    /// geometry and vertical scroll direction.
    pub fn new() -> Self {
        Self {
            represented_item: None,
            selected_item: None,
            layout_scroll_direction: VlcCollectionViewScrollDirection::Vertical,
            content_view_top_constraint: None,
            content_view_bottom_constraint: None,
            content_view_left_constraint: None,
            content_view_right_constraint: None,
            internal_scroll_view: None,
            bounds: VlcRect::default(),
            arrow_size: VlcSize::new(
                SUPPLEMENTARY_DETAIL_ARROW_WIDTH,
                SUPPLEMENTARY_DETAIL_ARROW_HEIGHT,
            ),
            medium_spacing: SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING,
            needs_display: false,
            element_identifier: None,
        }
    }

    /// Creates a supplementary detail view pre-wired with the four content view
    /// layout constraints and an internal [`VlcSubScrollView`].
    pub fn with_default_outlets(bounds: VlcRect) -> Self {
        let mut view = Self::new();
        view.bounds = bounds;
        view.content_view_top_constraint = Some(VlcLayoutConstraint::new(
            "contentViewTopConstraint",
            SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING,
        ));
        view.content_view_bottom_constraint = Some(VlcLayoutConstraint::new(
            "contentViewBottomConstraint",
            SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING,
        ));
        view.content_view_left_constraint = Some(VlcLayoutConstraint::new(
            "contentViewLeftConstraint",
            SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING,
        ));
        view.content_view_right_constraint = Some(VlcLayoutConstraint::new(
            "contentViewRightConstraint",
            SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING,
        ));
        view.internal_scroll_view = Some(VlcSubScrollView::new());
        view.set_layout_scroll_direction(VlcCollectionViewScrollDirection::Vertical);
        view
    }

    /// Returns `true` when all four content-view layout constraints are wired.
    pub fn has_valid_constraint_props(&self) -> bool {
        self.content_view_top_constraint.is_some()
            && self.content_view_bottom_constraint.is_some()
            && self.content_view_left_constraint.is_some()
            && self.content_view_right_constraint.is_some()
    }

    /// Sets `layoutScrollDirection`, updating the content inset constraints to
    /// leave room for the top or left pointer arrow and marking the view for redraw.
    pub fn set_layout_scroll_direction(&mut self, direction: VlcCollectionViewScrollDirection) {
        self.layout_scroll_direction = direction;

        if self.has_valid_constraint_props() {
            let arrow_inset = SUPPLEMENTARY_DETAIL_ARROW_HEIGHT + self.medium_spacing;
            let edge_inset = self.medium_spacing;

            match direction {
                VlcCollectionViewScrollDirection::Vertical => {
                    if let Some(c) = self.content_view_top_constraint.as_mut() {
                        c.set_constant(arrow_inset);
                    }
                    if let Some(c) = self.content_view_bottom_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                    if let Some(c) = self.content_view_left_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                    if let Some(c) = self.content_view_right_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                }
                VlcCollectionViewScrollDirection::Horizontal => {
                    if let Some(c) = self.content_view_top_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                    if let Some(c) = self.content_view_bottom_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                    if let Some(c) = self.content_view_left_constraint.as_mut() {
                        c.set_constant(arrow_inset);
                    }
                    if let Some(c) = self.content_view_right_constraint.as_mut() {
                        c.set_constant(edge_inset);
                    }
                }
            }
        }

        self.needs_display = true;
    }

    /// Configures standard play and enqueue buttons (`-configurePlayButton:enqueueButton:`).
    pub fn configure_play_button_and_enqueue_button(
        &self,
        play_button: &mut VlcButtonConfig,
        enqueue_button: &mut VlcButtonConfig,
    ) {
        play_button.image_name = "VLCPlayTemplate".to_string();
        play_button.system_symbol_name = Some("play.fill".to_string());
        play_button.tool_tip = "Play".to_string();
        play_button.accessibility_label = play_button.tool_tip.clone();

        enqueue_button.image_name = "NSListViewTemplate".to_string();
        enqueue_button.system_symbol_name =
            Some("text.line.last.and.arrowtriangle.forward".to_string());
        enqueue_button.tool_tip = "Append to Play Queue".to_string();
        enqueue_button.accessibility_label = enqueue_button.tool_tip.clone();
    }

    /// Base-class `-updateRepresentation` hook.
    ///
    /// Upstream explicitly raises `doesNotRecognizeSelector:` on the base class
    /// because subclasses are required to override `-updateRepresentation`.
    pub fn update_representation(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VLCLibraryCollectionViewSupplementaryDetailView::update_representation must be overridden by a subclass".to_string(),
        ))
    }

    /// Sets `representedItem` and invokes the subclass updater (`-setRepresentedItem:`).
    pub fn set_represented_item_with<U: VlcSupplementaryDetailViewUpdating>(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        updater: &mut U,
    ) -> VlcResult<()> {
        self.represented_item = represented_item;
        updater.update_representation(self)
    }

    /// Computes the background rectangle and pointer-arrow anchor points from
    /// the current `bounds`, `arrow_size`, `layout_scroll_direction`, and
    /// `selected_item`.
    pub fn compute_arrow_geometry(&self) -> Option<VlcSupplementaryArrowGeometry> {
        let selected = self.selected_item.as_ref()?;
        let effective_arrow = if self.arrow_size.is_zero() {
            VlcSize::new(
                SUPPLEMENTARY_DETAIL_ARROW_WIDTH,
                SUPPLEMENTARY_DETAIL_ARROW_HEIGHT,
            )
        } else {
            self.arrow_size
        };
        let item_center = selected.view_frame.center();

        match self.layout_scroll_direction {
            VlcCollectionViewScrollDirection::Vertical => {
                let background_rect = VlcRect::new(
                    self.bounds.min_x(),
                    self.bounds.min_y(),
                    self.bounds.size.width + 2.0,
                    (self.bounds.size.height - effective_arrow.height).max(0.0),
                );
                let background_top = background_rect.max_y();
                let half_w = effective_arrow.width * 0.5;
                Some(VlcSupplementaryArrowGeometry {
                    scroll_direction: VlcCollectionViewScrollDirection::Vertical,
                    background_rect,
                    corner_radius: SUPPLEMENTARY_DETAIL_BACKGROUND_CORNER_RADIUS,
                    arrow_base_start: VlcPoint::new(item_center.x - half_w, background_top),
                    arrow_tip: VlcPoint::new(
                        item_center.x,
                        background_top + SUPPLEMENTARY_DETAIL_ARROW_HEIGHT - 1.0,
                    ),
                    arrow_base_end: VlcPoint::new(item_center.x + half_w, background_top),
                })
            }
            VlcCollectionViewScrollDirection::Horizontal => {
                let background_rect = VlcRect::new(
                    self.bounds.min_x() + effective_arrow.height,
                    self.bounds.min_y(),
                    (self.bounds.size.width - effective_arrow.height).max(0.0),
                    self.bounds.size.height,
                );
                let background_left = background_rect.min_x();
                let half_w = effective_arrow.width * 0.5;
                Some(VlcSupplementaryArrowGeometry {
                    scroll_direction: VlcCollectionViewScrollDirection::Horizontal,
                    background_rect,
                    corner_radius: SUPPLEMENTARY_DETAIL_BACKGROUND_CORNER_RADIUS,
                    arrow_base_start: VlcPoint::new(background_left, item_center.y + half_w),
                    arrow_tip: VlcPoint::new(
                        background_left - SUPPLEMENTARY_DETAIL_ARROW_HEIGHT + 1.0,
                        item_center.y,
                    ),
                    arrow_base_end: VlcPoint::new(background_left, item_center.y - half_w),
                })
            }
        }
    }
}

impl VlcCollectionViewElement for VlcLibraryCollectionViewSupplementaryDetailView {
    fn identifier(&self) -> Option<&str> {
        self.element_identifier.as_deref()
    }

    fn prepare_for_reuse(&mut self) {
        self.represented_item = None;
        self.selected_item = None;
        self.needs_display = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDetailSubclass {
        updated_ids: Vec<Option<i64>>,
    }

    impl VlcSupplementaryDetailViewUpdating for TestDetailSubclass {
        fn update_representation(
            &mut self,
            view: &VlcLibraryCollectionViewSupplementaryDetailView,
        ) -> VlcResult<()> {
            self.updated_ids
                .push(view.represented_item.as_ref().map(|item| item.library_id));
            Ok(())
        }
    }

    #[test]
    fn configure_play_and_enqueue_buttons_sets_labels_and_symbols() {
        let view = VlcLibraryCollectionViewSupplementaryDetailView::new();
        let mut play = VlcButtonConfig::new();
        let mut enqueue = VlcButtonConfig::new();

        view.configure_play_button_and_enqueue_button(&mut play, &mut enqueue);

        assert_eq!(play.tool_tip, "Play");
        assert_eq!(play.accessibility_label, "Play");
        assert_eq!(play.system_symbol_name.as_deref(), Some("play.fill"));

        assert_eq!(enqueue.tool_tip, "Append to Play Queue");
        assert_eq!(enqueue.accessibility_label, "Append to Play Queue");
        assert_eq!(
            enqueue.system_symbol_name.as_deref(),
            Some("text.line.last.and.arrowtriangle.forward")
        );
    }

    #[test]
    fn layout_scroll_direction_updates_content_view_constraints() {
        let mut view = VlcLibraryCollectionViewSupplementaryDetailView::with_default_outlets(
            VlcRect::new(0.0, 0.0, 600.0, 300.0),
        );
        let expected_arrow_inset =
            SUPPLEMENTARY_DETAIL_ARROW_HEIGHT + SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING;
        let expected_edge_inset = SUPPLEMENTARY_DETAIL_DEFAULT_MEDIUM_SPACING;

        assert_eq!(
            view.content_view_top_constraint
                .as_ref()
                .map(|c| c.constant),
            Some(expected_arrow_inset)
        );
        assert_eq!(
            view.content_view_left_constraint
                .as_ref()
                .map(|c| c.constant),
            Some(expected_edge_inset)
        );

        view.needs_display = false;
        view.set_layout_scroll_direction(VlcCollectionViewScrollDirection::Horizontal);

        assert!(view.needs_display);
        assert_eq!(
            view.content_view_top_constraint
                .as_ref()
                .map(|c| c.constant),
            Some(expected_edge_inset)
        );
        assert_eq!(
            view.content_view_left_constraint
                .as_ref()
                .map(|c| c.constant),
            Some(expected_arrow_inset)
        );
    }

    #[test]
    fn base_update_representation_is_unsupported_and_subclass_receives_item_changes() {
        let mut view = VlcLibraryCollectionViewSupplementaryDetailView::new();
        assert!(matches!(
            view.update_representation(),
            Err(VlcError::Unsupported(_))
        ));

        let mut subclass = TestDetailSubclass {
            updated_ids: Vec::new(),
        };
        let item = VlcLibraryRepresentedItem::new(42, "album", "Kind of Blue", "Miles Davis")
            .with_duration(vlc_tick_from_sec(2740));

        view.set_represented_item_with(Some(item), &mut subclass)
            .expect("subclass update should succeed");
        view.set_represented_item_with(None, &mut subclass)
            .expect("clearing item should succeed");

        assert_eq!(subclass.updated_ids, vec![Some(42), None]);
    }

    #[test]
    fn arrow_geometry_and_prepare_for_reuse_behave_consistently() {
        let mut view = VlcLibraryCollectionViewSupplementaryDetailView::with_default_outlets(
            VlcRect::new(0.0, 0.0, 500.0, 220.0),
        );
        view.element_identifier = Some("VLCLibraryAlbumSupplementaryDetailView".to_string());
        view.selected_item = Some(VlcCollectionViewItemHandle::new(
            7,
            VlcRect::new(100.0, 240.0, 120.0, 120.0),
        ));

        let top_geom = view
            .compute_arrow_geometry()
            .expect("geometry available when selected_item is set");
        assert_eq!(
            top_geom.scroll_direction,
            VlcCollectionViewScrollDirection::Vertical
        );
        assert_eq!(top_geom.background_rect.size.height, 200.0);
        assert_eq!(top_geom.arrow_tip.x, 160.0);
        assert_eq!(top_geom.arrow_tip.y, 219.0);

        view.prepare_for_reuse();
        assert!(view.represented_item.is_none());
        assert!(view.selected_item.is_none());
        assert_eq!(
            view.identifier(),
            Some("VLCLibraryAlbumSupplementaryDetailView")
        );
        assert!(view.compute_arrow_geometry().is_none());
    }
}
