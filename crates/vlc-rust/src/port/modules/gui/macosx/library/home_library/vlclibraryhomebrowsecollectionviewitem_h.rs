//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeBrowseCollectionViewItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   matching upstream `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.
//!
//! Declares [`VlcLibraryHomeBrowseCollectionViewItem`], the pure-Rust equivalent
//! of `@interface VLCLibraryHomeBrowseCollectionViewItem : NSCollectionViewItem`,
//! together with the inherited AppKit `<Cocoa/Cocoa.h>` [`NsCollectionViewItem`]
//! contract and Cocoa geometry primitives ([`NsPoint`], [`NsSize`], [`NsRect`]).

use std::fmt;

use crate::prelude::*;

/// Objective-C class name matching `@interface VLCLibraryHomeBrowseCollectionViewItem`.
pub const VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_CLASS: &str =
    "VLCLibraryHomeBrowseCollectionViewItem";

/// Objective-C superclass name (`NSCollectionViewItem` from `<Cocoa/Cocoa.h>`).
pub const VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_SUPERCLASS: &str = "NSCollectionViewItem";

/// Pure-Rust representation of AppKit's `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Zero origin point (`NSZeroPoint`).
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of AppKit's `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Zero size (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a size with `(width, height)`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Pure-Rust representation of AppKit's `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    /// Creates a rectangle from an origin and size.
    pub const fn new(origin: NsPoint, size: NsSize) -> Self {
        Self { origin, size }
    }
}

/// Pure-Rust port of AppKit's `NSCollectionViewItemHighlightState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsCollectionViewItemHighlightState {
    /// No highlight applied (`NSCollectionViewItemHighlightNone`).
    #[default]
    None,
    /// Highlighted for pending selection (`NSCollectionViewItemHighlightForSelection`).
    ForSelection,
    /// Highlighted for pending deselection (`NSCollectionViewItemHighlightForDeselection`).
    ForDeselection,
    /// Highlighted as a drag-and-drop target (`NSCollectionViewItemHighlightAsDropTarget`).
    AsDropTarget,
}

/// Pure-Rust state representing the view managed by
/// [`VlcLibraryHomeBrowseCollectionViewItem`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HomeBrowseItemViewState {
    /// Frame rectangle of the item's view (`NSView.frame`).
    pub frame: NsRect,
    /// Media resource locator displayed/activated by the browse card (`mrl`).
    pub mrl: String,
    /// Whether an action target is currently bound (`target != nil`).
    pub has_target: bool,
    /// Whether an action selector is currently bound (`action != NULL`).
    pub has_action: bool,
    /// Whether an owning carousel view reference is currently attached (`carouselView != nil`).
    pub has_carousel_view: bool,
}

impl HomeBrowseItemViewState {
    /// Creates a new view state with the given frame rectangle.
    pub fn with_frame(frame: NsRect) -> Self {
        Self {
            frame,
            mrl: String::new(),
            has_target: false,
            has_action: false,
            has_carousel_view: false,
        }
    }

    /// Resets transient card bindings while preserving view geometry.
    pub fn reset_bindings(&mut self) {
        self.mrl.clear();
        self.has_target = false;
        self.has_action = false;
        self.has_carousel_view = false;
    }
}

/// Pure-Rust interface contract corresponding to AppKit's `NSCollectionViewItem`
/// (`<Cocoa/Cocoa.h>`), inherited by `VLCLibraryHomeBrowseCollectionViewItem`.
pub trait NsCollectionViewItem {
    /// Returns whether the item's view has been loaded (`isViewLoaded`).
    fn is_view_loaded(&self) -> bool;

    /// Instantiates or assigns the item's view (`loadView`).
    fn load_view(&mut self);

    /// Resets item state before the item is dequeued for reuse (`prepareForReuse`).
    fn prepare_for_reuse(&mut self);

    /// Returns whether the collection view item is currently selected (`isSelected`).
    fn is_selected(&self) -> bool;

    /// Updates the selection state (`setSelected:`).
    fn set_selected(&mut self, selected: bool);

    /// Returns the current highlight state (`highlightState`).
    fn highlight_state(&self) -> NsCollectionViewItemHighlightState;

    /// Sets the current highlight state (`setHighlightState:`).
    fn set_highlight_state(&mut self, state: NsCollectionViewItemHighlightState);

    /// Returns the represented object attached to the item (`representedObject`).
    fn represented_object(&self) -> Option<&VlcValue>;

    /// Sets the represented object attached to the item (`setRepresentedObject:`).
    fn set_represented_object(&mut self, object: Option<VlcValue>);
}

/// Pure-Rust port of
/// `@interface VLCLibraryHomeBrowseCollectionViewItem : NSCollectionViewItem`.
///
/// Upstream header declares a minimal `NSCollectionViewItem` subclass under
/// `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` with no additional public
/// `@property` or method declarations beyond those inherited from
/// `NSCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHomeBrowseCollectionViewItem {
    view: Option<HomeBrowseItemViewState>,
    represented_object: Option<VlcValue>,
    selected: bool,
    highlight_state: NsCollectionViewItemHighlightState,
    reuse_count: u64,
}

impl VlcLibraryHomeBrowseCollectionViewItem {
    /// Objective-C runtime class name.
    pub const CLASS_NAME: &'static str = VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_CLASS;

    /// Objective-C runtime superclass name.
    pub const SUPERCLASS_NAME: &'static str =
        VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_SUPERCLASS;

    /// Creates an unloaded, unselected [`VlcLibraryHomeBrowseCollectionViewItem`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a reference to the underlying view, invoking [`Self::load_view`]
    /// first if the view has not yet been loaded (matching `NSViewController.view`).
    pub fn view(&mut self) -> &HomeBrowseItemViewState {
        if self.view.is_none() {
            self.load_view();
        }
        self.view
            .as_ref()
            .expect("load_view always initializes the item view")
    }

    /// Returns a mutable reference to the underlying view, invoking [`Self::load_view`]
    /// first if the view has not yet been loaded.
    pub fn view_mut(&mut self) -> &mut HomeBrowseItemViewState {
        if self.view.is_none() {
            self.load_view();
        }
        self.view
            .as_mut()
            .expect("load_view always initializes the item view")
    }

    /// Returns the loaded view without triggering `load_view` (`viewIfLoaded`).
    pub fn view_if_loaded(&self) -> Option<&HomeBrowseItemViewState> {
        self.view.as_ref()
    }

    /// Replaces or clears the item's view (`setView:`).
    pub fn set_view(&mut self, view: Option<HomeBrowseItemViewState>) {
        self.view = view;
    }

    /// Returns the number of times [`NsCollectionViewItem::prepare_for_reuse`] has run.
    pub fn reuse_count(&self) -> u64 {
        self.reuse_count
    }

    /// Validates that any loaded view carries finite, non-negative frame dimensions.
    pub fn validate(&self) -> VlcResult<()> {
        if let Some(view) = &self.view {
            if !view.frame.size.is_valid() {
                return Err(VlcError::InvalidArg(
                    "collection view item frame size must be finite and non-negative".to_string(),
                ));
            }
        }
        Ok(())
    }
}

impl NsCollectionViewItem for VlcLibraryHomeBrowseCollectionViewItem {
    fn is_view_loaded(&self) -> bool {
        self.view.is_some()
    }

    fn load_view(&mut self) {
        if self.view.is_none() {
            self.view = Some(HomeBrowseItemViewState::with_frame(NsRect::ZERO));
        }
    }

    fn prepare_for_reuse(&mut self) {
        self.selected = false;
        self.highlight_state = NsCollectionViewItemHighlightState::None;
        self.represented_object = None;
        if let Some(view) = &mut self.view {
            view.reset_bindings();
        }
        self.reuse_count = self.reuse_count.saturating_add(1);
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn highlight_state(&self) -> NsCollectionViewItemHighlightState {
        self.highlight_state
    }

    fn set_highlight_state(&mut self, state: NsCollectionViewItemHighlightState) {
        self.highlight_state = state;
    }

    fn represented_object(&self) -> Option<&VlcValue> {
        self.represented_object.as_ref()
    }

    fn set_represented_object(&mut self, object: Option<VlcValue>) {
        self.represented_object = object;
    }
}

impl fmt::Display for VlcLibraryHomeBrowseCollectionViewItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (selected={}, loaded={})",
            Self::CLASS_NAME,
            self.selected,
            self.is_view_loaded()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_class_constants_and_initial_state() {
        assert_eq!(
            VlcLibraryHomeBrowseCollectionViewItem::CLASS_NAME,
            "VLCLibraryHomeBrowseCollectionViewItem"
        );
        assert_eq!(
            VlcLibraryHomeBrowseCollectionViewItem::SUPERCLASS_NAME,
            "NSCollectionViewItem"
        );

        let item = VlcLibraryHomeBrowseCollectionViewItem::new();
        assert!(!item.is_view_loaded());
        assert!(!item.is_selected());
        assert_eq!(
            item.highlight_state(),
            NsCollectionViewItemHighlightState::None
        );
        assert_eq!(item.represented_object(), None);
        assert_eq!(item.reuse_count(), 0);
        assert_eq!(item.validate(), Ok(()));
    }

    #[test]
    fn test_lazy_load_view_and_prepare_for_reuse() {
        let mut item = VlcLibraryHomeBrowseCollectionViewItem::new();
        {
            let view = item.view_mut();
            view.frame = NsRect::new(NsPoint::ZERO, NsSize::new(240.0, 160.0));
            view.mrl = "file:///Users/demo/movie.mkv".to_string();
            view.has_target = true;
            view.has_action = true;
            view.has_carousel_view = true;
        }
        assert!(item.is_view_loaded());

        item.set_selected(true);
        item.set_highlight_state(NsCollectionViewItemHighlightState::ForSelection);
        item.set_represented_object(Some(VlcValue::String("movie.mkv".to_string())));

        item.prepare_for_reuse();

        assert!(!item.is_selected());
        assert_eq!(
            item.highlight_state(),
            NsCollectionViewItemHighlightState::None
        );
        assert_eq!(item.represented_object(), None);
        assert_eq!(item.reuse_count(), 1);

        let view = item.view_if_loaded().expect("view stays loaded on reuse");
        assert_eq!(view.mrl, "");
        assert!(!view.has_target);
        assert!(!view.has_action);
        assert!(!view.has_carousel_view);
        assert_eq!(view.frame.size, NsSize::new(240.0, 160.0));
    }

    #[test]
    fn test_validate_rejects_invalid_frame_dimensions() {
        let mut item = VlcLibraryHomeBrowseCollectionViewItem::new();
        item.set_view(Some(HomeBrowseItemViewState::with_frame(NsRect::new(
            NsPoint::ZERO,
            NsSize::new(-10.0, 100.0),
        ))));
        assert!(matches!(item.validate(), Err(VlcError::InvalidArg(_))));

        item.set_view(Some(HomeBrowseItemViewState::with_frame(NsRect::new(
            NsPoint::ZERO,
            NsSize::new(f64::NAN, 100.0),
        ))));
        assert!(matches!(item.validate(), Err(VlcError::InvalidArg(_))));
    }
}
