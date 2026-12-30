//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryMarkUnplayedButton.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryMarkUnplayedButton`], a pure-Rust representation of the macOS
//! `NSButton` subclass used in the media library UI to mark audio, video, or generic
//! media items as unplayed, alongside [`VlcMlMediaType`] (`vlc_ml_media_type_t`).

use std::fmt;

use crate::prelude::*;

/// Fallback AppKit template image name (`NSImageNameRefreshTemplate`).
pub const NS_IMAGE_NAME_REFRESH_TEMPLATE: &str = "NSRefreshTemplate";

/// Action title / accessibility label when marking an audio item unplayed.
pub const LABEL_MARK_AS_UNHEARD: &str = "Mark as Unheard";
/// Action title / accessibility label when marking a video item unplayed.
pub const LABEL_MARK_AS_UNSEEN: &str = "Mark as Unseen";
/// Action title / accessibility label when marking an unknown/generic item unplayed.
pub const LABEL_MARK_AS_UNPLAYED: &str = "Mark as Unplayed";

/// SF Symbol name for audio items on macOS 11–25.
pub const SYMBOL_AUDIO_DEFAULT: &str = "speaker.slash";
/// SF Symbol name for audio items on macOS 26.0+.
pub const SYMBOL_AUDIO_MACOS_26: &str = "music.note.slash";
/// SF Symbol name for video items.
pub const SYMBOL_VIDEO: &str = "eye.slash";
/// SF Symbol name for unknown/generic media items.
pub const SYMBOL_DEFAULT: &str = "arrow.counterclockwise";

/// Pure-Rust port of `vlc_ml_media_type_t` from `include/vlc_media_library.h`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcMlMediaType {
    /// `VLC_ML_MEDIA_TYPE_UNKNOWN` (0)
    #[default]
    Unknown = 0,
    /// `VLC_ML_MEDIA_TYPE_VIDEO` (1)
    Video = 1,
    /// `VLC_ML_MEDIA_TYPE_AUDIO` (2)
    Audio = 2,
}

impl VlcMlMediaType {
    /// Converts a raw C `vlc_ml_media_type_t` integer discriminant into [`VlcMlMediaType`].
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Video),
            2 => Ok(Self::Audio),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_ml_media_type_t value: {raw}"
            ))),
        }
    }

    /// Returns the raw integer discriminant matching `vlc_ml_media_type_t`.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for VlcMlMediaType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_raw(value)
    }
}

impl fmt::Display for VlcMlMediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("unknown"),
            Self::Video => f.write_str("video"),
            Self::Audio => f.write_str("audio"),
        }
    }
}

/// Pure-Rust model of AppKit's `NSCellImagePosition` values used by the button.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonImagePosition {
    #[default]
    NoImage,
    ImageOnly,
    ImageLeading,
}

/// Pure-Rust model of AppKit's `NSImageScaling` values used by the button.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonImageScaling {
    #[default]
    ScaleNone,
    ScaleProportionallyDown,
    ScaleAxesIndependently,
    ScaleProportionallyUpOrDown,
}

/// Pure-Rust model of AppKit's `NSBezelStyle` values used by the button.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonBezelStyle {
    #[default]
    Push,
    Recessed,
}

/// Pure-Rust representation of a button icon descriptor (`NSImage`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonImage {
    /// Primary SF Symbol name, when available (`imageWithSystemSymbolName:`).
    pub system_symbol_name: Option<String>,
    /// Fallback AppKit template image name (`imageNamed:NSImageNameRefreshTemplate`).
    pub fallback_image_name: String,
    /// Accessibility description attached to the symbol image.
    pub accessibility_description: String,
}

/// Interface contract corresponding to `@interface VLCLibraryMarkUnplayedButton : NSButton`.
pub trait LibraryMarkUnplayedButton {
    /// Configures the button's icon, bezel, tooltip, and accessibility metadata
    /// for the supplied [`VlcMlMediaType`] (`- (void)configureForMediaType:(vlc_ml_media_type_t)mediaType`).
    fn configure_for_media_type(&mut self, media_type: VlcMlMediaType);
}

/// Pure-Rust port of `@interface VLCLibraryMarkUnplayedButton : NSButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMarkUnplayedButton {
    media_type: VlcMlMediaType,
    image: Option<ButtonImage>,
    image_position: ButtonImagePosition,
    image_scaling: ButtonImageScaling,
    bordered: bool,
    bezel_style: ButtonBezelStyle,
    shows_border_only_while_mouse_inside: bool,
    tool_tip: Option<String>,
    accessibility_label: Option<String>,
    macos_26_symbols_available: bool,
}

impl Default for VlcLibraryMarkUnplayedButton {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryMarkUnplayedButton {
    /// Creates an unconfigured [`VlcLibraryMarkUnplayedButton`] with default `NSButton` state.
    pub fn new() -> Self {
        Self {
            media_type: VlcMlMediaType::Unknown,
            image: None,
            image_position: ButtonImagePosition::NoImage,
            image_scaling: ButtonImageScaling::ScaleNone,
            bordered: false,
            bezel_style: ButtonBezelStyle::Push,
            shows_border_only_while_mouse_inside: false,
            tool_tip: None,
            accessibility_label: None,
            macos_26_symbols_available: false,
        }
    }

    /// Creates a [`VlcLibraryMarkUnplayedButton`] preconfigured for `media_type`.
    pub fn for_media_type(media_type: VlcMlMediaType) -> Self {
        let mut button = Self::new();
        button.configure_for_media_type(media_type);
        button
    }

    /// Controls whether macOS 26.0+ SF Symbol names (e.g. `music.note.slash`) are selected
    /// during [`Self::configure_for_media_type`].
    pub fn set_macos_26_symbols_available(&mut self, available: bool) {
        self.macos_26_symbols_available = available;
    }

    /// Returns whether macOS 26.0+ SF Symbol names are enabled.
    pub const fn macos_26_symbols_available(&self) -> bool {
        self.macos_26_symbols_available
    }

    /// Returns the most recently configured [`VlcMlMediaType`].
    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    /// Returns the configured button image descriptor, if any (`NSButton.image`).
    pub fn image(&self) -> Option<&ButtonImage> {
        self.image.as_ref()
    }

    /// Returns the button's image position (`NSButton.imagePosition`).
    pub const fn image_position(&self) -> ButtonImagePosition {
        self.image_position
    }

    /// Returns the button's image scaling (`NSButton.imageScaling`).
    pub const fn image_scaling(&self) -> ButtonImageScaling {
        self.image_scaling
    }

    /// Returns whether the button draws a border (`NSButton.bordered`).
    pub const fn is_bordered(&self) -> bool {
        self.bordered
    }

    /// Returns the button's bezel style (`NSButton.bezelStyle`).
    pub const fn bezel_style(&self) -> ButtonBezelStyle {
        self.bezel_style
    }

    /// Returns whether the border appears only while hovered (`NSButton.showsBorderOnlyWhileMouseInside`).
    pub const fn shows_border_only_while_mouse_inside(&self) -> bool {
        self.shows_border_only_while_mouse_inside
    }

    /// Returns the button tooltip (`NSView.toolTip`).
    pub fn tool_tip(&self) -> Option<&str> {
        self.tool_tip.as_deref()
    }

    /// Returns the button accessibility label (`NSAccessibility.accessibilityLabel`).
    pub fn accessibility_label(&self) -> Option<&str> {
        self.accessibility_label.as_deref()
    }

    /// Resolves `(action_title, sf_symbol_name)` for a given [`VlcMlMediaType`].
    pub const fn descriptor_for_media_type(
        media_type: VlcMlMediaType,
        macos_26_symbols_available: bool,
    ) -> (&'static str, &'static str) {
        match media_type {
            VlcMlMediaType::Audio => (
                LABEL_MARK_AS_UNHEARD,
                if macos_26_symbols_available {
                    SYMBOL_AUDIO_MACOS_26
                } else {
                    SYMBOL_AUDIO_DEFAULT
                },
            ),
            VlcMlMediaType::Video => (LABEL_MARK_AS_UNSEEN, SYMBOL_VIDEO),
            VlcMlMediaType::Unknown => (LABEL_MARK_AS_UNPLAYED, SYMBOL_DEFAULT),
        }
    }

    /// Objective-C selector-style method: `- (void)configureForMediaType:(vlc_ml_media_type_t)mediaType`.
    pub fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        let (action_title, symbol_name) =
            Self::descriptor_for_media_type(media_type, self.macos_26_symbols_available);

        self.media_type = media_type;
        self.image = Some(ButtonImage {
            system_symbol_name: Some(symbol_name.to_string()),
            fallback_image_name: NS_IMAGE_NAME_REFRESH_TEMPLATE.to_string(),
            accessibility_description: action_title.to_string(),
        });
        self.image_position = ButtonImagePosition::ImageOnly;
        self.image_scaling = ButtonImageScaling::ScaleProportionallyDown;
        self.bordered = true;
        self.bezel_style = ButtonBezelStyle::Recessed;
        self.shows_border_only_while_mouse_inside = true;
        self.tool_tip = Some(action_title.to_string());
        self.accessibility_label = Some(action_title.to_string());
    }
}

impl LibraryMarkUnplayedButton for VlcLibraryMarkUnplayedButton {
    fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        VlcLibraryMarkUnplayedButton::configure_for_media_type(self, media_type);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vlc_ml_media_type_discriminants_and_validation() {
        assert_eq!(VlcMlMediaType::Unknown.as_raw(), 0);
        assert_eq!(VlcMlMediaType::Video.as_raw(), 1);
        assert_eq!(VlcMlMediaType::Audio.as_raw(), 2);

        assert_eq!(VlcMlMediaType::try_from(0), Ok(VlcMlMediaType::Unknown));
        assert_eq!(VlcMlMediaType::try_from(1), Ok(VlcMlMediaType::Video));
        assert_eq!(VlcMlMediaType::try_from(2), Ok(VlcMlMediaType::Audio));
        assert!(matches!(
            VlcMlMediaType::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_configure_for_audio_and_video_media_types() {
        let mut button = VlcLibraryMarkUnplayedButton::new();
        button.configure_for_media_type(VlcMlMediaType::Audio);

        assert_eq!(button.media_type(), VlcMlMediaType::Audio);
        assert_eq!(button.tool_tip(), Some(LABEL_MARK_AS_UNHEARD));
        assert_eq!(button.accessibility_label(), Some(LABEL_MARK_AS_UNHEARD));
        assert_eq!(
            button.image().and_then(|img| img.system_symbol_name.as_deref()),
            Some(SYMBOL_AUDIO_DEFAULT)
        );
        assert_eq!(button.image_position(), ButtonImagePosition::ImageOnly);
        assert_eq!(
            button.image_scaling(),
            ButtonImageScaling::ScaleProportionallyDown
        );
        assert!(button.is_bordered());
        assert_eq!(button.bezel_style(), ButtonBezelStyle::Recessed);
        assert!(button.shows_border_only_while_mouse_inside());

        button.set_macos_26_symbols_available(true);
        button.configure_for_media_type(VlcMlMediaType::Audio);
        assert_eq!(
            button.image().and_then(|img| img.system_symbol_name.as_deref()),
            Some(SYMBOL_AUDIO_MACOS_26)
        );

        button.configure_for_media_type(VlcMlMediaType::Video);
        assert_eq!(button.media_type(), VlcMlMediaType::Video);
        assert_eq!(button.tool_tip(), Some(LABEL_MARK_AS_UNSEEN));
        assert_eq!(button.accessibility_label(), Some(LABEL_MARK_AS_UNSEEN));
        assert_eq!(
            button.image().and_then(|img| img.system_symbol_name.as_deref()),
            Some(SYMBOL_VIDEO)
        );
    }

    #[test]
    fn test_configure_for_unknown_media_type_and_trait_dispatch() {
        let mut button = VlcLibraryMarkUnplayedButton::for_media_type(VlcMlMediaType::Unknown);
        assert_eq!(button.tool_tip(), Some(LABEL_MARK_AS_UNPLAYED));
        assert_eq!(button.accessibility_label(), Some(LABEL_MARK_AS_UNPLAYED));
        let image = button.image().expect("image must be populated");
        assert_eq!(image.system_symbol_name.as_deref(), Some(SYMBOL_DEFAULT));
        assert_eq!(image.fallback_image_name, NS_IMAGE_NAME_REFRESH_TEMPLATE);
        assert_eq!(image.accessibility_description, LABEL_MARK_AS_UNPLAYED);

        let trait_obj: &mut dyn LibraryMarkUnplayedButton = &mut button;
        trait_obj.configure_for_media_type(VlcMlMediaType::Video);
        assert_eq!(button.media_type(), VlcMlMediaType::Video);
        assert_eq!(button.tool_tip(), Some(LABEL_MARK_AS_UNSEEN));
    }
}
