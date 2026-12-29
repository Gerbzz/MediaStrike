//! Pure-Rust port of `videolan/vlc` `src/config/cat.c` (and companion
//! definitions from `include/vlc_config_cat.h` and `include/vlc_plugin.h`).
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `src/config/cat.c`
//! - Copyright (C) 2003 VLC authors and VideoLAN
//! - Copyright (C) 2023 Videolabs
//! - Authors: Clément Stenac, Anil Daoud, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

#[allow(unused_imports)]
use crate::prelude::*;

pub const MAIN_TITLE: &str = "VLC preferences";

// Titles used for simple preferences tabs, category/subcategory tree nodes,
// and general subcategory panel headers.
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

// Tooltip text for simple preferences tabs.
pub const INTF_TOOLTIP: &str = "Interface Settings";
pub const AUDIO_TOOLTIP: &str = "Audio Settings";
pub const VIDEO_TOOLTIP: &str = "Video Settings";
pub const SUBPIC_TOOLTIP: &str = "Subtitle & On Screen Display Settings";
pub const INPUT_TOOLTIP: &str = "Input & Codec Settings";
pub const HOTKEYS_TOOLTIP: &str = "Hotkeys Settings";
pub const ML_TOOLTIP: &str = "Media Library Settings";

// Interface help strings.
pub const INTF_HELP: &str = "Settings for VLC's interfaces";
pub const INTF_GENERAL_HELP: &str = "Main interfaces settings";
pub const INTF_MAIN_HELP: &str = "Settings for the main interface";
pub const INTF_CONTROL_HELP: &str = "Settings for VLC's control interfaces";
pub const INTF_HOTKEYS_HELP: &str = "Hotkeys settings";

// Audio help strings.
pub const AUDIO_HELP: &str = "Audio settings";
pub const AUDIO_GENERAL_HELP: &str = "General audio settings";
pub const AFILTER_HELP: &str = "Audio filters are used to process the audio stream.";
pub const AVISUAL_HELP: &str = "Audio visualizations";
pub const AOUT_HELP: &str = "General settings for audio output modules.";

// Video help strings.
pub const VIDEO_HELP: &str = "Video settings";
pub const VIDEO_GENERAL_HELP: &str = "General video settings";
pub const VOUT_HELP: &str = "General settings for video output modules.";
pub const VFILTER_HELP: &str = "Video filters are used to process the video stream.";
pub const SUBPIC_HELP: &str =
    "Settings related to On-Screen-Display, subtitles and \"overlay subpictures\"";
pub const SPLITTER_HELP: &str = "Video splitters separate the stream into multiple videos.";

// Input help strings.
pub const INPUT_HELP: &str = "Settings for input, demultiplexing, decoding and encoding";
pub const ACCESS_HELP: &str = "Settings related to the various access methods. Common settings you may want to alter are HTTP proxy or caching settings.";
pub const STREAM_FILTER_HELP: &str = "Stream filters are special modules that allow advanced operations on the input side of VLC. Use with care...";
pub const DEMUX_HELP: &str = "Demuxers are used to separate audio and video streams.";
pub const VDEC_HELP: &str = "Settings for the video, images or video+audio decoders and encoders.";
pub const ADEC_HELP: &str = "Settings for the audio-only decoders and encoders.";
pub const SDEC_HELP: &str = "Settings for subtitle, teletext and CC decoders and encoders.";

// Stream output help strings.
pub const SOUT_HELP: &str = "Stream output settings are used when acting as a streaming server or when saving incoming streams.\nStreams are first muxed and then sent through an \"access output\" module that can either save the stream to a file, or stream it (UDP, HTTP, RTP/RTSP).\nSout streams modules allow advanced stream processing (transcoding, duplicating...).";
pub const SOUT_GENERAL_HELP: &str = "General stream output settings";
pub const SOUT_MUX_HELP: &str = "Muxers create the encapsulation formats that are used to put all the elementary streams (video, audio, ...) together. This setting allows you to always force a specific muxer. You should probably not do that.\nYou can also set default parameters for each muxer.";
pub const SOUT_ACO_HELP: &str = "Access output modules control the ways the muxed streams are sent. This setting allows you to always force a specific access output method. You should probably not do that.\nYou can also set default parameters for each access output.";
pub const SOUT_PACKET_HELP: &str = "Packetizers are used to \"preprocess\" the elementary streams before muxing. This setting allows you to always force a packetizer. You should probably not do that.\nYou can also set default parameters for each packetizer.";
pub const SOUT_RENDER_HELP: &str = "External renderer discovery related settings.";
pub const SOUT_STREAM_HELP: &str = "Sout stream modules allow to build a sout processing chain. Please refer to the Streaming 'how-to' for more information. You can configure default options for each sout stream module here.";
pub const SOUT_VOD_HELP: &str = "VLC's implementation of Video On Demand";

// Play Queue help strings.
pub const PLAYLIST_HELP: &str = "Settings related to play queue behaviour (e.g. playback mode) and to modules that automatically add items to the play queue (\"service discovery\" modules).";
pub const PGENERAL_HELP: &str = "General play queue behaviour";
pub const SD_HELP: &str =
    "Services discovery modules are facilities that automatically add items to play queue.";
pub const PEXPORT_HELP: &str = "Settings relating to exporting playlists.";

// Advanced help strings.
pub const AADVANCED_HELP: &str = "Advanced settings. Use with care...";
pub const ANETWORK_HELP: &str = "Advanced network settings.";

/// Configuration category (`enum vlc_config_cat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum VlcConfigCat {
    Hidden = -1,
    #[default]
    Unknown = 0,
    Interface = 1,
    Audio = 2,
    Video = 3,
    Input = 4,
    Sout = 5,
    Advanced = 6,
    Playlist = 7,
}

impl TryFrom<i32> for VlcConfigCat {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::Hidden),
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Interface),
            2 => Ok(Self::Audio),
            3 => Ok(Self::Video),
            4 => Ok(Self::Input),
            5 => Ok(Self::Sout),
            6 => Ok(Self::Advanced),
            7 => Ok(Self::Playlist),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlc_config_cat id: {other}"
            ))),
        }
    }
}

/// Configuration subcategory (`enum vlc_config_subcat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum VlcConfigSubcat {
    Hidden = -1,
    #[default]
    Unknown = 0,

    InterfaceGeneral = 101,
    InterfaceMain = 102,
    InterfaceControl = 103,
    InterfaceHotkeys = 104,

    AudioGeneral = 201,
    AudioAout = 202,
    AudioAfilter = 203,
    AudioVisual = 204,
    AudioResampler = 206,

    VideoGeneral = 301,
    VideoVout = 302,
    VideoVfilter = 303,
    VideoSubpic = 305,
    VideoSplitter = 306,

    InputGeneral = 401,
    InputAccess = 402,
    InputDemux = 403,
    InputVcodec = 404,
    InputAcodec = 405,
    InputScodec = 406,
    InputStreamFilter = 407,

    SoutGeneral = 501,
    SoutStream = 502,
    SoutMux = 503,
    SoutAco = 504,
    SoutPacketizer = 505,
    SoutVod = 507,
    SoutRenderer = 508,

    AdvancedMisc = 602,
    AdvancedNetwork = 603,

    PlaylistGeneral = 701,
    PlaylistSd = 702,
    PlaylistExport = 703,
}

impl TryFrom<i32> for VlcConfigSubcat {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::Hidden),
            0 => Ok(Self::Unknown),

            101 => Ok(Self::InterfaceGeneral),
            102 => Ok(Self::InterfaceMain),
            103 => Ok(Self::InterfaceControl),
            104 => Ok(Self::InterfaceHotkeys),

            201 => Ok(Self::AudioGeneral),
            202 => Ok(Self::AudioAout),
            203 => Ok(Self::AudioAfilter),
            204 => Ok(Self::AudioVisual),
            206 => Ok(Self::AudioResampler),

            301 => Ok(Self::VideoGeneral),
            302 => Ok(Self::VideoVout),
            303 => Ok(Self::VideoVfilter),
            305 => Ok(Self::VideoSubpic),
            306 => Ok(Self::VideoSplitter),

            401 => Ok(Self::InputGeneral),
            402 => Ok(Self::InputAccess),
            403 => Ok(Self::InputDemux),
            404 => Ok(Self::InputVcodec),
            405 => Ok(Self::InputAcodec),
            406 => Ok(Self::InputScodec),
            407 => Ok(Self::InputStreamFilter),

            501 => Ok(Self::SoutGeneral),
            502 => Ok(Self::SoutStream),
            503 => Ok(Self::SoutMux),
            504 => Ok(Self::SoutAco),
            505 => Ok(Self::SoutPacketizer),
            507 => Ok(Self::SoutVod),
            508 => Ok(Self::SoutRenderer),

            602 => Ok(Self::AdvancedMisc),
            603 => Ok(Self::AdvancedNetwork),

            701 => Ok(Self::PlaylistGeneral),
            702 => Ok(Self::PlaylistSd),
            703 => Ok(Self::PlaylistExport),

            other => Err(VlcError::InvalidArg(format!(
                "unknown vlc_config_subcat id: {other}"
            ))),
        }
    }
}

/// Top-level configuration category descriptor (`struct config_category_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ConfigCategory {
    pub id: VlcConfigCat,
    pub general_subcat: VlcConfigSubcat,
    pub help: &'static str,
}

/// Configuration subcategory descriptor (`struct config_subcategory_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ConfigSubcategory {
    pub id: VlcConfigSubcat,
    pub cat: VlcConfigCat,
    pub name: Option<&'static str>,
    pub help: Option<&'static str>,
}

const CATEGORIES_ARRAY: [ConfigCategory; 7] = [
    ConfigCategory {
        id: VlcConfigCat::Playlist,
        general_subcat: VlcConfigSubcat::PlaylistGeneral,
        help: PLAYLIST_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Interface,
        general_subcat: VlcConfigSubcat::InterfaceGeneral,
        help: INTF_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Audio,
        general_subcat: VlcConfigSubcat::AudioGeneral,
        help: AUDIO_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Video,
        general_subcat: VlcConfigSubcat::VideoGeneral,
        help: VIDEO_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Input,
        general_subcat: VlcConfigSubcat::InputGeneral,
        help: INPUT_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Sout,
        general_subcat: VlcConfigSubcat::SoutGeneral,
        help: SOUT_HELP,
    },
    ConfigCategory {
        id: VlcConfigCat::Advanced,
        general_subcat: VlcConfigSubcat::AdvancedMisc,
        help: AADVANCED_HELP,
    },
];

const SUBCATEGORIES_ARRAY: [ConfigSubcategory; 34] = [
    ConfigSubcategory {
        id: VlcConfigSubcat::PlaylistGeneral,
        cat: VlcConfigCat::Playlist,
        name: Some(PLAYLIST_TITLE),
        help: Some(PGENERAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::PlaylistExport,
        cat: VlcConfigCat::Playlist,
        name: Some("Export"),
        help: Some(PEXPORT_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::PlaylistSd,
        cat: VlcConfigCat::Playlist,
        name: Some("Services discovery"),
        help: Some(SD_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InterfaceGeneral,
        cat: VlcConfigCat::Interface,
        name: Some(INTF_TITLE),
        help: Some(INTF_GENERAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InterfaceControl,
        cat: VlcConfigCat::Interface,
        name: Some("Control interfaces"),
        help: Some(INTF_CONTROL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InterfaceHotkeys,
        cat: VlcConfigCat::Interface,
        name: Some("Hotkeys settings"),
        help: Some(INTF_HOTKEYS_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InterfaceMain,
        cat: VlcConfigCat::Interface,
        name: Some("Main interfaces"),
        help: Some(INTF_MAIN_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AudioGeneral,
        cat: VlcConfigCat::Audio,
        name: Some(AUDIO_TITLE),
        help: Some(AUDIO_GENERAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AudioResampler,
        cat: VlcConfigCat::Audio,
        name: Some("Audio resampler"),
        help: Some(AFILTER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AudioAfilter,
        cat: VlcConfigCat::Audio,
        name: Some("Filters"),
        help: Some(AFILTER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AudioAout,
        cat: VlcConfigCat::Audio,
        name: Some("Output modules"),
        help: Some(AOUT_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AudioVisual,
        cat: VlcConfigCat::Audio,
        name: Some("Visualizations"),
        help: Some(AVISUAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::VideoGeneral,
        cat: VlcConfigCat::Video,
        name: Some(VIDEO_TITLE),
        help: Some(VIDEO_GENERAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::VideoVfilter,
        cat: VlcConfigCat::Video,
        name: Some("Filters"),
        help: Some(VFILTER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::VideoVout,
        cat: VlcConfigCat::Video,
        name: Some("Output modules"),
        help: Some(VOUT_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::VideoSplitter,
        cat: VlcConfigCat::Video,
        name: Some("Splitters"),
        help: Some(SPLITTER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::VideoSubpic,
        cat: VlcConfigCat::Video,
        name: Some("Subtitles / OSD"),
        help: Some(SUBPIC_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputGeneral,
        cat: VlcConfigCat::Input,
        name: Some(INPUT_TITLE),
        help: Some(INPUT_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputAccess,
        cat: VlcConfigCat::Input,
        name: Some("Access modules"),
        help: Some(ACCESS_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputAcodec,
        cat: VlcConfigCat::Input,
        name: Some("Audio codecs"),
        help: Some(ADEC_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputDemux,
        cat: VlcConfigCat::Input,
        name: Some("Demuxers"),
        help: Some(DEMUX_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputStreamFilter,
        cat: VlcConfigCat::Input,
        name: Some("Stream filters"),
        help: Some(STREAM_FILTER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputScodec,
        cat: VlcConfigCat::Input,
        name: Some("Subtitle codecs"),
        help: Some(SDEC_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::InputVcodec,
        cat: VlcConfigCat::Input,
        name: Some("Video codecs"),
        help: Some(VDEC_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutGeneral,
        cat: VlcConfigCat::Sout,
        name: Some(SOUT_TITLE),
        help: Some(SOUT_GENERAL_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutAco,
        cat: VlcConfigCat::Sout,
        name: Some("Access output"),
        help: Some(SOUT_ACO_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutMux,
        cat: VlcConfigCat::Sout,
        name: Some("Muxers"),
        help: Some(SOUT_MUX_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutPacketizer,
        cat: VlcConfigCat::Sout,
        name: Some("Packetizers"),
        help: Some(SOUT_PACKET_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutRenderer,
        cat: VlcConfigCat::Sout,
        name: Some("Renderers"),
        help: Some(SOUT_RENDER_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutStream,
        cat: VlcConfigCat::Sout,
        name: Some("Sout stream"),
        help: Some(SOUT_STREAM_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::SoutVod,
        cat: VlcConfigCat::Sout,
        name: Some("VOD"),
        help: Some(SOUT_VOD_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AdvancedMisc,
        cat: VlcConfigCat::Advanced,
        name: Some(AADVANCED_TITLE),
        help: Some(AADVANCED_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::AdvancedNetwork,
        cat: VlcConfigCat::Advanced,
        name: Some("Network"),
        help: Some(ANETWORK_HELP),
    },
    ConfigSubcategory {
        id: VlcConfigSubcat::Hidden,
        cat: VlcConfigCat::Hidden,
        name: None,
        help: None,
    },
];

/// Look up a configuration category by its `VlcConfigCat` identifier.
#[allow(non_snake_case)]
pub fn vlc_config_cat_Find(cat: VlcConfigCat) -> Option<&'static ConfigCategory> {
    CATEGORIES_ARRAY.iter().find(|entry| entry.id == cat)
}

/// Return the configuration category at `index`, or `None` if out of bounds.
#[allow(non_snake_case)]
pub fn vlc_config_cat_GetAt(index: usize) -> Option<&'static ConfigCategory> {
    CATEGORIES_ARRAY.get(index)
}

/// Look up a configuration subcategory by its `VlcConfigSubcat` identifier.
#[allow(non_snake_case)]
pub fn vlc_config_subcat_Find(subcat: VlcConfigSubcat) -> Option<&'static ConfigSubcategory> {
    SUBCATEGORIES_ARRAY.iter().find(|entry| entry.id == subcat)
}

/// Return the configuration subcategory at `index`, or `None` if out of bounds.
#[allow(non_snake_case)]
pub fn vlc_config_subcat_GetAt(index: usize) -> Option<&'static ConfigSubcategory> {
    SUBCATEGORIES_ARRAY.get(index)
}

/// Return the total number of top-level configuration categories.
#[allow(non_snake_case)]
pub const fn vlc_config_cat_Count() -> usize {
    CATEGORIES_ARRAY.len()
}

/// Return the total number of configuration subcategories.
#[allow(non_snake_case)]
pub const fn vlc_config_subcat_Count() -> usize {
    SUBCATEGORIES_ARRAY.len()
}

/// Return the "general" subcategory for a given category (`SUBCAT_UNKNOWN` if missing).
#[allow(non_snake_case)]
pub fn vlc_config_cat_GetGeneralSubcat(cat: VlcConfigCat) -> VlcConfigSubcat {
    match vlc_config_cat_Find(cat) {
        Some(c) => c.general_subcat,
        None => VlcConfigSubcat::Unknown,
    }
}

/// Return the display name for a subcategory.
#[allow(non_snake_case)]
pub fn vlc_config_subcat_GetName(subcat: VlcConfigSubcat) -> Option<&'static str> {
    vlc_config_subcat_Find(subcat).and_then(|s| s.name)
}

/// Return the help text for a subcategory.
#[allow(non_snake_case)]
pub fn vlc_config_subcat_GetHelp(subcat: VlcConfigSubcat) -> Option<&'static str> {
    vlc_config_subcat_Find(subcat).and_then(|s| s.help)
}

/// Return the display name for a category (derived from its general subcategory).
#[allow(non_snake_case)]
pub fn vlc_config_cat_GetName(cat: VlcConfigCat) -> Option<&'static str> {
    let subcat = vlc_config_cat_GetGeneralSubcat(cat);
    vlc_config_subcat_GetName(subcat)
}

/// Return the help text for a category.
#[allow(non_snake_case)]
pub fn vlc_config_cat_GetHelp(cat: VlcConfigCat) -> Option<&'static str> {
    vlc_config_cat_Find(cat).map(|c| c.help)
}

/// Return the parent category for the given subcategory (`CAT_UNKNOWN` if missing).
#[allow(non_snake_case)]
pub fn vlc_config_cat_FromSubcat(subcat: VlcConfigSubcat) -> VlcConfigCat {
    match vlc_config_subcat_Find(subcat) {
        Some(s) => s.cat,
        None => VlcConfigCat::Unknown,
    }
}

/// Check whether the given subcategory is the "general" subcategory of its parent category.
#[allow(non_snake_case)]
pub fn vlc_config_subcat_IsGeneral(subcat: VlcConfigSubcat) -> bool {
    if subcat == VlcConfigSubcat::Unknown {
        return false;
    }
    let cat = vlc_config_cat_FromSubcat(subcat);
    subcat == vlc_config_cat_GetGeneralSubcat(cat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_counts_and_indexed_access() {
        assert_eq!(vlc_config_cat_Count(), 7);
        assert_eq!(vlc_config_subcat_Count(), 34);

        for i in 0..vlc_config_cat_Count() {
            assert!(vlc_config_cat_GetAt(i).is_some());
        }
        assert!(vlc_config_cat_GetAt(vlc_config_cat_Count()).is_none());

        for i in 0..vlc_config_subcat_Count() {
            assert!(vlc_config_subcat_GetAt(i).is_some());
        }
        assert!(vlc_config_subcat_GetAt(vlc_config_subcat_Count()).is_none());

        assert_eq!(
            vlc_config_cat_GetAt(0).map(|c| c.id),
            Some(VlcConfigCat::Playlist)
        );
        assert_eq!(
            vlc_config_subcat_GetAt(33).map(|s| s.id),
            Some(VlcConfigSubcat::Hidden)
        );
    }

    #[test]
    fn test_find_categories_and_subcategories() {
        let video = vlc_config_cat_Find(VlcConfigCat::Video).expect("video category");
        assert_eq!(video.general_subcat, VlcConfigSubcat::VideoGeneral);
        assert_eq!(video.help, VIDEO_HELP);

        assert!(vlc_config_cat_Find(VlcConfigCat::Unknown).is_none());
        assert!(vlc_config_cat_Find(VlcConfigCat::Hidden).is_none());

        let demux = vlc_config_subcat_Find(VlcConfigSubcat::InputDemux).expect("demux subcat");
        assert_eq!(demux.cat, VlcConfigCat::Input);
        assert_eq!(demux.name, Some("Demuxers"));
        assert_eq!(demux.help, Some(DEMUX_HELP));

        let hidden = vlc_config_subcat_Find(VlcConfigSubcat::Hidden).expect("hidden subcat");
        assert_eq!(hidden.cat, VlcConfigCat::Hidden);
        assert_eq!(hidden.name, None);
        assert_eq!(hidden.help, None);

        assert!(vlc_config_subcat_Find(VlcConfigSubcat::Unknown).is_none());
    }

    #[test]
    fn test_general_subcat_and_parent_helpers() {
        assert_eq!(
            vlc_config_cat_GetGeneralSubcat(VlcConfigCat::Audio),
            VlcConfigSubcat::AudioGeneral
        );
        assert_eq!(
            vlc_config_cat_GetGeneralSubcat(VlcConfigCat::Advanced),
            VlcConfigSubcat::AdvancedMisc
        );
        assert_eq!(
            vlc_config_cat_GetGeneralSubcat(VlcConfigCat::Unknown),
            VlcConfigSubcat::Unknown
        );

        assert_eq!(vlc_config_cat_GetName(VlcConfigCat::Playlist), Some(PLAYLIST_TITLE));
        assert_eq!(vlc_config_cat_GetHelp(VlcConfigCat::Sout), Some(SOUT_HELP));
        assert_eq!(vlc_config_cat_GetName(VlcConfigCat::Hidden), None);
        assert_eq!(vlc_config_cat_GetHelp(VlcConfigCat::Hidden), None);

        assert_eq!(
            vlc_config_cat_FromSubcat(VlcConfigSubcat::SoutMux),
            VlcConfigCat::Sout
        );
        assert_eq!(
            vlc_config_cat_FromSubcat(VlcConfigSubcat::Unknown),
            VlcConfigCat::Unknown
        );

        assert!(vlc_config_subcat_IsGeneral(VlcConfigSubcat::InterfaceGeneral));
        assert!(vlc_config_subcat_IsGeneral(VlcConfigSubcat::AdvancedMisc));
        assert!(!vlc_config_subcat_IsGeneral(VlcConfigSubcat::InterfaceHotkeys));
        assert!(!vlc_config_subcat_IsGeneral(VlcConfigSubcat::Unknown));
        assert!(!vlc_config_subcat_IsGeneral(VlcConfigSubcat::Hidden));
    }

    #[test]
    fn test_enum_try_from_discriminants() {
        assert_eq!(VlcConfigCat::try_from(-1), Ok(VlcConfigCat::Hidden));
        assert_eq!(VlcConfigCat::try_from(7), Ok(VlcConfigCat::Playlist));
        assert!(matches!(VlcConfigCat::try_from(99), Err(VlcError::InvalidArg(_))));

        assert_eq!(
            VlcConfigSubcat::try_from(407),
            Ok(VlcConfigSubcat::InputStreamFilter)
        );
        assert_eq!(
            VlcConfigSubcat::try_from(602),
            Ok(VlcConfigSubcat::AdvancedMisc)
        );
        assert!(matches!(
            VlcConfigSubcat::try_from(999),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
