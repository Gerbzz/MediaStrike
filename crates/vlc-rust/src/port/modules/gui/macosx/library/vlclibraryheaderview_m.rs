//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryHeaderView.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryHeaderView.m` (and `.h`)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)
//!
//! This module faithfully models the macOS library header view layout geometry,
//! spacing constants (`VLCUIUnits`), OS-version-dependent visual-effect / glass
//! background styling, appearance KVO border updates, label/button stack
//! configuration, represented-item binding with fallback strings, and
//! play/enqueue action dispatch in safe, self-contained pure Rust.

#[allow(unused_imports)]
use crate::prelude::*;

/// Fixed base height of the library header view (`VLCLibraryHeaderViewHeight`).
pub const VLC_LIBRARY_HEADER_VIEW_HEIGHT: f64 = 66.0;

/// Reuse/view identifier for the library header view (`VLCLibraryHeaderViewIdentifier`).
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderView";

/// Spacing and sizing constants mirrored from `VLCUIUnits`.
pub mod ui_units {
    pub const LARGE_SPACING: f64 = 16.0;
    pub const MEDIUM_SPACING: f64 = 8.0;
    pub const SMALL_SPACING: f64 = 4.0;
    pub const CORNER_RADIUS: f64 = 4.0;
    pub const BORDER_THICKNESS: f64 = 1.0;
    pub const SMALL_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 32.0;
}

/// Key path observed on `NSApplication.sharedApplication` for appearance changes.
pub const EFFECTIVE_APPEARANCE_KEY_PATH: &str = "effectiveAppearance";

/// Localized action button labels (matching `_NS("Play")` and `_NS("Append to Play Queue")`).
pub const PLAY_BUTTON_LABEL: &str = "Play";
pub const QUEUE_BUTTON_LABEL: &str = "Append to Play Queue";

/// Legacy template image identifiers and macOS 11+ SF Symbol names.
pub const PLAY_TEMPLATE_IMAGE_NAME: &str = "VLCPlayTemplateImage";
pub const QUEUE_TEMPLATE_IMAGE_NAME: &str = "NSListViewTemplate";
pub const PLAY_SYMBOL_NAME: &str = "play.fill";
pub const QUEUE_SYMBOL_NAME: &str = "text.line.last.and.arrowtriangle.forward";

/// Semantic macOS version used to evaluate `@available(macOS ...)` branches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
}

impl MacOsVersion {
    pub const MACOS_10_14: Self = Self { major: 10, minor: 14 };
    pub const MACOS_11_0: Self = Self { major: 11, minor: 0 };
    pub const MACOS_26_0: Self = Self { major: 26, minor: 0 };

    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    pub const fn at_least(self, required: Self) -> bool {
        self.major > required.major
            || (self.major == required.major && self.minor >= required.minor)
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::MACOS_11_0
    }
}

/// 2D rectangle corresponding to `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Autoresizing mask bitflags (`NSViewAutoresizingMask`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AutoresizingMask(pub u32);

impl AutoresizingMask {
    pub const NONE: Self = Self(0);
    pub const WIDTH_SIZABLE: Self = Self(1 << 1);
}

/// Semantic font role for header labels.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HeaderFont {
    VlcLibrarySectionHeader,
    VlcLibrarySubsectionSubheader,
}

/// Semantic color token used by `VLCLibraryHeaderView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HeaderColor {
    Clear,
    WindowBackground,
    Label,
    SecondaryLabel,
    VlcSubtleBorder,
    VlcDarkSubtleBorder,
    VlcLightSubtleBorder,
    VlcAccent,
}

/// Horizontal text alignment (`NSTextAlignment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// Line break mode (`NSLineBreakMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LineBreakMode {
    ByTruncatingTail,
}

/// Stack orientation (`NSUserInterfaceLayoutOrientation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Stack alignment (`NSLayoutAttribute`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LayoutAlignment {
    Leading,
    CenterY,
}

/// Auto Layout hugging/compression priority (`NSLayoutPriority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LayoutPriority {
    DefaultLow,
    Required,
}

/// `CALayer` styling state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LayerStyle {
    pub background_color: Option<HeaderColor>,
    pub border_color: Option<HeaderColor>,
    pub border_width: f64,
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self {
            background_color: None,
            border_color: None,
            border_width: 0.0,
            corner_radius: 0.0,
            masks_to_bounds: false,
        }
    }
}

/// Background view variant selected during initialization.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BackgroundKind {
    None,
    VisualEffect { uses_glass_effect: bool },
    FallbackSolid,
}

/// Active constraints applied to `backgroundView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum BackgroundConstraints {
    Unset,
    FillSuperview,
    Inset {
        top: f64,
        leading: f64,
        trailing: f64,
        bottom: f64,
    },
}

/// Horizontal content constraint specification between `labelsStackView` and `buttonsStackView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ContentLayoutConstraints {
    pub leading_inset: f64,
    pub trailing_inset: f64,
    pub min_inter_stack_spacing: f64,
}

/// Model of an `NSTextField` label in the header view.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelModel {
    pub string_value: String,
    pub font: HeaderFont,
    pub text_color: HeaderColor,
    pub alignment: TextAlignment,
    pub line_break_mode: LineBreakMode,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub hidden: bool,
}

impl LabelModel {
    fn build(font: HeaderFont, text_color: HeaderColor, alignment: TextAlignment) -> Self {
        Self {
            string_value: String::new(),
            font,
            text_color,
            alignment,
            line_break_mode: LineBreakMode::ByTruncatingTail,
            translates_autoresizing_mask_into_constraints: false,
            hidden: false,
        }
    }
}

/// Button selector target action (`play:` or `enqueue:`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HeaderButtonAction {
    Play,
    Queue,
}

/// Model of an `NSButton` action button in the header view.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionButtonModel {
    pub title: String,
    pub image_name: &'static str,
    pub tool_tip: &'static str,
    pub accessibility_label: &'static str,
    pub action: HeaderButtonAction,
    pub width_constant: f64,
    pub content_tint_color: Option<HeaderColor>,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub enabled: bool,
}

impl ActionButtonModel {
    fn build(
        image_name: &'static str,
        label: &'static str,
        action: HeaderButtonAction,
        os_version: MacOsVersion,
    ) -> Self {
        let content_tint_color = if os_version.at_least(MacOsVersion::MACOS_10_14) {
            Some(HeaderColor::VlcAccent)
        } else {
            None
        };
        Self {
            title: String::new(),
            image_name,
            tool_tip: label,
            accessibility_label: label,
            action,
            width_constant: ui_units::SMALL_PLAYBACK_CONTROL_BUTTON_SIZE,
            content_tint_color,
            translates_autoresizing_mask_into_constraints: false,
            enabled: true,
        }
    }
}

/// Model of an `NSStackView` container.
#[derive(Debug, Clone, PartialEq)]
pub struct StackViewModel {
    pub orientation: LayoutOrientation,
    pub alignment: LayoutAlignment,
    pub spacing: f64,
    pub horizontal_hugging_priority: LayoutPriority,
    pub horizontal_compression_resistance_priority: LayoutPriority,
    pub translates_autoresizing_mask_into_constraints: bool,
}

/// Media library item fields consumed by `VLCLibraryHeaderView` (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryItem {
    pub display_string: Option<String>,
    pub primary_detail_string: Option<String>,
}

impl VlcMediaLibraryItem {
    pub fn new(
        display_string: Option<impl Into<String>>,
        primary_detail_string: Option<impl Into<String>>,
    ) -> Self {
        Self {
            display_string: display_string.map(Into::into),
            primary_detail_string: primary_detail_string.map(Into::into),
        }
    }

    /// Construct a library item view-model from VLC metadata (`VlcMeta`).
    pub fn from_vlc_meta(meta: &VlcMeta) -> Self {
        Self {
            display_string: meta.get("title").map(str::to_owned),
            primary_detail_string: meta
                .get("artist")
                .or_else(|| meta.get("album"))
                .map(str::to_owned),
        }
    }
}

/// Represented library item (`VLCLibraryRepresentedItem`).
///
/// Tracks the optional underlying item and records `play()` / `queue()` invocations.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item: Option<VlcMediaLibraryItem>,
    pub play_count: usize,
    pub queue_count: usize,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: Option<VlcMediaLibraryItem>) -> Self {
        Self {
            item,
            play_count: 0,
            queue_count: 0,
        }
    }

    pub fn play(&mut self) {
        self.play_count += 1;
    }

    pub fn queue(&mut self) {
        self.queue_count += 1;
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHeaderView {
    pub frame: Rect,
    pub autoresizing_mask: AutoresizingMask,
    pub os_version: MacOsVersion,
    pub shows_background: bool,
    internal_padding_added_for_content_view: bool,
    represented_item: Option<VlcLibraryRepresentedItem>,

    pub background_kind: BackgroundKind,
    pub background_layer: LayerStyle,
    pub background_constraints: BackgroundConstraints,
    pub background_top_inset: f64,
    pub background_bottom_inset: f64,

    pub root_layer: LayerStyle,
    pub content_constraints: ContentLayoutConstraints,
    pub observes_effective_appearance: bool,

    pub labels_stack_view: StackViewModel,
    pub buttons_stack_view: StackViewModel,
    pub title_field: LabelModel,
    pub detail_field: LabelModel,
    pub play_button: ActionButtonModel,
    pub queue_button: ActionButtonModel,
}

impl VlcLibraryHeaderView {
    /// `+ (CGFloat)internalPaddingHeight`
    pub const fn internal_padding_height(os_version: MacOsVersion) -> f64 {
        let top_inset = ui_units::LARGE_SPACING + ui_units::MEDIUM_SPACING;
        let bottom_inset = if os_version.at_least(MacOsVersion::MACOS_26_0) {
            ui_units::LARGE_SPACING + ui_units::MEDIUM_SPACING + ui_units::SMALL_SPACING
        } else {
            0.0
        };
        top_inset + bottom_inset
    }

    /// `+ (CGFloat)paddedHeaderViewHeight`
    pub const fn padded_header_view_height(os_version: MacOsVersion) -> f64 {
        VLC_LIBRARY_HEADER_VIEW_HEIGHT + Self::internal_padding_height(os_version)
    }

    /// `+ (instancetype)paddedHeaderView`
    pub fn padded_header_view(os_version: MacOsVersion, uses_glass_effect: bool) -> Self {
        let frame = Rect::new(0.0, 0.0, 0.0, Self::padded_header_view_height(os_version));
        let mut header_view =
            Self::with_environment(frame, true, true, os_version, uses_glass_effect);
        header_view.autoresizing_mask = AutoresizingMask::WIDTH_SIZABLE;
        header_view
    }

    /// `- (instancetype)initWithFrame:(NSRect)frameRect`
    pub fn new(frame: Rect) -> Self {
        Self::with_shows_background(frame, true)
    }

    /// `- (instancetype)initWithFrame:(NSRect)frameRect showsBackground:(BOOL)showsBackground`
    pub fn with_shows_background(frame: Rect, shows_background: bool) -> Self {
        Self::with_environment(frame, shows_background, false, MacOsVersion::default(), false)
    }

    /// `- (instancetype)initWithCoder:(NSCoder *)coder`
    pub fn from_coder(os_version: MacOsVersion, uses_glass_effect: bool) -> Self {
        Self::with_environment(Rect::default(), true, false, os_version, uses_glass_effect)
    }

    /// `- (instancetype)initWithFrame:(NSRect)frameRect withInternalPaddingAddedForContentView:(BOOL)`
    pub fn with_internal_padding(
        frame: Rect,
        internal_padding_added_for_content_view: bool,
    ) -> Self {
        Self::with_environment(
            frame,
            true,
            internal_padding_added_for_content_view,
            MacOsVersion::default(),
            false,
        )
    }

    /// Constructs a `VlcLibraryHeaderView` with explicit OS version and glass-effect capabilities.
    pub fn with_environment(
        frame: Rect,
        shows_background: bool,
        internal_padding_added_for_content_view: bool,
        os_version: MacOsVersion,
        uses_glass_effect: bool,
    ) -> Self {
        let background_top_inset = ui_units::LARGE_SPACING + ui_units::MEDIUM_SPACING;
        let mut background_bottom_inset = 0.0;
        let mut background_layer = LayerStyle::default();

        let background_kind = if shows_background {
            if os_version.at_least(MacOsVersion::MACOS_10_14) {
                if uses_glass_effect {
                    background_bottom_inset =
                        ui_units::LARGE_SPACING + ui_units::MEDIUM_SPACING + ui_units::SMALL_SPACING;
                }
                BackgroundKind::VisualEffect { uses_glass_effect }
            } else {
                background_layer.background_color = Some(HeaderColor::WindowBackground);
                BackgroundKind::FallbackSolid
            }
        } else {
            BackgroundKind::None
        };

        let title_field = LabelModel::build(
            HeaderFont::VlcLibrarySectionHeader,
            HeaderColor::Label,
            TextAlignment::Left,
        );
        let detail_field = LabelModel::build(
            HeaderFont::VlcLibrarySubsectionSubheader,
            HeaderColor::SecondaryLabel,
            TextAlignment::Left,
        );

        let (play_image, queue_image) = if os_version.at_least(MacOsVersion::MACOS_11_0) {
            (PLAY_SYMBOL_NAME, QUEUE_SYMBOL_NAME)
        } else {
            (PLAY_TEMPLATE_IMAGE_NAME, QUEUE_TEMPLATE_IMAGE_NAME)
        };

        let play_button = ActionButtonModel::build(
            play_image,
            PLAY_BUTTON_LABEL,
            HeaderButtonAction::Play,
            os_version,
        );
        let queue_button = ActionButtonModel::build(
            queue_image,
            QUEUE_BUTTON_LABEL,
            HeaderButtonAction::Queue,
            os_version,
        );

        let labels_stack_view = StackViewModel {
            orientation: LayoutOrientation::Vertical,
            alignment: LayoutAlignment::Leading,
            spacing: ui_units::SMALL_SPACING,
            horizontal_hugging_priority: LayoutPriority::DefaultLow,
            horizontal_compression_resistance_priority: LayoutPriority::Required,
            translates_autoresizing_mask_into_constraints: false,
        };

        let buttons_stack_view = StackViewModel {
            orientation: LayoutOrientation::Horizontal,
            alignment: LayoutAlignment::CenterY,
            spacing: ui_units::SMALL_SPACING,
            horizontal_hugging_priority: LayoutPriority::Required,
            horizontal_compression_resistance_priority: LayoutPriority::Required,
            translates_autoresizing_mask_into_constraints: false,
        };

        let horizontal_content_inset = ui_units::MEDIUM_SPACING;
        let content_constraints = ContentLayoutConstraints {
            leading_inset: horizontal_content_inset,
            trailing_inset: horizontal_content_inset,
            min_inter_stack_spacing: ui_units::LARGE_SPACING,
        };

        let root_layer = LayerStyle {
            background_color: Some(HeaderColor::Clear),
            border_color: None,
            border_width: 0.0,
            corner_radius: 0.0,
            masks_to_bounds: false,
        };

        let mut observes_effective_appearance = false;
        if shows_background && !os_version.at_least(MacOsVersion::MACOS_26_0) {
            background_layer.border_color = Some(HeaderColor::VlcSubtleBorder);
            background_layer.border_width = ui_units::BORDER_THICKNESS;
            background_layer.corner_radius = ui_units::CORNER_RADIUS;
            background_layer.masks_to_bounds = true;
            if os_version.at_least(MacOsVersion::MACOS_10_14) {
                observes_effective_appearance = true;
            }
        }

        let mut view = Self {
            frame,
            autoresizing_mask: AutoresizingMask::NONE,
            os_version,
            shows_background,
            internal_padding_added_for_content_view,
            represented_item: None,
            background_kind,
            background_layer,
            background_constraints: BackgroundConstraints::Unset,
            background_top_inset,
            background_bottom_inset,
            root_layer,
            content_constraints,
            observes_effective_appearance,
            labels_stack_view,
            buttons_stack_view,
            title_field,
            detail_field,
            play_button,
            queue_button,
        };
        view.update_background_constraints();
        view
    }

    /// `- (void)updateBackgroundConstraints`
    pub fn update_background_constraints(&mut self) {
        if self.background_kind == BackgroundKind::None {
            self.background_constraints = BackgroundConstraints::Unset;
            return;
        }
        if !self.internal_padding_added_for_content_view {
            self.background_constraints = BackgroundConstraints::FillSuperview;
            return;
        }
        self.background_constraints = BackgroundConstraints::Inset {
            top: self.background_top_inset,
            leading: 0.0,
            trailing: 0.0,
            bottom: -self.background_bottom_inset,
        };
    }

    /// `internalPaddingAddedForContentView` getter.
    pub const fn internal_padding_added_for_content_view(&self) -> bool {
        self.internal_padding_added_for_content_view
    }

    /// `- (void)setInternalPaddingAddedForContentView:(BOOL)`
    pub fn set_internal_padding_added_for_content_view(
        &mut self,
        internal_padding_added_for_content_view: bool,
    ) {
        if self.internal_padding_added_for_content_view == internal_padding_added_for_content_view {
            return;
        }
        self.internal_padding_added_for_content_view = internal_padding_added_for_content_view;
        self.update_background_constraints();
    }

    /// `- (void)observeValueForKeyPath:ofObject:change:context:`
    ///
    /// Updates `background_layer.border_color` when `effectiveAppearance` changes
    /// on macOS 10.14..<26.0. Returns `true` if the border color was updated.
    pub fn observe_value_for_key_path(
        &mut self,
        key_path: &str,
        should_show_dark_appearance: bool,
    ) -> bool {
        if self.os_version.at_least(MacOsVersion::MACOS_26_0) {
            return false;
        }
        if key_path == EFFECTIVE_APPEARANCE_KEY_PATH
            && self.os_version.at_least(MacOsVersion::MACOS_10_14)
        {
            if self.background_kind == BackgroundKind::None {
                return false;
            }
            self.background_layer.border_color = Some(if should_show_dark_appearance {
                HeaderColor::VlcDarkSubtleBorder
            } else {
                HeaderColor::VlcLightSubtleBorder
            });
            return true;
        }
        false
    }

    /// `- (BOOL)hidesTitle`
    pub const fn hides_title(&self) -> bool {
        self.title_field.hidden
    }

    /// `- (void)setHidesTitle:(BOOL)hidesTitle`
    pub fn set_hides_title(&mut self, hides_title: bool) {
        self.title_field.hidden = hides_title;
    }

    /// `representedItem` getter.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// `- (void)setRepresentedItem:(VLCLibraryRepresentedItem *)representedItem`
    pub fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>) {
        self.represented_item = represented_item;
        self.apply_represented_item_with_fallback(None, None);
    }

    /// `- (void)applyRepresentedItemWithFallbackTitle:(NSString *)fallbackTitle fallbackDetail:(NSString *)fallbackDetail`
    pub fn apply_represented_item_with_fallback(
        &mut self,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        let item = self.represented_item.as_ref().and_then(|r| r.item.as_ref());
        let Some(item) = item else {
            self.title_field.string_value = fallback_title.unwrap_or("").to_owned();
            self.detail_field.string_value = fallback_detail.unwrap_or("").to_owned();
            self.play_button.enabled = false;
            self.queue_button.enabled = false;
            return;
        };

        self.title_field.string_value = item
            .display_string
            .as_deref()
            .or(fallback_title)
            .unwrap_or("")
            .to_owned();
        self.detail_field.string_value = item
            .primary_detail_string
            .as_deref()
            .or(fallback_detail)
            .unwrap_or("")
            .to_owned();
        self.play_button.enabled = true;
        self.queue_button.enabled = true;
    }

    /// `- (void)updateWithRepresentedItem:fallbackTitle:fallbackDetail:`
    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.represented_item = represented_item;
        self.apply_represented_item_with_fallback(fallback_title, fallback_detail);
    }

    /// `- (void)play:(id)sender`
    ///
    /// Dispatches play to `represented_item`. Returns `Err(VlcError::NoObj)` when
    /// no represented item is bound.
    pub fn play(&mut self) -> VlcResult<()> {
        match self.represented_item.as_mut() {
            Some(item) => {
                item.play();
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }

    /// `- (void)enqueue:(id)sender`
    ///
    /// Dispatches enqueue to `represented_item`. Returns `Err(VlcError::NoObj)` when
    /// no represented item is bound.
    pub fn enqueue(&mut self) -> VlcResult<()> {
        match self.represented_item.as_mut() {
            Some(item) => {
                item.queue();
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_height_and_glass_insets_match_macos_versions() {
        assert_eq!(VLC_LIBRARY_HEADER_VIEW_HEIGHT, 66.0);
        assert_eq!(VLC_LIBRARY_HEADER_VIEW_IDENTIFIER, "VLCLibraryHeaderView");

        // Pre-macOS 26: top inset = 16 + 8 = 24, bottom inset = 0
        assert_eq!(
            VlcLibraryHeaderView::internal_padding_height(MacOsVersion::MACOS_11_0),
            24.0
        );
        assert_eq!(
            VlcLibraryHeaderView::padded_header_view_height(MacOsVersion::MACOS_11_0),
            90.0
        );

        // macOS 26+: top = 24, bottom = 16 + 8 + 4 = 28 -> 52 total, 118 padded height
        assert_eq!(
            VlcLibraryHeaderView::internal_padding_height(MacOsVersion::MACOS_26_0),
            52.0
        );
        assert_eq!(
            VlcLibraryHeaderView::padded_header_view_height(MacOsVersion::MACOS_26_0),
            118.0
        );

        let padded = VlcLibraryHeaderView::padded_header_view(MacOsVersion::MACOS_26_0, true);
        assert_eq!(padded.frame, Rect::new(0.0, 0.0, 0.0, 118.0));
        assert_eq!(padded.autoresizing_mask, AutoresizingMask::WIDTH_SIZABLE);
        assert!(padded.internal_padding_added_for_content_view());
        assert_eq!(
            padded.background_constraints,
            BackgroundConstraints::Inset {
                top: 24.0,
                leading: 0.0,
                trailing: 0.0,
                bottom: -28.0,
            }
        );
    }

    #[test]
    fn background_and_appearance_observation_follow_os_version_rules() {
        // Without background: no layer border, no appearance observer, unset constraints.
        let mut no_bg = VlcLibraryHeaderView::with_shows_background(Rect::default(), false);
        assert_eq!(no_bg.background_kind, BackgroundKind::None);
        assert_eq!(no_bg.background_constraints, BackgroundConstraints::Unset);
        assert!(!no_bg.observes_effective_appearance);
        assert!(!no_bg.observe_value_for_key_path(EFFECTIVE_APPEARANCE_KEY_PATH, true));

        // macOS 11: visual effect background with subtle border and appearance KVO.
        let mut v11 = VlcLibraryHeaderView::with_environment(
            Rect::new(0.0, 0.0, 300.0, 66.0),
            true,
            false,
            MacOsVersion::MACOS_11_0,
            false,
        );
        assert_eq!(
            v11.background_kind,
            BackgroundKind::VisualEffect {
                uses_glass_effect: false
            }
        );
        assert_eq!(v11.background_constraints, BackgroundConstraints::FillSuperview);
        assert!(v11.observes_effective_appearance);
        assert_eq!(
            v11.background_layer.border_color,
            Some(HeaderColor::VlcSubtleBorder)
        );
        assert!(v11.observe_value_for_key_path(EFFECTIVE_APPEARANCE_KEY_PATH, true));
        assert_eq!(
            v11.background_layer.border_color,
            Some(HeaderColor::VlcDarkSubtleBorder)
        );
        assert!(v11.observe_value_for_key_path(EFFECTIVE_APPEARANCE_KEY_PATH, false));
        assert_eq!(
            v11.background_layer.border_color,
            Some(HeaderColor::VlcLightSubtleBorder)
        );

        // macOS 26+: skips border styling and ignores appearance KVO.
        let mut v26 = VlcLibraryHeaderView::with_environment(
            Rect::default(),
            true,
            true,
            MacOsVersion::MACOS_26_0,
            true,
        );
        assert!(!v26.observes_effective_appearance);
        assert_eq!(v26.background_layer.border_color, None);
        assert!(!v26.observe_value_for_key_path(EFFECTIVE_APPEARANCE_KEY_PATH, true));
    }

    #[test]
    fn represented_item_fallback_and_actions_behave_faithfully() {
        let mut view = VlcLibraryHeaderView::new(Rect::new(0.0, 0.0, 400.0, 66.0));
        assert!(!view.hides_title());
        view.set_hides_title(true);
        assert!(view.hides_title());

        // Missing item disables action buttons and uses fallbacks.
        view.update_with_represented_item(None, Some("Fallback Title"), Some("Fallback Detail"));
        assert_eq!(view.title_field.string_value, "Fallback Title");
        assert_eq!(view.detail_field.string_value, "Fallback Detail");
        assert!(!view.play_button.enabled);
        assert!(!view.queue_button.enabled);
        assert_eq!(view.play(), Err(VlcError::NoObj));
        assert_eq!(view.enqueue(), Err(VlcError::NoObj));

        // Represented item with partial metadata uses item displayString and fallback detail.
        let item = VlcMediaLibraryItem::new(Some("Album Title"), None::<String>);
        view.update_with_represented_item(
            Some(VlcLibraryRepresentedItem::new(Some(item))),
            Some("Unused Fallback"),
            Some("12 tracks"),
        );
        assert_eq!(view.title_field.string_value, "Album Title");
        assert_eq!(view.detail_field.string_value, "12 tracks");
        assert!(view.play_button.enabled);
        assert!(view.queue_button.enabled);
        assert_eq!(view.play(), Ok(()));
        assert_eq!(view.enqueue(), Ok(()));
        assert_eq!(view.represented_item().unwrap().play_count, 1);
        assert_eq!(view.represented_item().unwrap().queue_count, 1);

        // VlcMeta bridge populates display and detail fields.
        let mut meta = VlcMeta::new();
        meta.set("title", "Track One");
        meta.set("artist", "Example Artist");
        let meta_item = VlcMediaLibraryItem::from_vlc_meta(&meta);
        view.set_represented_item(Some(VlcLibraryRepresentedItem::new(Some(meta_item))));
        assert_eq!(view.title_field.string_value, "Track One");
        assert_eq!(view.detail_field.string_value, "Example Artist");
    }

    #[test]
    fn toggling_internal_padding_updates_background_constraints() {
        let mut view = VlcLibraryHeaderView::with_internal_padding(Rect::default(), false);
        assert_eq!(view.background_constraints, BackgroundConstraints::FillSuperview);

        view.set_internal_padding_added_for_content_view(true);
        assert_eq!(
            view.background_constraints,
            BackgroundConstraints::Inset {
                top: 24.0,
                leading: 0.0,
                trailing: 0.0,
                bottom: 0.0,
            }
        );

        view.set_internal_padding_added_for_content_view(false);
        assert_eq!(view.background_constraints, BackgroundConstraints::FillSuperview);
    }
}
