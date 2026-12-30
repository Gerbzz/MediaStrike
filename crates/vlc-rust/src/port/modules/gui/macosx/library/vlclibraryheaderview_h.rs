//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryHeaderView.h`
//!
//! Upstream copyright & license:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   compatible with VLC's `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! Declares `VLCLibraryHeaderView`, an `NSTableHeaderView` subclass displaying a
//! library section title, detail subtitle, and play/enqueue action controls for
//! an optional `VLCLibraryRepresentedItem`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Default height of a `VLCLibraryHeaderView` in points (`VLCLibraryHeaderViewHeight`).
pub const VLC_LIBRARY_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Reuse / view identifier for `VLCLibraryHeaderView` (`VLCLibraryHeaderViewIdentifier`).
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Upstream Objective-C symbol alias for [`VLC_LIBRARY_HEADER_VIEW_HEIGHT`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryHeaderViewHeight: f64 = VLC_LIBRARY_HEADER_VIEW_HEIGHT;

/// Upstream Objective-C symbol alias for [`VLC_LIBRARY_HEADER_VIEW_IDENTIFIER`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryHeaderViewIdentifier: &str = VLC_LIBRARY_HEADER_VIEW_IDENTIFIER;

/// Default top internal padding (`VLCUIUnits.largeSpacing + VLCUIUnits.mediumSpacing`,
/// `10.0 + 5.0 = 15.0`) applied when `internalPaddingAddedForContentView` is enabled.
const DEFAULT_INTERNAL_TOP_PADDING: f64 = 15.0;

/// Two-dimensional origin point (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Two-dimensional size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle geometry (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from origin and size.
    pub const fn new(origin: NsPoint, size: NsSize) -> Self {
        Self { origin, size }
    }

    /// Creates a new `NsRect` from `(x, y, width, height)`, matching `NSMakeRect`.
    pub const fn from_xywh(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Forward-declared represented library item (`@class VLCLibraryRepresentedItem`)
/// bound to a [`VLCLibraryHeaderView`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryRepresentedItem {
    pub library_id: i64,
    pub display_string: Option<String>,
    pub primary_detail_string: Option<String>,
    play_count: u64,
    queue_count: u64,
}

impl VLCLibraryRepresentedItem {
    /// Creates a new represented item with display and primary detail strings.
    pub fn new(
        library_id: i64,
        display_string: Option<impl Into<String>>,
        primary_detail_string: Option<impl Into<String>>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.map(Into::into),
            primary_detail_string: primary_detail_string.map(Into::into),
            play_count: 0,
            queue_count: 0,
        }
    }

    /// Triggers playback for the represented item (`- (void)play`).
    pub fn play(&mut self) {
        self.play_count = self.play_count.saturating_add(1);
    }

    /// Appends the represented item to the play queue (`- (void)queue`).
    pub fn queue(&mut self) {
        self.queue_count = self.queue_count.saturating_add(1);
    }

    /// Returns how many times `play` has been invoked on this represented item.
    pub const fn play_count(&self) -> u64 {
        self.play_count
    }

    /// Returns how many times `queue` has been invoked on this represented item.
    pub const fn queue_count(&self) -> u64 {
        self.queue_count
    }
}

/// Trait representing the AppKit `NSTableHeaderView` base contract inherited by
/// `VLCLibraryHeaderView`.
pub trait NsTableHeaderViewInterface {
    /// Returns the view frame rectangle (`frame`).
    fn frame(&self) -> NsRect;

    /// Sets the view frame rectangle (`setFrame:`).
    fn set_frame(&mut self, frame: NsRect);

    /// Returns the header view identifier.
    fn identifier(&self) -> &'static str;
}

/// Pure-Rust representation of `@interface VLCLibraryHeaderView : NSTableHeaderView`
/// declared in `modules/gui/macosx/library/VLCLibraryHeaderView.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryHeaderView {
    frame: NsRect,
    shows_background: bool,
    represented_item: Option<VLCLibraryRepresentedItem>,
    internal_padding_added_for_content_view: bool,
    hides_title: bool,
    title: String,
    detail: String,
    play_button_enabled: bool,
    queue_button_enabled: bool,
    background_top_inset: f64,
    background_bottom_inset: f64,
}

impl Default for VLCLibraryHeaderView {
    fn default() -> Self {
        Self::init_with_frame_shows_background(
            NsRect::from_xywh(0.0, 0.0, 0.0, VLC_LIBRARY_HEADER_VIEW_HEIGHT),
            true,
        )
    }
}

impl VLCLibraryHeaderView {
    /// Creates a padded header view sized to `VLCLibraryHeaderViewHeight` plus internal
    /// content-view padding (`+ (instancetype)paddedHeaderView`).
    pub fn padded_header_view() -> Self {
        let padded_height = VLC_LIBRARY_HEADER_VIEW_HEIGHT + DEFAULT_INTERNAL_TOP_PADDING;
        let header_frame = NsRect::from_xywh(0.0, 0.0, 0.0, padded_height);
        Self::init_with_frame_with_internal_padding_added_for_content_view(header_frame, true)
    }

    /// Initializes the header view with `frameRect` and configurable background visibility
    /// (`- (instancetype)initWithFrame:(NSRect)frameRect showsBackground:(BOOL)showsBackground`).
    pub fn init_with_frame_shows_background(frame_rect: NsRect, shows_background: bool) -> Self {
        Self {
            frame: frame_rect,
            shows_background,
            represented_item: None,
            internal_padding_added_for_content_view: false,
            hides_title: false,
            title: String::new(),
            detail: String::new(),
            play_button_enabled: false,
            queue_button_enabled: false,
            background_top_inset: 0.0,
            background_bottom_inset: 0.0,
        }
    }

    /// Initializes the header view with `frameRect` and whether internal padding is added
    /// for the content view
    /// (`- (instancetype)initWithFrame:(NSRect)frameRect withInternalPaddingAddedForContentView:(BOOL)internalPaddingAddedForContentView`).
    pub fn init_with_frame_with_internal_padding_added_for_content_view(
        frame_rect: NsRect,
        internal_padding_added_for_content_view: bool,
    ) -> Self {
        let mut view = Self::init_with_frame_shows_background(frame_rect, true);
        view.set_internal_padding_added_for_content_view(internal_padding_added_for_content_view);
        view
    }

    /// Returns whether the background view is enabled.
    pub const fn shows_background(&self) -> bool {
        self.shows_background
    }

    /// Returns the currently assigned `VLCLibraryRepresentedItem`, if any
    /// (`@property (nullable, nonatomic) VLCLibraryRepresentedItem *representedItem`).
    pub const fn represented_item(&self) -> Option<&VLCLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Returns a mutable reference to the currently assigned `VLCLibraryRepresentedItem`.
    pub fn represented_item_mut(&mut self) -> Option<&mut VLCLibraryRepresentedItem> {
        self.represented_item.as_mut()
    }

    /// Sets the `representedItem` property and refreshes labels and action button states
    /// (`setRepresentedItem:`).
    pub fn set_represented_item(&mut self, represented_item: Option<VLCLibraryRepresentedItem>) {
        self.represented_item = represented_item;
        self.apply_represented_item_with_fallbacks(None, None);
    }

    /// Returns whether internal padding is added for the content view
    /// (`@property (readwrite, nonatomic) BOOL internalPaddingAddedForContentView`).
    pub const fn internal_padding_added_for_content_view(&self) -> bool {
        self.internal_padding_added_for_content_view
    }

    /// Updates `internalPaddingAddedForContentView` and refreshes background insets.
    pub fn set_internal_padding_added_for_content_view(&mut self, enabled: bool) {
        if self.internal_padding_added_for_content_view == enabled {
            return;
        }
        self.internal_padding_added_for_content_view = enabled;
        self.update_background_constraints();
    }

    /// Returns whether the title label is hidden
    /// (`@property (readwrite, nonatomic) BOOL hidesTitle`).
    pub const fn hides_title(&self) -> bool {
        self.hides_title
    }

    /// Sets whether the title label is hidden (`setHidesTitle:`).
    pub fn set_hides_title(&mut self, hides_title: bool) {
        self.hides_title = hides_title;
    }

    /// Returns the resolved header title string.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the resolved header detail subtitle string.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Returns whether the Play action button is enabled.
    pub const fn is_play_button_enabled(&self) -> bool {
        self.play_button_enabled
    }

    /// Returns whether the Append to Play Queue action button is enabled.
    pub const fn is_queue_button_enabled(&self) -> bool {
        self.queue_button_enabled
    }

    /// Returns the top inset applied to the background view when internal padding is active.
    pub const fn background_top_inset(&self) -> f64 {
        self.background_top_inset
    }

    /// Returns the bottom inset applied to the background view.
    pub const fn background_bottom_inset(&self) -> f64 {
        self.background_bottom_inset
    }

    /// Updates the header view with `representedItem` and fallback title/detail strings
    /// (`- (void)updateWithRepresentedItem:fallbackTitle:fallbackDetail:`).
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VLCLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.represented_item = represented_item;
        self.apply_represented_item_with_fallbacks(fallback_title, fallback_detail);
    }

    /// Invokes playback on the current `representedItem`, returning `VlcError::NoObj`
    /// if no item is assigned.
    pub fn play(&mut self) -> VlcResult<()> {
        let Some(item) = self.represented_item.as_mut() else {
            return Err(VlcError::NoObj);
        };
        item.play();
        Ok(())
    }

    /// Enqueues the current `representedItem`, returning `VlcError::NoObj`
    /// if no item is assigned.
    pub fn enqueue(&mut self) -> VlcResult<()> {
        let Some(item) = self.represented_item.as_mut() else {
            return Err(VlcError::NoObj);
        };
        item.queue();
        Ok(())
    }

    fn update_background_constraints(&mut self) {
        if !self.shows_background || !self.internal_padding_added_for_content_view {
            self.background_top_inset = 0.0;
            self.background_bottom_inset = 0.0;
            return;
        }
        self.background_top_inset = DEFAULT_INTERNAL_TOP_PADDING;
        self.background_bottom_inset = 0.0;
    }

    fn apply_represented_item_with_fallbacks(
        &mut self,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        let Some(item) = self.represented_item.as_ref() else {
            self.title = fallback_title.unwrap_or_default().to_string();
            self.detail = fallback_detail.unwrap_or_default().to_string();
            self.play_button_enabled = false;
            self.queue_button_enabled = false;
            return;
        };

        self.title = item
            .display_string
            .as_deref()
            .or(fallback_title)
            .unwrap_or_default()
            .to_string();
        self.detail = item
            .primary_detail_string
            .as_deref()
            .or(fallback_detail)
            .unwrap_or_default()
            .to_string();
        self.play_button_enabled = true;
        self.queue_button_enabled = true;
    }
}

impl NsTableHeaderViewInterface for VLCLibraryHeaderView {
    fn frame(&self) -> NsRect {
        self.frame
    }

    fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
    }

    fn identifier(&self) -> &'static str {
        VLC_LIBRARY_HEADER_VIEW_IDENTIFIER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_padded_header_defaults() {
        assert_eq!(VLC_LIBRARY_HEADER_VIEW_HEIGHT, 66.0);
        assert_eq!(VLCLibraryHeaderViewHeight, 66.0);
        assert_eq!(VLC_LIBRARY_HEADER_VIEW_IDENTIFIER, "VLCLibraryHeaderView");
        assert_eq!(VLCLibraryHeaderViewIdentifier, "VLCLibraryHeaderView");

        let padded = VLCLibraryHeaderView::padded_header_view();
        assert!(padded.shows_background());
        assert!(padded.internal_padding_added_for_content_view());
        assert!(!padded.hides_title());
        assert!(padded.frame().size.height > VLC_LIBRARY_HEADER_VIEW_HEIGHT);
        assert!(padded.background_top_inset() > 0.0);
        assert_eq!(padded.identifier(), VLC_LIBRARY_HEADER_VIEW_IDENTIFIER);
    }

    #[test]
    fn initializers_configure_background_and_padding() {
        let rect = NsRect::from_xywh(10.0, 20.0, 480.0, VLC_LIBRARY_HEADER_VIEW_HEIGHT);
        let no_bg = VLCLibraryHeaderView::init_with_frame_shows_background(rect, false);
        assert_eq!(no_bg.frame(), rect);
        assert!(!no_bg.shows_background());
        assert!(!no_bg.internal_padding_added_for_content_view());
        assert_eq!(no_bg.background_top_inset(), 0.0);

        let mut padded =
            VLCLibraryHeaderView::init_with_frame_with_internal_padding_added_for_content_view(
                rect, true,
            );
        assert!(padded.shows_background());
        assert!(padded.internal_padding_added_for_content_view());
        assert_eq!(padded.background_top_inset(), DEFAULT_INTERNAL_TOP_PADDING);

        padded.set_internal_padding_added_for_content_view(false);
        assert!(!padded.internal_padding_added_for_content_view());
        assert_eq!(padded.background_top_inset(), 0.0);
    }

    #[test]
    fn update_with_represented_item_applies_fallbacks_and_buttons() {
        let mut view = VLCLibraryHeaderView::default();
        view.update_with_represented_item(None, Some("Albums"), Some("0 items"));
        assert_eq!(view.title(), "Albums");
        assert_eq!(view.detail(), "0 items");
        assert!(!view.is_play_button_enabled());
        assert!(!view.is_queue_button_enabled());

        let item = VLCLibraryRepresentedItem::new(42, Some("Discovery"), None::<String>);
        view.update_with_represented_item(Some(item), Some("Fallback Title"), Some("14 tracks"));
        assert_eq!(view.title(), "Discovery");
        assert_eq!(view.detail(), "14 tracks");
        assert!(view.is_play_button_enabled());
        assert!(view.is_queue_button_enabled());

        view.set_hides_title(true);
        assert!(view.hides_title());
    }

    #[test]
    fn play_and_enqueue_actions_require_represented_item() {
        let mut view = VLCLibraryHeaderView::default();
        assert_eq!(view.play(), Err(VlcError::NoObj));
        assert_eq!(view.enqueue(), Err(VlcError::NoObj));

        let item = VLCLibraryRepresentedItem::new(7, Some("Live Session"), Some("64 min"));
        view.set_represented_item(Some(item));
        assert_eq!(view.title(), "Live Session");
        assert_eq!(view.detail(), "64 min");

        view.play().expect("play should succeed when item is present");
        view.enqueue()
            .expect("enqueue should succeed when item is present");
        let current = view.represented_item().expect("item must be set");
        assert_eq!(current.play_count(), 1);
        assert_eq!(current.queue_count(), 1);
    }
}
