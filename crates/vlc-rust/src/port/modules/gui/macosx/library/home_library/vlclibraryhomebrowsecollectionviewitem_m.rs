//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeBrowseCollectionViewItem.m`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later compatibility for MediaStrike `vlc-rust`).

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Compact library card width from `VLCUIUnits.libraryCompactCardSize` (`200.`).
pub const LIBRARY_COMPACT_CARD_WIDTH: f64 = 200.0;

/// Compact library card height from `VLCUIUnits.libraryCompactCardSize` (`72.`).
pub const LIBRARY_COMPACT_CARD_HEIGHT: f64 = 72.0;

/// Origin point corresponding to Cocoa's `NSZeroPoint`.
pub const NS_ZERO_POINT: VlcUiPoint = VlcUiPoint { x: 0.0, y: 0.0 };

/// Card dimensions corresponding to `VLCUIUnits.libraryCompactCardSize`.
pub const LIBRARY_COMPACT_CARD_SIZE: VlcUiSize = VlcUiSize {
    width: LIBRARY_COMPACT_CARD_WIDTH,
    height: LIBRARY_COMPACT_CARD_HEIGHT,
};

/// 2D point mirroring Cocoa's `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcUiPoint {
    pub x: f64,
    pub y: f64,
}

/// 2D size mirroring Cocoa's `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcUiSize {
    pub width: f64,
    pub height: f64,
}

/// 2D rectangle mirroring Cocoa's `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcUiRect {
    pub origin: VlcUiPoint,
    pub size: VlcUiSize,
}

impl VlcUiRect {
    /// Constructs a rectangle from an origin point and size.
    pub const fn new(origin: VlcUiPoint, size: VlcUiSize) -> Self {
        Self { origin, size }
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewBrowseCarouselItemView`.
///
/// Mirrors the view properties initialized and reset by
/// `VLCLibraryHomeBrowseCollectionViewItem`:
/// - `frame` (from `initWithFrame:`)
/// - `mrl` (`NSString *`, reset to `""`)
/// - `subtitle` (read-only `NSString *`)
/// - `target` (`NSControl` target handle, reset to `nil`)
/// - `action` (`NSControl` selector name, reset to `NULL`)
/// - `carouselView` (weak reference handle to `VLCCarouselView`, reset to `nil`)
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHomeViewBrowseCarouselItemView {
    pub frame: VlcUiRect,
    pub mrl: String,
    subtitle: String,
    pub target: Option<usize>,
    pub action: Option<String>,
    pub carousel_view: Option<usize>,
}

impl VlcLibraryHomeViewBrowseCarouselItemView {
    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselItemView initWithFrame:]`.
    pub fn init_with_frame(frame: VlcUiRect) -> Self {
        Self {
            frame,
            mrl: String::new(),
            subtitle: String::new(),
            target: None,
            action: None,
            carousel_view: None,
        }
    }

    /// Read-only accessor matching `@property (nonatomic, readonly, copy) NSString *subtitle`.
    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }

    /// Resets the reusable control/card properties as done in `prepareForReuse`.
    pub fn reset_for_reuse(&mut self) {
        self.mrl.clear();
        self.target = None;
        self.action = None;
        self.carousel_view = None;
    }
}

/// Pure-Rust port of `VLCLibraryHomeBrowseCollectionViewItem` (`NSCollectionViewItem` subclass).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHomeBrowseCollectionViewItem {
    pub view: Option<VlcLibraryHomeViewBrowseCarouselItemView>,
    pub represented_object: Option<VlcValue>,
    pub selected: bool,
}

impl VlcLibraryHomeBrowseCollectionViewItem {
    /// Creates an unloaded collection view item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a collection view item and immediately invokes `load_view`.
    pub fn with_loaded_view() -> Self {
        let mut item = Self::new();
        item.load_view();
        item
    }

    /// Returns `true` if `load_view` has populated `self.view`.
    pub fn is_view_loaded(&self) -> bool {
        self.view.is_some()
    }

    /// Returns a shared reference to the loaded carousel item view.
    pub fn view(&self) -> VlcResult<&VlcLibraryHomeViewBrowseCarouselItemView> {
        self.view.as_ref().ok_or(VlcError::NoObj)
    }

    /// Returns a mutable reference to the loaded carousel item view.
    pub fn view_mut(&mut self) -> VlcResult<&mut VlcLibraryHomeViewBrowseCarouselItemView> {
        self.view.as_mut().ok_or(VlcError::NoObj)
    }

    /// Mirrors `-[VLCLibraryHomeBrowseCollectionViewItem loadView]`:
    /// initializes `self.view` with `NSZeroPoint` and `VLCUIUnits.libraryCompactCardSize`.
    pub fn load_view(&mut self) {
        let frame = VlcUiRect::new(NS_ZERO_POINT, LIBRARY_COMPACT_CARD_SIZE);
        self.view = Some(VlcLibraryHomeViewBrowseCarouselItemView::init_with_frame(frame));
    }

    /// Mirrors `-[VLCLibraryHomeBrowseCollectionViewItem prepareForReuse]`:
    /// resets superclass collection-item state, clears `representedObject`, and resets
    /// the card view's `mrl`, `target`, `action`, and `carouselView`.
    pub fn prepare_for_reuse(&mut self) {
        // [super prepareForReuse]
        self.selected = false;
        self.represented_object = None;

        if let Some(card) = self.view.as_mut() {
            card.reset_for_reuse();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_view_sets_compact_card_frame() {
        let mut item = VlcLibraryHomeBrowseCollectionViewItem::new();
        assert!(!item.is_view_loaded());
        assert_eq!(item.view(), Err(VlcError::NoObj));

        item.load_view();
        let card = item.view().expect("view should be loaded");
        assert_eq!(card.frame.origin, NS_ZERO_POINT);
        assert_eq!(card.frame.size, LIBRARY_COMPACT_CARD_SIZE);
        assert_eq!(card.frame.size.width, 200.0);
        assert_eq!(card.frame.size.height, 72.0);
        assert_eq!(card.mrl, "");
        assert_eq!(card.subtitle(), "");
        assert_eq!(card.target, None);
        assert_eq!(card.action, None);
        assert_eq!(card.carousel_view, None);
    }

    #[test]
    fn prepare_for_reuse_clears_item_and_card_fields() {
        let mut item = VlcLibraryHomeBrowseCollectionViewItem::with_loaded_view();
        item.selected = true;
        item.represented_object = Some(VlcValue::String("media-item-42".to_owned()));

        let card = item.view_mut().expect("view should be loaded");
        card.mrl = "file:///Users/vlc/Movies/sample.mkv".to_owned();
        card.target = Some(101);
        card.action = Some("playMediaItem:".to_owned());
        card.carousel_view = Some(7);

        item.prepare_for_reuse();

        assert!(!item.selected);
        assert_eq!(item.represented_object, None);
        let card = item.view().expect("view remains attached after reuse prep");
        assert_eq!(card.mrl, "");
        assert_eq!(card.target, None);
        assert_eq!(card.action, None);
        assert_eq!(card.carousel_view, None);
        assert_eq!(card.frame.size, LIBRARY_COMPACT_CARD_SIZE);
    }

    #[test]
    fn prepare_for_reuse_without_loaded_view_is_safe_noop() {
        let mut item = VlcLibraryHomeBrowseCollectionViewItem::new();
        item.selected = true;
        item.represented_object = Some(VlcValue::Int(99));

        item.prepare_for_reuse();

        assert!(!item.selected);
        assert_eq!(item.represented_object, None);
        assert!(!item.is_view_loaded());
    }
}
