//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionView.m`
//! (and its paired declarations in `VLCLibraryCollectionView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCollectionView.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

/// Notification name posted when the user enlarges library collection view items (`Cmd +`).
///
/// Upstream: `VLCLibraryCollectionViewItemAdjustmentBigger`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER: &str =
    "VLCLibraryCollectionViewItemAdjustmentBigger";

/// Notification name posted when the user shrinks library collection view items (`Cmd -`).
///
/// Upstream: `VLCLibraryCollectionViewItemAdjustmentSmaller`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER: &str =
    "VLCLibraryCollectionViewItemAdjustmentSmaller";

/// UserDefaults key storing the integer row-item-count adjustment offset.
///
/// Upstream: `VLCLibraryCollectionViewItemAdjustmentKey` in `VLCUIUnits`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY: &str =
    "VLCLibraryCollectionViewItemAdjustmentKey";

/// Minimum number of items allowed in a collection view row.
///
/// Upstream: `VLCUIUnits.collectionViewMinItemsInRow`.
pub const COLLECTION_VIEW_MIN_ITEMS_IN_ROW: usize = 2;

/// Minimum width (in points) for a dynamically sized collection view item.
///
/// Upstream: `VLCUIUnits.collectionViewItemMinimumWidth` /
/// `VLCUIUnits.dynamicCollectionViewItemMinimumWidth`.
pub const COLLECTION_VIEW_ITEM_MINIMUM_WIDTH: f64 = 150.0;

/// Maximum reference width (in points) used when computing the base row item count.
///
/// Upstream: `VLCUIUnits.dynamicCollectionViewItemMaximumWidth`.
pub const DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH: f64 = 200.0;

/// Footer text height (in points) added below media item artwork.
///
/// Upstream: `VLCUIUnits.mediaItemCollectionViewItemFooterTextHeight` (`4 + 16 + 4 + 16 + 4`).
pub const MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: f64 = 44.0;

/// Aspect ratio multiplier (`10.0 / 16.0`) for video item artwork.
///
/// Upstream: `VLCUIUnits.videoItemCollectionViewImageViewAspectRatioMultiplier`.
pub const VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;

/// Default inter-item spacing (`VLCUIUnits.largeSpacing`).
pub const DEFAULT_COLLECTION_VIEW_ITEM_SPACING: f64 = 16.0;

/// Aspect ratio mode for library collection view items.
///
/// Upstream: `VLCLibraryCollectionViewItemAspectRatio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem,
    VideoItem,
}

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CollectionViewSize {
    pub width: f64,
    pub height: f64,
}

impl CollectionViewSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Edge insets in points (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CollectionViewEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl CollectionViewEdgeInsets {
    pub const fn uniform(inset: f64) -> Self {
        Self {
            top: inset,
            left: inset,
            bottom: inset,
            right: inset,
        }
    }
}

impl Default for CollectionViewEdgeInsets {
    fn default() -> Self {
        Self::uniform(DEFAULT_COLLECTION_VIEW_ITEM_SPACING)
    }
}

/// Computed item sizing and row capacity for a collection view.
///
/// Upstream: `VLCCollectionViewItemSizing`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CollectionViewItemSizing {
    pub unclamped_row_item_count: isize,
    pub row_item_count: usize,
    pub item_size: CollectionViewSize,
}

/// Flow layout configuration and invalidation tracking for `VLCLibraryCollectionView`.
///
/// Upstream: `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewFlowLayout {
    pub section_inset: CollectionViewEdgeInsets,
    pub minimum_interitem_spacing: f64,
    pub layout_valid: bool,
    pub invalidation_count: u64,
}

impl Default for LibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            section_inset: CollectionViewEdgeInsets::default(),
            minimum_interitem_spacing: DEFAULT_COLLECTION_VIEW_ITEM_SPACING,
            layout_valid: true,
            invalidation_count: 0,
        }
    }
}

impl LibraryCollectionViewFlowLayout {
    pub fn new(section_inset: CollectionViewEdgeInsets, minimum_interitem_spacing: f64) -> Self {
        Self {
            section_inset,
            minimum_interitem_spacing,
            layout_valid: true,
            invalidation_count: 0,
        }
    }

    /// Marks the layout as invalid and records an invalidation pass (`invalidateLayout`).
    pub fn invalidate_layout(&mut self) {
        self.layout_valid = false;
        self.invalidation_count = self.invalidation_count.saturating_add(1);
    }

    /// Computes adjusted item sizing matching
    /// `[VLCUIUnits adjustedItemSizingForCollectionView:withLayout:withItemsAspectRatio:]`.
    pub fn adjusted_item_sizing(
        &self,
        bounds_width: f64,
        items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
        adjustment: isize,
    ) -> VlcResult<CollectionViewItemSizing> {
        if !bounds_width.is_finite() || bounds_width < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "collection view bounds width must be finite and non-negative, got {bounds_width}"
            )));
        }
        if !self.minimum_interitem_spacing.is_finite() || self.minimum_interitem_spacing < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "minimum inter-item spacing must be finite and non-negative, got {}",
                self.minimum_interitem_spacing
            )));
        }

        let inter_item_spacing = self.minimum_interitem_spacing;
        let available_width =
            (bounds_width - (self.section_inset.left + self.section_inset.right)).max(0.0);

        let max_possible_num_items_in_row = (available_width
            / (COLLECTION_VIEW_ITEM_MINIMUM_WIDTH + inter_item_spacing))
            .floor();
        let min_possible_num_items_in_row = (available_width
            / (DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH + inter_item_spacing))
            .ceil()
            .min(max_possible_num_items_in_row);

        let mid_possible_num_items_in_row =
            ((min_possible_num_items_in_row + max_possible_num_items_in_row) / 2.0).round() as isize;

        let unclamped_row_item_count = mid_possible_num_items_in_row.saturating_add(adjustment);
        let row_item_count =
            unclamped_row_item_count.max(COLLECTION_VIEW_MIN_ITEMS_IN_ROW as isize) as usize;

        let row_of_items_width = bounds_width
            - (self.section_inset.left
                + self.section_inset.right
                + (inter_item_spacing * (row_item_count.saturating_sub(1) as f64))
                + 1.0);

        let item_width = (row_of_items_width / (row_item_count as f64)).max(1.0);
        let item_height = match items_aspect_ratio {
            LibraryCollectionViewItemAspectRatio::DefaultItem => {
                item_width + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
            }
            LibraryCollectionViewItemAspectRatio::VideoItem => {
                (item_width * VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER)
                    + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
            }
        };

        Ok(CollectionViewItemSizing {
            unclamped_row_item_count,
            row_item_count,
            item_size: CollectionViewSize::new(item_width, item_height),
        })
    }
}

/// Layout attached to `VlcLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub enum CollectionViewLayout {
    Flow(LibraryCollectionViewFlowLayout),
    Other { invalidation_count: u64 },
}

impl Default for CollectionViewLayout {
    fn default() -> Self {
        Self::Flow(LibraryCollectionViewFlowLayout::default())
    }
}

impl CollectionViewLayout {
    pub fn invalidate_layout(&mut self) {
        match self {
            Self::Flow(flow) => flow.invalidate_layout(),
            Self::Other { invalidation_count } => {
                *invalidation_count = invalidation_count.saturating_add(1);
            }
        }
    }

    pub fn as_flow(&self) -> Option<&LibraryCollectionViewFlowLayout> {
        match self {
            Self::Flow(flow) => Some(flow),
            Self::Other { .. } => None,
        }
    }

    pub fn as_flow_mut(&mut self) -> Option<&mut LibraryCollectionViewFlowLayout> {
        match self {
            Self::Flow(flow) => Some(flow),
            Self::Other { .. } => None,
        }
    }
}

/// Keyboard event passed to `VLCLibraryCollectionView::key_down`.
///
/// Upstream: `NSEvent *`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CollectionViewKeyEvent {
    pub characters_ignoring_modifiers: String,
    pub command_modifier: bool,
}

impl CollectionViewKeyEvent {
    pub fn new(characters_ignoring_modifiers: impl Into<String>, command_modifier: bool) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            command_modifier,
        }
    }
}

/// Delegate metadata exposed by `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibraryCollectionViewDelegateInfo {
    pub items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
}

/// Trait modeling `NSCollectionViewDelegate` / `VLCLibraryCollectionViewDelegate` /
/// `VLCLibraryContainerCollectionViewDelegate` checks in `VLCLibraryCollectionView.m`.
pub trait LibraryCollectionViewDelegate {
    /// Returns `Some(info)` when the delegate is a `VLCLibraryCollectionViewDelegate`
    /// (or subclass such as `VLCLibraryContainerCollectionViewDelegate`).
    fn as_library_delegate(&self) -> Option<LibraryCollectionViewDelegateInfo> {
        None
    }

    /// If the delegate is a `VLCLibraryContainerCollectionViewDelegate`, handles the key event
    /// and returns `Some(handled)`. Returns `None` for non-container delegates.
    fn handle_container_key_down(&mut self, _event: &CollectionViewKeyEvent) -> Option<bool> {
        None
    }
}

/// Standard `VLCLibraryCollectionViewDelegate` implementation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StandardLibraryCollectionViewDelegate {
    pub items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
}

impl StandardLibraryCollectionViewDelegate {
    pub const fn new(items_aspect_ratio: LibraryCollectionViewItemAspectRatio) -> Self {
        Self { items_aspect_ratio }
    }
}

impl LibraryCollectionViewDelegate for StandardLibraryCollectionViewDelegate {
    fn as_library_delegate(&self) -> Option<LibraryCollectionViewDelegateInfo> {
        Some(LibraryCollectionViewDelegateInfo {
            items_aspect_ratio: self.items_aspect_ratio,
        })
    }
}

/// Container `VLCLibraryContainerCollectionViewDelegate` implementation.
pub struct ContainerLibraryCollectionViewDelegate<F>
where
    F: FnMut(&CollectionViewKeyEvent) -> bool,
{
    pub items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
    pub on_key_down: F,
}

impl<F> ContainerLibraryCollectionViewDelegate<F>
where
    F: FnMut(&CollectionViewKeyEvent) -> bool,
{
    pub fn new(items_aspect_ratio: LibraryCollectionViewItemAspectRatio, on_key_down: F) -> Self {
        Self {
            items_aspect_ratio,
            on_key_down,
        }
    }
}

impl<F> LibraryCollectionViewDelegate for ContainerLibraryCollectionViewDelegate<F>
where
    F: FnMut(&CollectionViewKeyEvent) -> bool,
{
    fn as_library_delegate(&self) -> Option<LibraryCollectionViewDelegateInfo> {
        Some(LibraryCollectionViewDelegateInfo {
            items_aspect_ratio: self.items_aspect_ratio,
        })
    }

    fn handle_container_key_down(&mut self, event: &CollectionViewKeyEvent) -> Option<bool> {
        Some((self.on_key_down)(event))
    }
}

/// Non-library delegate used to test fallback to `[super keyDown:]`.
#[derive(Debug, Copy, Clone, Default)]
pub struct UnrelatedCollectionViewDelegate;

impl LibraryCollectionViewDelegate for UnrelatedCollectionViewDelegate {}

/// Minimal `NSUserDefaults` abstraction storing integer preferences.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UserDefaultsStore {
    integers: HashMap<String, isize>,
}

impl UserDefaultsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn integer_for_key(&self, key: &str) -> isize {
        self.integers.get(key).copied().unwrap_or(0)
    }

    pub fn set_integer(&mut self, key: impl Into<String>, value: isize) {
        self.integers.insert(key.into(), value);
    }
}

/// Notification posted to `NSNotificationCenter.defaultCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryNotification {
    pub name: String,
    pub sender_id: usize,
}

/// Minimal `NSNotificationCenter` abstraction recording posted notifications.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NotificationCenter {
    posted: Vec<LibraryNotification>,
}

impl NotificationCenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn post_notification(&mut self, name: impl Into<String>, sender_id: usize) {
        self.posted.push(LibraryNotification {
            name: name.into(),
            sender_id,
        });
    }

    pub fn posted(&self) -> &[LibraryNotification] {
        &self.posted
    }

    pub fn clear(&mut self) {
        self.posted.clear();
    }
}

/// Outcome of `VlcLibraryCollectionView::key_down`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KeyDownOutcome {
    /// Handled directly by `VLCLibraryContainerCollectionViewDelegate`.
    HandledByContainerDelegate,
    /// Passed through to `[super keyDown:event]`.
    ForwardedToSuper,
    /// Ignored because the row item count or item width is already clamped at its limit.
    IgnoredAtBounds,
    /// Enlarged items (`Cmd +`) and updated defaults/notifications/layout.
    AdjustedBigger { new_adjustment: isize },
    /// Shrunk items (`Cmd -`) and updated defaults/notifications/layout.
    AdjustedSmaller { new_adjustment: isize },
}

/// Pure-Rust representation of `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionView {
    pub id: usize,
    pub bounds: CollectionViewSize,
    pub collection_view_layout: CollectionViewLayout,
    pub super_layout_calls: u64,
    pub super_key_down_events: Vec<CollectionViewKeyEvent>,
}

impl VlcLibraryCollectionView {
    pub fn new(id: usize, bounds: CollectionViewSize) -> Self {
        Self {
            id,
            bounds,
            collection_view_layout: CollectionViewLayout::default(),
            super_layout_calls: 0,
            super_key_down_events: Vec::new(),
        }
    }

    /// Ports `-[VLCLibraryCollectionView layout]`.
    ///
    /// Manually invalidates the collection view layout before calling `[super layout]`,
    /// fixing item size calculations not always updating when expected.
    pub fn layout(&mut self) {
        self.collection_view_layout.invalidate_layout();
        if let CollectionViewLayout::Flow(flow) = &mut self.collection_view_layout {
            flow.layout_valid = true;
        }
        self.super_layout_calls = self.super_layout_calls.saturating_add(1);
    }

    /// Ports `-[VLCLibraryCollectionView keyDown:]`.
    pub fn key_down(
        &mut self,
        event: &CollectionViewKeyEvent,
        delegate: Option<&mut dyn LibraryCollectionViewDelegate>,
        defaults: &mut UserDefaultsStore,
        notification_center: &mut NotificationCenter,
    ) -> VlcResult<KeyDownOutcome> {
        let delegate_info = if let Some(del) = delegate {
            if let Some(true) = del.handle_container_key_down(event) {
                return Ok(KeyDownOutcome::HandledByContainerDelegate);
            }
            del.as_library_delegate()
        } else {
            None
        };

        let first_char = event.characters_ignoring_modifiers.chars().next();
        let (flow_layout, library_delegate, key) = match (
            self.collection_view_layout.as_flow(),
            delegate_info,
            event.command_modifier,
            first_char,
        ) {
            (Some(flow), Some(info), true, Some(ch)) if ch == '+' || ch == '-' => {
                (flow, info, ch)
            }
            _ => {
                self.super_key_down_events.push(event.clone());
                return Ok(KeyDownOutcome::ForwardedToSuper);
            }
        };

        let current_adjustment = defaults.integer_for_key(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY);
        let current_row_item_sizing = flow_layout.adjusted_item_sizing(
            self.bounds.width,
            library_delegate.items_aspect_ratio,
            current_adjustment,
        )?;

        if current_row_item_sizing.row_item_count <= COLLECTION_VIEW_MIN_ITEMS_IN_ROW && key == '+' {
            return Ok(KeyDownOutcome::IgnoredAtBounds);
        } else if current_row_item_sizing.item_size.width <= COLLECTION_VIEW_ITEM_MINIMUM_WIDTH
            && key == '-'
        {
            return Ok(KeyDownOutcome::IgnoredAtBounds);
        }

        let mut collection_view_adjustment = current_adjustment;
        let (notification_name, outcome) = if key == '+' {
            collection_view_adjustment = collection_view_adjustment.saturating_sub(1);
            (
                VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER,
                KeyDownOutcome::AdjustedBigger {
                    new_adjustment: collection_view_adjustment,
                },
            )
        } else {
            if current_row_item_sizing.row_item_count == COLLECTION_VIEW_MIN_ITEMS_IN_ROW
                && current_row_item_sizing.unclamped_row_item_count
                    <= COLLECTION_VIEW_MIN_ITEMS_IN_ROW as isize
            {
                // Work around negative clamped adjustments after window shrinking so pressing
                // `Cmd -` immediately steps to `min_items_in_row + 1`.
                let unadjusted_row_count = current_row_item_sizing
                    .unclamped_row_item_count
                    .saturating_sub(collection_view_adjustment);
                collection_view_adjustment = (COLLECTION_VIEW_MIN_ITEMS_IN_ROW as isize)
                    .saturating_sub(unadjusted_row_count)
                    .saturating_add(1);
            } else {
                collection_view_adjustment = collection_view_adjustment.saturating_add(1);
            }
            (
                VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER,
                KeyDownOutcome::AdjustedSmaller {
                    new_adjustment: collection_view_adjustment,
                },
            )
        };

        defaults.set_integer(
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY,
            collection_view_adjustment,
        );
        notification_center.post_notification(notification_name, self.id);
        self.collection_view_layout.invalidate_layout();

        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_invalidates_before_super_layout() {
        let mut view = VlcLibraryCollectionView::new(42, CollectionViewSize::new(900.0, 600.0));
        assert_eq!(view.super_layout_calls, 0);

        view.layout();
        view.layout();

        assert_eq!(view.super_layout_calls, 2);
        let flow = view
            .collection_view_layout
            .as_flow()
            .expect("expected flow layout");
        assert_eq!(flow.invalidation_count, 2);
        assert!(flow.layout_valid);
    }

    #[test]
    fn key_down_delegates_to_container_or_forwards_non_matching_events() {
        let mut view = VlcLibraryCollectionView::new(1, CollectionViewSize::new(1000.0, 600.0));
        let mut defaults = UserDefaultsStore::new();
        let mut notifications = NotificationCenter::new();

        // Container delegate consumes the event first.
        let mut container_delegate = ContainerLibraryCollectionViewDelegate::new(
            LibraryCollectionViewItemAspectRatio::DefaultItem,
            |ev| ev.characters_ignoring_modifiers == "\r",
        );
        let enter_event = CollectionViewKeyEvent::new("\r", false);
        let outcome = view
            .key_down(
                &enter_event,
                Some(&mut container_delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(outcome, KeyDownOutcome::HandledByContainerDelegate);
        assert!(view.super_key_down_events.is_empty());

        // Non-command '+' is forwarded to super.
        let mut std_delegate = StandardLibraryCollectionViewDelegate::new(
            LibraryCollectionViewItemAspectRatio::DefaultItem,
        );
        let plain_plus = CollectionViewKeyEvent::new("+", false);
        let outcome = view
            .key_down(
                &plain_plus,
                Some(&mut std_delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(outcome, KeyDownOutcome::ForwardedToSuper);
        assert_eq!(view.super_key_down_events.len(), 1);

        // Unrelated delegate forwards even with Command modifier.
        let mut unrelated = UnrelatedCollectionViewDelegate;
        let cmd_plus = CollectionViewKeyEvent::new("+", true);
        let outcome = view
            .key_down(
                &cmd_plus,
                Some(&mut unrelated),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(outcome, KeyDownOutcome::ForwardedToSuper);
        assert_eq!(view.super_key_down_events.len(), 2);
    }

    #[test]
    fn command_plus_and_minus_adjust_items_and_post_notifications() {
        let mut view = VlcLibraryCollectionView::new(7, CollectionViewSize::new(1000.0, 600.0));
        let mut defaults = UserDefaultsStore::new();
        let mut notifications = NotificationCenter::new();
        let mut delegate = StandardLibraryCollectionViewDelegate::new(
            LibraryCollectionViewItemAspectRatio::VideoItem,
        );

        let cmd_plus = CollectionViewKeyEvent::new("+", true);
        let outcome = view
            .key_down(
                &cmd_plus,
                Some(&mut delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(
            outcome,
            KeyDownOutcome::AdjustedBigger { new_adjustment: -1 }
        );
        assert_eq!(
            defaults.integer_for_key(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY),
            -1
        );
        assert_eq!(
            notifications.posted(),
            &[LibraryNotification {
                name: VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER.to_string(),
                sender_id: 7,
            }]
        );

        let cmd_minus = CollectionViewKeyEvent::new("-", true);
        let outcome = view
            .key_down(
                &cmd_minus,
                Some(&mut delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(
            outcome,
            KeyDownOutcome::AdjustedSmaller { new_adjustment: 0 }
        );
        assert_eq!(
            defaults.integer_for_key(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY),
            0
        );
        assert_eq!(
            notifications.posted().last().unwrap(),
            &LibraryNotification {
                name: VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER.to_string(),
                sender_id: 7,
            }
        );
        assert_eq!(
            view.collection_view_layout
                .as_flow()
                .expect("flow layout")
                .invalidation_count,
            2
        );
    }

    #[test]
    fn shrinking_from_negative_clamped_adjustment_jumps_to_min_plus_one() {
        // With width=500, section_inset=16+16 -> available=468.
        // maxPossible = floor(468 / 166) = 2, minPossible = min(ceil(468 / 216), 2) = 2 -> mid = 2.
        // Suppose prior adjustment was -3 (clamped at 2 items in row, unclamped = -1).
        let mut view = VlcLibraryCollectionView::new(9, CollectionViewSize::new(500.0, 400.0));
        let mut defaults = UserDefaultsStore::new();
        defaults.set_integer(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY, -3);
        let mut notifications = NotificationCenter::new();
        let mut delegate = StandardLibraryCollectionViewDelegate::new(
            LibraryCollectionViewItemAspectRatio::DefaultItem,
        );

        // Cmd + is clamped because row_item_count == 2.
        let cmd_plus = CollectionViewKeyEvent::new("+", true);
        let plus_outcome = view
            .key_down(
                &cmd_plus,
                Some(&mut delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(plus_outcome, KeyDownOutcome::IgnoredAtBounds);
        assert_eq!(
            defaults.integer_for_key(VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY),
            -3
        );
        assert!(notifications.posted().is_empty());

        // Cmd - jumps adjustment to `2 - (-1 - (-3)) + 1 = 1`, giving 3 items in row immediately.
        let cmd_minus = CollectionViewKeyEvent::new("-", true);
        let minus_outcome = view
            .key_down(
                &cmd_minus,
                Some(&mut delegate),
                &mut defaults,
                &mut notifications,
            )
            .expect("key_down succeeds");
        assert_eq!(
            minus_outcome,
            KeyDownOutcome::AdjustedSmaller { new_adjustment: 1 }
        );
        let sizing = view
            .collection_view_layout
            .as_flow()
            .expect("flow")
            .adjusted_item_sizing(
                view.bounds.width,
                LibraryCollectionViewItemAspectRatio::DefaultItem,
                1,
            )
            .expect("sizing succeeds");
        assert_eq!(sizing.row_item_count, COLLECTION_VIEW_MIN_ITEMS_IN_ROW + 1);
    }
}
