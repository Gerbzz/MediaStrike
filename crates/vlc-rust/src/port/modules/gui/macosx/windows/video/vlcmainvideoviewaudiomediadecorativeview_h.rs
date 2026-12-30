//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/video/VLCMainVideoViewAudioMediaDecorativeView.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Pure-Rust representation of `NSVisualEffectMaterial` for the decorative backdrop.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectMaterial {
    #[default]
    UnderWindowBackground,
    WindowBackground,
    ContentBackground,
    FullScreenUi,
    Sidebar,
}

/// Pure-Rust representation of `NSVisualEffectBlendingMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectBlendingMode {
    #[default]
    BehindWindow,
    WithinWindow,
}

/// Pure-Rust representation of `NSVisualEffectState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectState {
    #[default]
    FollowsWindowActiveState,
    Active,
    Inactive,
}

/// Pure-Rust state mirror of AppKit `NSImageView` used for cover art outlets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsImageView {
    pub image_data: Option<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub hidden: bool,
    pub accessibility_label: Option<String>,
}

impl NsImageView {
    /// Creates an empty, visible `NsImageView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns cover art image bytes and pixel dimensions.
    pub fn set_image(&mut self, data: Option<Vec<u8>>, width: u32, height: u32) {
        self.image_data = data;
        self.width = width;
        self.height = height;
    }

    /// Returns `true` if cover art image bytes are currently assigned.
    pub fn has_image(&self) -> bool {
        self.image_data.as_ref().is_some_and(|bytes| !bytes.is_empty())
    }
}

/// Pure-Rust state mirror of AppKit `NSVisualEffectView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsVisualEffectView {
    pub material: VisualEffectMaterial,
    pub blending_mode: VisualEffectBlendingMode,
    pub state: VisualEffectState,
    pub hidden: bool,
}

impl NsVisualEffectView {
    /// Creates a default `NsVisualEffectView`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Pure-Rust state mirror of AppKit `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsLayoutConstraint {
    pub constant: f64,
    pub priority: f32,
    pub is_active: bool,
}

impl Default for NsLayoutConstraint {
    fn default() -> Self {
        Self {
            constant: 0.0,
            priority: 1000.0,
            is_active: true,
        }
    }
}

impl NsLayoutConstraint {
    /// Creates an active layout constraint with the given constant offset.
    pub fn with_constant(constant: f64) -> Self {
        Self {
            constant,
            ..Self::default()
        }
    }
}

/// Pure-Rust state mirror of AppKit `NSScrollView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsScrollView {
    pub hidden: bool,
    pub has_vertical_scroller: bool,
    pub has_horizontal_scroller: bool,
    pub content_offset_y: f64,
}

impl NsScrollView {
    /// Creates a default `NsScrollView`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Pure-Rust state mirror of AppKit `NSTableView` used for synchronized lyrics.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTableView {
    pub row_count: usize,
    pub selected_row: Option<usize>,
    pub clicked_row: Option<isize>,
    pub has_header_view: bool,
    pub selection_highlight_none: bool,
    pub visible_row: Option<usize>,
}

impl NsTableView {
    /// Creates a default `NsTableView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Scrolls the table view state to ensure `row` is marked visible if in bounds.
    pub fn scroll_row_to_visible(&mut self, row: usize) -> VlcResult<()> {
        if row >= self.row_count {
            return Err(VlcError::InvalidArg(format!(
                "row index {row} out of bounds for row_count {}",
                self.row_count
            )));
        }
        self.visible_row = Some(row);
        Ok(())
    }
}

/// Pure-Rust interface mirror of `VLCMainVideoViewAudioMediaDecorativeView : NSView`
/// from `VLCMainVideoViewAudioMediaDecorativeView.h`.
///
/// Each field corresponds to a `@property (readwrite, weak) IBOutlet` declared
/// in the upstream Objective-C header.
#[derive(Debug, Clone, Default)]
pub struct VlcMainVideoViewAudioMediaDecorativeView {
    /// `IBOutlet NSImageView *foregroundCoverArtView`
    pub foreground_cover_art_view: Option<Weak<Mutex<NsImageView>>>,
    /// `IBOutlet NSImageView *backgroundCoverArtView`
    pub background_cover_art_view: Option<Weak<Mutex<NsImageView>>>,
    /// `IBOutlet NSVisualEffectView *backgroundVisualEffectView`
    pub background_visual_effect_view: Option<Weak<Mutex<NsVisualEffectView>>>,
    /// `IBOutlet NSLayoutConstraint *foregroundViewTopConstraint`
    pub foreground_view_top_constraint: Option<Weak<Mutex<NsLayoutConstraint>>>,
    /// `IBOutlet NSScrollView *lyricsScrollView`
    pub lyrics_scroll_view: Option<Weak<Mutex<NsScrollView>>>,
    /// `IBOutlet NSTableView *lyricsTableView`
    pub lyrics_table_view: Option<Weak<Mutex<NsTableView>>>,
}

/// Exact upstream Objective-C class name alias for interoperability.
pub type VLCMainVideoViewAudioMediaDecorativeView = VlcMainVideoViewAudioMediaDecorativeView;

impl VlcMainVideoViewAudioMediaDecorativeView {
    /// Creates a new `VlcMainVideoViewAudioMediaDecorativeView` with unbound weak outlets.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `foregroundCoverArtView` weak outlet.
    pub fn set_foreground_cover_art_view(&mut self, outlet: Option<Weak<Mutex<NsImageView>>>) {
        self.foreground_cover_art_view = outlet;
    }

    /// Upgrades and returns the `foregroundCoverArtView` outlet if bound and alive.
    pub fn foreground_cover_art_view(&self) -> Option<Arc<Mutex<NsImageView>>> {
        self.foreground_cover_art_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the `backgroundCoverArtView` weak outlet.
    pub fn set_background_cover_art_view(&mut self, outlet: Option<Weak<Mutex<NsImageView>>>) {
        self.background_cover_art_view = outlet;
    }

    /// Upgrades and returns the `backgroundCoverArtView` outlet if bound and alive.
    pub fn background_cover_art_view(&self) -> Option<Arc<Mutex<NsImageView>>> {
        self.background_cover_art_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the `backgroundVisualEffectView` weak outlet.
    pub fn set_background_visual_effect_view(
        &mut self,
        outlet: Option<Weak<Mutex<NsVisualEffectView>>>,
    ) {
        self.background_visual_effect_view = outlet;
    }

    /// Upgrades and returns the `backgroundVisualEffectView` outlet if bound and alive.
    pub fn background_visual_effect_view(&self) -> Option<Arc<Mutex<NsVisualEffectView>>> {
        self.background_visual_effect_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the `foregroundViewTopConstraint` weak outlet.
    pub fn set_foreground_view_top_constraint(
        &mut self,
        outlet: Option<Weak<Mutex<NsLayoutConstraint>>>,
    ) {
        self.foreground_view_top_constraint = outlet;
    }

    /// Upgrades and returns the `foregroundViewTopConstraint` outlet if bound and alive.
    pub fn foreground_view_top_constraint(&self) -> Option<Arc<Mutex<NsLayoutConstraint>>> {
        self.foreground_view_top_constraint.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the `lyricsScrollView` weak outlet.
    pub fn set_lyrics_scroll_view(&mut self, outlet: Option<Weak<Mutex<NsScrollView>>>) {
        self.lyrics_scroll_view = outlet;
    }

    /// Upgrades and returns the `lyricsScrollView` outlet if bound and alive.
    pub fn lyrics_scroll_view(&self) -> Option<Arc<Mutex<NsScrollView>>> {
        self.lyrics_scroll_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the `lyricsTableView` weak outlet.
    pub fn set_lyrics_table_view(&mut self, outlet: Option<Weak<Mutex<NsTableView>>>) {
        self.lyrics_table_view = outlet;
    }

    /// Upgrades and returns the `lyricsTableView` outlet if bound and alive.
    pub fn lyrics_table_view(&self) -> Option<Arc<Mutex<NsTableView>>> {
        self.lyrics_table_view.as_ref().and_then(Weak::upgrade)
    }

    /// Verifies that all six IBOutlets declared in the header are bound and alive.
    pub fn validate_outlets(&self) -> VlcResult<()> {
        if self.foreground_cover_art_view().is_none()
            || self.background_cover_art_view().is_none()
            || self.background_visual_effect_view().is_none()
            || self.foreground_view_top_constraint().is_none()
            || self.lyrics_scroll_view().is_none()
            || self.lyrics_table_view().is_none()
        {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    /// Updates both `backgroundCoverArtView` and `foregroundCoverArtView` if bound.
    pub fn set_cover_art(
        &self,
        image_data: Option<Vec<u8>>,
        width: u32,
        height: u32,
    ) -> VlcResult<()> {
        if let Some(bg) = self.background_cover_art_view() {
            let mut guard = bg
                .lock()
                .map_err(|_| VlcError::Generic("backgroundCoverArtView lock poisoned".into()))?;
            guard.set_image(image_data.clone(), width, height);
        }
        if let Some(fg) = self.foreground_cover_art_view() {
            let mut guard = fg
                .lock()
                .map_err(|_| VlcError::Generic("foregroundCoverArtView lock poisoned".into()))?;
            guard.set_image(image_data, width, height);
        }
        Ok(())
    }

    /// Toggles visibility between `lyricsScrollView` and `foregroundCoverArtView`.
    pub fn set_lyrics_visible(&self, has_lyrics: bool) -> VlcResult<()> {
        if let Some(scroll) = self.lyrics_scroll_view() {
            let mut guard = scroll
                .lock()
                .map_err(|_| VlcError::Generic("lyricsScrollView lock poisoned".into()))?;
            guard.hidden = !has_lyrics;
        }
        if let Some(fg) = self.foreground_cover_art_view() {
            let mut guard = fg
                .lock()
                .map_err(|_| VlcError::Generic("foregroundCoverArtView lock poisoned".into()))?;
            guard.hidden = has_lyrics;
        }
        Ok(())
    }

    /// Updates the `constant` of `foregroundViewTopConstraint` when bound.
    pub fn set_foreground_top_offset(&self, constant: f64) -> VlcResult<()> {
        let constraint = self
            .foreground_view_top_constraint()
            .ok_or(VlcError::NoObj)?;
        let mut guard = constraint
            .lock()
            .map_err(|_| VlcError::Generic("foregroundViewTopConstraint lock poisoned".into()))?;
        guard.constant = constant;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OutletBundle {
        fg_art: Arc<Mutex<NsImageView>>,
        bg_art: Arc<Mutex<NsImageView>>,
        fx_view: Arc<Mutex<NsVisualEffectView>>,
        top_constraint: Arc<Mutex<NsLayoutConstraint>>,
        lyrics_scroll: Arc<Mutex<NsScrollView>>,
        lyrics_table: Arc<Mutex<NsTableView>>,
    }

    fn bind_all_outlets(view: &mut VLCMainVideoViewAudioMediaDecorativeView) -> OutletBundle {
        let bundle = OutletBundle {
            fg_art: Arc::new(Mutex::new(NsImageView::new())),
            bg_art: Arc::new(Mutex::new(NsImageView::new())),
            fx_view: Arc::new(Mutex::new(NsVisualEffectView::new())),
            top_constraint: Arc::new(Mutex::new(NsLayoutConstraint::with_constant(24.0))),
            lyrics_scroll: Arc::new(Mutex::new(NsScrollView::new())),
            lyrics_table: Arc::new(Mutex::new(NsTableView::new())),
        };

        view.set_foreground_cover_art_view(Some(Arc::downgrade(&bundle.fg_art)));
        view.set_background_cover_art_view(Some(Arc::downgrade(&bundle.bg_art)));
        view.set_background_visual_effect_view(Some(Arc::downgrade(&bundle.fx_view)));
        view.set_foreground_view_top_constraint(Some(Arc::downgrade(&bundle.top_constraint)));
        view.set_lyrics_scroll_view(Some(Arc::downgrade(&bundle.lyrics_scroll)));
        view.set_lyrics_table_view(Some(Arc::downgrade(&bundle.lyrics_table)));
        bundle
    }

    #[test]
    fn unbound_view_fails_validation_and_drops_weak_outlets() {
        let mut view = VLCMainVideoViewAudioMediaDecorativeView::new();
        assert_eq!(view.validate_outlets(), Err(VlcError::NoObj));

        let bundle = bind_all_outlets(&mut view);
        assert_eq!(view.validate_outlets(), Ok(()));

        drop(bundle.lyrics_table);
        assert!(view.lyrics_table_view().is_none());
        assert_eq!(view.validate_outlets(), Err(VlcError::NoObj));
    }

    #[test]
    fn cover_art_and_lyrics_visibility_sync_outlets() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        let bundle = bind_all_outlets(&mut view);

        view.set_cover_art(Some(vec![1, 2, 3, 4]), 512, 512)
            .expect("cover art update should succeed");
        assert!(bundle.bg_art.lock().unwrap().has_image());
        assert!(bundle.fg_art.lock().unwrap().has_image());
        assert_eq!(bundle.fg_art.lock().unwrap().width, 512);

        view.set_lyrics_visible(true)
            .expect("lyrics toggle should succeed");
        assert!(!bundle.lyrics_scroll.lock().unwrap().hidden);
        assert!(bundle.fg_art.lock().unwrap().hidden);

        view.set_lyrics_visible(false)
            .expect("lyrics toggle off should succeed");
        assert!(bundle.lyrics_scroll.lock().unwrap().hidden);
        assert!(!bundle.fg_art.lock().unwrap().hidden);
    }

    #[test]
    fn top_constraint_and_lyrics_table_bounds_checks() {
        let mut view = VlcMainVideoViewAudioMediaDecorativeView::new();
        assert_eq!(view.set_foreground_top_offset(40.0), Err(VlcError::NoObj));

        let bundle = bind_all_outlets(&mut view);
        view.set_foreground_top_offset(48.5)
            .expect("top offset update should succeed");
        assert_eq!(bundle.top_constraint.lock().unwrap().constant, 48.5);

        let mut table = bundle.lyrics_table.lock().unwrap();
        table.row_count = 3;
        assert_eq!(table.scroll_row_to_visible(2), Ok(()));
        assert_eq!(table.visible_row, Some(2));
        assert!(matches!(
            table.scroll_row_to_visible(3),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
