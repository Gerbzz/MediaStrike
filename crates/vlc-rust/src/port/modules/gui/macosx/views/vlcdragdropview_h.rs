//! Pure-Rust port of `modules/gui/macosx/views/VLCDragDropView.h`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/gui/macosx/views/VLCDragDropView.h`)
//! - Copyright (C) 2003 - 2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later /
//!   LGPL-2.1-or-later distribution terms)
//!
//! Defines the platform-independent state machines and interfaces for:
//! - `VlcDropDisabledImageView` (`VLCDropDisabledImageView`): an image view
//!   subclass whose default drag-and-drop registration is cleared so sub-views
//!   within a `VlcDragDropView` do not intercept drops.
//! - `VlcDragDropView` (`VLCDragDropView`): a drag-and-drop view extending
//!   file-drag recognition with configurable drop-border rendering
//!   (`draw_border`) and play-queue item drag activation
//!   (`enable_play_queue_items`).

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// Default corner radius applied to the layer-backed `VLCDragDropView`.
pub const DEFAULT_CORNER_RADIUS: f64 = 5.0;

/// Border width drawn while an accepted drag hovers over `VLCDragDropView`
/// with `draw_border == true`.
pub const ACTIVE_BORDER_WIDTH: f64 = 5.0;

/// Border width when no drag is active or after a drag exits/concludes.
pub const INACTIVE_BORDER_WIDTH: f64 = 0.0;

/// Standard pasteboard type identifier for file URL drag items.
pub const PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Legacy pasteboard type identifier for filename arrays.
pub const PASTEBOARD_TYPE_FILENAMES: &str = "NSFilenamesPboardType";

/// Standard pasteboard type identifier for generic URLs / MRLs.
pub const PASTEBOARD_TYPE_URL: &str = "public.url";

/// Mirror of AppKit `NSDragOperation` bitmask values used during drag tracking.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DragOperation(pub u32);

impl DragOperation {
    pub const NONE: Self = Self(0);
    pub const COPY: Self = Self(1);
    pub const LINK: Self = Self(2);
    pub const GENERIC: Self = Self(4);
    pub const PRIVATE: Self = Self(8);
    pub const MOVE: Self = Self(16);
    pub const DELETE: Self = Self(32);
    pub const EVERY: Self = Self(u32::MAX);

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl fmt::Debug for DragOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DragOperation(0x{:08x})", self.0)
    }
}

/// Logical frame rectangle mirroring `NSRect` for view initialization.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Effective macOS appearance mode used when updating the drop border color.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ViewAppearance {
    #[default]
    Aqua,
    DarkAqua,
    VibrantLight,
    VibrantDark,
}

impl ViewAppearance {
    /// Returns the symbolic control-accent color token for the appearance.
    pub const fn selected_control_color_token(self) -> &'static str {
        match self {
            Self::Aqua => "NSColor.selectedControlColor/Aqua",
            Self::DarkAqua => "NSColor.selectedControlColor/DarkAqua",
            Self::VibrantLight => "NSColor.selectedControlColor/VibrantLight",
            Self::VibrantDark => "NSColor.selectedControlColor/VibrantDark",
        }
    }
}

/// Pure-Rust representation of `NSPasteboard` contents from a drag session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DragPasteboard {
    pub types: Vec<String>,
    pub items: Vec<String>,
    pub metadata: VlcMeta,
}

impl DragPasteboard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_file_paths<I, S>(paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let items: Vec<String> = paths.into_iter().map(Into::into).collect();
        let types = if items.is_empty() {
            Vec::new()
        } else {
            vec![
                PASTEBOARD_TYPE_FILE_URL.to_string(),
                PASTEBOARD_TYPE_FILENAMES.to_string(),
            ]
        };
        let mut metadata = VlcMeta::new();
        metadata.set("item_count", items.len().to_string());
        Self {
            types,
            items,
            metadata,
        }
    }

    pub fn has_any_type(&self, accepted: &[String]) -> bool {
        self.types.iter().any(|t| accepted.iter().any(|a| a == t))
    }

    pub fn non_empty_items(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    }
}

/// Trait mirroring `@protocol VLCDragDropTarget` from `VLCFileDragRecognisingView.h`.
pub trait DragDropTarget {
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &DragPasteboard) -> bool;
}

/// Disables default drag / drop behaviour of an `NSImageView`.
///
/// Mirrors `@interface VLCDropDisabledImageView : NSImageView`.
/// Set this for all sub-image views within a `VlcDragDropView` so child
/// image views do not swallow drag sessions intended for the parent drop zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDropDisabledImageView {
    registered_dragged_types: Vec<String>,
    image_identifier: Option<String>,
    awake_from_nib_called: bool,
}

impl Default for VlcDropDisabledImageView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDropDisabledImageView {
    /// Creates a new image view with default drag types initially present
    /// prior to `awake_from_nib` (matching AppKit `NSImageView` defaults).
    pub fn new() -> Self {
        Self {
            registered_dragged_types: vec![
                "public.image".to_string(),
                PASTEBOARD_TYPE_FILE_URL.to_string(),
            ],
            image_identifier: None,
            awake_from_nib_called: false,
        }
    }

    /// Creates an instance already initialized as if loaded from a NIB.
    pub fn awakened() -> Self {
        let mut view = Self::new();
        view.awake_from_nib();
        view
    }

    /// Mirrors `- (void)awakeFromNib` by unregistering all dragged types.
    pub fn awake_from_nib(&mut self) {
        self.awake_from_nib_called = true;
        self.unregister_dragged_types();
    }

    /// Clears all registered drag types (`[self unregisterDraggedTypes]`).
    pub fn unregister_dragged_types(&mut self) {
        self.registered_dragged_types.clear();
    }

    /// Registers explicit drag types if re-enabled manually.
    pub fn register_for_dragged_types<I, S>(&mut self, types: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.registered_dragged_types = types.into_iter().map(Into::into).collect();
    }

    /// Returns currently registered pasteboard drag types.
    pub fn registered_dragged_types(&self) -> &[String] {
        &self.registered_dragged_types
    }

    /// Returns `true` only if drag types are still registered.
    pub fn accepts_drag(&self) -> bool {
        !self.registered_dragged_types.is_empty()
    }

    /// Returns whether `awake_from_nib` has been invoked.
    pub fn is_awake_from_nib_called(&self) -> bool {
        self.awake_from_nib_called
    }

    /// Sets an optional image resource identifier for view state tracking.
    pub fn set_image_identifier(&mut self, id: Option<String>) {
        self.image_identifier = id;
    }

    /// Returns the optional image resource identifier.
    pub fn image_identifier(&self) -> Option<&str> {
        self.image_identifier.as_deref()
    }
}

/// Superclass state mirroring `VLCFileDragRecognisingView`.
#[derive(Default)]
pub struct FileDragRecognisingState {
    pub frame: ViewRect,
    pub registered_dragged_types: Vec<String>,
    pub drag_recognition_enabled: bool,
    pub drop_target: Option<Box<dyn DragDropTarget>>,
    pub last_play_queue_items: Vec<String>,
}

impl fmt::Debug for FileDragRecognisingState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileDragRecognisingState")
            .field("frame", &self.frame)
            .field("registered_dragged_types", &self.registered_dragged_types)
            .field("drag_recognition_enabled", &self.drag_recognition_enabled)
            .field("has_drop_target", &self.drop_target.is_some())
            .field("last_play_queue_items", &self.last_play_queue_items)
            .finish()
    }
}

impl FileDragRecognisingState {
    pub fn with_frame(frame: ViewRect) -> Self {
        Self {
            frame,
            ..Self::default()
        }
    }

    /// Mirrors `- (void)setupDragRecognition`.
    pub fn setup_drag_recognition(&mut self) {
        self.drag_recognition_enabled = true;
        self.registered_dragged_types = vec![
            PASTEBOARD_TYPE_FILE_URL.to_string(),
            PASTEBOARD_TYPE_FILENAMES.to_string(),
            PASTEBOARD_TYPE_URL.to_string(),
        ];
    }

    /// Evaluates whether the drag pasteboard can be accepted by this view.
    pub fn dragging_entered(&self, pasteboard: &DragPasteboard) -> DragOperation {
        if !self.drag_recognition_enabled {
            return DragOperation::NONE;
        }
        if pasteboard.has_any_type(&self.registered_dragged_types)
            && !pasteboard.non_empty_items().is_empty()
        {
            DragOperation::COPY
        } else {
            DragOperation::NONE
        }
    }

    /// Mirrors `+ (BOOL)handlePasteboardFromDragSessionAsPlayQueueItems:(NSPasteboard *)pasteboard`.
    pub fn handle_pasteboard_as_play_queue_items(
        pasteboard: &DragPasteboard,
    ) -> VlcResult<Vec<String>> {
        let items = pasteboard.non_empty_items();
        if items.is_empty() {
            return Err(VlcError::InvalidArg(
                "drag pasteboard contains no playable items".to_string(),
            ));
        }
        Ok(items)
    }
}

/// Pure-Rust representation of `@interface VLCDragDropView : VLCFileDragRecognisingView`.
///
/// Supports optional drop-target border highlighting (`draw_border`) during
/// active drag-and-drop sessions and enabling play-queue item drops via
/// `enable_play_queue_items`.
#[derive(Debug)]
pub struct VlcDragDropView {
    base: FileDragRecognisingState,
    draw_border: bool,
    wants_layer: bool,
    corner_radius: f64,
    border_width: f64,
    border_color_token: &'static str,
    appearance: ViewAppearance,
}

impl Default for VlcDragDropView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDragDropView {
    /// Creates a `VlcDragDropView` with a zero frame and `draw_border = true`.
    pub fn new() -> Self {
        Self::with_frame(ViewRect::default())
    }

    /// Mirrors `- (id)initWithFrame:(NSRect)frame` (`drawBorder` defaults to `YES`).
    pub fn with_frame(frame: ViewRect) -> Self {
        Self {
            base: FileDragRecognisingState::with_frame(frame),
            draw_border: true,
            wants_layer: false,
            corner_radius: 0.0,
            border_width: INACTIVE_BORDER_WIDTH,
            border_color_token: ViewAppearance::Aqua.selected_control_color_token(),
            appearance: ViewAppearance::Aqua,
        }
    }

    /// Mirrors `- (instancetype)initWithCoder:(NSCoder *)coder` (`drawBorder` defaults to `YES`).
    pub fn from_coder() -> Self {
        Self::new()
    }

    /// Mirrors `@property (nonatomic, assign) BOOL drawBorder` getter.
    pub const fn draw_border(&self) -> bool {
        self.draw_border
    }

    /// Mirrors `@property (nonatomic, assign) BOOL drawBorder` setter.
    pub fn set_draw_border(&mut self, draw_border: bool) {
        self.draw_border = draw_border;
        if !draw_border {
            self.border_width = INACTIVE_BORDER_WIDTH;
        }
    }

    /// Exposes `drawBorder` state as a dynamic `VlcValue`.
    pub const fn draw_border_value(&self) -> VlcValue {
        VlcValue::Bool(self.draw_border)
    }

    /// Mirrors `- (void)enablePlayQueueItems`.
    pub fn enable_play_queue_items(&mut self) {
        self.base.setup_drag_recognition();
    }

    /// Assigns an explicit `DragDropTarget` delegate.
    pub fn set_drop_target(&mut self, target: Option<Box<dyn DragDropTarget>>) {
        self.base.drop_target = target;
    }

    /// Mirrors `- (BOOL)mouseDownCanMoveWindow`.
    pub const fn mouse_down_can_move_window(&self) -> bool {
        true
    }

    /// Mirrors `- (void)awakeFromNib`: enables layer backing, sets corner
    /// radius to `5.0`, and updates the border color for the current appearance.
    pub fn awake_from_nib(&mut self) {
        self.wants_layer = true;
        self.corner_radius = DEFAULT_CORNER_RADIUS;
        self.update_border_color();
    }

    /// Mirrors `- (void)updateBorderColor`.
    pub fn update_border_color(&mut self) {
        self.border_color_token = self.appearance.selected_control_color_token();
    }

    /// Mirrors `- (void)viewDidChangeEffectiveAppearance`.
    pub fn view_did_change_effective_appearance(&mut self, appearance: ViewAppearance) {
        self.appearance = appearance;
        self.update_border_color();
    }

    /// Mirrors `- (NSDragOperation)draggingEntered:(id <NSDraggingInfo>)sender`.
    pub fn dragging_entered(&mut self, pasteboard: &DragPasteboard) -> DragOperation {
        let operation = self.base.dragging_entered(pasteboard);
        if !operation.is_none() && self.draw_border {
            self.border_width = ACTIVE_BORDER_WIDTH;
        }
        operation
    }

    /// Mirrors `- (void)draggingEnded:(id <NSDraggingInfo>)sender`.
    pub fn dragging_ended(&mut self) {
        self.border_width = INACTIVE_BORDER_WIDTH;
    }

    /// Mirrors `- (void)draggingExited:(id <NSDraggingInfo>)sender`.
    pub fn dragging_exited(&mut self) {
        self.border_width = INACTIVE_BORDER_WIDTH;
    }

    /// Mirrors `- (void)concludeDragOperation:(id <NSDraggingInfo>)sender`.
    ///
    /// Resets the border width and routes the pasteboard either to the
    /// configured `DragDropTarget` or to play-queue item handling.
    pub fn conclude_drag_operation(&mut self, pasteboard: &DragPasteboard) -> VlcResult<bool> {
        self.border_width = INACTIVE_BORDER_WIDTH;

        if !self.base.drag_recognition_enabled {
            return Err(VlcError::Unsupported(
                "drag recognition is not enabled on VLCDragDropView".to_string(),
            ));
        }

        if let Some(target) = self.base.drop_target.as_mut() {
            return Ok(target.handle_pasteboard_from_drag_session(pasteboard));
        }

        let items = FileDragRecognisingState::handle_pasteboard_as_play_queue_items(pasteboard)?;
        self.base.last_play_queue_items = items;
        Ok(true)
    }

    pub const fn frame(&self) -> ViewRect {
        self.base.frame
    }

    pub const fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    pub const fn corner_radius(&self) -> f64 {
        self.corner_radius
    }

    pub const fn border_width(&self) -> f64 {
        self.border_width
    }

    pub const fn border_color_token(&self) -> &'static str {
        self.border_color_token
    }

    pub const fn is_drag_recognition_enabled(&self) -> bool {
        self.base.drag_recognition_enabled
    }

    pub fn registered_dragged_types(&self) -> &[String] {
        &self.base.registered_dragged_types
    }

    pub fn last_play_queue_items(&self) -> &[String] {
        &self.base.last_play_queue_items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingDropTarget {
        received: Vec<String>,
        accept: bool,
    }

    impl DragDropTarget for RecordingDropTarget {
        fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &DragPasteboard) -> bool {
            self.received = pasteboard.non_empty_items();
            self.accept
        }
    }

    #[test]
    fn drop_disabled_image_view_unregisters_drag_types_on_awake() {
        let mut image_view = VlcDropDisabledImageView::new();
        assert!(image_view.accepts_drag());
        assert!(!image_view.is_awake_from_nib_called());

        image_view.awake_from_nib();
        assert!(image_view.is_awake_from_nib_called());
        assert!(!image_view.accepts_drag());
        assert!(image_view.registered_dragged_types().is_empty());
    }

    #[test]
    fn drag_drop_view_defaults_and_border_lifecycle() {
        let mut view = VlcDragDropView::with_frame(ViewRect::new(0.0, 0.0, 320.0, 240.0));
        assert!(view.draw_border());
        assert_eq!(view.draw_border_value(), VlcValue::Bool(true));
        assert!(view.mouse_down_can_move_window());

        view.awake_from_nib();
        assert!(view.wants_layer());
        assert_eq!(view.corner_radius(), DEFAULT_CORNER_RADIUS);
        assert_eq!(view.border_width(), INACTIVE_BORDER_WIDTH);

        view.enable_play_queue_items();
        assert!(view.is_drag_recognition_enabled());

        let pasteboard = DragPasteboard::from_file_paths(["file:///tmp/sample.mkv"]);
        let op = view.dragging_entered(&pasteboard);
        assert_eq!(op, DragOperation::COPY);
        assert_eq!(view.border_width(), ACTIVE_BORDER_WIDTH);

        view.dragging_exited();
        assert_eq!(view.border_width(), INACTIVE_BORDER_WIDTH);

        view.set_draw_border(false);
        let op_no_border = view.dragging_entered(&pasteboard);
        assert_eq!(op_no_border, DragOperation::COPY);
        assert_eq!(view.border_width(), INACTIVE_BORDER_WIDTH);
    }

    #[test]
    fn conclude_drag_routes_to_play_queue_or_custom_target() {
        let mut view = VlcDragDropView::from_coder();
        let pasteboard = DragPasteboard::from_file_paths(["/media/track1.flac", "  "]);

        // Before enable_play_queue_items(), concluding a drag returns Unsupported.
        let err = view.conclude_drag_operation(&pasteboard).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        view.enable_play_queue_items();
        assert_eq!(view.conclude_drag_operation(&pasteboard), Ok(true));
        assert_eq!(view.last_play_queue_items(), &["/media/track1.flac"]);

        // Empty pasteboard fails cleanly with InvalidArg.
        let empty = DragPasteboard::new();
        assert!(matches!(
            view.conclude_drag_operation(&empty),
            Err(VlcError::InvalidArg(_))
        ));

        // Explicit drop target overrides default play-queue handling.
        view.set_drop_target(Some(Box::new(RecordingDropTarget {
            received: Vec::new(),
            accept: true,
        })));
        assert_eq!(view.conclude_drag_operation(&pasteboard), Ok(true));
    }

    #[test]
    fn appearance_change_updates_border_color_token() {
        let mut view = VlcDragDropView::new();
        view.awake_from_nib();
        assert_eq!(
            view.border_color_token(),
            ViewAppearance::Aqua.selected_control_color_token()
        );

        view.view_did_change_effective_appearance(ViewAppearance::DarkAqua);
        assert_eq!(
            view.border_color_token(),
            ViewAppearance::DarkAqua.selected_control_color_token()
        );
    }
}
