//! Pure-Rust port of `videolan/vlc` `include/vlc_config_cat.h`
//! (and its static category/subcategory lookup tables from `src/config/cat.c`).
//!
//! Upstream provenance:
//! - File: `include/vlc_config_cat.h`
//! - Copyright (C) 2003 VLC authors and VideoLAN
//! - Copyright (C) 2023 Videolabs
//! - Authors: Clément Stenac, Anil Daoud, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(unused_imports)]

use crate::prelude::*;

/// Main preferences window title (`MAIN_TITLE`).
pub const MAIN_TITLE: &str = "VLC preferences";

// - Titles -
// These are used for simple prefs view tabs, for advanced prefs view
// cat & subcat nodes, and for the panel titles of general subcat panels.

pub const INTF_TITLE: &str = "Interface";
pub const AUDIO_TITLE: &str = "Audio";
pub const VIDEO_TITLE: &str = "Video";
pub const INPUT_TITLE: &str = "Input / Codecs";
pub const SOUT_TITLE: &str = "Stream output";
pub const PLAYLIST_TITLE: &str = "Play Queue";
pub const AADVANCED_TITLE: &str = "Advanced";
pub const SUBPIC_TITLE: &str = "Subtitles / OSD";
pub const HOTKEYS_TITLE: &str = "Hotkeys";
pub const ML_TITLE: &str = "Media Library";

// - Tooltip text -
// These are used for simple prefs view tabs.

pub const INTF_TOOLTIP: &str = "Interface Settings";
pub const AUDIO_TOOLTIP: &str = "Audio Settings";
pub const VIDEO_TOOLTIP: &str = "Video Settings";
pub const SUBPIC_TOOLTIP: &str = "Subtitle & On Screen Display Settings";
pub const INPUT_TOOLTIP: &str = "Input & Codec Settings";
pub const HOTKEYS_TOOLTIP: &str = "Hotkeys Settings";
pub const ML_TOOLTIP: &str = "Media Library Settings";

// - Help text -
// These are shown on advanced view panels.

// Interface
pub const INTF_HELP: &str = "Settings for VLC's interfaces";
pub const INTF_GENERAL_HELP: &str = "Main interfaces settings";
pub const INTF_MAIN_HELP: &str = "Settings for the main interface";
pub const INTF_CONTROL_HELP: &str = "Settings for VLC's control interfaces";
pub const INTF_HOTKEYS_HELP: &str = "Hotkeys settings";

// Audio
pub const AUDIO_HELP: &str = "Audio settings";
pub const AUDIO_GENERAL_HELP: &str = "General audio settings";
pub const AFILTER_HELP: &str = "Audio filters are used to process the audio stream.";
pub const AVISUAL_HELP: &str = "Audio visualizations";
pub const AOUT_HELP: &str = "General settings for audio output modules.";

// Video
pub const VIDEO_HELP: &str = "Video settings";
pub const VIDEO_GENERAL_HELP: &str = "General video settings";
pub const VOUT_HELP: &str = "General settings for video output modules.";
pub const VFILTER_HELP: &str = "Video filters are used to process the video stream.";
pub const SUBPIC_HELP: &str =
    "Settings related to On-Screen-Display, subtitles and \"overlay subpictures\"";
pub const SPLITTER_HELP: &str = "Video splitters separate the stream into multiple videos.";

// Input
pub const INPUT_HELP: &str = "Settings for input, demultiplexing, decoding and encoding";
pub const ACCESS_HELP: &str = "Settings related to the various access methods. \
Common settings you may want to alter are HTTP proxy or caching settings.";
pub const STREAM_FILTER_HELP: &str = "Stream filters are special modules that allow advanced \
operations on the input side of VLC. Use with care...";
pub const DEMUX_HELP: &str = "Demuxers are used to separate audio and video streams.";
pub const VDEC_HELP: &str =
    "Settings for the video, images or video+audio decoders and encoders.";
pub const ADEC_HELP: &str = "Settings for the audio-only decoders and encoders.";
pub const SDEC_HELP: &str = "Settings for subtitle, teletext and CC decoders and encoders.";

// Sout
pub const SOUT_HELP: &str = "Stream output settings are used when acting as a streaming server \
or when saving incoming streams.\n\
Streams are first muxed and then sent through an \"access output\" \
module that can either save the stream to a file, or stream \
it (UDP, HTTP, RTP/RTSP).\n\
Sout streams modules allow advanced stream processing (transcoding, \
duplicating...).";
pub const SOUT_GENERAL_HELP: &str = "General stream output settings";
pub const SOUT_MUX_HELP: &str = "Muxers create the encapsulation formats that are used to \
put all the elementary streams (video, audio, ...) \
together. This setting allows you to always force a specific muxer. \
You should probably not do that.\n\
You can also set default parameters for each muxer.";
pub const SOUT_ACO_HELP: &str = "Access output modules control the ways the muxed streams are sent. \
This setting allows you to always force a specific access output method. \
You should probably not do that.\n\
You can also set default parameters for each access output.";
pub const SOUT_PACKET_HELP: &str = "Packetizers are used to \"preprocess\" the elementary \
streams before muxing. \
This setting allows you to always force a specific packetizer. \
You should probably not do that.\n\
You can also set default parameters for each packetizer.";
pub const SOUT_RENDER_HELP: &str = "External renderer discovery related settings.";
pub const SOUT_STREAM_HELP: &str = "Sout stream modules allow to build a sout \
processing chain. Please refer to the Streaming 'how-to' for \
more information. You can configure default options for \
each sout stream module here.";
pub const SOUT_VOD_HELP: &str = "VLC's implementation of Video On Demand";

// Play Queue
pub const PLAYLIST_HELP: &str = "Settings related to play queue behaviour \
(e.g. playback mode) and to modules that automatically add \
items to the play queue (\"service discovery\" modules).";
pub const PGENERAL_HELP: &str = "General play queue behaviour";
pub const SD_HELP: &str = "Services discovery modules are facilities \
that automatically add items to play queue.";
pub const PEXPORT_HELP: &str = "Settings relating to exporting playlists.";

// Advanced
pub const AADVANCED_HELP: &str = "Advanced settings. Use with care...";
pub const ANETWORK_HELP: &str = "Advanced network settings.";

/// Configuration category identifier (`enum vlc_config_cat` from `vlc_plugin.h`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum vlc_config_cat {
    /// Hidden category. Options under this are hidden in GUI preferences,
    /// but listed in command-line help output.
    CAT_HIDDEN = -1,
    #[default]
    CAT_UNKNOWN = 0,
    CAT_INTERFACE = 1,
    CAT_AUDIO = 2,
    CAT_VIDEO = 3,
    CAT_INPUT = 4,
    CAT_SOUT = 5,
    CAT_ADVANCED = 6,
    CAT_PLAYLIST = 7,
}

pub type VlcConfigCat = vlc_config_cat;

impl vlc_config_cat {
    /// Converts a raw `i32` discriminant to `vlc_config_cat`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::CAT_HIDDEN),
            0 => Some(Self::CAT_UNKNOWN),
            1 => Some(Self::CAT_INTERFACE),
            2 => Some(Self::CAT_AUDIO),
            3 => Some(Self::CAT_VIDEO),
            4 => Some(Self::CAT_INPUT),
            5 => Some(Self::CAT_SOUT),
            6 => Some(Self::CAT_ADVANCED),
            7 => Some(Self::CAT_PLAYLIST),
            _ => None,
        }
    }
}

/// Configuration subcategory identifier (`enum vlc_config_subcat` from `vlc_plugin.h`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum vlc_config_subcat {
    /// Hidden subcategory. Options under this are hidden in GUI preferences,
    /// but listed in command-line help output.
    SUBCAT_HIDDEN = -1,
    #[default]
    SUBCAT_UNKNOWN = 0,

    SUBCAT_INTERFACE_GENERAL = 101,
    SUBCAT_INTERFACE_MAIN = 102,
    SUBCAT_INTERFACE_CONTROL = 103,
    SUBCAT_INTERFACE_HOTKEYS = 104,

    SUBCAT_AUDIO_GENERAL = 201,
    SUBCAT_AUDIO_AOUT = 202,
    SUBCAT_AUDIO_AFILTER = 203,
    SUBCAT_AUDIO_VISUAL = 204,
    SUBCAT_AUDIO_RESAMPLER = 206,

    SUBCAT_VIDEO_GENERAL = 301,
    SUBCAT_VIDEO_VOUT = 302,
    SUBCAT_VIDEO_VFILTER = 303,
    SUBCAT_VIDEO_SUBPIC = 305,
    SUBCAT_VIDEO_SPLITTER = 306,

    SUBCAT_INPUT_GENERAL = 401,
    SUBCAT_INPUT_ACCESS = 402,
    SUBCAT_INPUT_DEMUX = 403,
    SUBCAT_INPUT_VCODEC = 404,
    SUBCAT_INPUT_ACODEC = 405,
    SUBCAT_INPUT_SCODEC = 406,
    SUBCAT_INPUT_STREAM_FILTER = 407,

    SUBCAT_SOUT_GENERAL = 501,
    SUBCAT_SOUT_STREAM = 502,
    SUBCAT_SOUT_MUX = 503,
    SUBCAT_SOUT_ACO = 504,
    SUBCAT_SOUT_PACKETIZER = 505,
    SUBCAT_SOUT_VOD = 507,
    SUBCAT_SOUT_RENDERER = 508,

    SUBCAT_ADVANCED_MISC = 602,
    SUBCAT_ADVANCED_NETWORK = 603,

    SUBCAT_PLAYLIST_GENERAL = 701,
    SUBCAT_PLAYLIST_SD = 702,
    SUBCAT_PLAYLIST_EXPORT = 703,
}

pub type VlcConfigSubcat = vlc_config_subcat;

impl vlc_config_subcat {
    /// Converts a raw `i32` discriminant to `vlc_config_subcat`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::SUBCAT_HIDDEN),
            0 => Some(Self::SUBCAT_UNKNOWN),
            101 => Some(Self::SUBCAT_INTERFACE_GENERAL),
            102 => Some(Self::SUBCAT_INTERFACE_MAIN),
            103 => Some(Self::SUBCAT_INTERFACE_CONTROL),
            104 => Some(Self::SUBCAT_INTERFACE_HOTKEYS),
            201 => Some(Self::SUBCAT_AUDIO_GENERAL),
            202 => Some(Self::SUBCAT_AUDIO_AOUT),
            203 => Some(Self::SUBCAT_AUDIO_AFILTER),
            204 => Some(Self::SUBCAT_AUDIO_VISUAL),
            206 => Some(Self::SUBCAT_AUDIO_RESAMPLER),
            301 => Some(Self::SUBCAT_VIDEO_GENERAL),
            302 => Some(Self::SUBCAT_VIDEO_VOUT),
            303 => Some(Self::SUBCAT_VIDEO_VFILTER),
            305 => Some(Self::SUBCAT_VIDEO_SUBPIC),
            306 => Some(Self::SUBCAT_VIDEO_SPLITTER),
            401 => Some(Self::SUBCAT_INPUT_GENERAL),
            402 => Some(Self::SUBCAT_INPUT_ACCESS),
            403 => Some(Self::SUBCAT_INPUT_DEMUX),
            404 => Some(Self::SUBCAT_INPUT_VCODEC),
            405 => Some(Self::SUBCAT_INPUT_ACODEC),
            406 => Some(Self::SUBCAT_INPUT_SCODEC),
            407 => Some(Self::SUBCAT_INPUT_STREAM_FILTER),
            501 => Some(Self::SUBCAT_SOUT_GENERAL),
            502 => Some(Self::SUBCAT_SOUT_STREAM),
            503 => Some(Self::SUBCAT_SOUT_MUX),
            504 => Some(Self::SUBCAT_SOUT_ACO),
            505 => Some(Self::SUBCAT_SOUT_PACKETIZER),
            507 => Some(Self::SUBCAT_SOUT_VOD),
            508 => Some(Self::SUBCAT_SOUT_RENDERER),
            602 => Some(Self::SUBCAT_ADVANCED_MISC),
            603 => Some(Self::SUBCAT_ADVANCED_NETWORK),
            701 => Some(Self::SUBCAT_PLAYLIST_GENERAL),
            702 => Some(Self::SUBCAT_PLAYLIST_SD),
            703 => Some(Self::SUBCAT_PLAYLIST_EXPORT),
            _ => None,
        }
    }
}

/// Configuration category descriptor (`struct config_category_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct config_category_t {
    pub id: vlc_config_cat,
    pub general_subcat: vlc_config_subcat,
    pub help: Option<&'static str>,
}

pub type ConfigCategory = config_category_t;

/// Configuration subcategory descriptor (`struct config_subcategory_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct config_subcategory_t {
    pub id: vlc_config_subcat,
    pub cat: vlc_config_cat,
    pub name: Option<&'static str>,
    pub help: Option<&'static str>,
}

pub type ConfigSubcategory = config_subcategory_t;

/// Built-in VLC configuration category table (`categories_array`).
pub const CATEGORIES: [config_category_t; 7] = [
    config_category_t {
        id: vlc_config_cat::CAT_PLAYLIST,
        general_subcat: vlc_config_subcat::SUBCAT_PLAYLIST_GENERAL,
        help: Some(PLAYLIST_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_INTERFACE,
        general_subcat: vlc_config_subcat::SUBCAT_INTERFACE_GENERAL,
        help: Some(INTF_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_AUDIO,
        general_subcat: vlc_config_subcat::SUBCAT_AUDIO_GENERAL,
        help: Some(AUDIO_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_VIDEO,
        general_subcat: vlc_config_subcat::SUBCAT_VIDEO_GENERAL,
        help: Some(VIDEO_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_INPUT,
        general_subcat: vlc_config_subcat::SUBCAT_INPUT_GENERAL,
        help: Some(INPUT_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_SOUT,
        general_subcat: vlc_config_subcat::SUBCAT_SOUT_GENERAL,
        help: Some(SOUT_HELP),
    },
    config_category_t {
        id: vlc_config_cat::CAT_ADVANCED,
        general_subcat: vlc_config_subcat::SUBCAT_ADVANCED_MISC,
        help: Some(AADVANCED_HELP),
    },
];

/// Built-in VLC configuration subcategory table (`subcategories_array`).
pub const SUBCATEGORIES: [config_subcategory_t; 34] = [
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_PLAYLIST_GENERAL,
        cat: vlc_config_cat::CAT_PLAYLIST,
        name: Some(PLAYLIST_TITLE),
        help: Some(PGENERAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_PLAYLIST_EXPORT,
        cat: vlc_config_cat::CAT_PLAYLIST,
        name: Some("Export"),
        help: Some(PEXPORT_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_PLAYLIST_SD,
        cat: vlc_config_cat::CAT_PLAYLIST,
        name: Some("Services discovery"),
        help: Some(SD_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INTERFACE_GENERAL,
        cat: vlc_config_cat::CAT_INTERFACE,
        name: Some(INTF_TITLE),
        help: Some(INTF_GENERAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INTERFACE_CONTROL,
        cat: vlc_config_cat::CAT_INTERFACE,
        name: Some("Control interfaces"),
        help: Some(INTF_CONTROL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INTERFACE_HOTKEYS,
        cat: vlc_config_cat::CAT_INTERFACE,
        name: Some("Hotkeys settings"),
        help: Some(INTF_HOTKEYS_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INTERFACE_MAIN,
        cat: vlc_config_cat::CAT_INTERFACE,
        name: Some("Main interfaces"),
        help: Some(INTF_MAIN_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_AUDIO_GENERAL,
        cat: vlc_config_cat::CAT_AUDIO,
        name: Some(AUDIO_TITLE),
        help: Some(AUDIO_GENERAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_AUDIO_RESAMPLER,
        cat: vlc_config_cat::CAT_AUDIO,
        name: Some("Audio resampler"),
        help: Some(AFILTER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_AUDIO_AFILTER,
        cat: vlc_config_cat::CAT_AUDIO,
        name: Some("Filters"),
        help: Some(AFILTER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_AUDIO_AOUT,
        cat: vlc_config_cat::CAT_AUDIO,
        name: Some("Output modules"),
        help: Some(AOUT_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_AUDIO_VISUAL,
        cat: vlc_config_cat::CAT_AUDIO,
        name: Some("Visualizations"),
        help: Some(AVISUAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_VIDEO_GENERAL,
        cat: vlc_config_cat::CAT_VIDEO,
        name: Some(VIDEO_TITLE),
        help: Some(VIDEO_GENERAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_VIDEO_VFILTER,
        cat: vlc_config_cat::CAT_VIDEO,
        name: Some("Filters"),
        help: Some(VFILTER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_VIDEO_VOUT,
        cat: vlc_config_cat::CAT_VIDEO,
        name: Some("Output modules"),
        help: Some(VOUT_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_VIDEO_SPLITTER,
        cat: vlc_config_cat::CAT_VIDEO,
        name: Some("Splitters"),
        help: Some(SPLITTER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_VIDEO_SUBPIC,
        cat: vlc_config_cat::CAT_VIDEO,
        name: Some("Subtitles / OSD"),
        help: Some(SUBPIC_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_GENERAL,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some(INPUT_TITLE),
        help: Some(INPUT_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_ACCESS,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Access modules"),
        help: Some(ACCESS_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_ACODEC,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Audio codecs"),
        help: Some(ADEC_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_DEMUX,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Demuxers"),
        help: Some(DEMUX_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_STREAM_FILTER,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Stream filters"),
        help: Some(STREAM_FILTER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_SCODEC,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Subtitle codecs"),
        help: Some(SDEC_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_INPUT_VCODEC,
        cat: vlc_config_cat::CAT_INPUT,
        name: Some("Video codecs"),
        help: Some(VDEC_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_GENERAL,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some(SOUT_TITLE),
        help: Some(SOUT_GENERAL_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_ACO,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("Access output"),
        help: Some(SOUT_ACO_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_MUX,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("Muxers"),
        help: Some(SOUT_MUX_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_PACKETIZER,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("Packetizers"),
        help: Some(SOUT_PACKET_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_RENDERER,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("Renderers"),
        help: Some(SOUT_RENDER_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_STREAM,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("Sout stream"),
        help: Some(SOUT_STREAM_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_SOUT_VOD,
        cat: vlc_config_cat::CAT_SOUT,
        name: Some("VOD"),
        help: Some(SOUT_VOD_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_ADVANCED_MISC,
        cat: vlc_config_cat::CAT_ADVANCED,
        name: Some(AADVANCED_TITLE),
        help: Some(AADVANCED_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_ADVANCED_NETWORK,
        cat: vlc_config_cat::CAT_ADVANCED,
        name: Some("Network"),
        help: Some(ANETWORK_HELP),
    },
    config_subcategory_t {
        id: vlc_config_subcat::SUBCAT_HIDDEN,
        cat: vlc_config_cat::CAT_HIDDEN,
        name: None,
        help: None,
    },
];

/// Identity localization passthrough (`vlc_gettext` fallback).
#[inline]
pub const fn vlc_gettext(msgid: Option<&'static str>) -> Option<&'static str> {
    msgid
}

/// Fetch category information from VLC (`vlc_config_cat_Find`).
#[inline]
pub const fn vlc_config_cat_Find(cat: vlc_config_cat) -> Option<&'static config_category_t> {
    let mut i = 0;
    while i < CATEGORIES.len() {
        if CATEGORIES[i].id as i32 == cat as i32 {
            return Some(&CATEGORIES[i]);
        }
        i += 1;
    }
    None
}

/// Fetch category descriptor by table index (`vlc_config_cat_GetAt`).
#[inline]
pub const fn vlc_config_cat_GetAt(index: usize) -> Option<&'static config_category_t> {
    if index < CATEGORIES.len() {
        Some(&CATEGORIES[index])
    } else {
        None
    }
}

/// Fetch subcategory information from VLC (`vlc_config_subcat_Find`).
#[inline]
pub const fn vlc_config_subcat_Find(
    subcat: vlc_config_subcat,
) -> Option<&'static config_subcategory_t> {
    let mut i = 0;
    while i < SUBCATEGORIES.len() {
        if SUBCATEGORIES[i].id as i32 == subcat as i32 {
            return Some(&SUBCATEGORIES[i]);
        }
        i += 1;
    }
    None
}

/// Fetch subcategory descriptor by table index (`vlc_config_subcat_GetAt`).
#[inline]
pub const fn vlc_config_subcat_GetAt(index: usize) -> Option<&'static config_subcategory_t> {
    if index < SUBCATEGORIES.len() {
        Some(&SUBCATEGORIES[index])
    } else {
        None
    }
}

/// Return the number of registered categories (`vlc_config_cat_Count`).
#[inline]
pub const fn vlc_config_cat_Count() -> usize {
    CATEGORIES.len()
}

/// Return the number of registered subcategories (`vlc_config_subcat_Count`).
#[inline]
pub const fn vlc_config_subcat_Count() -> usize {
    SUBCATEGORIES.len()
}

/// Get the "general" subcategory for a given category (`vlc_config_cat_GetGeneralSubcat`).
///
/// In a cat/subcat preference tree, subcategories typically appear as child
/// nodes under their respective parent category node. Core config items, which
/// are always associated with a particular subcategory, are shown when that
/// subcategory node is selected. Each category however has a "general"
/// subcategory which is not shown as a child node; instead the options for
/// this are shown when the category node itself is selected in the tree.
#[inline]
pub const fn vlc_config_cat_GetGeneralSubcat(cat: vlc_config_cat) -> vlc_config_subcat {
    match vlc_config_cat_Find(cat) {
        Some(c) => c.general_subcat,
        None => vlc_config_subcat::SUBCAT_UNKNOWN,
    }
}

/// Get the name for a subcategory (`vlc_config_subcat_GetName`).
#[inline]
pub const fn vlc_config_subcat_GetName(subcat: vlc_config_subcat) -> Option<&'static str> {
    match vlc_config_subcat_Find(subcat) {
        Some(s) => vlc_gettext(s.name),
        None => None,
    }
}

/// Get the help text for a subcategory (`vlc_config_subcat_GetHelp`).
#[inline]
pub const fn vlc_config_subcat_GetHelp(subcat: vlc_config_subcat) -> Option<&'static str> {
    match vlc_config_subcat_Find(subcat) {
        Some(s) => vlc_gettext(s.help),
        None => None,
    }
}

/// Get the name for a category (`vlc_config_cat_GetName`).
#[inline]
pub const fn vlc_config_cat_GetName(cat: vlc_config_cat) -> Option<&'static str> {
    let subcat = vlc_config_cat_GetGeneralSubcat(cat);
    vlc_config_subcat_GetName(subcat)
}

/// Get the help text for a category (`vlc_config_cat_GetHelp`).
#[inline]
pub const fn vlc_config_cat_GetHelp(cat: vlc_config_cat) -> Option<&'static str> {
    match vlc_config_cat_Find(cat) {
        Some(c) => vlc_gettext(c.help),
        None => None,
    }
}

/// Get the parent category for the given subcategory (`vlc_config_cat_FromSubcat`).
#[inline]
pub const fn vlc_config_cat_FromSubcat(subcat: vlc_config_subcat) -> vlc_config_cat {
    match vlc_config_subcat_Find(subcat) {
        Some(s) => s.cat,
        None => vlc_config_cat::CAT_UNKNOWN,
    }
}

/// Check if the given subcategory is a "general" one (`vlc_config_subcat_IsGeneral`).
#[inline]
pub const fn vlc_config_subcat_IsGeneral(subcat: vlc_config_subcat) -> bool {
    if subcat as i32 == vlc_config_subcat::SUBCAT_UNKNOWN as i32 {
        return false;
    }
    let cat = vlc_config_cat_FromSubcat(subcat);
    subcat as i32 == vlc_config_cat_GetGeneralSubcat(cat) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_indexed_access() {
        assert_eq!(vlc_config_cat_Count(), 7);
        assert_eq!(vlc_config_subcat_Count(), 34);

        for i in 0..vlc_config_cat_Count() {
            let cat = vlc_config_cat_GetAt(i).expect("valid category index");
            assert_eq!(vlc_config_cat_Find(cat.id), Some(cat));
        }
        assert_eq!(vlc_config_cat_GetAt(vlc_config_cat_Count()), None);

        for i in 0..vlc_config_subcat_Count() {
            let subcat = vlc_config_subcat_GetAt(i).expect("valid subcategory index");
            assert_eq!(vlc_config_subcat_Find(subcat.id), Some(subcat));
        }
        assert_eq!(vlc_config_subcat_GetAt(vlc_config_subcat_Count()), None);
    }

    #[test]
    fn category_names_help_and_general_subcats() {
        assert_eq!(vlc_config_cat_GetName(vlc_config_cat::CAT_AUDIO), Some(AUDIO_TITLE));
        assert_eq!(vlc_config_cat_GetHelp(vlc_config_cat::CAT_AUDIO), Some(AUDIO_HELP));
        assert_eq!(
            vlc_config_cat_GetGeneralSubcat(vlc_config_cat::CAT_ADVANCED),
            vlc_config_subcat::SUBCAT_ADVANCED_MISC
        );
        assert_eq!(
            vlc_config_cat_GetName(vlc_config_cat::CAT_ADVANCED),
            Some(AADVANCED_TITLE)
        );

        assert_eq!(vlc_config_cat_GetName(vlc_config_cat::CAT_UNKNOWN), None);
        assert_eq!(vlc_config_cat_GetHelp(vlc_config_cat::CAT_HIDDEN), None);
        assert_eq!(
            vlc_config_cat_GetGeneralSubcat(vlc_config_cat::CAT_HIDDEN),
            vlc_config_subcat::SUBCAT_UNKNOWN
        );
    }

    #[test]
    fn subcategory_parent_lookup_and_is_general() {
        assert_eq!(
            vlc_config_cat_FromSubcat(vlc_config_subcat::SUBCAT_INPUT_VCODEC),
            vlc_config_cat::CAT_INPUT
        );
        assert_eq!(
            vlc_config_subcat_GetName(vlc_config_subcat::SUBCAT_INPUT_VCODEC),
            Some("Video codecs")
        );
        assert_eq!(
            vlc_config_subcat_GetHelp(vlc_config_subcat::SUBCAT_INPUT_VCODEC),
            Some(VDEC_HELP)
        );

        assert!(vlc_config_subcat_IsGeneral(vlc_config_subcat::SUBCAT_VIDEO_GENERAL));
        assert!(vlc_config_subcat_IsGeneral(vlc_config_subcat::SUBCAT_ADVANCED_MISC));
        assert!(!vlc_config_subcat_IsGeneral(vlc_config_subcat::SUBCAT_VIDEO_VOUT));
        assert!(!vlc_config_subcat_IsGeneral(vlc_config_subcat::SUBCAT_UNKNOWN));
        assert!(!vlc_config_subcat_IsGeneral(vlc_config_subcat::SUBCAT_HIDDEN));

        assert_eq!(
            vlc_config_cat_FromSubcat(vlc_config_subcat::SUBCAT_HIDDEN),
            vlc_config_cat::CAT_HIDDEN
        );
        assert_eq!(vlc_config_subcat_GetName(vlc_config_subcat::SUBCAT_HIDDEN), None);
        assert_eq!(vlc_config_subcat_GetHelp(vlc_config_subcat::SUBCAT_HIDDEN), None);
    }

    #[test]
    fn raw_discriminant_conversions() {
        assert_eq!(vlc_config_cat::from_i32(-1), Some(vlc_config_cat::CAT_HIDDEN));
        assert_eq!(vlc_config_cat::from_i32(7), Some(vlc_config_cat::CAT_PLAYLIST));
        assert_eq!(vlc_config_cat::from_i32(99), None);

        assert_eq!(
            vlc_config_subcat::from_i32(407),
            Some(vlc_config_subcat::SUBCAT_INPUT_STREAM_FILTER)
        );
        assert_eq!(vlc_config_subcat::from_i32(999), None);
    }
}
