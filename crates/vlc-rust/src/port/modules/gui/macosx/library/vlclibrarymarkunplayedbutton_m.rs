//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryMarkUnplayedButton.m`
//! (and its companion interface `VLCLibraryMarkUnplayedButton.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Licensed under GPL-2.0-or-later (and compatible with LGPL-2.1-or-later / GPL-2.0-or-later
//!   MediaStrike VLC port provenance).
//!
//! Models the macOS library "Mark as Unplayed / Unheard / Unseen" action button,
//! its `VLCUIUnits.smallIconButtonSize` intrinsic sizing, macOS SF Symbol selection
//! across OS availability thresholds, fallback template image behavior, and AppKit
//! button configuration state.

use crate::prelude::*;

/// Equivalent of `VLCUIUnits.smallIconButtonSize` (`28.` pt in `VLCUIUnits.m`).
pub const SMALL_ICON_BUTTON_SIZE: f64 = 28.0;

/// Minimum macOS version supporting `+[NSImage imageWithSystemSymbolName:accessibilityDescription:]`.
pub const MACOS_11_0: MacOsVersion = MacOsVersion::new(11, 0, 0);

/// macOS 26.0 availability threshold selecting `music.note.slash` over `speaker.slash`.
pub const MACOS_26_0: MacOsVersion = MacOsVersion::new(26, 0, 0);

/// Fallback AppKit template image name (`NSImageNameRefreshTemplate`).
pub const NS_IMAGE_NAME_REFRESH_TEMPLATE: &str = "NSRefreshTemplate";

/// Localized action title for audio media (`_NS("Mark as Unheard")`).
pub const ACTION_TITLE_MARK_AS_UNHEARD: &str = "Mark as Unheard";

/// Localized action title for video media (`_NS("Mark as Unseen")`).
pub const ACTION_TITLE_MARK_AS_UNSEEN: &str = "Mark as Unseen";

/// Localized action title for unknown/other media (`_NS("Mark as Unplayed")`).
pub const ACTION_TITLE_MARK_AS_UNPLAYED: &str = "Mark as Unplayed";

/// SF Symbol name for audio media on macOS 26.0+.
pub const SYMBOL_MUSIC_NOTE_SLASH: &str = "music.note.slash";

/// SF Symbol name for audio media prior to macOS 26.0.
pub const SYMBOL_SPEAKER_SLASH: &str = "speaker.slash";

/// SF Symbol name for video media.
pub const SYMBOL_EYE_SLASH: &str = "eye.slash";

/// SF Symbol name for default/unknown media.
pub const SYMBOL_ARROW_COUNTERCLOCKWISE: &str = "arrow.counterclockwise";

/// Semantic macOS version tuple for `@available(macOS X.Y, *)` checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl MacOsVersion {
    /// Creates a new macOS version descriptor.
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    /// Returns `true` when `self >= min` in `(major, minor, patch)` order.
    pub const fn is_at_least(self, min: Self) -> bool {
        if self.major != min.major {
            return self.major > min.major;
        }
        if self.minor != min.minor {
            return self.minor > min.minor;
        }
        self.patch >= min.patch
    }
}

/// Pure-Rust representation of AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Equivalent of `NSMakeSize(width, height)`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust mirror of `vlc_ml_media_type_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

impl From<EsCategory> for VlcMlMediaType {
    fn from(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Video => Self::Video,
            EsCategory::Audio => Self::Audio,
            EsCategory::Unknown | EsCategory::Spu | EsCategory::Data => Self::Unknown,
        }
    }
}

impl From<VlcMlMediaType> for EsCategory {
    fn from(media_type: VlcMlMediaType) -> Self {
        match media_type {
            VlcMlMediaType::Video => Self::Video,
            VlcMlMediaType::Audio => Self::Audio,
            VlcMlMediaType::Unknown => Self::Unknown,
        }
    }
}

impl TryFrom<u32> for VlcMlMediaType {
    type Error = VlcError;

    fn try_from(raw: u32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Video),
            2 => Ok(Self::Audio),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_ml_media_type_t value: {raw}"
            ))),
        }
    }
}

/// Pure-Rust mirror of AppKit `NSCellImagePosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CellImagePosition {
    #[default]
    NoImage,
    ImageOnly,
    ImageLeft,
    ImageRight,
    ImageBelow,
    ImageAbove,
    ImageOverlaps,
}

/// Pure-Rust mirror of AppKit `NSImageScaling`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    ProportionallyDown,
    AxesIndependently,
    None,
    ProportionallyUpOrDown,
}

/// Pure-Rust mirror of AppKit `NSBezelStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezelStyle {
    #[default]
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

/// Pure-Rust representation of the `NSImage` assigned to `VLCLibraryMarkUnplayedButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ButtonImage {
    /// Image created via `+[NSImage imageWithSystemSymbolName:accessibilityDescription:]`.
    SystemSymbol {
        name: String,
        accessibility_description: String,
    },
    /// Fallback image loaded via `+[NSImage imageNamed:NSImageNameRefreshTemplate]`.
    NamedTemplate(String),
}

/// Resolves `(actionTitle, symbolName)` for a given `vlc_ml_media_type_t` and macOS version.
pub const fn resolve_media_type_descriptor(
    media_type: VlcMlMediaType,
    os_version: MacOsVersion,
) -> (&'static str, &'static str) {
    match media_type {
        VlcMlMediaType::Audio => {
            let symbol = if os_version.is_at_least(MACOS_26_0) {
                SYMBOL_MUSIC_NOTE_SLASH
            } else {
                SYMBOL_SPEAKER_SLASH
            };
            (ACTION_TITLE_MARK_AS_UNHEARD, symbol)
        }
        VlcMlMediaType::Video => (ACTION_TITLE_MARK_AS_UNSEEN, SYMBOL_EYE_SLASH),
        VlcMlMediaType::Unknown => (ACTION_TITLE_MARK_AS_UNPLAYED, SYMBOL_ARROW_COUNTERCLOCKWISE),
    }
}

/// Pure-Rust port of `@interface VLCLibraryMarkUnplayedButton : NSButton`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryMarkUnplayedButton {
    pub image: Option<ButtonImage>,
    pub image_position: CellImagePosition,
    pub image_scaling: ImageScaling,
    pub bordered: bool,
    pub bezel_style: BezelStyle,
    pub shows_border_only_while_mouse_inside: bool,
    pub tool_tip: Option<String>,
    pub accessibility_label: Option<String>,
}

impl VlcLibraryMarkUnplayedButton {
    /// Creates an unconfigured `VLCLibraryMarkUnplayedButton`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Port of `-[VLCLibraryMarkUnplayedButton intrinsicContentSize]`.
    ///
    /// Returns `NSMakeSize(size, size)` where `size = VLCUIUnits.smallIconButtonSize`.
    pub const fn intrinsic_content_size(&self) -> NsSize {
        NsSize::new(SMALL_ICON_BUTTON_SIZE, SMALL_ICON_BUTTON_SIZE)
    }

    /// Port of `-[VLCLibraryMarkUnplayedButton configureForMediaType:]`
    /// targeting modern macOS (`>= 26.0`, system symbols available).
    pub fn configure_for_media_type(&mut self, media_type: VlcMlMediaType) {
        self.configure_for_media_type_with_env(media_type, MACOS_26_0, true);
    }

    /// Port of `-[VLCLibraryMarkUnplayedButton configureForMediaType:]` with explicit
    /// macOS availability version and system-symbol resolution flag.
    pub fn configure_for_media_type_with_env(
        &mut self,
        media_type: VlcMlMediaType,
        os_version: MacOsVersion,
        system_symbol_available: bool,
    ) {
        let (action_title, symbol_name) = resolve_media_type_descriptor(media_type, os_version);

        let image = if os_version.is_at_least(MACOS_11_0) && system_symbol_available {
            ButtonImage::SystemSymbol {
                name: symbol_name.to_owned(),
                accessibility_description: action_title.to_owned(),
            }
        } else {
            ButtonImage::NamedTemplate(NS_IMAGE_NAME_REFRESH_TEMPLATE.to_owned())
        };

        self.image = Some(image);
        self.image_position = CellImagePosition::ImageOnly;
        self.image_scaling = ImageScaling::ProportionallyDown;
        self.bordered = true;
        self.bezel_style = BezelStyle::Recessed;
        self.shows_border_only_while_mouse_inside = true;
        self.tool_tip = Some(action_title.to_owned());
        self.accessibility_label = Some(action_title.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intrinsic_content_size_matches_small_icon_button_size() {
        let btn = VlcLibraryMarkUnplayedButton::new();
        assert_eq!(
            btn.intrinsic_content_size(),
            NsSize::new(SMALL_ICON_BUTTON_SIZE, SMALL_ICON_BUTTON_SIZE)
        );
        assert_eq!(btn.intrinsic_content_size(), NsSize::new(28.0, 28.0));
    }

    #[test]
    fn configure_audio_respects_macos_26_symbol_availability() {
        let mut btn = VlcLibraryMarkUnplayedButton::new();

        btn.configure_for_media_type_with_env(
            VlcMlMediaType::Audio,
            MacOsVersion::new(26, 0, 0),
            true,
        );
        assert_eq!(
            btn.image,
            Some(ButtonImage::SystemSymbol {
                name: "music.note.slash".to_owned(),
                accessibility_description: "Mark as Unheard".to_owned(),
            })
        );
        assert_eq!(btn.tool_tip.as_deref(), Some("Mark as Unheard"));
        assert_eq!(btn.accessibility_label.as_deref(), Some("Mark as Unheard"));

        btn.configure_for_media_type_with_env(
            VlcMlMediaType::Audio,
            MacOsVersion::new(15, 4, 0),
            true,
        );
        assert_eq!(
            btn.image,
            Some(ButtonImage::SystemSymbol {
                name: "speaker.slash".to_owned(),
                accessibility_description: "Mark as Unheard".to_owned(),
            })
        );
    }

    #[test]
    fn configure_video_and_unknown_set_expected_symbols_and_button_style() {
        let mut btn = VlcLibraryMarkUnplayedButton::new();

        btn.configure_for_media_type(VlcMlMediaType::Video);
        assert_eq!(
            btn.image,
            Some(ButtonImage::SystemSymbol {
                name: "eye.slash".to_owned(),
                accessibility_description: "Mark as Unseen".to_owned(),
            })
        );
        assert_eq!(btn.image_position, CellImagePosition::ImageOnly);
        assert_eq!(btn.image_scaling, ImageScaling::ProportionallyDown);
        assert!(btn.bordered);
        assert_eq!(btn.bezel_style, BezelStyle::Recessed);
        assert!(btn.shows_border_only_while_mouse_inside);
        assert_eq!(btn.tool_tip.as_deref(), Some("Mark as Unseen"));
        assert_eq!(btn.accessibility_label.as_deref(), Some("Mark as Unseen"));

        btn.configure_for_media_type(VlcMlMediaType::Unknown);
        assert_eq!(
            btn.image,
            Some(ButtonImage::SystemSymbol {
                name: "arrow.counterclockwise".to_owned(),
                accessibility_description: "Mark as Unplayed".to_owned(),
            })
        );
        assert_eq!(btn.tool_tip.as_deref(), Some("Mark as Unplayed"));
        assert_eq!(btn.accessibility_label.as_deref(), Some("Mark as Unplayed"));
    }

    #[test]
    fn falls_back_to_refresh_template_when_symbol_unavailable_or_pre_macos_11() {
        let mut btn = VlcLibraryMarkUnplayedButton::new();

        btn.configure_for_media_type_with_env(
            VlcMlMediaType::Video,
            MacOsVersion::new(10, 15, 7),
            true,
        );
        assert_eq!(
            btn.image,
            Some(ButtonImage::NamedTemplate(
                NS_IMAGE_NAME_REFRESH_TEMPLATE.to_owned()
            ))
        );

        btn.configure_for_media_type_with_env(
            VlcMlMediaType::Audio,
            MacOsVersion::new(14, 0, 0),
            false,
        );
        assert_eq!(
            btn.image,
            Some(ButtonImage::NamedTemplate(
                NS_IMAGE_NAME_REFRESH_TEMPLATE.to_owned()
            ))
        );
        assert_eq!(btn.tool_tip.as_deref(), Some("Mark as Unheard"));
    }

    #[test]
    fn media_type_conversions_roundtrip_cleanly() {
        assert_eq!(VlcMlMediaType::from(EsCategory::Audio), VlcMlMediaType::Audio);
        assert_eq!(VlcMlMediaType::from(EsCategory::Video), VlcMlMediaType::Video);
        assert_eq!(VlcMlMediaType::from(EsCategory::Spu), VlcMlMediaType::Unknown);
        assert_eq!(EsCategory::from(VlcMlMediaType::Video), EsCategory::Video);
        assert_eq!(VlcMlMediaType::try_from(2), Ok(VlcMlMediaType::Audio));
        assert!(VlcMlMediaType::try_from(99).is_err());
    }
}
