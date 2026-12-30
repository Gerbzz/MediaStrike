//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/macosx.m`.
//!
//! Mac OS X / macOS interface and video output window provider module descriptor,
//! configuration schema, option validation, and lifecycle entrypoints.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/main/macosx.m`
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - Copyright (C) 2001-2014 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Upstream VLC module license identifier (`VLC_LICENSE_GPL_2_PLUS`).
pub const VLC_MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// VLC main interface subcategory constant (`SUBCAT_INTERFACE_MAIN`).
pub const SUBCAT_INTERFACE_MAIN: u32 = 101;

/// Module capability for the primary macOS interface.
pub const INTERFACE_CAPABILITY: &str = "interface";
/// Priority score for the primary macOS interface module.
pub const INTERFACE_SCORE: i32 = 200;
/// Module description for the primary macOS interface.
pub const INTERFACE_DESCRIPTION: &str = "Mac OS X interface";

/// Submodule capability for the macOS video output window provider.
pub const VOUT_WINDOW_CAPABILITY: &str = "vout window";
/// Priority score for the macOS video output window provider submodule.
pub const VOUT_WINDOW_SCORE: i32 = 100;
/// Submodule description for the macOS video output window provider.
pub const VOUT_WINDOW_DESCRIPTION: &str = "Mac OS X Video Output Provider";

/// Pseudo VLC target module name (`MACOS_PSEUDO_VLC`).
pub const MACOS_PSEUDO_VLC_MODULE_NAME: &str = "macos-pseudo-vlc";

// ---------------------------------------------------------------------------
// Module descriptor option text & longtext constants
// ---------------------------------------------------------------------------

pub const VDEV_TEXT: &str = "Video device";
pub const VDEV_LONGTEXT: &str = "Number of the screen to use by default to display videos in 'fullscreen'. The screen number correspondence can be found in the video device selection menu.";

pub const OPAQUENESS_TEXT: &str = "Opaqueness";
pub const OPAQUENESS_LONGTEXT: &str = "Set the transparency of the video output. 1 is non-transparent (default) 0 is fully transparent.";

pub const BLACK_TEXT: &str = "Black screens in fullscreen";
pub const BLACK_LONGTEXT: &str = "In fullscreen mode, keep screen where there is no video displayed black";

/// Note: upstream `macosx.m` defines this macro as `AUTOPLAY_OSX_TEST`.
pub const AUTOPLAY_OSX_TEST: &str = "Auto-playback of new items";
/// Alias for [`AUTOPLAY_OSX_TEST`].
pub const AUTOPLAY_OSX_TEXT: &str = AUTOPLAY_OSX_TEST;
pub const AUTOPLAY_OSX_LONGTEXT: &str =
    "Start playback of new items immediately once they were added.";

pub const RECENT_ITEMS_TEXT: &str = "Keep Recent Items";
pub const RECENT_ITEMS_LONGTEXT: &str =
    "By default, VLC keeps a list of the last 10 items. This feature can be disabled here.";

pub const USE_APPLE_REMOTE_TEXT: &str = "Control playback with the Apple Remote";
pub const USE_APPLE_REMOTE_LONGTEXT: &str =
    "By default, VLC can be remotely controlled with the Apple Remote.";

pub const USE_APPLE_REMOTE_VOLUME_TEXT: &str = "Control system volume with the Apple Remote";
pub const USE_APPLE_REMOTE_VOLUME_LONGTEXT: &str = "By default, VLC will control its own volume with the Apple Remote. However, you can choose to control the global system volume instead.";

pub const DISPLAY_STATUS_ICONMENU_TEXT: &str = "Display VLC status menu icon";
pub const DISPLAY_STATUS_ICONMENU_LONGTEXT: &str = "By default, VLC will show the statusbar icon menu. However, you can choose to disable it (restart required).";

pub const USE_APPLE_REMOTE_PREVNEXT_TEXT: &str = "Control play queue items with the Apple Remote";
pub const USE_APPLE_REMOTE_PREVNEXT_LONGTEXT: &str = "By default, VLC will allow you to switch to the next or previous item with the Apple Remote. You can disable this behavior with this option.";

pub const USE_MEDIAKEYS_TEXT: &str = "Control playback with media keys";
pub const USE_MEDIAKEYS_LONGTEXT: &str =
    "By default, VLC can be controlled using the media keys on modern Apple keyboards.";

pub const NATIVE_FULLSCREEN_MODE_ON_LION_TEXT: &str = "Use the native fullscreen mode";
pub const NATIVE_FULLSCREEN_MODE_ON_LION_LONGTEXT: &str = "By default, VLC uses the fullscreen mode known from previous Mac OS X releases. It can also use the native fullscreen mode on Mac OS X 10.7 and later.";

pub const KEEPSIZE_TEXT: &str = "Resize interface to the native video size";
pub const KEEPSIZE_LONGTEXT: &str = "You have two choices:\n - The interface will resize to the native video size\n - The video will fit to the interface size\n By default, interface resize to the native video size.";

pub const PAUSE_MINIMIZED_TEXT: &str = "Pause the video playback when minimized";
pub const PAUSE_MINIMIZED_LONGTEXT: &str =
    "With this option enabled, the playback will be automatically paused when minimizing the window.";

pub const ICONCHANGE_TEXT: &str = "Allow automatic icon changes";
pub const ICONCHANGE_LONGTEXT: &str =
    "This option allows the interface to change its icon on various occasions.";

pub const LOCK_ASPECT_RATIO_TEXT: &str = "Lock Aspect Ratio";

pub const DIM_KEYBOARD_PLAYBACK_TEXT: &str = "Dim keyboard backlight during fullscreen playback";
pub const DIM_KEYBOARD_PLAYBACK_LONGTEXT: &str = "Turn off the MacBook keyboard backlight while a video is playing in fullscreen. Automatic brightness adjustment should be disabled in System Preferences.";

pub const ITUNES_TEXT: &str = "Control external music players";
pub const ITUNES_LONGTEXT: &str =
    "VLC will pause and resume supported music players on playback.";

pub const AUTOLOAD_EXTENSIONS_TEXT: &str = "Automatically load extensions on startup";
pub const AUTOLOAD_EXTENSIONS_LONGTEXT: &str =
    "Automatically load and enable VLC extensions when the application starts.";

pub const ITUNES_LIST: [i64; 3] = [0, 1, 2];
pub const ITUNES_LIST_TEXT: [&str; 3] = [
    "Do nothing",
    "Pause iTunes / Spotify",
    "Pause and resume iTunes / Spotify",
];

pub const CONTINUE_PLAYBACK_TEXT: &str = "Continue playback where you left off";
pub const CONTINUE_PLAYBACK_LONGTEXT: &str = "VLC will store playback positions of the last 30 items you played. If you re-open one of those, playback will continue.";

pub const CONTINUE_PLAYBACK_LIST: [i64; 3] = [0, 1, 2];
pub const CONTINUE_PLAYBACK_LIST_TEXT: [&str; 3] = ["Ask", "Always", "Never"];

pub const VOLUME_MAX_TEXT: &str = "Maximum Volume displayed";

// ---------------------------------------------------------------------------
// Option name constants & bounds
// ---------------------------------------------------------------------------

pub const OPT_NATIVE_FULLSCREEN_MODE: &str = "macosx-nativefullscreenmode";
pub const OPT_STATUS_ICON: &str = "macosx-statusicon";
pub const OPT_ICON_CHANGE: &str = "macosx-icon-change";
pub const OPT_MAX_VOLUME: &str = "macosx-max-volume";
pub const OPT_LARGE_TEXT_OBSOLETE: &str = "macosx-large-text";

pub const OPT_AUTOPLAY: &str = "macosx-autoplay";
pub const OPT_RECENT_ITEMS: &str = "macosx-recentitems";
pub const OPT_VIDEO_AUTORESIZE: &str = "macosx-video-autoresize";
pub const OPT_PAUSE_MINIMIZED: &str = "macosx-pause-minimized";
pub const OPT_LOCK_ASPECT_RATIO: &str = "macosx-lock-aspect-ratio";
pub const OPT_DIM_KEYBOARD: &str = "macosx-dim-keyboard";
pub const OPT_AUTOLOAD_EXTENSIONS: &str = "macosx-autoload-extensions";
pub const OPT_CONTROL_ITUNES: &str = "macosx-control-itunes";
pub const OPT_CONTINUE_PLAYBACK: &str = "macosx-continue-playback";

pub const OPT_APPLE_REMOTE: &str = "macosx-appleremote";
pub const OPT_APPLE_REMOTE_SYSVOL: &str = "macosx-appleremote-sysvol";
pub const OPT_APPLE_REMOTE_PREVNEXT: &str = "macosx-appleremote-prevnext";
pub const OPT_MEDIAKEYS: &str = "macosx-mediakeys";

pub const OPT_SHOW_SIDEBAR_OBSOLETE: &str = "macosx-show-sidebar";
pub const OPT_INTERFACE_STYLE_OBSOLETE: &str = "macosx-interfacestyle";
pub const OPT_SHOW_PLAYMODE_BUTTONS_OBSOLETE: &str = "macosx-show-playmode-buttons";
pub const OPT_SHOW_PLAYBACK_BUTTONS_OBSOLETE: &str = "macosx-show-playback-buttons";
pub const OPT_SHOW_EFFECTS_BUTTON_OBSOLETE: &str = "macosx-show-effects-button";

pub const OPT_VDEV: &str = "macosx-vdev";
pub const OPT_OPAQUENESS: &str = "macosx-opaqueness";
pub const OPT_BLACK: &str = "macosx-black";

pub const MAX_VOLUME_MIN: i64 = 60;
pub const MAX_VOLUME_DEFAULT: i64 = 125;
pub const MAX_VOLUME_MAX: i64 = 200;

pub const OPAQUENESS_MIN: f32 = 0.0;
pub const OPAQUENESS_DEFAULT: f32 = 1.0;
pub const OPAQUENESS_MAX: f32 = 1.0;

// ---------------------------------------------------------------------------
// Typed configuration enums
// ---------------------------------------------------------------------------

/// External music player control behavior (`macosx-control-itunes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum ItunesControlMode {
    DoNothing = 0,
    #[default]
    Pause = 1,
    PauseAndResume = 2,
}

impl ItunesControlMode {
    pub const fn as_i64(self) -> i64 {
        self as i64
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DoNothing => ITUNES_LIST_TEXT[0],
            Self::Pause => ITUNES_LIST_TEXT[1],
            Self::PauseAndResume => ITUNES_LIST_TEXT[2],
        }
    }

    pub fn from_i64(v: i64) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::DoNothing),
            1 => Ok(Self::Pause),
            2 => Ok(Self::PauseAndResume),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid {OPT_CONTROL_ITUNES} value {v}; expected one of {:?}",
                ITUNES_LIST
            ))),
        }
    }
}

impl TryFrom<i64> for ItunesControlMode {
    type Error = VlcError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        Self::from_i64(value)
    }
}

impl fmt::Display for ItunesControlMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Playback resume behavior (`macosx-continue-playback`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum ContinuePlaybackMode {
    #[default]
    Ask = 0,
    Always = 1,
    Never = 2,
}

impl ContinuePlaybackMode {
    pub const fn as_i64(self) -> i64 {
        self as i64
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Ask => CONTINUE_PLAYBACK_LIST_TEXT[0],
            Self::Always => CONTINUE_PLAYBACK_LIST_TEXT[1],
            Self::Never => CONTINUE_PLAYBACK_LIST_TEXT[2],
        }
    }

    pub fn from_i64(v: i64) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Ask),
            1 => Ok(Self::Always),
            2 => Ok(Self::Never),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid {OPT_CONTINUE_PLAYBACK} value {v}; expected one of {:?}",
                CONTINUE_PLAYBACK_LIST
            ))),
        }
    }
}

impl TryFrom<i64> for ContinuePlaybackMode {
    type Error = VlcError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        Self::from_i64(value)
    }
}

impl fmt::Display for ContinuePlaybackMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

// ---------------------------------------------------------------------------
// Module descriptor schema types
// ---------------------------------------------------------------------------

/// Specification of a VLC module option declared in `vlc_module_begin()`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleOptionKind {
    Bool {
        default: bool,
    },
    Integer {
        default: i64,
        range: Option<(i64, i64)>,
        choices: Option<&'static [(i64, &'static str)]>,
    },
    Float {
        default: f32,
        range: Option<(f32, f32)>,
    },
    ObsoleteBool {
        removed_since: &'static str,
    },
}

/// A single option entry in a module or submodule descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleOptionDesc {
    pub name: &'static str,
    pub section: &'static str,
    pub text: Option<&'static str>,
    pub longtext: Option<&'static str>,
    pub kind: ModuleOptionKind,
}

/// Submodule descriptor (`add_submodule()`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubmoduleDesc {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: &'static str,
    pub options: Vec<ModuleOptionDesc>,
}

/// Full module descriptor corresponding to `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub license: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: u32,
    pub open_callback: &'static str,
    pub close_callback: &'static str,
    pub cannot_unload_broken_library: bool,
    pub options: Vec<ModuleOptionDesc>,
    pub submodules: Vec<SubmoduleDesc>,
}

const ITUNES_CHOICES: &[(i64, &str)] = &[
    (0, ITUNES_LIST_TEXT[0]),
    (1, ITUNES_LIST_TEXT[1]),
    (2, ITUNES_LIST_TEXT[2]),
];

const CONTINUE_PLAYBACK_CHOICES: &[(i64, &str)] = &[
    (0, CONTINUE_PLAYBACK_LIST_TEXT[0]),
    (1, CONTINUE_PLAYBACK_LIST_TEXT[1]),
    (2, CONTINUE_PLAYBACK_LIST_TEXT[2]),
];

/// Returns the complete VLC module descriptor for `modules/gui/macosx/main/macosx.m`.
pub fn macosx_module_descriptor() -> ModuleDescriptor {
    let options = vec![
        // Section: Appearance
        ModuleOptionDesc {
            name: OPT_NATIVE_FULLSCREEN_MODE,
            section: "Appearance",
            text: Some(NATIVE_FULLSCREEN_MODE_ON_LION_TEXT),
            longtext: Some(NATIVE_FULLSCREEN_MODE_ON_LION_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_STATUS_ICON,
            section: "Appearance",
            text: Some(DISPLAY_STATUS_ICONMENU_TEXT),
            longtext: Some(DISPLAY_STATUS_ICONMENU_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_ICON_CHANGE,
            section: "Appearance",
            text: Some(ICONCHANGE_TEXT),
            longtext: Some(ICONCHANGE_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_MAX_VOLUME,
            section: "Appearance",
            text: Some(VOLUME_MAX_TEXT),
            longtext: None,
            kind: ModuleOptionKind::Integer {
                default: MAX_VOLUME_DEFAULT,
                range: Some((MAX_VOLUME_MIN, MAX_VOLUME_MAX)),
                choices: None,
            },
        },
        ModuleOptionDesc {
            name: OPT_LARGE_TEXT_OBSOLETE,
            section: "Appearance",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
        },
        // Section: Behavior
        ModuleOptionDesc {
            name: OPT_AUTOPLAY,
            section: "Behavior",
            text: Some(AUTOPLAY_OSX_TEST),
            longtext: Some(AUTOPLAY_OSX_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_RECENT_ITEMS,
            section: "Behavior",
            text: Some(RECENT_ITEMS_TEXT),
            longtext: Some(RECENT_ITEMS_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_VIDEO_AUTORESIZE,
            section: "Behavior",
            text: Some(KEEPSIZE_TEXT),
            longtext: Some(KEEPSIZE_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_PAUSE_MINIMIZED,
            section: "Behavior",
            text: Some(PAUSE_MINIMIZED_TEXT),
            longtext: Some(PAUSE_MINIMIZED_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: false },
        },
        ModuleOptionDesc {
            name: OPT_LOCK_ASPECT_RATIO,
            section: "Behavior",
            text: Some(LOCK_ASPECT_RATIO_TEXT),
            longtext: None,
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_DIM_KEYBOARD,
            section: "Behavior",
            text: Some(DIM_KEYBOARD_PLAYBACK_TEXT),
            longtext: Some(DIM_KEYBOARD_PLAYBACK_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: false },
        },
        ModuleOptionDesc {
            name: OPT_AUTOLOAD_EXTENSIONS,
            section: "Behavior",
            text: Some(AUTOLOAD_EXTENSIONS_TEXT),
            longtext: Some(AUTOLOAD_EXTENSIONS_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_CONTROL_ITUNES,
            section: "Behavior",
            text: Some(ITUNES_TEXT),
            longtext: Some(ITUNES_LONGTEXT),
            kind: ModuleOptionKind::Integer {
                default: ItunesControlMode::Pause.as_i64(),
                range: None,
                choices: Some(ITUNES_CHOICES),
            },
        },
        ModuleOptionDesc {
            name: OPT_CONTINUE_PLAYBACK,
            section: "Behavior",
            text: Some(CONTINUE_PLAYBACK_TEXT),
            longtext: Some(CONTINUE_PLAYBACK_LONGTEXT),
            kind: ModuleOptionKind::Integer {
                default: ContinuePlaybackMode::Ask.as_i64(),
                range: None,
                choices: Some(CONTINUE_PLAYBACK_CHOICES),
            },
        },
        // Section: Apple Remote and media keys
        ModuleOptionDesc {
            name: OPT_APPLE_REMOTE,
            section: "Apple Remote and media keys",
            text: Some(USE_APPLE_REMOTE_TEXT),
            longtext: Some(USE_APPLE_REMOTE_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        ModuleOptionDesc {
            name: OPT_APPLE_REMOTE_SYSVOL,
            section: "Apple Remote and media keys",
            text: Some(USE_APPLE_REMOTE_VOLUME_TEXT),
            longtext: Some(USE_APPLE_REMOTE_VOLUME_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: false },
        },
        ModuleOptionDesc {
            name: OPT_APPLE_REMOTE_PREVNEXT,
            section: "Apple Remote and media keys",
            text: Some(USE_APPLE_REMOTE_PREVNEXT_TEXT),
            longtext: Some(USE_APPLE_REMOTE_PREVNEXT_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: false },
        },
        ModuleOptionDesc {
            name: OPT_MEDIAKEYS,
            section: "Apple Remote and media keys",
            text: Some(USE_MEDIAKEYS_TEXT),
            longtext: Some(USE_MEDIAKEYS_LONGTEXT),
            kind: ModuleOptionKind::Bool { default: true },
        },
        // Obsolete options
        ModuleOptionDesc {
            name: OPT_SHOW_SIDEBAR_OBSOLETE,
            section: "Apple Remote and media keys",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "3.0.1",
            },
        },
        ModuleOptionDesc {
            name: OPT_INTERFACE_STYLE_OBSOLETE,
            section: "Apple Remote and media keys",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
        },
        ModuleOptionDesc {
            name: OPT_SHOW_PLAYMODE_BUTTONS_OBSOLETE,
            section: "Apple Remote and media keys",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
        },
        ModuleOptionDesc {
            name: OPT_SHOW_PLAYBACK_BUTTONS_OBSOLETE,
            section: "Apple Remote and media keys",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
        },
        ModuleOptionDesc {
            name: OPT_SHOW_EFFECTS_BUTTON_OBSOLETE,
            section: "Apple Remote and media keys",
            text: None,
            longtext: None,
            kind: ModuleOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
        },
    ];

    let vout_submodule = SubmoduleDesc {
        description: VOUT_WINDOW_DESCRIPTION,
        capability: VOUT_WINDOW_CAPABILITY,
        score: VOUT_WINDOW_SCORE,
        open_callback: "WindowOpen",
        options: vec![
            ModuleOptionDesc {
                name: OPT_VDEV,
                section: "Video output",
                text: Some(VDEV_TEXT),
                longtext: Some(VDEV_LONGTEXT),
                kind: ModuleOptionKind::Integer {
                    default: 0,
                    range: None,
                    choices: None,
                },
            },
            ModuleOptionDesc {
                name: OPT_OPAQUENESS,
                section: "Video output",
                text: Some(OPAQUENESS_TEXT),
                longtext: Some(OPAQUENESS_LONGTEXT),
                kind: ModuleOptionKind::Float {
                    default: OPAQUENESS_DEFAULT,
                    range: Some((OPAQUENESS_MIN, OPAQUENESS_MAX)),
                },
            },
            ModuleOptionDesc {
                name: OPT_BLACK,
                section: "Video output",
                text: Some(BLACK_TEXT),
                longtext: Some(BLACK_LONGTEXT),
                kind: ModuleOptionKind::Bool { default: false },
            },
        ],
    };

    ModuleDescriptor {
        license: VLC_MODULE_LICENSE,
        description: INTERFACE_DESCRIPTION,
        capability: INTERFACE_CAPABILITY,
        score: INTERFACE_SCORE,
        subcategory: SUBCAT_INTERFACE_MAIN,
        open_callback: "OpenIntf",
        close_callback: "CloseIntf",
        cannot_unload_broken_library: true,
        options,
        submodules: vec![vout_submodule],
    }
}

/// Returns the version in which an obsolete macOS option was removed, if obsolete.
pub fn obsolete_option_since(name: &str) -> Option<&'static str> {
    match name {
        OPT_SHOW_SIDEBAR_OBSOLETE => Some("3.0.1"),
        OPT_LARGE_TEXT_OBSOLETE
        | OPT_INTERFACE_STYLE_OBSOLETE
        | OPT_SHOW_PLAYMODE_BUTTONS_OBSOLETE
        | OPT_SHOW_PLAYBACK_BUTTONS_OBSOLETE
        | OPT_SHOW_EFFECTS_BUTTON_OBSOLETE => Some("4.0.0"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Runtime configuration state
// ---------------------------------------------------------------------------

/// Live configuration values for the macOS interface and video window provider.
#[derive(Debug, Clone, PartialEq)]
pub struct MacosxConfig {
    // Appearance
    pub native_fullscreen_mode: bool,
    pub status_icon: bool,
    pub icon_change: bool,
    pub max_volume: i64,

    // Behavior
    pub autoplay: bool,
    pub recent_items: bool,
    pub video_autoresize: bool,
    pub pause_minimized: bool,
    pub lock_aspect_ratio: bool,
    pub dim_keyboard: bool,
    pub autoload_extensions: bool,
    pub control_itunes: ItunesControlMode,
    pub continue_playback: ContinuePlaybackMode,

    // Apple Remote and media keys
    pub apple_remote: bool,
    pub apple_remote_sysvol: bool,
    pub apple_remote_prevnext: bool,
    pub mediakeys: bool,

    // Video output submodule
    pub vdev: i64,
    pub opaqueness: f32,
    pub black_screens: bool,
}

impl Default for MacosxConfig {
    fn default() -> Self {
        Self {
            native_fullscreen_mode: true,
            status_icon: true,
            icon_change: true,
            max_volume: MAX_VOLUME_DEFAULT,
            autoplay: true,
            recent_items: true,
            video_autoresize: true,
            pause_minimized: false,
            lock_aspect_ratio: true,
            dim_keyboard: false,
            autoload_extensions: true,
            control_itunes: ItunesControlMode::Pause,
            continue_playback: ContinuePlaybackMode::Ask,
            apple_remote: true,
            apple_remote_sysvol: false,
            apple_remote_prevnext: false,
            mediakeys: true,
            vdev: 0,
            opaqueness: OPAQUENESS_DEFAULT,
            black_screens: false,
        }
    }
}

impl MacosxConfig {
    /// Validates all fields against the upstream descriptor constraints.
    pub fn validate(&self) -> VlcResult<()> {
        if !(MAX_VOLUME_MIN..=MAX_VOLUME_MAX).contains(&self.max_volume) {
            return Err(VlcError::InvalidArg(format!(
                "{OPT_MAX_VOLUME} ({}) out of range [{MAX_VOLUME_MIN}, {MAX_VOLUME_MAX}]",
                self.max_volume
            )));
        }
        if !self.opaqueness.is_finite()
            || self.opaqueness < OPAQUENESS_MIN
            || self.opaqueness > OPAQUENESS_MAX
        {
            return Err(VlcError::InvalidArg(format!(
                "{OPT_OPAQUENESS} ({}) out of range [{OPAQUENESS_MIN}, {OPAQUENESS_MAX}]",
                self.opaqueness
            )));
        }
        Ok(())
    }

    /// Reads an option by its VLC configuration variable name.
    pub fn get_option(&self, name: &str) -> VlcResult<VlcValue> {
        if let Some(since) = obsolete_option_since(name) {
            return Err(VlcError::Unsupported(format!(
                "option '{name}' is obsolete since VLC {since}"
            )));
        }

        match name {
            OPT_NATIVE_FULLSCREEN_MODE => Ok(VlcValue::Bool(self.native_fullscreen_mode)),
            OPT_STATUS_ICON => Ok(VlcValue::Bool(self.status_icon)),
            OPT_ICON_CHANGE => Ok(VlcValue::Bool(self.icon_change)),
            OPT_MAX_VOLUME => Ok(VlcValue::Int(self.max_volume)),
            OPT_AUTOPLAY => Ok(VlcValue::Bool(self.autoplay)),
            OPT_RECENT_ITEMS => Ok(VlcValue::Bool(self.recent_items)),
            OPT_VIDEO_AUTORESIZE => Ok(VlcValue::Bool(self.video_autoresize)),
            OPT_PAUSE_MINIMIZED => Ok(VlcValue::Bool(self.pause_minimized)),
            OPT_LOCK_ASPECT_RATIO => Ok(VlcValue::Bool(self.lock_aspect_ratio)),
            OPT_DIM_KEYBOARD => Ok(VlcValue::Bool(self.dim_keyboard)),
            OPT_AUTOLOAD_EXTENSIONS => Ok(VlcValue::Bool(self.autoload_extensions)),
            OPT_CONTROL_ITUNES => Ok(VlcValue::Int(self.control_itunes.as_i64())),
            OPT_CONTINUE_PLAYBACK => Ok(VlcValue::Int(self.continue_playback.as_i64())),
            OPT_APPLE_REMOTE => Ok(VlcValue::Bool(self.apple_remote)),
            OPT_APPLE_REMOTE_SYSVOL => Ok(VlcValue::Bool(self.apple_remote_sysvol)),
            OPT_APPLE_REMOTE_PREVNEXT => Ok(VlcValue::Bool(self.apple_remote_prevnext)),
            OPT_MEDIAKEYS => Ok(VlcValue::Bool(self.mediakeys)),
            OPT_VDEV => Ok(VlcValue::Int(self.vdev)),
            OPT_OPAQUENESS => Ok(VlcValue::Float(self.opaqueness)),
            OPT_BLACK => Ok(VlcValue::Bool(self.black_screens)),
            _ => Err(VlcError::NoVar),
        }
    }

    /// Sets an option by its VLC configuration variable name with full type & range checks.
    pub fn set_option(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        if let Some(since) = obsolete_option_since(name) {
            return Err(VlcError::Unsupported(format!(
                "option '{name}' is obsolete since VLC {since}"
            )));
        }

        match (name, value) {
            (OPT_NATIVE_FULLSCREEN_MODE, VlcValue::Bool(v)) => self.native_fullscreen_mode = v,
            (OPT_STATUS_ICON, VlcValue::Bool(v)) => self.status_icon = v,
            (OPT_ICON_CHANGE, VlcValue::Bool(v)) => self.icon_change = v,
            (OPT_MAX_VOLUME, VlcValue::Int(v)) => {
                if !(MAX_VOLUME_MIN..=MAX_VOLUME_MAX).contains(&v) {
                    return Err(VlcError::InvalidArg(format!(
                        "{OPT_MAX_VOLUME} ({v}) out of range [{MAX_VOLUME_MIN}, {MAX_VOLUME_MAX}]"
                    )));
                }
                self.max_volume = v;
            }
            (OPT_AUTOPLAY, VlcValue::Bool(v)) => self.autoplay = v,
            (OPT_RECENT_ITEMS, VlcValue::Bool(v)) => self.recent_items = v,
            (OPT_VIDEO_AUTORESIZE, VlcValue::Bool(v)) => self.video_autoresize = v,
            (OPT_PAUSE_MINIMIZED, VlcValue::Bool(v)) => self.pause_minimized = v,
            (OPT_LOCK_ASPECT_RATIO, VlcValue::Bool(v)) => self.lock_aspect_ratio = v,
            (OPT_DIM_KEYBOARD, VlcValue::Bool(v)) => self.dim_keyboard = v,
            (OPT_AUTOLOAD_EXTENSIONS, VlcValue::Bool(v)) => self.autoload_extensions = v,
            (OPT_CONTROL_ITUNES, VlcValue::Int(v)) => {
                self.control_itunes = ItunesControlMode::from_i64(v)?;
            }
            (OPT_CONTINUE_PLAYBACK, VlcValue::Int(v)) => {
                self.continue_playback = ContinuePlaybackMode::from_i64(v)?;
            }
            (OPT_APPLE_REMOTE, VlcValue::Bool(v)) => self.apple_remote = v,
            (OPT_APPLE_REMOTE_SYSVOL, VlcValue::Bool(v)) => self.apple_remote_sysvol = v,
            (OPT_APPLE_REMOTE_PREVNEXT, VlcValue::Bool(v)) => self.apple_remote_prevnext = v,
            (OPT_MEDIAKEYS, VlcValue::Bool(v)) => self.mediakeys = v,
            (OPT_VDEV, VlcValue::Int(v)) => self.vdev = v,
            (OPT_OPAQUENESS, VlcValue::Float(v)) => {
                if !v.is_finite() || !(OPAQUENESS_MIN..=OPAQUENESS_MAX).contains(&v) {
                    return Err(VlcError::InvalidArg(format!(
                        "{OPT_OPAQUENESS} ({v}) out of range [{OPAQUENESS_MIN}, {OPAQUENESS_MAX}]"
                    )));
                }
                self.opaqueness = v;
            }
            (OPT_BLACK, VlcValue::Bool(v)) => self.black_screens = v,
            (
                OPT_NATIVE_FULLSCREEN_MODE
                | OPT_STATUS_ICON
                | OPT_ICON_CHANGE
                | OPT_MAX_VOLUME
                | OPT_AUTOPLAY
                | OPT_RECENT_ITEMS
                | OPT_VIDEO_AUTORESIZE
                | OPT_PAUSE_MINIMIZED
                | OPT_LOCK_ASPECT_RATIO
                | OPT_DIM_KEYBOARD
                | OPT_AUTOLOAD_EXTENSIONS
                | OPT_CONTROL_ITUNES
                | OPT_CONTINUE_PLAYBACK
                | OPT_APPLE_REMOTE
                | OPT_APPLE_REMOTE_SYSVOL
                | OPT_APPLE_REMOTE_PREVNEXT
                | OPT_MEDIAKEYS
                | OPT_VDEV
                | OPT_OPAQUENESS
                | OPT_BLACK,
                _,
            ) => return Err(VlcError::BadVar),
            _ => return Err(VlcError::NoVar),
        }

        Ok(())
    }

    /// Exports all active option values as a variable map.
    pub fn to_map(&self) -> HashMap<&'static str, VlcValue> {
        let mut map = HashMap::with_capacity(20);
        map.insert(
            OPT_NATIVE_FULLSCREEN_MODE,
            VlcValue::Bool(self.native_fullscreen_mode),
        );
        map.insert(OPT_STATUS_ICON, VlcValue::Bool(self.status_icon));
        map.insert(OPT_ICON_CHANGE, VlcValue::Bool(self.icon_change));
        map.insert(OPT_MAX_VOLUME, VlcValue::Int(self.max_volume));
        map.insert(OPT_AUTOPLAY, VlcValue::Bool(self.autoplay));
        map.insert(OPT_RECENT_ITEMS, VlcValue::Bool(self.recent_items));
        map.insert(OPT_VIDEO_AUTORESIZE, VlcValue::Bool(self.video_autoresize));
        map.insert(OPT_PAUSE_MINIMIZED, VlcValue::Bool(self.pause_minimized));
        map.insert(OPT_LOCK_ASPECT_RATIO, VlcValue::Bool(self.lock_aspect_ratio));
        map.insert(OPT_DIM_KEYBOARD, VlcValue::Bool(self.dim_keyboard));
        map.insert(
            OPT_AUTOLOAD_EXTENSIONS,
            VlcValue::Bool(self.autoload_extensions),
        );
        map.insert(
            OPT_CONTROL_ITUNES,
            VlcValue::Int(self.control_itunes.as_i64()),
        );
        map.insert(
            OPT_CONTINUE_PLAYBACK,
            VlcValue::Int(self.continue_playback.as_i64()),
        );
        map.insert(OPT_APPLE_REMOTE, VlcValue::Bool(self.apple_remote));
        map.insert(
            OPT_APPLE_REMOTE_SYSVOL,
            VlcValue::Bool(self.apple_remote_sysvol),
        );
        map.insert(
            OPT_APPLE_REMOTE_PREVNEXT,
            VlcValue::Bool(self.apple_remote_prevnext),
        );
        map.insert(OPT_MEDIAKEYS, VlcValue::Bool(self.mediakeys));
        map.insert(OPT_VDEV, VlcValue::Int(self.vdev));
        map.insert(OPT_OPAQUENESS, VlcValue::Float(self.opaqueness));
        map.insert(OPT_BLACK, VlcValue::Bool(self.black_screens));
        map
    }
}

// ---------------------------------------------------------------------------
// Module callbacks & lifecycle handles (`OpenIntf`, `CloseIntf`, `WindowOpen`)
// ---------------------------------------------------------------------------

/// Lifecycle state of the macOS interface module (`OpenIntf` / `CloseIntf`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacosxIntfState {
    pub object_name: String,
    pub active: bool,
    pub cannot_unload: bool,
    pub config: MacosxConfig,
}

/// Lifecycle state of a macOS vout window (`WindowOpen`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacosxWindowState {
    pub title: String,
    pub vdev: i64,
    pub opaqueness: f32,
    pub black_screens: bool,
    pub open: bool,
}

/// Callback interface mirroring the external prototypes declared in `macosx.m`:
/// `OpenIntf(vlc_object_t *)`, `CloseIntf(vlc_object_t *)`, `WindowOpen(vlc_window_t *)`.
pub trait MacosxModuleCallbacks {
    fn open_intf(&mut self, object_name: &str, config: MacosxConfig) -> VlcResult<MacosxIntfState>;
    fn close_intf(&mut self, state: &mut MacosxIntfState) -> VlcResult<()>;
    fn window_open(&mut self, title: &str, config: &MacosxConfig) -> VlcResult<MacosxWindowState>;
}

/// Default pure-Rust implementation of the macOS module lifecycle callbacks.
#[derive(Debug, Default, Clone)]
pub struct DefaultMacosxCallbacks {
    pub open_count: usize,
    pub window_count: usize,
}

impl MacosxModuleCallbacks for DefaultMacosxCallbacks {
    fn open_intf(&mut self, object_name: &str, config: MacosxConfig) -> VlcResult<MacosxIntfState> {
        if object_name.is_empty() {
            return Err(VlcError::NoObj);
        }
        config.validate()?;
        self.open_count += 1;
        Ok(MacosxIntfState {
            object_name: object_name.to_owned(),
            active: true,
            cannot_unload: true,
            config,
        })
    }

    fn close_intf(&mut self, state: &mut MacosxIntfState) -> VlcResult<()> {
        if !state.active {
            return Err(VlcError::Generic(
                "macosx interface is already closed".to_owned(),
            ));
        }
        state.active = false;
        Ok(())
    }

    fn window_open(&mut self, title: &str, config: &MacosxConfig) -> VlcResult<MacosxWindowState> {
        config.validate()?;
        self.window_count += 1;
        Ok(MacosxWindowState {
            title: title.to_owned(),
            vdev: config.vdev,
            opaqueness: config.opaqueness,
            black_screens: config.black_screens,
            open: true,
        })
    }
}

/// Pure-Rust equivalent of `OpenIntf(vlc_object_t *)`.
pub fn open_intf(
    callbacks: &mut impl MacosxModuleCallbacks,
    object_name: &str,
    config: MacosxConfig,
) -> VlcResult<MacosxIntfState> {
    callbacks.open_intf(object_name, config)
}

/// Pure-Rust equivalent of `CloseIntf(vlc_object_t *)`.
pub fn close_intf(
    callbacks: &mut impl MacosxModuleCallbacks,
    state: &mut MacosxIntfState,
) -> VlcResult<()> {
    callbacks.close_intf(state)
}

/// Pure-Rust equivalent of `WindowOpen(vlc_window_t *)`.
pub fn window_open(
    callbacks: &mut impl MacosxModuleCallbacks,
    title: &str,
    config: &MacosxConfig,
) -> VlcResult<MacosxWindowState> {
    callbacks.window_open(title, config)
}

/// Pseudo VLC executable entrypoint (`#ifdef MACOS_PSEUDO_VLC`).
pub const fn pseudo_vlc_main(_args: &[&str]) -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream_definition() {
        let desc = macosx_module_descriptor();
        assert_eq!(desc.license, "GPL-2.0-or-later");
        assert_eq!(desc.description, "Mac OS X interface");
        assert_eq!(desc.capability, "interface");
        assert_eq!(desc.score, 200);
        assert_eq!(desc.subcategory, SUBCAT_INTERFACE_MAIN);
        assert!(desc.cannot_unload_broken_library);
        assert_eq!(desc.open_callback, "OpenIntf");
        assert_eq!(desc.close_callback, "CloseIntf");

        let active_count = desc
            .options
            .iter()
            .filter(|o| !matches!(o.kind, ModuleOptionKind::ObsoleteBool { .. }))
            .count();
        let obsolete_count = desc
            .options
            .iter()
            .filter(|o| matches!(o.kind, ModuleOptionKind::ObsoleteBool { .. }))
            .count();
        assert_eq!(active_count, 17);
        assert_eq!(obsolete_count, 6);

        assert_eq!(desc.submodules.len(), 1);
        let sub = &desc.submodules[0];
        assert_eq!(sub.description, "Mac OS X Video Output Provider");
        assert_eq!(sub.capability, "vout window");
        assert_eq!(sub.score, 100);
        assert_eq!(sub.open_callback, "WindowOpen");
        assert_eq!(sub.options.len(), 3);
    }

    #[test]
    fn default_config_matches_vlc_defaults() {
        let cfg = MacosxConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(
            cfg.get_option(OPT_NATIVE_FULLSCREEN_MODE),
            Ok(VlcValue::Bool(true))
        );
        assert_eq!(cfg.get_option(OPT_MAX_VOLUME), Ok(VlcValue::Int(125)));
        assert_eq!(cfg.get_option(OPT_PAUSE_MINIMIZED), Ok(VlcValue::Bool(false)));
        assert_eq!(cfg.get_option(OPT_CONTROL_ITUNES), Ok(VlcValue::Int(1)));
        assert_eq!(cfg.get_option(OPT_CONTINUE_PLAYBACK), Ok(VlcValue::Int(0)));
        assert_eq!(cfg.get_option(OPT_VDEV), Ok(VlcValue::Int(0)));
        assert_eq!(cfg.get_option(OPT_OPAQUENESS), Ok(VlcValue::Float(1.0)));
        assert_eq!(cfg.get_option(OPT_BLACK), Ok(VlcValue::Bool(false)));
        assert_eq!(cfg.to_map().len(), 20);
    }

    #[test]
    fn config_set_and_validation_enforces_ranges_and_enums() {
        let mut cfg = MacosxConfig::default();

        assert!(cfg.set_option(OPT_MAX_VOLUME, VlcValue::Int(200)).is_ok());
        assert!(matches!(
            cfg.set_option(OPT_MAX_VOLUME, VlcValue::Int(59)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            cfg.set_option(OPT_MAX_VOLUME, VlcValue::Int(201)),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(cfg.set_option(OPT_OPAQUENESS, VlcValue::Float(0.5)).is_ok());
        assert!(matches!(
            cfg.set_option(OPT_OPAQUENESS, VlcValue::Float(-0.1)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            cfg.set_option(OPT_OPAQUENESS, VlcValue::Float(f32::NAN)),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(cfg.set_option(OPT_CONTROL_ITUNES, VlcValue::Int(2)).is_ok());
        assert_eq!(cfg.control_itunes, ItunesControlMode::PauseAndResume);
        assert!(matches!(
            cfg.set_option(OPT_CONTROL_ITUNES, VlcValue::Int(3)),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(matches!(
            cfg.set_option(OPT_SHOW_SIDEBAR_OBSOLETE, VlcValue::Bool(true)),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(obsolete_option_since(OPT_LARGE_TEXT_OBSOLETE), Some("4.0.0"));
        assert_eq!(
            cfg.set_option(OPT_VDEV, VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            cfg.get_option("macosx-nonexistent"),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn interface_and_window_lifecycle_callbacks() {
        let mut cb = DefaultMacosxCallbacks::default();
        let mut cfg = MacosxConfig::default();
        cfg.vdev = 2;
        cfg.opaqueness = 0.75;
        cfg.black_screens = true;

        let mut intf = open_intf(&mut cb, "macosx", cfg.clone()).expect("open_intf");
        assert!(intf.active);
        assert!(intf.cannot_unload);
        assert_eq!(cb.open_count, 1);

        let win = window_open(&mut cb, "VLC", &cfg).expect("window_open");
        assert!(win.open);
        assert_eq!(win.vdev, 2);
        assert_eq!(win.opaqueness, 0.75);
        assert!(win.black_screens);
        assert_eq!(cb.window_count, 1);

        assert!(close_intf(&mut cb, &mut intf).is_ok());
        assert!(!intf.active);
        assert!(close_intf(&mut cb, &mut intf).is_err());

        assert_eq!(MACOS_PSEUDO_VLC_MODULE_NAME, "macos-pseudo-vlc");
        assert_eq!(pseudo_vlc_main(&["vlc"]), 0);
    }
}
