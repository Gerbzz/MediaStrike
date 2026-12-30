//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCTimeField.m`
//! (and its companion header `modules/gui/macosx/views/VLCTimeField.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCTimeField.m`
//! - Copyright (C) 2003-2017 VLC authors and VideoLAN
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Preference key for displaying elapsed playback time (`VLCTimeFieldDisplayTimeAsElapsed`).
pub const VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED: &str = "DisplayTimeAsTimeElapsed";

/// Preference key for displaying remaining playback time (`VLCTimeFieldDisplayTimeAsRemaining`).
pub const VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING: &str = "DisplayTimeAsTimeRemaining";

/// Cocoa `NSButtonType` subset used by `VLCTimeField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonType {
    MomentaryLight,
    PushOnPushOff,
    Toggle,
    Switch,
    Radio,
    MomentaryChange,
    OnOff,
    MomentaryPushIn,
}

/// Cocoa `NSBezelStyle` subset used by `VLCTimeField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BezelStyle {
    Rounded,
    RegularSquare,
    Disclosure,
    ShadowlessSquare,
    Circular,
    TexturedSquare,
    HelpButton,
    SmallSquare,
    TexturedRounded,
    RoundRect,
    Recessed,
    RoundedDisclosure,
    Inline,
}

/// Cocoa `NSFocusRingType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FocusRingType {
    Default,
    None,
    Exterior,
}

/// Cocoa `NSCellImagePosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImagePosition {
    NoImage,
    ImageOnly,
    ImageLeft,
    ImageRight,
    ImageBelow,
    ImageAbove,
    ImageOverlaps,
}

/// Cocoa `NSLineBreakMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LineBreakMode {
    ByWordWrapping,
    ByCharWrapping,
    ByClipping,
    ByTruncatingHead,
    ByTruncatingTail,
    ByTruncatingMiddle,
}

/// Cocoa `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Left,
    Right,
    Center,
    Justified,
    Natural,
}

/// 2D rectangle matching `NSRect`.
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

/// Minimal mouse event abstraction matching `NSEvent` fields read by `VLCTimeField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MouseEvent {
    pub click_count: u32,
}

impl MouseEvent {
    pub const fn new(click_count: u32) -> Self {
        Self { click_count }
    }
}

/// Font specification mirroring `NSFont` attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub family: String,
    pub size_pt: f64,
}

impl FontSpec {
    pub const SMALL_SYSTEM_FONT_SIZE: f64 = 11.0;

    pub fn system_font_of_size(size_pt: f64) -> Self {
        Self {
            family: ".AppleSystemUIFont".to_owned(),
            size_pt,
        }
    }

    pub fn small_system() -> Self {
        Self::system_font_of_size(Self::SMALL_SYSTEM_FONT_SIZE)
    }
}

impl Default for FontSpec {
    fn default() -> Self {
        Self::small_system()
    }
}

/// Semantic/named color specification mirroring `NSColor`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum ColorSpec {
    LabelColor,
    Custom(String),
}

impl Default for ColorSpec {
    fn default() -> Self {
        Self::LabelColor
    }
}

/// Paragraph style mirroring `NSMutableParagraphStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ParagraphStyle {
    pub alignment: TextAlignment,
    pub line_break_mode: LineBreakMode,
}

impl Default for ParagraphStyle {
    fn default() -> Self {
        Self {
            alignment: TextAlignment::Left,
            line_break_mode: LineBreakMode::ByClipping,
        }
    }
}

/// Text attributes dictionary mirroring `NSDictionary<NSAttributedStringKey, id>`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextAttributes {
    pub font: Option<FontSpec>,
    pub foreground_color: Option<ColorSpec>,
    pub paragraph_style: Option<ParagraphStyle>,
}

/// Attributed string mirroring `NSAttributedString`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AttributedString {
    pub string: String,
    pub attributes: TextAttributes,
}

impl AttributedString {
    pub fn new(string: impl Into<String>, attributes: TextAttributes) -> Self {
        Self {
            string: string.into(),
            attributes,
        }
    }

    pub fn len(&self) -> usize {
        self.string.len()
    }

    pub fn is_empty(&self) -> bool {
        self.string.is_empty()
    }
}

/// Button cell state mirroring `NSButtonCell` fields accessed by `VLCTimeField`.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonCell {
    pub font: Option<FontSpec>,
    pub line_break_mode: LineBreakMode,
    pub alignment: TextAlignment,
}

impl Default for ButtonCell {
    fn default() -> Self {
        Self {
            font: Some(FontSpec::small_system()),
            line_break_mode: LineBreakMode::ByClipping,
            alignment: TextAlignment::Left,
        }
    }
}

/// In-memory preferences store modeling `NSUserDefaults.standardUserDefaults`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserDefaults {
    registered_defaults: HashMap<String, bool>,
    values: HashMap<String, bool>,
}

impl UserDefaults {
    /// Creates an empty defaults store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a defaults store with `VLCTimeField`'s `+initialize` defaults registered.
    pub fn with_vlc_defaults() -> Self {
        let mut defaults = Self::new();
        VlcTimeField::initialize_defaults(&mut defaults);
        defaults
    }

    /// Equivalent to `[NSUserDefaults registerDefaults:]` for boolean keys.
    pub fn register_default_bool(&mut self, key: impl Into<String>, value: bool) {
        self.registered_defaults.insert(key.into(), value);
    }

    /// Equivalent to `[NSUserDefaults boolForKey:]`.
    pub fn bool_for_key(&self, key: &str) -> bool {
        if let Some(&v) = self.values.get(key) {
            v
        } else if let Some(&v) = self.registered_defaults.get(key) {
            v
        } else {
            false
        }
    }

    /// Equivalent to `[NSUserDefaults setBool:forKey:]`.
    pub fn set_bool_for_key(&mut self, value: bool, key: impl Into<String>) {
        self.values.insert(key.into(), value);
    }
}

/// High-level action produced by `VlcTimeField::mouse_down`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TimeFieldAction {
    /// Single click toggled whether remaining time is displayed.
    ToggledTimeRemaining(bool),
    /// Double (or multi) click requested `[VLCMain.sharedInstance.mainMenu goToSpecificTime:nil]`.
    GoToSpecificTime,
}

/// Pure-Rust representation of macOS `VLCTimeField` (`NSButton` subclass for playback time fields).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTimeField {
    frame: Rect,
    identifier: Option<String>,
    preferences_identifier: Option<String>,
    is_time_remaining: bool,
    cached_time: Option<String>,
    remaining_time: Option<String>,
    title_font: Option<FontSpec>,
    title_color: Option<ColorSpec>,
    bordered: bool,
    button_type: ButtonType,
    bezel_style: BezelStyle,
    focus_ring_type: FocusRingType,
    image_position: ImagePosition,
    title: String,
    attributed_title: AttributedString,
    cell: ButtonCell,
    defaults: UserDefaults,
}

impl VlcTimeField {
    /// Equivalent to `+ (void)initialize`.
    ///
    /// Registers `{ VLCTimeFieldDisplayTimeAsRemaining : NO }` in defaults.
    pub fn initialize_defaults(defaults: &mut UserDefaults) {
        defaults.register_default_bool(VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING, false);
    }

    /// Equivalent to `- (instancetype)initWithFrame:(NSRect)frameRect`.
    pub fn init_with_frame(frame: Rect, mut defaults: UserDefaults) -> Self {
        Self::initialize_defaults(&mut defaults);
        let mut field = Self {
            frame,
            identifier: None,
            preferences_identifier: None,
            is_time_remaining: false,
            cached_time: None,
            remaining_time: None,
            title_font: None,
            title_color: None,
            bordered: true,
            button_type: ButtonType::MomentaryPushIn,
            bezel_style: BezelStyle::Rounded,
            focus_ring_type: FocusRingType::Default,
            image_position: ImagePosition::ImageLeft,
            title: String::new(),
            attributed_title: AttributedString::default(),
            cell: ButtonCell::default(),
            defaults,
        };
        field.setup();
        field
    }

    /// Equivalent to `- (instancetype)initWithCoder:(NSCoder *)coder` when decoded from nib/xib
    /// with pre-existing `attributedTitle` attributes and cell font.
    pub fn init_with_coder(
        frame: Rect,
        initial_attributed_title: AttributedString,
        cell_font: Option<FontSpec>,
        alignment: TextAlignment,
        mut defaults: UserDefaults,
    ) -> Self {
        Self::initialize_defaults(&mut defaults);
        let title = initial_attributed_title.string.clone();
        let mut field = Self {
            frame,
            identifier: None,
            preferences_identifier: None,
            is_time_remaining: false,
            cached_time: None,
            remaining_time: None,
            title_font: None,
            title_color: None,
            bordered: true,
            button_type: ButtonType::MomentaryPushIn,
            bezel_style: BezelStyle::Rounded,
            focus_ring_type: FocusRingType::Default,
            image_position: ImagePosition::ImageLeft,
            title,
            attributed_title: initial_attributed_title,
            cell: ButtonCell {
                font: cell_font,
                line_break_mode: LineBreakMode::ByWordWrapping,
                alignment,
            },
            defaults,
        };
        field.setup();
        field
    }

    /// Equivalent to `- (void)setup`.
    pub fn setup(&mut self) {
        let initial_font = if !self.attributed_title.is_empty() {
            self.attributed_title.attributes.font.clone()
        } else {
            None
        };
        let initial_color = if !self.attributed_title.is_empty() {
            self.attributed_title.attributes.foreground_color.clone()
        } else {
            None
        };

        self.title_font = initial_font.or_else(|| self.cell.font.clone());
        self.title_color = initial_color.or(Some(ColorSpec::LabelColor));

        self.bordered = false;
        self.button_type = ButtonType::MomentaryChange;
        self.bezel_style = BezelStyle::RegularSquare;
        self.focus_ring_type = FocusRingType::None;
        self.image_position = ImagePosition::NoImage;
        self.cell.line_break_mode = LineBreakMode::ByClipping;
        self.title.clear();
        self.update_displayed_title();
    }

    /// Equivalent to `- (BOOL)acceptsFirstMouse:(NSEvent *)event`.
    pub fn accepts_first_mouse(&self, _event: &MouseEvent) -> bool {
        true
    }

    /// Equivalent to `- (BOOL)mouseDownCanMoveWindow`.
    pub fn mouse_down_can_move_window(&self) -> bool {
        false
    }

    /// Returns the view's `NSUserInterfaceItemIdentification` identifier.
    pub fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }

    /// Sets the view's `NSUserInterfaceItemIdentification` identifier.
    pub fn set_identifier(&mut self, identifier: Option<String>) {
        self.identifier = identifier;
    }

    /// Returns `preferencesIdentifier`.
    pub fn preferences_identifier(&self) -> Option<&str> {
        self.preferences_identifier.as_deref()
    }

    /// Equivalent to `- (void)setPreferencesIdentifier:(NSString *)preferencesIdentifier`.
    pub fn set_preferences_identifier(&mut self, preferences_identifier: Option<String>) {
        self.preferences_identifier = preferences_identifier;
        let persisted = match self.preferences_identifier.as_deref() {
            Some(key) => self.defaults.bool_for_key(key),
            None => false,
        };
        self.set_is_time_remaining(persisted);
    }

    /// Returns the raw `_isTimeRemaining` backing flag.
    pub fn is_time_remaining(&self) -> bool {
        self.is_time_remaining
    }

    /// Equivalent to `- (void)setIsTimeRemaining:(BOOL)isTimeRemaining`.
    pub fn set_is_time_remaining(&mut self, is_time_remaining: bool) {
        self.is_time_remaining = is_time_remaining;

        if self.identifier.is_some() {
            if let Some(ref pref_key) = self.preferences_identifier {
                self.defaults
                    .set_bool_for_key(self.is_time_remaining, pref_key.clone());
            }
        }

        self.update_displayed_title();
    }

    /// Equivalent to `- (NSTextAlignment)alignment`.
    pub fn alignment(&self) -> TextAlignment {
        self.cell.alignment
    }

    /// Equivalent to `- (void)setAlignment:(NSTextAlignment)alignment`.
    pub fn set_alignment(&mut self, alignment: TextAlignment) {
        self.cell.alignment = alignment;
        self.update_displayed_title();
    }

    /// Equivalent to `- (void)mouseDown:(NSEvent *)event`.
    ///
    /// Double-clicks (`click_count > 1`) emit `TimeFieldAction::GoToSpecificTime`,
    /// mirroring `[VLCMain.sharedInstance.mainMenu goToSpecificTime:nil]`.
    /// Single clicks toggle `is_time_remaining`.
    pub fn mouse_down(&mut self, event: &MouseEvent) -> TimeFieldAction {
        if event.click_count > 1 {
            TimeFieldAction::GoToSpecificTime
        } else {
            let next = !self.is_time_remaining;
            self.set_is_time_remaining(next);
            TimeFieldAction::ToggledTimeRemaining(next)
        }
    }

    /// Equivalent to `- (void)setTime:(NSString *)time withRemainingTime:(NSString *)remainingTime`.
    pub fn set_time(&mut self, time: Option<&str>, remaining_time: Option<&str>) {
        self.cached_time = time.map(str::to_owned);
        self.remaining_time = remaining_time.map(str::to_owned);
        self.update_displayed_title();
    }

    /// Equivalent to `- (void)updateDisplayedTitle`.
    pub fn update_displayed_title(&mut self) {
        let title = if self.time_remaining() {
            self.remaining_time.as_deref().unwrap_or("")
        } else {
            self.cached_time.as_deref().unwrap_or("")
        }
        .to_owned();

        let paragraph_style = ParagraphStyle {
            alignment: self.alignment(),
            line_break_mode: LineBreakMode::ByClipping,
        };

        let attributes = TextAttributes {
            font: Some(
                self.title_font
                    .clone()
                    .unwrap_or_else(FontSpec::small_system),
            ),
            foreground_color: Some(
                self.title_color
                    .clone()
                    .unwrap_or(ColorSpec::LabelColor),
            ),
            paragraph_style: Some(paragraph_style),
        };

        self.title = title.clone();
        self.attributed_title = AttributedString::new(title, attributes);
    }

    /// Equivalent to `- (BOOL)timeRemaining`.
    pub fn time_remaining(&self) -> bool {
        if let Some(ref pref_key) = self.preferences_identifier {
            self.defaults.bool_for_key(pref_key)
        } else {
            self.is_time_remaining
        }
    }

    /// Returns the view frame rectangle.
    pub fn frame(&self) -> Rect {
        self.frame
    }

    /// Returns whether the button is bordered.
    pub fn bordered(&self) -> bool {
        self.bordered
    }

    /// Returns the configured `ButtonType`.
    pub fn button_type(&self) -> ButtonType {
        self.button_type
    }

    /// Returns the configured `BezelStyle`.
    pub fn bezel_style(&self) -> BezelStyle {
        self.bezel_style
    }

    /// Returns the configured `FocusRingType`.
    pub fn focus_ring_type(&self) -> FocusRingType {
        self.focus_ring_type
    }

    /// Returns the configured `ImagePosition`.
    pub fn image_position(&self) -> ImagePosition {
        self.image_position
    }

    /// Returns the plain displayed title string.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the styled `AttributedString` currently displayed.
    pub fn attributed_title(&self) -> &AttributedString {
        &self.attributed_title
    }

    /// Returns the underlying `ButtonCell`.
    pub fn cell(&self) -> &ButtonCell {
        &self.cell
    }

    /// Returns the `UserDefaults` backing this field.
    pub fn defaults(&self) -> &UserDefaults {
        &self.defaults
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_configures_expected_button_appearance_and_defaults() {
        let field = VlcTimeField::init_with_frame(
            Rect::new(0.0, 0.0, 80.0, 20.0),
            UserDefaults::new(),
        );

        assert!(!field.bordered());
        assert_eq!(field.button_type(), ButtonType::MomentaryChange);
        assert_eq!(field.bezel_style(), BezelStyle::RegularSquare);
        assert_eq!(field.focus_ring_type(), FocusRingType::None);
        assert_eq!(field.image_position(), ImagePosition::NoImage);
        assert_eq!(field.cell().line_break_mode, LineBreakMode::ByClipping);
        assert_eq!(field.title(), "");
        assert!(field.accepts_first_mouse(&MouseEvent::new(1)));
        assert!(!field.mouse_down_can_move_window());
        assert!(!field
            .defaults()
            .bool_for_key(VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING));
    }

    #[test]
    fn single_and_double_click_mouse_down_behavior() {
        let mut field = VlcTimeField::init_with_frame(Rect::default(), UserDefaults::new());
        field.set_time(Some("01:23"), Some("-04:56"));
        assert_eq!(field.title(), "01:23");
        assert!(!field.time_remaining());

        let action1 = field.mouse_down(&MouseEvent::new(1));
        assert_eq!(action1, TimeFieldAction::ToggledTimeRemaining(true));
        assert!(field.time_remaining());
        assert_eq!(field.title(), "-04:56");

        let action2 = field.mouse_down(&MouseEvent::new(2));
        assert_eq!(action2, TimeFieldAction::GoToSpecificTime);
        assert!(field.time_remaining());
        assert_eq!(field.title(), "-04:56");
    }

    #[test]
    fn preferences_identifier_persists_when_identifier_is_set() {
        let mut defaults = UserDefaults::new();
        defaults.set_bool_for_key(true, VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING);

        let mut field = VlcTimeField::init_with_frame(Rect::default(), defaults);
        field.set_time(Some("00:10"), Some("-00:50"));
        field.set_identifier(Some("time_field_main".to_owned()));
        field.set_preferences_identifier(Some(
            VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING.to_owned(),
        ));

        assert!(field.time_remaining());
        assert_eq!(field.title(), "-00:50");

        let action = field.mouse_down(&MouseEvent::new(1));
        assert_eq!(action, TimeFieldAction::ToggledTimeRemaining(false));
        assert!(!field
            .defaults()
            .bool_for_key(VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING));
        assert_eq!(field.title(), "00:10");
    }

    #[test]
    fn init_with_coder_preserves_initial_font_and_color_attributes() {
        let custom_font = FontSpec {
            family: "Menlo".to_owned(),
            size_pt: 13.0,
        };
        let custom_color = ColorSpec::Custom("#FFCC00".to_owned());
        let initial_attr = AttributedString::new(
            "00:00",
            TextAttributes {
                font: Some(custom_font.clone()),
                foreground_color: Some(custom_color.clone()),
                paragraph_style: None,
            },
        );

        let mut field = VlcTimeField::init_with_coder(
            Rect::new(0.0, 0.0, 100.0, 24.0),
            initial_attr,
            None,
            TextAlignment::Right,
            UserDefaults::new(),
        );

        assert_eq!(field.alignment(), TextAlignment::Right);
        field.set_time(Some("02:00"), None);
        assert_eq!(field.attributed_title().string, "02:00");
        assert_eq!(field.attributed_title().attributes.font, Some(custom_font));
        assert_eq!(
            field.attributed_title().attributes.foreground_color,
            Some(custom_color)
        );
        assert_eq!(
            field.attributed_title().attributes.paragraph_style,
            Some(ParagraphStyle {
                alignment: TextAlignment::Right,
                line_break_mode: LineBreakMode::ByClipping,
            })
        );
    }
}
