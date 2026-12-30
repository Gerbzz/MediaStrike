//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCDragDropView.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCDragDropView.m` (and `VLCDragDropView.h`)
//! - Copyright (C) 2003 - 2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Default corner radius applied to `VLCDragDropView` backing layer on `awakeFromNib`.
pub const DEFAULT_CORNER_RADIUS: f64 = 5.0;

/// Border width applied while an accepted drag session hovers over `VLCDragDropView`.
pub const ACTIVE_BORDER_WIDTH: f64 = 5.0;

/// Border width when no active drag session is hovering over `VLCDragDropView`.
pub const INACTIVE_BORDER_WIDTH: f64 = 0.0;

/// Pasteboard UTI for VLC media library items (`VLCMediaLibraryMediaItemUTI`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibrarymediaitem";

/// Pasteboard type for URLs (`NSPasteboardTypeURL`).
pub const PASTEBOARD_TYPE_URL: &str = "public.url";

/// Pasteboard type for file URLs (`NSPasteboardTypeFileURL`).
pub const PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Pasteboard type for UTF-8 strings (`NSPasteboardTypeString`).
pub const PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";

/// Legacy Cocoa filenames pasteboard type (`NSFilenamesPboardType`).
pub const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";

/// Standard dragged types registered by `VLCFileDragRecognisingView::setupDragRecognition`.
pub const STANDARD_DRAG_TYPES: [&str; 5] = [
    VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI,
    PASTEBOARD_TYPE_URL,
    PASTEBOARD_TYPE_FILE_URL,
    PASTEBOARD_TYPE_STRING,
    NS_FILENAMES_PBOARD_TYPE,
];

/// 2D rectangle matching Cocoa `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
}

/// RGBA color value representing `CGColor` / `NSColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// Effective macOS appearance state driving `selectedControlColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EffectiveAppearance {
    #[default]
    Aqua,
    DarkAqua,
    VibrantLight,
    VibrantDark,
}

impl EffectiveAppearance {
    /// Returns the `NSColor.selectedControlColor` equivalent for this appearance.
    pub const fn selected_control_color(self) -> RgbaColor {
        match self {
            Self::Aqua | Self::VibrantLight => RgbaColor::new(0.70, 0.84, 1.0, 1.0),
            Self::DarkAqua | Self::VibrantDark => RgbaColor::new(0.24, 0.45, 0.72, 1.0),
        }
    }
}

/// Drag operation result corresponding to `NSDragOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DragOperation {
    #[default]
    None = 0,
    Copy = 1,
    Link = 2,
    Generic = 4,
    Private = 8,
    Move = 16,
    Delete = 32,
}

/// Bitmask of allowed `NSDragOperation` flags from a drag source.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DragOperationMask(pub u32);

impl DragOperationMask {
    pub const NONE: Self = Self(0);
    pub const COPY: Self = Self(1 << 0);
    pub const LINK: Self = Self(1 << 1);
    pub const GENERIC: Self = Self(1 << 2);
    pub const PRIVATE: Self = Self(1 << 3);
    pub const MOVE: Self = Self(1 << 4);
    pub const DELETE: Self = Self(1 << 5);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Core Animation layer properties mirrored from `NSView.layer` (`CALayer`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LayerState {
    pub corner_radius: f64,
    pub border_width: f64,
    pub border_color: Option<RgbaColor>,
}

impl Default for LayerState {
    fn default() -> Self {
        Self {
            corner_radius: 0.0,
            border_width: INACTIVE_BORDER_WIDTH,
            border_color: None,
        }
    }
}

/// Disables default drag / drop behavior of an `NSImageView`.
///
/// Intended for all sub image views placed inside a `VLCDragDropView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCDropDisabledImageView {
    registered_dragged_types: Vec<String>,
}

impl VLCDropDisabledImageView {
    /// Creates a new image view with default AppKit image-drag types pre-populated.
    pub fn new() -> Self {
        Self {
            registered_dragged_types: vec![
                PASTEBOARD_TYPE_FILE_URL.to_string(),
                PASTEBOARD_TYPE_URL.to_string(),
            ],
        }
    }

    /// Creates an image view initialized with an explicit list of dragged types.
    pub fn with_dragged_types<I, S>(types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            registered_dragged_types: types.into_iter().map(Into::into).collect(),
        }
    }

    /// Mirrors `-[VLCDropDisabledImageView awakeFromNib]` by unregistering all dragged types.
    pub fn awake_from_nib(&mut self) {
        self.unregister_dragged_types();
    }

    /// Mirrors `-[NSView unregisterDraggedTypes]`.
    pub fn unregister_dragged_types(&mut self) {
        self.registered_dragged_types.clear();
    }

    /// Returns the currently registered dragged pasteboard types.
    pub fn registered_dragged_types(&self) -> &[String] {
        &self.registered_dragged_types
    }
}

/// Drag-and-drop destination view with visual border feedback during drag sessions.
///
/// Mirrors `VLCDragDropView` (subclass of `VLCFileDragRecognisingView`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCDragDropView {
    pub frame: Rect,
    pub draw_border: bool,
    pub wants_layer: bool,
    pub layer: LayerState,
    pub effective_appearance: EffectiveAppearance,
    registered_dragged_types: Vec<String>,
}

impl Default for VLCDragDropView {
    fn default() -> Self {
        Self::init_with_frame(Rect::default())
    }
}

impl VLCDragDropView {
    /// Mirrors `-[VLCDragDropView initWithFrame:]`.
    pub fn init_with_frame(frame: Rect) -> Self {
        let mut view = Self {
            frame,
            draw_border: false,
            wants_layer: false,
            layer: LayerState::default(),
            effective_appearance: EffectiveAppearance::default(),
            registered_dragged_types: Vec::new(),
        };
        view.setup_drag_recognition();
        view.set_draw_border(true);
        view
    }

    /// Mirrors `-[VLCDragDropView initWithCoder:]`.
    pub fn init_with_coder() -> Self {
        let mut view = Self {
            frame: Rect::default(),
            draw_border: false,
            wants_layer: false,
            layer: LayerState::default(),
            effective_appearance: EffectiveAppearance::default(),
            registered_dragged_types: Vec::new(),
        };
        view.setup_drag_recognition();
        view.draw_border = true;
        view
    }

    /// Sets whether a focus border is drawn around the view during an accepted drag.
    pub fn set_draw_border(&mut self, draw_border: bool) {
        self.draw_border = draw_border;
    }

    /// Returns whether border drawing during drag hover is enabled.
    pub const fn draw_border(&self) -> bool {
        self.draw_border
    }

    /// Mirrors `-[VLCDragDropView enablePlayQueueItems]`.
    pub fn enable_play_queue_items(&mut self) {
        self.setup_drag_recognition();
    }

    /// Mirrors `-[VLCFileDragRecognisingView setupDragRecognition]`.
    pub fn setup_drag_recognition(&mut self) {
        self.registered_dragged_types = STANDARD_DRAG_TYPES
            .iter()
            .map(|&ty| ty.to_string())
            .collect();
    }

    /// Unregisters all dragged pasteboard types from the view.
    pub fn unregister_dragged_types(&mut self) {
        self.registered_dragged_types.clear();
    }

    /// Returns the currently registered dragged pasteboard types.
    pub fn registered_dragged_types(&self) -> &[String] {
        &self.registered_dragged_types
    }

    /// Mirrors `-[VLCDragDropView mouseDownCanMoveWindow]`.
    pub const fn mouse_down_can_move_window(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCDragDropView awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.setup_drag_recognition();
        self.wants_layer = true;
        self.layer.corner_radius = DEFAULT_CORNER_RADIUS;
        self.update_border_color();
    }

    /// Mirrors `-[VLCDragDropView updateBorderColor]`.
    pub fn update_border_color(&mut self) {
        self.layer.border_color = Some(self.effective_appearance.selected_control_color());
    }

    /// Mirrors `-[VLCDragDropView draggingEntered:]`.
    ///
    /// Evaluates the superclass `VLCFileDragRecognisingView` operation mask check and,
    /// when a copy operation is accepted and `draw_border` is enabled, sets the border
    /// width to `ACTIVE_BORDER_WIDTH` (`5.0`).
    pub fn dragging_entered(&mut self, source_operation_mask: DragOperationMask) -> DragOperation {
        let operation = if source_operation_mask.contains(DragOperationMask::COPY)
            || source_operation_mask.contains(DragOperationMask::GENERIC)
        {
            DragOperation::Copy
        } else {
            DragOperation::None
        };

        if operation != DragOperation::None && self.draw_border {
            self.layer.border_width = ACTIVE_BORDER_WIDTH;
        }
        operation
    }

    /// Mirrors `-[VLCDragDropView draggingEnded:]`.
    pub fn dragging_ended(&mut self) {
        self.layer.border_width = INACTIVE_BORDER_WIDTH;
    }

    /// Mirrors `-[VLCDragDropView draggingExited:]`.
    pub fn dragging_exited(&mut self) {
        self.layer.border_width = INACTIVE_BORDER_WIDTH;
    }

    /// Mirrors `-[VLCDragDropView concludeDragOperation:]`.
    pub fn conclude_drag_operation(&mut self) {
        self.layer.border_width = INACTIVE_BORDER_WIDTH;
    }

    /// Mirrors `-[VLCDragDropView viewDidChangeEffectiveAppearance]`.
    pub fn view_did_change_effective_appearance(&mut self) {
        self.update_border_color();
    }

    /// Updates the effective appearance and triggers `view_did_change_effective_appearance`.
    pub fn set_effective_appearance(&mut self, appearance: EffectiveAppearance) {
        self.effective_appearance = appearance;
        self.view_did_change_effective_appearance();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_disabled_image_view_unregisters_drag_types_on_awake() {
        let mut image_view = VLCDropDisabledImageView::with_dragged_types([
            PASTEBOARD_TYPE_FILE_URL,
            PASTEBOARD_TYPE_STRING,
        ]);
        assert_eq!(image_view.registered_dragged_types().len(), 2);

        image_view.awake_from_nib();
        assert!(image_view.registered_dragged_types().is_empty());
    }

    #[test]
    fn drag_drop_view_init_defaults_and_awake() {
        let frame = Rect::new(0.0, 0.0, 640.0, 360.0);
        let mut view = VLCDragDropView::init_with_frame(frame);
        assert_eq!(view.frame, frame);
        assert!(view.draw_border());
        assert!(view.mouse_down_can_move_window());
        assert!(!view.wants_layer);

        let coder_view = VLCDragDropView::init_with_coder();
        assert!(coder_view.draw_border());

        view.awake_from_nib();
        assert!(view.wants_layer);
        assert_eq!(view.layer.corner_radius, DEFAULT_CORNER_RADIUS);
        assert_eq!(
            view.layer.border_color,
            Some(EffectiveAppearance::Aqua.selected_control_color())
        );
        assert_eq!(view.registered_dragged_types().len(), STANDARD_DRAG_TYPES.len());
    }

    #[test]
    fn dragging_lifecycle_updates_border_width_respecting_draw_border() {
        let mut view = VLCDragDropView::init_with_frame(Rect::new(0.0, 0.0, 200.0, 200.0));
        view.awake_from_nib();

        assert_eq!(view.dragging_entered(DragOperationMask::NONE), DragOperation::None);
        assert_eq!(view.layer.border_width, INACTIVE_BORDER_WIDTH);

        assert_eq!(view.dragging_entered(DragOperationMask::COPY), DragOperation::Copy);
        assert_eq!(view.layer.border_width, ACTIVE_BORDER_WIDTH);

        view.dragging_exited();
        assert_eq!(view.layer.border_width, INACTIVE_BORDER_WIDTH);

        assert_eq!(
            view.dragging_entered(DragOperationMask::GENERIC),
            DragOperation::Copy
        );
        assert_eq!(view.layer.border_width, ACTIVE_BORDER_WIDTH);
        view.dragging_ended();
        assert_eq!(view.layer.border_width, INACTIVE_BORDER_WIDTH);

        assert_eq!(view.dragging_entered(DragOperationMask::COPY), DragOperation::Copy);
        assert_eq!(view.layer.border_width, ACTIVE_BORDER_WIDTH);
        view.conclude_drag_operation();
        assert_eq!(view.layer.border_width, INACTIVE_BORDER_WIDTH);

        view.set_draw_border(false);
        assert_eq!(
            view.dragging_entered(DragOperationMask::COPY.union(DragOperationMask::GENERIC)),
            DragOperation::Copy
        );
        assert_eq!(view.layer.border_width, INACTIVE_BORDER_WIDTH);
    }

    #[test]
    fn appearance_change_updates_border_color_and_enable_play_queue_items() {
        let mut view = VLCDragDropView::init_with_coder();
        view.awake_from_nib();

        view.unregister_dragged_types();
        assert!(view.registered_dragged_types().is_empty());

        view.enable_play_queue_items();
        assert_eq!(view.registered_dragged_types().len(), STANDARD_DRAG_TYPES.len());

        let light_color = view.layer.border_color;
        view.set_effective_appearance(EffectiveAppearance::DarkAqua);
        let dark_color = view.layer.border_color;
        assert_ne!(light_color, dark_color);
        assert_eq!(
            dark_color,
            Some(EffectiveAppearance::DarkAqua.selected_control_color())
        );
    }
}
