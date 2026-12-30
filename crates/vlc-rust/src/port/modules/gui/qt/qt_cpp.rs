//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/qt.cpp` (and tightly coupled
//! option/interface definitions from `modules/gui/qt/qt.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/qt.cpp`
//! - Copyright © 2006-2009 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Module metadata constants matching `vlc_module_begin()` in `modules/gui/qt/qt.cpp`.
pub const QT_MODULE_SHORTNAME: &str = "Qt";
pub const QT_MODULE_DESCRIPTION: &str = "Qt interface";
pub const QT_MODULE_CAPABILITY: &str = "interface";
pub const QT_MODULE_SCORE: i32 = 151;
pub const QT_MODULE_SHORTCUT: &str = "qt";

/// Submodule metadata constants.
pub const QT_DIALOGS_DESCRIPTION: &str = "Dialogs provider";
pub const QT_DIALOGS_CAPABILITY: &str = "dialogs provider";
pub const QT_DIALOGS_SCORE: i32 = 51;

pub const QT_VOUT_WINDOW_CAPABILITY: &str = "vout window";
pub const QT_VOUT_WINDOW_SCORE: i32 = 0;

pub const QT_THEME_PROVIDER_CAPABILITY: &str = "qt theme provider";
pub const QT_WINDOWS_THEME_SCORE: i32 = 10;
pub const QT_WINDOWS_THEME_DESCRIPTION: &str = "Qt Windows theme";
pub const QT_WINDOWS_THEME_SHORTCUT: &str = "qt-themeprovider-windows";

pub const QT_SYSTEM_THEME_SCORE: i32 = 1;
pub const QT_SYSTEM_THEME_DESCRIPTION: &str = "Qt basic system theme";
pub const QT_SYSTEM_THEME_SHORTCUT: &str = "qt-themeprovider-systempalette";

pub const QT_WINDOW_EFFECTS_SHORTCUT: &str = "QtWin32WindowEffects";
pub const QT_WINDOW_EFFECTS_DESCRIPTION: &str = "Provides window effects on Windows.";
pub const QT_WINDOW_EFFECTS_CAPABILITY: &str = "qtwindoweffects";
pub const QT_WINDOW_EFFECTS_SCORE: i32 = 10;

pub const QT_CSD_MENU_SHORTCUT: &str = "QtWin32CSDMenu";
pub const QT_CSD_MENU_DESCRIPTION: &str = "Provides csd menu on Windows.";
pub const QT_CSD_MENU_CAPABILITY: &str = "qtcsdmenu";
pub const QT_CSD_MENU_SCORE: i32 = 10;

/// Day of year after which the holiday cone icon is selected (`QT_XMAS_JOKE_DAY` in `qt.hpp`).
pub const QT_XMAS_JOKE_DAY: u32 = 354;

/// Default legacy volume slider color specification (12 semicolon-separated RGB components).
pub const DEFAULT_QT_SLIDER_COLOURS: &str = "153;210;153;20;210;20;255;199;15;245;39;29";

/// Settings keys used by `qt.cpp`.
pub const GRAPHICS_API_KEY: &str = "graphics-api";
pub const GRAPHICS_API_RHI_SOFTWARE_KEY: &str = "graphics-api-rhi-software";
pub const ASYNC_RHI_PROBE_COMPLETED_PROPERTY: &str = "asyncRhiProbeCompleted";
pub const QTSTYLE_KEY: &str = "MainWindow/QtStyle";

/// Notification popup modes (`NOTIFICATION_*` in `qt.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum NotificationMode {
    Never = 0,
    #[default]
    Minimized = 1,
    Always = 2,
}

impl NotificationMode {
    pub const VALUES: [i64; 3] = [0, 1, 2];
    pub const LABELS: [&'static str; 3] = ["Never", "When minimized", "Always"];

    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Never),
            1 => Some(Self::Minimized),
            2 => Some(Self::Always),
            _ => None,
        }
    }
}

/// Initial preferences view modes (`initial_prefs_view_list` in `qt.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum InitialPrefsView {
    #[default]
    Simple = 0,
    Advanced = 1,
    Expert = 2,
}

impl InitialPrefsView {
    pub const VALUES: [i64; 3] = [0, 1, 2];
    pub const LABELS: [&'static str; 3] = ["Simple", "Advanced", "Expert"];

    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Simple),
            1 => Some(Self::Advanced),
            2 => Some(Self::Expert),
            _ => None,
        }
    }
}

/// Auto-raise behavior on playback (`MainCtx::RAISE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum RaiseMode {
    Never = 0,
    #[default]
    Video = 1,
    Audio = 2,
    AudioVideo = 3,
}

impl RaiseMode {
    pub const VALUES: [i64; 4] = [0, 1, 2, 3];
    pub const LABELS: [&'static str; 4] = ["Never", "Video", "Audio", "Audio/Video"];

    pub const fn from_i64(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Never),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            3 => Some(Self::AudioVideo),
            _ => None,
        }
    }
}

/// Compositor backend descriptor (`compositor_vlc` / `compositor_user`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CompositorChoice {
    pub id: &'static str,
    pub label: &'static str,
}

/// Target platform flags controlling platform-specific option defaults and compositor choices.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TargetPlatformProfile {
    pub is_windows: bool,
    pub has_wayland_compositor: bool,
    pub has_x11_compositor: bool,
    pub enable_update_check: bool,
    pub enable_qml_debug: bool,
}

impl TargetPlatformProfile {
    pub const fn current() -> Self {
        Self {
            is_windows: cfg!(target_os = "windows"),
            has_wayland_compositor: cfg!(any(target_os = "linux", target_os = "freebsd")),
            has_x11_compositor: cfg!(any(target_os = "linux", target_os = "freebsd")),
            enable_update_check: true,
            enable_qml_debug: false,
        }
    }
}

impl Default for TargetPlatformProfile {
    fn default() -> Self {
        Self::current()
    }
}

/// Returns the ordered list of compositor choices matching `qt.cpp`'s `#ifdef` table.
pub fn compositor_choices(profile: TargetPlatformProfile) -> Vec<CompositorChoice> {
    let mut choices = Vec::with_capacity(7);
    choices.push(CompositorChoice {
        id: "auto",
        label: "Automatic",
    });
    if profile.is_windows {
        choices.push(CompositorChoice {
            id: "dcomp",
            label: "Direct Composition",
        });
        choices.push(CompositorChoice {
            id: "platform",
            label: "Platform Composition",
        });
        choices.push(CompositorChoice {
            id: "win7",
            label: "Windows 7",
        });
    }
    if profile.has_wayland_compositor {
        choices.push(CompositorChoice {
            id: "wayland",
            label: "Wayland",
        });
    }
    if profile.has_x11_compositor {
        choices.push(CompositorChoice {
            id: "x11",
            label: "X11",
        });
    }
    choices.push(CompositorChoice {
        id: "dummy",
        label: "Dummy",
    });
    choices
}

/// Kind and default constraints for a VLC module configuration item.
#[derive(Debug, Clone, PartialEq)]
pub enum QtOptionKind {
    Bool {
        default: bool,
    },
    Integer {
        default: i64,
        min: Option<i64>,
        max: Option<i64>,
        choices: &'static [i64],
        choice_labels: &'static [&'static str],
    },
    Float {
        default: f32,
        min: Option<f32>,
        max: Option<f32>,
    },
    String {
        default: Option<&'static str>,
        dynamic_choices: bool,
    },
    ObsoleteBool,
    ObsoleteInteger,
    ObsoleteString,
}

/// Descriptor for a single configuration option registered in `qt.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtOptionDescriptor {
    pub name: &'static str,
    pub short_text: &'static str,
    pub long_text: Option<&'static str>,
    pub kind: QtOptionKind,
    pub is_volatile: bool,
    pub is_private: bool,
}

/// Descriptor for a VLC submodule declared in `qt.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QtSubmoduleDescriptor {
    pub description: Option<&'static str>,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: Option<&'static str>,
    pub callback_name: &'static str,
}

/// Complete module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub cannot_unload_broken_library: bool,
    pub options: Vec<QtOptionDescriptor>,
    pub compositors: Vec<CompositorChoice>,
    pub submodules: Vec<QtSubmoduleDescriptor>,
}

/// Builds the full `QtModuleDescriptor` for the given platform profile.
pub fn build_module_descriptor(profile: TargetPlatformProfile) -> QtModuleDescriptor {
    let mut options = vec![
        QtOptionDescriptor {
            name: "qt-minimal-view",
            short_text: "Start in minimal view (without menus)",
            long_text: None,
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-system-tray",
            short_text: "Systray icon",
            long_text: Some(
                "Show an icon in the systray allowing you to control VLC media player for basic actions.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-notification",
            short_text: "Show notification popup on track change",
            long_text: Some(
                "Show a notification popup with the artist and track name when the current play queue item changes, when VLC is minimized or hidden.",
            ),
            kind: QtOptionKind::Integer {
                default: NotificationMode::Minimized as i64,
                min: None,
                max: None,
                choices: &NotificationMode::VALUES,
                choice_labels: &NotificationMode::LABELS,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-start-minimized",
            short_text: "Start VLC with only a systray icon",
            long_text: Some("VLC will start with just an icon in your taskbar."),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-pause-minimized",
            short_text: "Pause the video playback when minimized",
            long_text: Some(
                "With this option enabled, the playback will be automatically paused when minimizing the window.",
            ),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-opacity",
            short_text: "Windows opacity between 0.1 and 1",
            long_text: Some(
                "Sets the windows opacity between 0.1 and 1 for main interface, play queue and extended panel. This option only works with Windows and X11 with composite extensions.",
            ),
            kind: QtOptionKind::Float {
                default: 1.0,
                min: Some(0.1),
                max: Some(1.0),
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-fs-opacity",
            short_text: "Fullscreen controller opacity between 0.1 and 1",
            long_text: Some(
                "Sets the fullscreen controller opacity between 0.1 and 1 for main interface, play queue and extended panel. This option only works with Windows and X11 with composite extensions.",
            ),
            kind: QtOptionKind::Float {
                default: 0.8,
                min: Some(0.1),
                max: Some(1.0),
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-interface-scale",
            short_text: "Initial user scale factor for the interface, between 0.3 and 3.0",
            long_text: None,
            kind: QtOptionKind::Float {
                default: -1.0,
                min: Some(0.3),
                max: Some(3.0),
            },
            is_volatile: true,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-video-autoresize",
            short_text: "Resize interface to the native video size",
            long_text: Some(
                "You have two choices:\n - The interface will resize to the native video size\n - The video will fit to the interface size\n By default, interface resize to the native video size.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-name-in-title",
            short_text: "Show playing item name in window title",
            long_text: Some(
                "Show the name of the song or video in the controller window title.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-fs-controller",
            short_text: "Show a controller in fullscreen mode",
            long_text: None,
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-compositor",
            short_text: "Select Qt video integration backend",
            long_text: Some(
                "Select Qt video integration backend. Use with care, the interface may not start if an incompatible compositor is selected",
            ),
            kind: QtOptionKind::String {
                default: Some("auto"),
                dynamic_choices: true,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-recentplay",
            short_text: "",
            long_text: None,
            kind: QtOptionKind::ObsoleteBool,
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-recentplay-filter",
            short_text: "",
            long_text: None,
            kind: QtOptionKind::ObsoleteString,
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-continue",
            short_text: "",
            long_text: None,
            kind: QtOptionKind::ObsoleteInteger,
            is_volatile: false,
            is_private: false,
        },
    ];

    if profile.enable_update_check {
        options.push(QtOptionDescriptor {
            name: "qt-updates-notif",
            short_text: "Activate the updates availability notification",
            long_text: Some(
                "Activate the automatic notification of new versions of the software. It runs once every two weeks.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        });
        options.push(QtOptionDescriptor {
            name: "qt-updates-days",
            short_text: "Number of days between two update checks",
            long_text: None,
            kind: QtOptionKind::Integer {
                default: 3,
                min: Some(0),
                max: Some(180),
                choices: &[],
                choice_labels: &[],
            },
            is_volatile: false,
            is_private: false,
        });
    }

    if profile.enable_qml_debug {
        options.push(QtOptionDescriptor {
            name: "qt-qmljsdebugger",
            short_text: "set the options for qml debugger",
            long_text: Some(
                "set the options for qml debugger (see http://doc.qt.io/qt-5/qtquick-debugging.html#starting-applications)",
            ),
            kind: QtOptionKind::String {
                default: None,
                dynamic_choices: false,
            },
            is_volatile: false,
            is_private: false,
        });
    }

    if profile.is_windows {
        options.push(QtOptionDescriptor {
            name: "qt-disable-volume-keys",
            short_text: "Ignore keyboard volume buttons.",
            long_text: Some(
                "With this option checked, the volume up, volume down and mute buttons on your keyboard will always change your system volume. With this option unchecked, the volume buttons will change VLC's volume when VLC is selected and change the system volume when VLC is not selected.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        });
    }

    options.extend([
        QtOptionDescriptor {
            name: "qt-titlebar",
            short_text: "Enable window titlebar",
            long_text: Some(
                "This option enables the title bar. Disabling it will remove the titlebar and move window buttons within the interface (Client Side Decoration)",
            ),
            kind: QtOptionKind::Bool {
                // CSD by default on Windows (`false`), native titlebar elsewhere (`true`).
                default: !profile.is_windows,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-menubar",
            short_text: "Show the menu bar",
            long_text: Some("This option displays the classic menu bar"),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-embedded-open",
            short_text: "Embed the file browser in open dialog",
            long_text: None,
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-pin-controls",
            short_text: "Pin video controls",
            long_text: Some("Place video controls above and below the video instead of above"),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-advanced-pref",
            short_text: "",
            long_text: None,
            kind: QtOptionKind::ObsoleteBool,
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-initial-prefs-view",
            short_text: "Select the initial preferences view",
            long_text: Some(
                "Select which preferences view to show upon opening the preferences dialog.",
            ),
            kind: QtOptionKind::Integer {
                default: InitialPrefsView::Simple as i64,
                min: Some(0),
                max: Some(2),
                choices: &InitialPrefsView::VALUES,
                choice_labels: &InitialPrefsView::LABELS,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-error-dialogs",
            short_text: "Show unimportant error and warnings dialogs",
            long_text: None,
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-slider-colours",
            short_text: "Define the colors of the legacy volume slider",
            long_text: Some(
                "Define the colors of the legacy volume slider\nBy specifying the 12 numbers separated by a ';'\nDefault is '255;255;255;20;226;20;255;176;15;235;30;20'\nAn alternative can be '30;30;50;40;40;100;50;50;160;150;150;255'",
            ),
            kind: QtOptionKind::String {
                default: Some(DEFAULT_QT_SLIDER_COLOURS),
                dynamic_choices: false,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-privacy-ask",
            short_text: "Ask for network policy at start",
            long_text: None,
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: true,
        },
        QtOptionDescriptor {
            name: "qt-fullscreen-screennumber",
            short_text: "Define which screen fullscreen goes",
            long_text: Some(
                "Screennumber of fullscreen, instead of same screen where interface is.",
            ),
            kind: QtOptionKind::Integer {
                default: -1,
                min: None,
                max: None,
                choices: &[],
                choice_labels: &[],
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-autoload-extensions",
            short_text: "Load extensions on startup",
            long_text: Some("Automatically load the extensions module on startup."),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-bgcone",
            short_text: "Display background cone or art",
            long_text: Some(
                "Display background cone or current album art when not playing. Can be disabled to prevent burning screen.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-bgcone-expands",
            short_text: "Expanding background cone or art",
            long_text: Some("Background art fits window's size."),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-icon-change",
            short_text: "Allow automatic icon changes",
            long_text: Some(
                "This option allows the interface to change its icon on various occasions.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-max-volume",
            short_text: "Maximum Volume displayed",
            long_text: None,
            kind: QtOptionKind::Integer {
                default: 125,
                min: Some(60),
                max: Some(300),
                choices: &[],
                choice_labels: &[],
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-fs-sensitivity",
            short_text: "Fullscreen controller mouse sensitivity",
            long_text: None,
            kind: QtOptionKind::Integer {
                default: 3,
                min: Some(0),
                max: Some(4000),
                choices: &[],
                choice_labels: &[],
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-auto-raise",
            short_text: "When to raise the interface",
            long_text: Some(
                "This option allows the interface to be shown and raised automatically when a video/audio playback starts, or never.",
            ),
            kind: QtOptionKind::Integer {
                default: RaiseMode::Video as i64,
                min: None,
                max: None,
                choices: &RaiseMode::VALUES,
                choice_labels: &RaiseMode::LABELS,
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-smooth-scrolling",
            short_text: "Use smooth scrolling in Flickable based views",
            long_text: Some(
                "Deactivating this option will disable smooth scrolling in Flickable based views (such as the Play Queue). This option is only respected with a scroll handler, see option `qt-use-scroll-handler`.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-use-scroll-handler",
            short_text: "Use Kirigami scroll handler for Flickable based views",
            long_text: Some("Using Kirigami scroll handler may improve scrolling behavior."),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-verbose",
            short_text: "Print Qt's important internal messages",
            long_text: Some("Enable Qt's all own messaging categories except the debug category."),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-close-to-system-tray",
            short_text: "Hide the window on close",
            long_text: Some(
                "Instead of closing the application, hide the window. This setting is only applicable when system tray icon is enabled.",
            ),
            kind: QtOptionKind::Bool { default: false },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-backdrop-blur",
            short_text: "Enable backdrop blur filter for the main window if possible",
            long_text: Some(
                "If backdrop blur filter is available, use translucency in the backgrounds of certain parts of the user interface instead of a solid color. This setting impairs readibility of text.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-pip-mode",
            short_text: "Enable picture-in-picture (PiP) mode",
            long_text: Some(
                "Picture-in-picture mode allows playing video contained in a smaller area so that the interface remains usable.",
            ),
            kind: QtOptionKind::Bool { default: true },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-safe-area",
            short_text: "Safe area for the user interface",
            long_text: Some(
                "Sets the safe area percentage between 0.0 and 100 when you want to ensure the visibility of the user interface on a constrained viewport",
            ),
            kind: QtOptionKind::Float {
                default: 0.0,
                min: Some(0.0),
                max: Some(100.0),
            },
            is_volatile: false,
            is_private: false,
        },
        QtOptionDescriptor {
            name: "qt-accent-color",
            short_text: "Accent color",
            long_text: Some(
                "Adjusts the accent color, special values are 'default' and 'system'.",
            ),
            kind: QtOptionKind::String {
                default: Some("default"),
                dynamic_choices: false,
            },
            is_volatile: false,
            is_private: false,
        },
    ]);

    let mut submodules = vec![
        QtSubmoduleDescriptor {
            description: Some(QT_DIALOGS_DESCRIPTION),
            capability: QT_DIALOGS_CAPABILITY,
            score: QT_DIALOGS_SCORE,
            shortcut: None,
            callback_name: "OpenDialogs",
        },
        QtSubmoduleDescriptor {
            description: None,
            capability: QT_VOUT_WINDOW_CAPABILITY,
            score: QT_VOUT_WINDOW_SCORE,
            shortcut: None,
            callback_name: "WindowOpen",
        },
    ];

    if profile.is_windows {
        submodules.extend([
            QtSubmoduleDescriptor {
                description: Some(QT_WINDOWS_THEME_DESCRIPTION),
                capability: QT_THEME_PROVIDER_CAPABILITY,
                score: QT_WINDOWS_THEME_SCORE,
                shortcut: Some(QT_WINDOWS_THEME_SHORTCUT),
                callback_name: "WindowsThemeProviderOpen",
            },
            QtSubmoduleDescriptor {
                description: Some(QT_WINDOW_EFFECTS_DESCRIPTION),
                capability: QT_WINDOW_EFFECTS_CAPABILITY,
                score: QT_WINDOW_EFFECTS_SCORE,
                shortcut: Some(QT_WINDOW_EFFECTS_SHORTCUT),
                callback_name: "QtWin32WindowEffectsOpen",
            },
            QtSubmoduleDescriptor {
                description: Some(QT_CSD_MENU_DESCRIPTION),
                capability: QT_CSD_MENU_CAPABILITY,
                score: QT_CSD_MENU_SCORE,
                shortcut: Some(QT_CSD_MENU_SHORTCUT),
                callback_name: "QtWin32CSDMenuOpen",
            },
        ]);
    }

    submodules.push(QtSubmoduleDescriptor {
        description: Some(QT_SYSTEM_THEME_DESCRIPTION),
        capability: QT_THEME_PROVIDER_CAPABILITY,
        score: QT_SYSTEM_THEME_SCORE,
        shortcut: Some(QT_SYSTEM_THEME_SHORTCUT),
        callback_name: "SystemPaletteThemeProviderOpen",
    });

    QtModuleDescriptor {
        shortname: QT_MODULE_SHORTNAME,
        description: QT_MODULE_DESCRIPTION,
        capability: QT_MODULE_CAPABILITY,
        score: QT_MODULE_SCORE,
        shortcut: QT_MODULE_SHORTCUT,
        cannot_unload_broken_library: true,
        options,
        compositors: compositor_choices(profile),
        submodules,
    }
}

/// Validates and stores Qt module variables using `VlcValue`.
#[derive(Debug, Clone)]
pub struct QtVarStore {
    vars: HashMap<String, VlcValue>,
    profile: TargetPlatformProfile,
}

impl Default for QtVarStore {
    fn default() -> Self {
        Self::new(TargetPlatformProfile::current())
    }
}

impl QtVarStore {
    /// Initializes a variable store populated with all defaults from `build_module_descriptor`.
    pub fn new(profile: TargetPlatformProfile) -> Self {
        let desc = build_module_descriptor(profile);
        let mut vars = HashMap::new();
        for opt in desc.options {
            let default_val = match opt.kind {
                QtOptionKind::Bool { default } => VlcValue::Bool(default),
                QtOptionKind::Integer { default, .. } => VlcValue::Int(default),
                QtOptionKind::Float { default, .. } => VlcValue::Float(default),
                QtOptionKind::String {
                    default: Some(s), ..
                } => VlcValue::String(s.to_owned()),
                QtOptionKind::String { default: None, .. } => VlcValue::Void,
                QtOptionKind::ObsoleteBool
                | QtOptionKind::ObsoleteInteger
                | QtOptionKind::ObsoleteString => continue,
            };
            vars.insert(opt.name.to_owned(), default_val);
        }
        Self { vars, profile }
    }

    pub fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    pub fn get_bool(&self, name: &str) -> VlcResult<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Ok(*b),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    pub fn get_int(&self, name: &str) -> VlcResult<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Ok(*v),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    pub fn get_float(&self, name: &str) -> VlcResult<f32> {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => Ok(*v),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    pub fn get_string(&self, name: &str) -> VlcResult<Option<&str>> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Ok(Some(s.as_str())),
            Some(VlcValue::Void) => Ok(None),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Sets a variable, checking option range/list constraints when the option is registered.
    pub fn set(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        let desc = build_module_descriptor(self.profile);
        if let Some(opt) = desc.options.iter().find(|o| o.name == name) {
            match (&opt.kind, &value) {
                (QtOptionKind::Bool { .. }, VlcValue::Bool(_)) => {}
                (
                    QtOptionKind::Integer {
                        min, max, choices, ..
                    },
                    VlcValue::Int(v),
                ) => {
                    if let Some(lo) = *min {
                        if *v < lo {
                            return Err(VlcError::InvalidArg(format!(
                                "{name}: {v} below minimum {lo}"
                            )));
                        }
                    }
                    if let Some(hi) = *max {
                        if *v > hi {
                            return Err(VlcError::InvalidArg(format!(
                                "{name}: {v} above maximum {hi}"
                            )));
                        }
                    }
                    if !choices.is_empty() && !choices.contains(v) {
                        return Err(VlcError::InvalidArg(format!(
                            "{name}: {v} not in allowed list"
                        )));
                    }
                }
                (QtOptionKind::Float { min, max, .. }, VlcValue::Float(v)) => {
                    if !v.is_finite() {
                        return Err(VlcError::InvalidArg(format!("{name}: non-finite float")));
                    }
                    if let Some(lo) = *min {
                        if *v < lo {
                            return Err(VlcError::InvalidArg(format!(
                                "{name}: {v} below minimum {lo}"
                            )));
                        }
                    }
                    if let Some(hi) = *max {
                        if *v > hi {
                            return Err(VlcError::InvalidArg(format!(
                                "{name}: {v} above maximum {hi}"
                            )));
                        }
                    }
                }
                (
                    QtOptionKind::String {
                        dynamic_choices, ..
                    },
                    VlcValue::String(s),
                ) => {
                    if *dynamic_choices && name == "qt-compositor" {
                        let valid = desc.compositors.iter().any(|c| c.id == s);
                        if !valid {
                            return Err(VlcError::InvalidArg(format!(
                                "unknown compositor backend: {s}"
                            )));
                        }
                    }
                }
                (QtOptionKind::String { .. }, VlcValue::Void) => {}
                (
                    QtOptionKind::ObsoleteBool
                    | QtOptionKind::ObsoleteInteger
                    | QtOptionKind::ObsoleteString,
                    _,
                ) => {
                    return Err(VlcError::Unsupported(format!(
                        "option {name} is obsolete"
                    )));
                }
                _ => return Err(VlcError::BadVar),
            }
        }
        self.vars.insert(name.to_owned(), value);
        Ok(())
    }
}

/// Parses the 12 semicolon-separated RGB numbers for `qt-slider-colours`.
pub fn parse_slider_colours(spec: &str) -> VlcResult<[[u8; 3]; 4]> {
    let parts: Vec<&str> = spec.split(';').collect();
    if parts.len() != 12 {
        return Err(VlcError::InvalidArg(format!(
            "expected 12 semicolon-separated numbers, got {}",
            parts.len()
        )));
    }
    let mut flat = [0u8; 12];
    for (dst, raw) in flat.iter_mut().zip(parts.iter()) {
        *dst = raw.trim().parse::<u8>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid RGB channel value in slider colours: {raw:?}"))
        })?;
    }
    Ok([
        [flat[0], flat[1], flat[2]],
        [flat[3], flat[4], flat[5]],
        [flat[6], flat[7], flat[8]],
        [flat[9], flat[10], flat[11]],
    ])
}

/// Selects the window icon name based on day of year and `qt-icon-change` (`qt.cpp` line 1287).
pub const fn choose_window_icon(day_of_year: u32, qt_icon_change: bool) -> (&'static str, &'static str) {
    if day_of_year >= QT_XMAS_JOKE_DAY && qt_icon_change {
        ("vlc-xmas", ":/logo/vlc128-xmas.png")
    } else {
        ("vlc", ":/logo/vlc256.png")
    }
}

/// Normalizes a Windows VLC config directory before passing it to `QSettings::setPath`.
///
/// Mirrors `qt.cpp` lines 975-976: `QSettings` appends `\vlc`, so a trailing `\vlc` is stripped.
pub fn normalize_windows_config_dir(dir: &str) -> String {
    if let Some(stripped) = dir.strip_suffix("\\vlc") {
        stripped.to_owned()
    } else {
        dir.to_owned()
    }
}

/// Resolves whether a preferred `QTSTYLE_KEY` value should be kept or removed from settings.
///
/// Mirrors `qt.cpp` lines 1451-1471:
/// - Empty string means no override (no-op).
/// - On Windows `< 10`, `"windows11"` is broken and removed.
/// - If `set_style(style)` fails, the setting is removed so future startups don't retry it.
pub fn resolve_preferred_qstyle<F>(
    settings: &mut HashMap<String, String>,
    is_windows_below_10: bool,
    mut apply_style: F,
) -> Option<String>
where
    F: FnMut(&str) -> bool,
{
    let style = settings.get(QTSTYLE_KEY)?.clone();
    if style.is_empty() {
        return None;
    }
    if is_windows_below_10 && style == "windows11" {
        settings.remove(QTSTYLE_KEY);
        return None;
    }
    if apply_style(&style) {
        Some(style)
    } else {
        settings.remove(QTSTYLE_KEY);
        None
    }
}

/// Translation adapter matching `Translator` in `qt.cpp` lines 550-570.
pub trait MessageCatalog {
    fn gettext<'a>(&self, source_text: &'a str) -> &'a str {
        source_text
    }

    fn ngettext<'a>(&self, singular: &'a str, plural: &'a str, n: i32) -> &'a str {
        if n == 1 { singular } else { plural }
    }
}

/// Default pass-through translator (`Translator` in `qt.cpp`).
#[derive(Debug, Default, Copy, Clone)]
pub struct Translator;

impl Translator {
    pub const fn is_empty(&self) -> bool {
        false
    }

    pub fn translate<'a, C: MessageCatalog>(
        &self,
        catalog: &C,
        source_text: &'a str,
        disambiguation: Option<&'a str>,
        n: i32,
    ) -> &'a str {
        match (n >= 0, disambiguation) {
            (true, Some(plural)) => catalog.ngettext(source_text, plural, n),
            _ => catalog.gettext(source_text),
        }
    }
}

/// Qt Graphics API identifiers matching `QSGRendererInterface::GraphicsApi`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GraphicsApi {
    #[default]
    Unknown = 0,
    Software = 1,
    OpenVg = 2,
    OpenGl = 3,
    Direct3D11 = 4,
    Vulkan = 5,
    Metal = 6,
    Direct3D12 = 7,
}

impl GraphicsApi {
    pub const fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Unknown),
            1 => Some(Self::Software),
            2 => Some(Self::OpenVg),
            3 => Some(Self::OpenGl),
            4 => Some(Self::Direct3D11),
            5 => Some(Self::Vulkan),
            6 => Some(Self::Metal),
            7 => Some(Self::Direct3D12),
            _ => None,
        }
    }
}

/// Renderable type of a `SurfaceFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum RenderableType {
    #[default]
    OpenGl,
    OpenGlEs,
}

/// OpenGL context profile.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum OpenGlProfile {
    #[default]
    NoProfile,
    CoreProfile,
    CompatibilityProfile,
}

/// Swap behavior for a surface format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SwapBehavior {
    #[default]
    DefaultSwapBehavior,
    SingleBuffer,
    DoubleBuffer,
}

/// Environment flags mirroring `QSG_*` checks in `createCompatibleOpenGLFormat()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QsgEnvFlags {
    pub use_depth: bool,
    pub use_stencil: bool,
    pub enable_debug: bool,
    pub disable_vsync: bool,
    pub has_default_alpha_buffer: bool,
}

impl Default for QsgEnvFlags {
    fn default() -> Self {
        Self {
            use_depth: true,
            use_stencil: true,
            enable_debug: false,
            disable_vsync: false,
            has_default_alpha_buffer: true,
        }
    }
}

/// Pure-Rust representation of `QSurfaceFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SurfaceFormat {
    pub depth_buffer_size: i32,
    pub stencil_buffer_size: i32,
    pub alpha_buffer_size: i32,
    pub swap_behavior: SwapBehavior,
    pub swap_interval: i32,
    pub debug_context: bool,
    pub major_version: i32,
    pub minor_version: i32,
    pub renderable_type: RenderableType,
    pub profile: OpenGlProfile,
}

impl Default for SurfaceFormat {
    fn default() -> Self {
        Self {
            depth_buffer_size: -1,
            stencil_buffer_size: -1,
            alpha_buffer_size: -1,
            swap_behavior: SwapBehavior::DefaultSwapBehavior,
            swap_interval: 1,
            debug_context: false,
            major_version: 2,
            minor_version: 0,
            renderable_type: RenderableType::OpenGl,
            profile: OpenGlProfile::NoProfile,
        }
    }
}

/// Applies `QSGDefaultContext::defaultSurfaceFormat()` rules from `qt.cpp` lines 1002-1021.
pub fn build_qsg_default_surface_format(
    mut format: SurfaceFormat,
    env: QsgEnvFlags,
) -> SurfaceFormat {
    if env.use_depth && format.depth_buffer_size == -1 {
        format.depth_buffer_size = 24;
    } else if !env.use_depth {
        format.depth_buffer_size = 0;
    }

    if env.use_stencil && format.stencil_buffer_size == -1 {
        format.stencil_buffer_size = 8;
    } else if !env.use_stencil {
        format.stencil_buffer_size = 0;
    }

    if env.enable_debug {
        format.debug_context = true;
    }

    if env.has_default_alpha_buffer {
        format.alpha_buffer_size = 8;
    }

    format.swap_behavior = SwapBehavior::DoubleBuffer;
    if env.disable_vsync {
        format.swap_interval = 0;
    }

    format
}

/// Mirrors `createCompatibleOpenGLFormat()` (`qt.cpp` lines 990-1054).
///
/// The `probe_context` callback receives a requested `SurfaceFormat` and returns
/// `Some(actual_format)` if context creation succeeded, or `None` on failure.
pub fn create_compatible_opengl_format<F>(
    default_ctx_format: SurfaceFormat,
    env: QsgEnvFlags,
    mut probe_context: F,
) -> Option<SurfaceFormat>
where
    F: FnMut(SurfaceFormat) -> Option<SurfaceFormat>,
{
    let initial = build_qsg_default_surface_format(default_ctx_format, env);
    let actual = probe_context(initial)?;

    // Require OpenGL (ES) 3.0+ since Qt shaders use `textureSize()`.
    if actual.major_version >= 3 {
        return Some(actual);
    }

    let mut compatible = actual;
    compatible.major_version = 3;
    compatible.minor_version = 0;
    if compatible.renderable_type == RenderableType::OpenGl {
        compatible.profile = OpenGlProfile::CoreProfile;
    }

    let upgraded = probe_context(compatible)?;
    if upgraded.major_version < 3 {
        None
    } else {
        Some(upgraded)
    }
}

/// Probe capabilities used by `probe_rhi()` (`qt.cpp` lines 1060-1156).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RhiProbeCapabilities {
    pub is_windows: bool,
    pub d3d11_hardware_ok: bool,
    pub opengl_compatible_format: Option<SurfaceFormat>,
    pub rhi_gles2_ok: bool,
    pub d3d11_warp_ok: bool,
}

/// Result of `probe_rhi()`: chosen `GraphicsApi` and whether software RHI (e.g. D3D Warp) is used.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RhiProbeResult {
    pub graphics_api: GraphicsApi,
    pub prefer_software_rhi: bool,
}

/// Mirrors `probeRhi()` (`qt.cpp` lines 1060-1156).
pub const fn probe_rhi(caps: RhiProbeCapabilities) -> RhiProbeResult {
    if caps.is_windows && caps.d3d11_hardware_ok {
        return RhiProbeResult {
            graphics_api: GraphicsApi::Direct3D11,
            prefer_software_rhi: false,
        };
    }

    if caps.opengl_compatible_format.is_some() && caps.rhi_gles2_ok {
        return RhiProbeResult {
            graphics_api: GraphicsApi::OpenGl,
            prefer_software_rhi: false,
        };
    }

    if caps.is_windows && caps.d3d11_warp_ok {
        return RhiProbeResult {
            graphics_api: GraphicsApi::Direct3D11,
            prefer_software_rhi: true,
        };
    }

    RhiProbeResult {
        graphics_api: GraphicsApi::Software,
        prefer_software_rhi: false,
    }
}

/// Clears cached RHI graphics API settings on `QQuickWindow::sceneGraphError` if async probing
/// has not yet completed (`qt.cpp` lines 1372-1383).
pub fn handle_scene_graph_error(
    is_windows: bool,
    async_rhi_probe_completed: bool,
    settings: &mut HashMap<String, String>,
) {
    if is_windows && !async_rhi_probe_completed {
        settings.remove(GRAPHICS_API_KEY);
    }
}

/// Qt platform backend classification (`qt.cpp` lines 1411-1430 & 1601-1606).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum QtPlatform {
    Xcb,
    Wayland(String),
    Windows,
    Direct2d,
    Cocoa,
    Ios,
    Unknown(String),
}

impl QtPlatform {
    pub fn from_name(name: &str) -> Self {
        if name == "xcb" {
            Self::Xcb
        } else if name.starts_with("wayland") {
            Self::Wayland(name.to_owned())
        } else if name == "windows" {
            Self::Windows
        } else if name == "direct2d" {
            Self::Direct2d
        } else if name == "cocoa" {
            Self::Cocoa
        } else if name == "ios" {
            Self::Ios
        } else {
            Self::Unknown(name.to_owned())
        }
    }

    pub const fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown(_))
    }

    pub const fn needs_wayland_popup_filter(&self) -> bool {
        matches!(self, Self::Wayland(_))
    }

    pub const fn is_windows_or_direct2d(&self) -> bool {
        matches!(self, Self::Windows | Self::Direct2d)
    }
}

/// Initialization state of the Qt interface thread (`open_state` in `qt.cpp` lines 528-532).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OpenState {
    Init,
    Opened,
    Error,
}

/// Cleanup reason passed to `ThreadCleanup()` (`CleanupReason` in `qt.cpp` lines 535-539).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CleanupReason {
    Error,
    AppTerminated,
    IntfClosed,
}

/// Touch event types handled by `TouchObserver` (`qt.cpp` lines 1315-1357).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TouchEventKind {
    Begin,
    End,
    Other,
}

/// Touch tracking state machine mirroring `TouchObserver` (`qt.cpp` lines 1315-1357).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TouchObserver {
    pub persistent: bool,
    pub using_touch: bool,
    pub scheduled_delete: bool,
}

impl TouchObserver {
    pub const fn new(persistent: bool) -> Self {
        Self {
            persistent,
            using_touch: false,
            scheduled_delete: false,
        }
    }

    /// Processes a touch event; always returns `false` so Qt does not swallow the event.
    pub fn on_event(&mut self, kind: TouchEventKind) -> bool {
        match kind {
            TouchEventKind::Begin => {
                self.using_touch = true;
                if self.persistent {
                    self.scheduled_delete = true;
                }
            }
            TouchEventKind::End if !self.persistent => {
                self.using_touch = false;
            }
            _ => {}
        }
        false
    }
}

/// Action taken by `QuitSpy` when `QEvent::Quit` arrives (`qt.cpp` lines 941-956).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QuitSpyAction {
    PassThrough,
    DialogsProviderQuit,
    LibvlcQuit,
}

pub fn handle_quit_event(is_quit_event: bool, dialogs_provider_alive: bool) -> QuitSpyAction {
    if !is_quit_event {
        return QuitSpyAction::PassThrough;
    }
    if dialogs_provider_alive {
        QuitSpyAction::DialogsProviderQuit
    } else {
        QuitSpyAction::LibvlcQuit
    }
}

/// Queued dialog event posted by `ShowDialog()` (`qt.cpp` lines 1548-1554).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogEvent {
    pub dialog_event: i32,
    pub arg: i32,
    pub message: Option<String>,
}

/// Compositor lifecycle hooks driven by `Thread()`, `ThreadCleanup()`, and `WindowOpen()`.
pub trait QtCompositor {
    fn make_main_interface(&mut self) -> bool;
    fn unload_gui(&mut self);
    fn destroy_main_interface(&mut self);
    fn setup_vout_window(&mut self, window_id: u64) -> bool;
}

/// Default in-memory compositor implementation used when no native Qt backend is attached.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct DefaultCompositor {
    pub interface_created: bool,
    pub gui_loaded: bool,
    pub vout_windows: Vec<u64>,
    pub fail_make_interface: bool,
    pub fail_vout_window: bool,
}

impl QtCompositor for DefaultCompositor {
    fn make_main_interface(&mut self) -> bool {
        if self.fail_make_interface {
            return false;
        }
        self.interface_created = true;
        self.gui_loaded = true;
        true
    }

    fn unload_gui(&mut self) {
        self.gui_loaded = false;
    }

    fn destroy_main_interface(&mut self) {
        self.gui_loaded = false;
        self.interface_created = false;
    }

    fn setup_vout_window(&mut self, window_id: u64) -> bool {
        if self.fail_vout_window {
            return false;
        }
        self.vout_windows.push(window_id);
        true
    }
}

/// Per-instance Qt interface state mirroring `qt_intf_t` (`qt.hpp` lines 79-106).
pub struct QtIntf {
    pub is_dialog_provider: bool,
    pub is_shutting_down: bool,
    pub preferences_reset_pending: bool,
    pub ref_count: i32,
    pub platform: QtPlatform,
    pub window_provider_var: Option<String>,
    pub main_ctx_alive: bool,
    pub player_controller_alive: bool,
    pub playlist_controller_alive: bool,
    pub dialogs_alive: bool,
    pub extensions_alive: bool,
    pub main_settings: Option<HashMap<String, String>>,
    pub posted_dialogs: Vec<DialogEvent>,
    pub compositor: Option<Box<dyn QtCompositor + Send>>,
    pub quit_requested: bool,
}

impl fmt::Debug for QtIntf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtIntf")
            .field("is_dialog_provider", &self.is_dialog_provider)
            .field("is_shutting_down", &self.is_shutting_down)
            .field("preferences_reset_pending", &self.preferences_reset_pending)
            .field("ref_count", &self.ref_count)
            .field("platform", &self.platform)
            .field("window_provider_var", &self.window_provider_var)
            .field("main_ctx_alive", &self.main_ctx_alive)
            .field("player_controller_alive", &self.player_controller_alive)
            .field("playlist_controller_alive", &self.playlist_controller_alive)
            .field("dialogs_alive", &self.dialogs_alive)
            .field("extensions_alive", &self.extensions_alive)
            .field("main_settings", &self.main_settings)
            .field("posted_dialogs", &self.posted_dialogs)
            .field(
                "compositor",
                &self.compositor.as_ref().map(|_| "<dyn QtCompositor>"),
            )
            .field("quit_requested", &self.quit_requested)
            .finish()
    }
}

impl QtIntf {
    fn new(is_dialog_provider: bool, platform: QtPlatform) -> Self {
        Self {
            is_dialog_provider,
            is_shutting_down: false,
            preferences_reset_pending: false,
            ref_count: 1,
            platform,
            window_provider_var: None,
            main_ctx_alive: false,
            player_controller_alive: false,
            playlist_controller_alive: false,
            dialogs_alive: false,
            extensions_alive: false,
            main_settings: None,
            posted_dialogs: Vec::new(),
            compositor: None,
            quit_requested: false,
        }
    }
}

#[derive(Debug)]
struct SharedQtState {
    busy: bool,
    open_state: OpenState,
    active_intf: Option<Arc<Mutex<QtIntf>>>,
}

/// Thread-safe coordinator for the single-instance Qt interface lifecycle (`qt.cpp` lines 524-776 & 1482-1618).
#[derive(Debug)]
pub struct QtInterfaceManager {
    state: Mutex<SharedQtState>,
    wait_ready: Condvar,
}

impl Default for QtInterfaceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl QtInterfaceManager {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(SharedQtState {
                busy: false,
                open_state: OpenState::Init,
                active_intf: None,
            }),
            wait_ready: Condvar::new(),
        }
    }

    pub fn open_state(&self) -> OpenState {
        self.state
            .lock()
            .map(|g| g.open_state)
            .unwrap_or(OpenState::Error)
    }

    pub fn is_busy(&self) -> bool {
        self.state.lock().map(|g| g.busy).unwrap_or(false)
    }

    /// Opens the primary Qt interface (`OpenIntf`, `qt.cpp` line 735).
    pub fn open_intf(
        &self,
        platform: QtPlatform,
        compositor: Box<dyn QtCompositor + Send>,
    ) -> VlcResult<Arc<Mutex<QtIntf>>> {
        self.open_intf_common(false, platform, compositor)
    }

    /// Opens the dialogs provider (`OpenDialogs`, `qt.cpp` line 741).
    /// Note: upstream passes `false` for `dialogProvider` in `OpenDialogs` (`qt.cpp` line 743).
    pub fn open_dialogs(
        &self,
        platform: QtPlatform,
        compositor: Box<dyn QtCompositor + Send>,
    ) -> VlcResult<Arc<Mutex<QtIntf>>> {
        self.open_intf_common(false, platform, compositor)
    }

    /// Opens the Qt interface with explicit `dialog_provider` mode (`OpenIntfCommon` + `OpenInternal`).
    pub fn open_intf_common(
        &self,
        dialog_provider: bool,
        platform: QtPlatform,
        compositor: Box<dyn QtCompositor + Send>,
    ) -> VlcResult<Arc<Mutex<QtIntf>>> {
        let intf = Arc::new(Mutex::new(QtIntf::new(dialog_provider, platform)));
        {
            let guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
            if guard.busy || guard.open_state == OpenState::Error {
                return Err(VlcError::Generic(if guard.busy {
                    "cannot start Qt multiple times".into()
                } else {
                    "Qt interface is in error state".into()
                }));
            }
        }

        self.run_ui_startup(&intf, compositor)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
        while guard.open_state == OpenState::Init {
            guard = self
                .wait_ready
                .wait(guard)
                .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
        }

        if guard.open_state == OpenState::Error {
            return Err(VlcError::Generic("unable to create main interface".into()));
        }

        guard.busy = true;
        Ok(intf)
    }

    /// Executes the UI initialization sequence from `Thread()` (`qt.cpp` lines 1294-1444).
    fn run_ui_startup(
        &self,
        intf: &Arc<Mutex<QtIntf>>,
        mut compositor: Box<dyn QtCompositor + Send>,
    ) -> VlcResult<()> {
        {
            let mut ui = intf
                .lock()
                .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
            ui.main_settings = Some(HashMap::new());
            ui.dialogs_alive = true;
            ui.player_controller_alive = true;
            ui.playlist_controller_alive = true;
            ui.extensions_alive = true;
            ui.main_ctx_alive = true;

            if !ui.is_dialog_provider {
                let made = compositor.make_main_interface();
                if !made {
                    compositor.destroy_main_interface();
                    ui.main_ctx_alive = false;
                    drop(ui);
                    self.thread_cleanup(intf, CleanupReason::Error)?;
                    return Err(VlcError::Generic("unable to create main interface".into()));
                }
                ui.compositor = Some(compositor);
                if ui.platform.is_known() {
                    ui.window_provider_var = Some("qt,any".to_owned());
                }
            }
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
        guard.active_intf = Some(Arc::clone(intf));
        guard.open_state = OpenState::Opened;
        self.wait_ready.notify_all();
        Ok(())
    }

    /// Executes `ThreadCleanup()` (`qt.cpp` lines 1482-1543).
    pub fn thread_cleanup(
        &self,
        intf: &Arc<Mutex<QtIntf>>,
        reason: CleanupReason,
    ) -> VlcResult<()> {
        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
            if reason == CleanupReason::Error {
                guard.open_state = OpenState::Error;
                self.wait_ready.notify_all();
            } else {
                guard.open_state = OpenState::Init;
            }
        }

        let mut ui = intf
            .lock()
            .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;

        if let Some(compositor) = ui.compositor.as_mut() {
            if reason == CleanupReason::IntfClosed {
                compositor.unload_gui();
            } else {
                compositor.destroy_main_interface();
            }
        }

        ui.extensions_alive = false;
        ui.dialogs_alive = false;
        if ui.main_ctx_alive {
            ui.main_ctx_alive = false;
        }

        if reason == CleanupReason::AppTerminated {
            ui.compositor = None;
            ui.main_settings = None;
        }

        ui.playlist_controller_alive = false;
        ui.player_controller_alive = false;
        Ok(())
    }

    /// Closes the interface (`Close()`, `qt.cpp` lines 747-776).
    pub fn close(&self, intf: &Arc<Mutex<QtIntf>>) -> VlcResult<()> {
        self.thread_cleanup(intf, CleanupReason::IntfClosed)?;

        let shutdown = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
            let mut ui = intf
                .lock()
                .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
            ui.ref_count -= 1;
            if ui.ref_count == 0 {
                guard.active_intf = None;
                true
            } else {
                ui.is_shutting_down = true;
                false
            }
        };

        if shutdown {
            self.close_internal(intf)?;
        }
        Ok(())
    }

    fn close_internal(&self, intf: &Arc<Mutex<QtIntf>>) -> VlcResult<()> {
        {
            let mut ui = intf
                .lock()
                .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
            ui.quit_requested = true;
        }

        self.thread_cleanup(intf, CleanupReason::AppTerminated)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
        guard.busy = false;
        guard.open_state = OpenState::Init;
        Ok(())
    }

    /// Posts a dialog event (`ShowDialog()`, `qt.cpp` lines 1548-1554).
    pub fn show_dialog(
        &self,
        intf: &Arc<Mutex<QtIntf>>,
        dialog_event: i32,
        arg: i32,
        message: Option<String>,
    ) -> VlcResult<()> {
        let mut ui = intf
            .lock()
            .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
        ui.posted_dialogs.push(DialogEvent {
            dialog_event,
            arg,
            message,
        });
        Ok(())
    }

    /// Provides an embedded video window (`WindowOpen()`, `qt.cpp` lines 1577-1618).
    pub fn window_open(
        &self,
        window_id: u64,
        embedded_video: bool,
        video_wallpaper: bool,
    ) -> VlcResult<()> {
        if !embedded_video {
            return Err(VlcError::Unsupported("embedded-video disabled".into()));
        }

        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
        let intf = guard
            .active_intf
            .as_ref()
            .ok_or_else(|| VlcError::NotFound("Qt interface not found".into()))?;

        if guard.open_state != OpenState::Opened {
            return Err(VlcError::Generic("Qt interface not opened".into()));
        }

        let mut ui = intf
            .lock()
            .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
        if ui.is_shutting_down {
            return Err(VlcError::Generic("Qt interface is shutting down".into()));
        }

        if ui.platform.is_windows_or_direct2d() && video_wallpaper {
            return Err(VlcError::Unsupported(
                "video-wallpaper is incompatible with embedded Qt video on Windows".into(),
            ));
        }

        let compositor = ui
            .compositor
            .as_mut()
            .ok_or_else(|| VlcError::NotFound("Qt compositor missing".into()))?;

        if compositor.setup_vout_window(window_id) {
            ui.ref_count += 1;
            Ok(())
        } else {
            Err(VlcError::Generic("setupVoutWindow failed".into()))
        }
    }

    /// Releases an embedded video window reference (`WindowCloseCb()`, `qt.cpp` lines 1556-1572).
    pub fn window_close_cb(&self) -> VlcResult<()> {
        let (intf, shutdown) = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("Qt state lock poisoned".into()))?;
            let intf = guard
                .active_intf
                .clone()
                .ok_or_else(|| VlcError::NoObj)?;
            let shutdown = {
                let mut ui = intf
                    .lock()
                    .map_err(|_| VlcError::Generic("QtIntf lock poisoned".into()))?;
                ui.ref_count -= 1;
                if ui.ref_count == 0 {
                    guard.active_intf = None;
                    true
                } else {
                    false
                }
            };
            (intf, shutdown)
        };

        if shutdown {
            self.close_internal(&intf)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_var_store_constraints() {
        let win_profile = TargetPlatformProfile {
            is_windows: true,
            has_wayland_compositor: false,
            has_x11_compositor: false,
            enable_update_check: true,
            enable_qml_debug: false,
        };
        let desc = build_module_descriptor(win_profile);
        assert_eq!(desc.shortname, "Qt");
        assert_eq!(desc.score, 151);
        assert!(desc.compositors.iter().any(|c| c.id == "dcomp"));
        assert!(!desc.compositors.iter().any(|c| c.id == "wayland"));

        let mut store = QtVarStore::new(win_profile);
        assert_eq!(store.get_bool("qt-titlebar").unwrap(), false);
        assert_eq!(store.get_int("qt-max-volume").unwrap(), 125);
        assert!(store.set("qt-max-volume", VlcValue::Int(400)).is_err());
        assert!(store.set("qt-compositor", VlcValue::String("invalid".into())).is_err());
        store
            .set("qt-compositor", VlcValue::String("dcomp".into()))
            .unwrap();
        assert_eq!(store.get_string("qt-compositor").unwrap(), Some("dcomp"));

        let colours = parse_slider_colours(DEFAULT_QT_SLIDER_COLOURS).unwrap();
        assert_eq!(colours[0], [153, 210, 153]);
        assert_eq!(colours[3], [245, 39, 29]);
    }

    #[test]
    fn opengl_format_and_rhi_probe_fallback() {
        let legacy = SurfaceFormat {
            major_version: 2,
            minor_version: 1,
            renderable_type: RenderableType::OpenGl,
            ..SurfaceFormat::default()
        };
        let compat = create_compatible_opengl_format(legacy, QsgEnvFlags::default(), |fmt| {
            assert_eq!(fmt.depth_buffer_size, 24);
            assert_eq!(fmt.stencil_buffer_size, 8);
            assert_eq!(fmt.alpha_buffer_size, 8);
            assert_eq!(fmt.swap_behavior, SwapBehavior::DoubleBuffer);
            Some(fmt)
        })
        .unwrap();
        assert_eq!(compat.major_version, 3);
        assert_eq!(compat.minor_version, 0);
        assert_eq!(compat.profile, OpenGlProfile::CoreProfile);

        // Windows D3D11 hardware -> OpenGL -> D3D11 Warp -> Software.
        assert_eq!(
            probe_rhi(RhiProbeCapabilities {
                is_windows: true,
                d3d11_hardware_ok: false,
                opengl_compatible_format: None,
                rhi_gles2_ok: false,
                d3d11_warp_ok: true,
            }),
            RhiProbeResult {
                graphics_api: GraphicsApi::Direct3D11,
                prefer_software_rhi: true,
            }
        );
        assert_eq!(
            probe_rhi(RhiProbeCapabilities::default()),
            RhiProbeResult {
                graphics_api: GraphicsApi::Software,
                prefer_software_rhi: false,
            }
        );
    }

    #[test]
    fn qt_interface_and_vout_window_refcount_lifecycle() {
        let mgr = QtInterfaceManager::new();
        let intf = mgr
            .open_intf(QtPlatform::Wayland("wayland-0".into()), Box::new(DefaultCompositor::default()))
            .unwrap();
        assert!(mgr.is_busy());
        assert_eq!(mgr.open_state(), OpenState::Opened);
        assert!(format!("{:?}", mgr).contains("QtInterfaceManager"));
        assert!(format!("{:?}", *intf.lock().unwrap()).contains("<dyn QtCompositor>"));
        assert!(mgr.open_intf(QtPlatform::Xcb, Box::new(DefaultCompositor::default())).is_err());

        mgr.window_open(42, true, false).unwrap();
        assert_eq!(intf.lock().unwrap().ref_count, 2);

        // Closing the interface while a vout window holds a ref defers teardown until window_close_cb.
        mgr.close(&intf).unwrap();
        assert!(intf.lock().unwrap().is_shutting_down);
        assert!(mgr.is_busy());
        assert!(mgr.window_open(43, true, false).is_err());

        mgr.window_close_cb().unwrap();
        assert!(!mgr.is_busy());
        assert_eq!(mgr.open_state(), OpenState::Init);
        assert!(intf.lock().unwrap().quit_requested);
    }

    #[test]
    fn xmas_icon_qstyle_and_touch_observer_rules() {
        assert_eq!(choose_window_icon(353, true).0, "vlc");
        assert_eq!(choose_window_icon(354, true).0, "vlc-xmas");
        assert_eq!(choose_window_icon(354, false).0, "vlc");

        assert_eq!(
            normalize_windows_config_dir(r"C:\Users\demo\AppData\Roaming\vlc"),
            r"C:\Users\demo\AppData\Roaming"
        );

        let mut settings = HashMap::from([(QTSTYLE_KEY.to_owned(), "windows11".to_owned())]);
        assert_eq!(resolve_preferred_qstyle(&mut settings, true, |_| true), None);
        assert!(!settings.contains_key(QTSTYLE_KEY));

        let mut touch = TouchObserver::new(true);
        assert!(!touch.on_event(TouchEventKind::Begin));
        assert!(touch.using_touch);
        assert!(touch.scheduled_delete);
        assert_eq!(handle_quit_event(true, false), QuitSpyAction::LibvlcQuit);
    }
}
