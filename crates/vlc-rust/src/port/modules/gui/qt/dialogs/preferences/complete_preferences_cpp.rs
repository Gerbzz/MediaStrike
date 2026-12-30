//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/complete_preferences.cpp`
//! ("Normal / Complete preferences" tree and advanced preferences panel).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/preferences/complete_preferences.cpp`
//! - Copyright (C) 2006-2011 the VideoLAN team
//! - Author: Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later (with core `vlc_config_cat` definitions LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Standard tree item icon height in pixels (`#define ITEM_HEIGHT 25`).
pub const ITEM_HEIGHT: u32 = 25;

/// Title height delta applied to the `AdvPrefsPanel` heading font (`titleFont.pointSize() + 6`).
pub const PANEL_TITLE_FONT_DELTA_PT: i32 = 6;

/// Configuration hint / item type constants mirroring `include/vlc_plugin.h`.
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// Returns the configuration item class mask (`CONFIG_CLASS(x)`).
pub const fn config_class(ty: u8) -> u8 {
    ty & !0x1F
}

/// Returns `true` if `ty` represents a real configurable option rather than a structural hint (`CONFIG_ITEM(x)`).
pub const fn config_is_item(ty: u8) -> bool {
    (ty & !0x0F) != 0
}

/// Top-level VLC preferences category (`enum vlc_config_cat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum VlcConfigCat {
    Hidden = -1,
    Unknown = 0,
    Interface = 1,
    Audio = 2,
    Video = 3,
    Input = 4,
    Sout = 5,
    Advanced = 6,
    Playlist = 7,
}

impl Default for VlcConfigCat {
    fn default() -> Self {
        Self::Unknown
    }
}

/// VLC preferences subcategory (`enum vlc_config_subcat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum VlcConfigSubcat {
    Hidden = -1,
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

impl Default for VlcConfigSubcat {
    fn default() -> Self {
        Self::Unknown
    }
}

impl VlcConfigSubcat {
    /// Converts a raw integer `module_config_t::value.i` into `VlcConfigSubcat`.
    pub const fn from_raw(raw: i64) -> Self {
        match raw {
            -1 => Self::Hidden,
            101 => Self::InterfaceGeneral,
            102 => Self::InterfaceMain,
            103 => Self::InterfaceControl,
            104 => Self::InterfaceHotkeys,
            201 => Self::AudioGeneral,
            202 => Self::AudioAout,
            203 => Self::AudioAfilter,
            204 => Self::AudioVisual,
            206 => Self::AudioResampler,
            301 => Self::VideoGeneral,
            302 => Self::VideoVout,
            303 => Self::VideoVfilter,
            305 => Self::VideoSubpic,
            306 => Self::VideoSplitter,
            401 => Self::InputGeneral,
            402 => Self::InputAccess,
            403 => Self::InputDemux,
            404 => Self::InputVcodec,
            405 => Self::InputAcodec,
            406 => Self::InputScodec,
            407 => Self::InputStreamFilter,
            501 => Self::SoutGeneral,
            502 => Self::SoutStream,
            503 => Self::SoutMux,
            504 => Self::SoutAco,
            505 => Self::SoutPacketizer,
            507 => Self::SoutVod,
            508 => Self::SoutRenderer,
            602 => Self::AdvancedMisc,
            603 => Self::AdvancedNetwork,
            701 => Self::PlaylistGeneral,
            702 => Self::PlaylistSd,
            703 => Self::PlaylistExport,
            _ => Self::Unknown,
        }
    }
}

/// Static descriptor for a top-level category (`struct config_category_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ConfigCategoryMeta {
    pub id: VlcConfigCat,
    pub general_subcat: VlcConfigSubcat,
    pub help: &'static str,
}

/// Static descriptor for a subcategory (`struct config_subcategory_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ConfigSubcategoryMeta {
    pub id: VlcConfigSubcat,
    pub cat: VlcConfigCat,
    pub name: &'static str,
    pub help: &'static str,
}

/// Preferred top-level category display order from `src/config/cat.c`.
pub const CONFIG_CATEGORIES: &[ConfigCategoryMeta] = &[
    ConfigCategoryMeta {
        id: VlcConfigCat::Playlist,
        general_subcat: VlcConfigSubcat::PlaylistGeneral,
        help: "Settings related to play queue behaviour (e.g. playback mode) and to modules that automatically add items to the play queue (\"service discovery\" modules).",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Interface,
        general_subcat: VlcConfigSubcat::InterfaceGeneral,
        help: "Settings for VLC's interfaces",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Audio,
        general_subcat: VlcConfigSubcat::AudioGeneral,
        help: "Audio settings",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Video,
        general_subcat: VlcConfigSubcat::VideoGeneral,
        help: "Video settings",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Input,
        general_subcat: VlcConfigSubcat::InputGeneral,
        help: "Settings for input, demultiplexing, decoding and encoding",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Sout,
        general_subcat: VlcConfigSubcat::SoutGeneral,
        help: "Stream output settings are used when acting as a streaming server or when saving incoming streams.\nStreams are first muxed and then sent through an \"access output\" module that can either save the stream to a file, or stream it (UDP, HTTP, RTP/RTSP).\nSout streams modules allow advanced stream processing (transcoding, duplicating...).",
    },
    ConfigCategoryMeta {
        id: VlcConfigCat::Advanced,
        general_subcat: VlcConfigSubcat::AdvancedMisc,
        help: "Advanced settings. Use with care...",
    },
];

/// Subcategory metadata table from `src/config/cat.c`.
pub const CONFIG_SUBCATEGORIES: &[ConfigSubcategoryMeta] = &[
    ConfigSubcategoryMeta { id: VlcConfigSubcat::PlaylistGeneral, cat: VlcConfigCat::Playlist, name: "Play Queue", help: "General play queue behaviour" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::PlaylistExport, cat: VlcConfigCat::Playlist, name: "Export", help: "Settings relating to exporting playlists." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::PlaylistSd, cat: VlcConfigCat::Playlist, name: "Services discovery", help: "Services discovery modules are facilities that automatically add items to play queue." },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::InterfaceGeneral, cat: VlcConfigCat::Interface, name: "Interface", help: "Main interfaces settings" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InterfaceControl, cat: VlcConfigCat::Interface, name: "Control interfaces", help: "Settings for VLC's control interfaces" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InterfaceHotkeys, cat: VlcConfigCat::Interface, name: "Hotkeys settings", help: "Hotkeys settings" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InterfaceMain, cat: VlcConfigCat::Interface, name: "Main interfaces", help: "Settings for the main interface" },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::AudioGeneral, cat: VlcConfigCat::Audio, name: "Audio", help: "General audio settings" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::AudioResampler, cat: VlcConfigCat::Audio, name: "Audio resampler", help: "Audio filters are used to process the audio stream." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::AudioAfilter, cat: VlcConfigCat::Audio, name: "Filters", help: "Audio filters are used to process the audio stream." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::AudioAout, cat: VlcConfigCat::Audio, name: "Output modules", help: "General settings for audio output modules." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::AudioVisual, cat: VlcConfigCat::Audio, name: "Visualizations", help: "Audio visualizations" },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::VideoGeneral, cat: VlcConfigCat::Video, name: "Video", help: "General video settings" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::VideoVfilter, cat: VlcConfigCat::Video, name: "Filters", help: "Video filters are used to process the video stream." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::VideoVout, cat: VlcConfigCat::Video, name: "Output modules", help: "General settings for video output modules." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::VideoSplitter, cat: VlcConfigCat::Video, name: "Splitters", help: "Video splitters separate the stream into multiple videos." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::VideoSubpic, cat: VlcConfigCat::Video, name: "Subtitles / OSD", help: "Settings related to On-Screen-Display, subtitles and \"overlay subpictures\"" },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputGeneral, cat: VlcConfigCat::Input, name: "Input / Codecs", help: "Settings for input, demultiplexing, decoding and encoding" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputAccess, cat: VlcConfigCat::Input, name: "Access modules", help: "Settings related to the various access methods. Common settings you may want to alter are HTTP proxy or caching settings." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputAcodec, cat: VlcConfigCat::Input, name: "Audio codecs", help: "Settings for the audio-only decoders and encoders." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputDemux, cat: VlcConfigCat::Input, name: "Demuxers", help: "Demuxers are used to separate audio and video streams." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputStreamFilter, cat: VlcConfigCat::Input, name: "Stream filters", help: "Stream filters are special modules that allow advanced operations on the input side of VLC. Use with care..." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputScodec, cat: VlcConfigCat::Input, name: "Subtitle codecs", help: "Settings for subtitle, teletext and CC decoders and encoders." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::InputVcodec, cat: VlcConfigCat::Input, name: "Video codecs", help: "Settings for the video, images or video+audio decoders and encoders." },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutGeneral, cat: VlcConfigCat::Sout, name: "Stream output", help: "General stream output settings" },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutAco, cat: VlcConfigCat::Sout, name: "Access output", help: "Access output modules control the ways the muxed streams are sent. This setting allows you to always force a specific access output method. You should probably not do that.\nYou can also set default parameters for each access output." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutMux, cat: VlcConfigCat::Sout, name: "Muxers", help: "Muxers create the encapsulation formats that are used to put all the elementary streams (video, audio, ...) together. This setting allows you to always force a specific muxer. You should probably not do that.\nYou can also set default parameters for each muxer." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutPacketizer, cat: VlcConfigCat::Sout, name: "Packetizers", help: "Packetizers are used to \"preprocess\" the elementary streams before muxing. This setting allows you to always force a specific packetizer. You should probably not do that.\nYou can also set default parameters for each packetizer." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutRenderer, cat: VlcConfigCat::Sout, name: "Renderers", help: "External renderer discovery related settings." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutStream, cat: VlcConfigCat::Sout, name: "Sout stream", help: "Sout stream modules allow to build a sout processing chain. Please refer to the Streaming 'how-to' for more information. You can configure default options for each sout stream module here." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::SoutVod, cat: VlcConfigCat::Sout, name: "VOD", help: "VLC's implementation of Video On Demand" },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::AdvancedMisc, cat: VlcConfigCat::Advanced, name: "Advanced", help: "Advanced settings. Use with care..." },
    ConfigSubcategoryMeta { id: VlcConfigSubcat::AdvancedNetwork, cat: VlcConfigCat::Advanced, name: "Network", help: "Advanced network settings." },

    ConfigSubcategoryMeta { id: VlcConfigSubcat::Hidden, cat: VlcConfigCat::Hidden, name: "", help: "" },
];

pub fn vlc_config_cat_count() -> usize {
    CONFIG_CATEGORIES.len()
}

pub fn vlc_config_cat_get_at(index: usize) -> Option<&'static ConfigCategoryMeta> {
    CONFIG_CATEGORIES.get(index)
}

pub fn vlc_config_cat_find(cat: VlcConfigCat) -> Option<&'static ConfigCategoryMeta> {
    CONFIG_CATEGORIES.iter().find(|entry| entry.id == cat)
}

pub fn vlc_config_subcat_find(subcat: VlcConfigSubcat) -> Option<&'static ConfigSubcategoryMeta> {
    CONFIG_SUBCATEGORIES.iter().find(|entry| entry.id == subcat)
}

pub fn vlc_config_cat_get_general_subcat(cat: VlcConfigCat) -> VlcConfigSubcat {
    vlc_config_cat_find(cat)
        .map(|entry| entry.general_subcat)
        .unwrap_or(VlcConfigSubcat::Unknown)
}

pub fn vlc_config_subcat_get_name(subcat: VlcConfigSubcat) -> &'static str {
    vlc_config_subcat_find(subcat)
        .map(|entry| entry.name)
        .unwrap_or("")
}

pub fn vlc_config_subcat_get_help(subcat: VlcConfigSubcat) -> &'static str {
    vlc_config_subcat_find(subcat)
        .map(|entry| entry.help)
        .unwrap_or("")
}

pub fn vlc_config_cat_get_name(cat: VlcConfigCat) -> &'static str {
    let subcat = vlc_config_cat_get_general_subcat(cat);
    vlc_config_subcat_get_name(subcat)
}

pub fn vlc_config_cat_from_subcat(subcat: VlcConfigSubcat) -> VlcConfigCat {
    vlc_config_subcat_find(subcat)
        .map(|entry| entry.cat)
        .unwrap_or(VlcConfigCat::Unknown)
}

/// Returns the Qt resource icon path associated with a preferences category (`createCatNode`).
pub const fn category_icon_path(cat: VlcConfigCat) -> Option<&'static str> {
    match cat {
        VlcConfigCat::Audio => Some(":/prefsmenu/advprefs_audio.svg"),
        VlcConfigCat::Video => Some(":/prefsmenu/advprefs_video.svg"),
        VlcConfigCat::Input => Some(":/prefsmenu/advprefs_codec.svg"),
        VlcConfigCat::Sout => Some(":/prefsmenu/advprefs_sout.svg"),
        VlcConfigCat::Advanced => Some(":/prefsmenu/advprefs_extended.svg"),
        VlcConfigCat::Playlist => Some(":/prefsmenu/advprefs_playlist.svg"),
        VlcConfigCat::Interface => Some(":/prefsmenu/advprefs_intf.svg"),
        VlcConfigCat::Hidden | VlcConfigCat::Unknown => None,
    }
}

/// Case sensitivity mode for preference search filtering (`Qt::CaseSensitivity`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CaseSensitivity {
    Sensitive,
    Insensitive,
}

/// Help text rendering mode (`Qt::TextFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextFormat {
    PlainText,
    RichText,
}

/// Pure-Rust representation of `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub i_type: u8,
    pub name: String,
    pub text: Option<String>,
    pub longtext: Option<String>,
    pub value: VlcValue,
}

impl ModuleConfigItem {
    /// Creates a `CONFIG_SUBCATEGORY` hint entry.
    pub fn subcategory(subcat: VlcConfigSubcat) -> Self {
        Self {
            i_type: CONFIG_SUBCATEGORY,
            name: String::new(),
            text: None,
            longtext: None,
            value: VlcValue::Int(subcat as i32 as i64),
        }
    }

    /// Creates a `CONFIG_SECTION` hint entry.
    pub fn section(title: impl Into<String>) -> Self {
        Self {
            i_type: CONFIG_SECTION,
            name: String::new(),
            text: Some(title.into()),
            longtext: None,
            value: VlcValue::Void,
        }
    }

    /// Creates a typed option entry.
    pub fn option(
        i_type: u8,
        name: impl Into<String>,
        text: impl Into<String>,
        value: VlcValue,
    ) -> Self {
        Self {
            i_type,
            name: name.into(),
            text: Some(text.into()),
            longtext: None,
            value,
        }
    }

    fn subcat_value(&self) -> VlcConfigSubcat {
        match self.value {
            VlcValue::Int(v) => VlcConfigSubcat::from_raw(v),
            _ => VlcConfigSubcat::Unknown,
        }
    }
}

/// Pure-Rust representation of a VLC module (`module_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub object_name: String,
    pub short_name: String,
    pub long_name: String,
    pub help: Option<String>,
    pub help_html: Option<String>,
    pub is_main: bool,
    pub config: Vec<ModuleConfigItem>,
}

/// Lightweight object tree node used by `populate_loaded_set` (`vlc_object_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcObjectNode {
    pub name: Option<String>,
    pub children: Vec<VlcObjectNode>,
}

/// Collects all non-empty running module/object names recursively (`populateLoadedSet`).
pub fn populate_loaded_set(loaded: &mut HashSet<String>, root: &VlcObjectNode) {
    if let Some(name) = root.name.as_deref() {
        if !name.is_empty() {
            loaded.insert(name.to_owned());
        }
    }
    for child in &root.children {
        populate_loaded_set(loaded, child);
    }
}

/// Node classification inside `PrefsTree` (`PrefsTreeItem::PrefsTreeItemType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PrefsTreeItemType {
    CategoryNode,
    SubcategoryNode,
    PluginNode,
}

/// Single control bound inside `AdvPrefsPanel` (`ConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigControlModel {
    pub option_name: String,
    pub option_type: u8,
    pub label: String,
    pub longtext: Option<String>,
    pub pending_value: VlcValue,
    pub applied_value: VlcValue,
    pub grid_row: usize,
    pub in_group_box: Option<usize>,
}

impl ConfigControlModel {
    /// Creates a control for `item` if it represents an editable config option or key binding.
    pub fn create_control(
        item: &ModuleConfigItem,
        grid_row: usize,
        in_group_box: Option<usize>,
    ) -> Option<Self> {
        if !config_is_item(item.i_type) {
            return None;
        }
        Some(Self {
            option_name: item.name.clone(),
            option_type: item.i_type,
            label: item.text.clone().unwrap_or_default(),
            longtext: item.longtext.clone(),
            pending_value: item.value.clone(),
            applied_value: item.value.clone(),
            grid_row,
            in_group_box,
        })
    }

    /// Commits `pending_value` into `applied_value` (`ConfigControl::doApply`).
    pub fn do_apply(&mut self) -> (&str, &VlcValue) {
        self.applied_value = self.pending_value.clone();
        (&self.option_name, &self.applied_value)
    }
}

/// Section group box inside `AdvPrefsPanel` (`QGroupBox`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefsGroupBox {
    pub title: String,
    pub visible: bool,
    pub grid_row: usize,
    pub row_count: usize,
}

/// Advanced preferences panel created for a `PrefsTreeItem` (`AdvPrefsPanel`).
#[derive(Debug, Clone, PartialEq)]
pub struct AdvPrefsPanel {
    pub heading: String,
    pub help_text: String,
    pub help_format: TextFormat,
    pub open_external_links: bool,
    pub group_boxes: Vec<PrefsGroupBox>,
    pub controls: Vec<ConfigControlModel>,
}

impl AdvPrefsPanel {
    /// Constructs an `AdvPrefsPanel` for `node` matching `AdvPrefsPanel::AdvPrefsPanel`.
    pub fn from_tree_item(node: &PrefsTreeItem) -> Self {
        let heading = if node.node_type != PrefsTreeItemType::PluginNode {
            node.name.clone()
        } else {
            node.module_long_name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| node.name.clone())
        };

        let (help_text, help_format, open_external_links) = if node.help_html.is_empty() {
            (node.help.clone(), TextFormat::PlainText, false)
        } else {
            (node.help_html.clone(), TextFormat::RichText, true)
        };

        let config = &node.module_config;
        let mut idx = 0usize;
        if node.node_type != PrefsTreeItemType::PluginNode {
            while idx < config.len() {
                if config[idx].i_type == CONFIG_SUBCATEGORY
                    && config[idx].subcat_value() == node.subcat_id
                {
                    break;
                }
                idx += 1;
            }
            if idx < config.len() {
                idx += 1;
            }
        }

        let mut group_boxes: Vec<PrefsGroupBox> = Vec::new();
        let mut controls: Vec<ConfigControlModel> = Vec::new();
        let mut current_box: Option<PrefsGroupBox> = None;
        let mut i_line = 0usize;
        let mut i_boxline = 0usize;
        let mut has_hotkey = false;

        while idx < config.len() {
            let item = &config[idx];
            idx += 1;

            if item.i_type == CONFIG_SUBCATEGORY {
                if node.node_type == PrefsTreeItemType::PluginNode {
                    continue;
                } else {
                    break;
                }
            }

            if item.i_type == CONFIG_SECTION {
                if let Some(mut prev) = current_box.take() {
                    if i_boxline > 0 {
                        prev.visible = true;
                        prev.grid_row = i_line;
                        prev.row_count = i_boxline;
                        group_boxes.push(prev);
                        i_line += 1;
                    }
                }
                i_boxline = 0;
                current_box = Some(PrefsGroupBox {
                    title: item.text.clone().unwrap_or_default(),
                    visible: false,
                    grid_row: 0,
                    row_count: 0,
                });
                continue;
            }

            if item.i_type == CONFIG_ITEM_KEY {
                if has_hotkey {
                    continue;
                }
                has_hotkey = true;
            }

            let control = if current_box.is_none() {
                ConfigControlModel::create_control(item, i_line, None)
            } else {
                let box_idx = group_boxes.len();
                ConfigControlModel::create_control(item, i_boxline, Some(box_idx))
            };

            let Some(control) = control else {
                continue;
            };

            if current_box.is_some() {
                i_boxline += 1;
            } else {
                i_line += 1;
            }
            controls.push(control);
        }

        if let Some(mut tail) = current_box.take() {
            if i_boxline > 0 {
                tail.visible = true;
                tail.grid_row = i_line;
                tail.row_count = i_boxline;
                group_boxes.push(tail);
            }
        }

        Self {
            heading,
            help_text,
            help_format,
            open_external_links,
            group_boxes,
            controls,
        }
    }

    /// Applies all controls in this panel (`AdvPrefsPanel::apply`) and returns the committed pairs.
    pub fn apply(&mut self) -> Vec<(String, VlcValue)> {
        let mut applied = Vec::with_capacity(self.controls.len());
        for cfg in &mut self.controls {
            let (name, val) = cfg.do_apply();
            applied.push((name.to_owned(), val.clone()));
        }
        applied
    }

    /// Clean hook matching `AdvPrefsPanel::clean()`.
    pub fn clean(&mut self) {}
}

/// Tree node model corresponding to `PrefsTreeItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefsTreeItem {
    pub node_type: PrefsTreeItemType,
    pub label: String,
    pub icon: Option<String>,
    pub name: String,
    pub help: String,
    pub help_html: String,
    pub cat_id: VlcConfigCat,
    pub subcat_id: VlcConfigSubcat,
    pub module_name: Option<String>,
    pub module_long_name: Option<String>,
    pub module_config: Vec<ModuleConfigItem>,
    pub module_is_loaded: bool,
    pub hidden: bool,
    pub expanded: bool,
    pub panel: Option<AdvPrefsPanel>,
    pub children: Vec<PrefsTreeItem>,
}

impl PrefsTreeItem {
    /// Creates an empty `PrefsTreeItem` with `node_type` (`PrefsTreeItem::PrefsTreeItem`).
    pub fn new(node_type: PrefsTreeItemType) -> Self {
        Self {
            node_type,
            label: String::new(),
            icon: None,
            name: String::new(),
            help: String::new(),
            help_html: String::new(),
            cat_id: VlcConfigCat::Unknown,
            subcat_id: VlcConfigSubcat::Unknown,
            module_name: None,
            module_long_name: None,
            module_config: Vec::new(),
            module_is_loaded: false,
            hidden: false,
            expanded: false,
            panel: None,
            children: Vec::new(),
        }
    }

    /// Searches this node's metadata and owned configuration option texts (`PrefsTreeItem::contains`).
    pub fn contains(&self, text: &str, cs: CaseSensitivity) -> bool {
        let is_core = self.node_type != PrefsTreeItemType::PluginNode;
        let id = self.subcat_id;

        let head = if !is_core {
            self.module_long_name.as_deref().unwrap_or("")
        } else {
            ""
        };

        let help_match = if !self.help_html.is_empty() {
            str_contains(&self.help_html, text, cs)
        } else {
            str_contains(&self.help, text, cs)
        };

        if str_contains(&self.name, text, cs)
            || (!is_core && str_contains(head, text, cs))
            || help_match
        {
            return true;
        }

        if self.module_config.is_empty() {
            return false;
        }

        let mut idx = 0usize;
        let end = self.module_config.len();

        if is_core {
            while idx < end {
                let item = &self.module_config[idx];
                if item.i_type == CONFIG_SUBCATEGORY && item.subcat_value() == id {
                    break;
                }
                idx += 1;
            }
            idx += 1;
            if idx >= end {
                return false;
            }
        }

        while idx < end {
            let item = &self.module_config[idx];
            if item.i_type == CONFIG_SUBCATEGORY {
                if is_core {
                    break;
                }
                idx += 1;
                continue;
            }

            if item.i_type == CONFIG_HINT_CATEGORY {
                idx += 1;
                continue;
            }

            if let Some(psz_text) = item.text.as_deref() {
                if str_contains(psz_text, text, cs) {
                    return true;
                }
            }

            idx += 1;
        }

        false
    }

    /// Recursively sorts child nodes alphabetically by display label (`Qt::AscendingOrder`).
    fn sort_children_recursive(&mut self) {
        for child in &mut self.children {
            child.sort_children_recursive();
        }
        self.children.sort_by(|a, b| a.label.cmp(&b.label));
    }
}

fn str_contains(haystack: &str, needle: &str, cs: CaseSensitivity) -> bool {
    if needle.is_empty() {
        return true;
    }
    match cs {
        CaseSensitivity::Sensitive => haystack.contains(needle),
        CaseSensitivity::Insensitive => haystack.to_lowercase().contains(&needle.to_lowercase()),
    }
}

/// Complete preferences tree (`PrefsTree`).
#[derive(Debug, Clone)]
pub struct PrefsTree {
    pub main_module: ModuleDescriptor,
    pub show_only_loaded: bool,
    pub top_level_items: Vec<PrefsTreeItem>,
    cat_map: HashMap<VlcConfigCat, usize>,
    subcat_map: HashMap<VlcConfigSubcat, (usize, Option<usize>)>,
}

impl PrefsTree {
    /// Builds the complete preferences tree from the core `main_module` and plugin list
    /// (`PrefsTree::PrefsTree`).
    pub fn new(main_module: ModuleDescriptor, plugins: &[ModuleDescriptor]) -> VlcResult<Self> {
        if !main_module.is_main {
            return Err(VlcError::InvalidArg(
                "main_module must have is_main = true".to_owned(),
            ));
        }

        let mut tree = Self {
            main_module,
            show_only_loaded: false,
            top_level_items: Vec::new(),
            cat_map: HashMap::new(),
            subcat_map: HashMap::new(),
        };

        // 1. Create base category/subcategory tree from core config set.
        let main_config = tree.main_module.config.clone();
        for item in &main_config {
            if item.i_type != CONFIG_SUBCATEGORY {
                continue;
            }
            let subcat = item.subcat_value();
            let cat = vlc_config_cat_from_subcat(subcat);
            if cat == VlcConfigCat::Unknown || cat == VlcConfigCat::Hidden {
                continue;
            }

            let cat_idx = match tree.find_cat_index(cat) {
                Some(idx) => idx,
                None => tree.create_cat_node(cat)?,
            };

            if tree.find_subcat_path(subcat).is_none() {
                tree.create_subcat_node(cat_idx, subcat);
            }
        }

        // 2. Add nodes for plugins (each plugin gets one node under its first used subcat).
        for module in plugins {
            if module.is_main {
                continue;
            }

            let mut cat = VlcConfigCat::Unknown;
            let mut subcat = VlcConfigSubcat::Unknown;
            let mut has_options = false;

            for item in &module.config {
                if item.i_type == CONFIG_SUBCATEGORY {
                    subcat = item.subcat_value();
                    cat = vlc_config_cat_from_subcat(subcat);
                    continue;
                }
                if config_is_item(item.i_type) {
                    has_options = true;
                    if cat != VlcConfigCat::Unknown {
                        break;
                    }
                }
            }

            if !has_options || cat == VlcConfigCat::Unknown || cat == VlcConfigCat::Hidden {
                continue;
            }

            let cat_idx = match tree.find_cat_index(cat) {
                Some(idx) => idx,
                None => tree.create_cat_node(cat)?,
            };

            let subcat_path = match tree.find_subcat_path(subcat) {
                Some(path) => path,
                None => tree.create_subcat_node(cat_idx, subcat),
            };

            tree.create_plugin_node(subcat_path, module);
        }

        // 3. Sort children alphabetically and force top-level category nodes into preferred order.
        for cat_item in &mut tree.top_level_items {
            cat_item.sort_children_recursive();
        }
        tree.top_level_items.sort_by(|a, b| a.label.cmp(&b.label));

        let mut index = 0usize;
        for cat_meta in CONFIG_CATEGORIES {
            let Some(cur_index) = tree
                .top_level_items
                .iter()
                .position(|item| item.cat_id == cat_meta.id)
            else {
                continue;
            };
            if cur_index != index {
                let mut item = tree.top_level_items.remove(cur_index);
                item.expanded = true;
                tree.top_level_items.insert(index, item);
            }
            index += 1;
        }

        tree.rebuild_indices();
        Ok(tree)
    }

    fn rebuild_indices(&mut self) {
        self.cat_map.clear();
        self.subcat_map.clear();
        for (cat_idx, cat_item) in self.top_level_items.iter().enumerate() {
            if cat_item.cat_id != VlcConfigCat::Unknown {
                self.cat_map.insert(cat_item.cat_id, cat_idx);
            }
            if cat_item.subcat_id != VlcConfigSubcat::Unknown {
                self.subcat_map.insert(cat_item.subcat_id, (cat_idx, None));
            }
            for (sub_idx, sub_item) in cat_item.children.iter().enumerate() {
                if sub_item.subcat_id != VlcConfigSubcat::Unknown {
                    self.subcat_map
                        .insert(sub_item.subcat_id, (cat_idx, Some(sub_idx)));
                }
            }
        }
    }

    fn find_cat_index(&self, cat: VlcConfigCat) -> Option<usize> {
        self.cat_map.get(&cat).copied()
    }

    fn find_subcat_path(&self, subcat: VlcConfigSubcat) -> Option<(usize, Option<usize>)> {
        self.subcat_map.get(&subcat).copied()
    }

    fn create_cat_node(&mut self, cat: VlcConfigCat) -> VlcResult<usize> {
        let general_subcat = vlc_config_cat_get_general_subcat(cat);
        if general_subcat == VlcConfigSubcat::Unknown || general_subcat == VlcConfigSubcat::Hidden {
            return Err(VlcError::InvalidArg(format!(
                "category {cat:?} lacks a valid general subcategory"
            )));
        }

        let mut item = PrefsTreeItem::new(PrefsTreeItemType::CategoryNode);
        item.cat_id = cat;
        item.subcat_id = general_subcat;
        item.module_config = self.main_module.config.clone();
        item.name = vlc_config_subcat_get_name(general_subcat).to_owned();
        item.help = vlc_config_subcat_get_help(general_subcat).to_owned();
        item.label = vlc_config_cat_get_name(cat).to_owned();
        item.icon = category_icon_path(cat).map(str::to_owned);
        item.expanded = true;

        let idx = self.top_level_items.len();
        self.top_level_items.push(item);
        self.cat_map.insert(cat, idx);
        self.subcat_map.insert(general_subcat, (idx, None));
        Ok(idx)
    }

    fn create_subcat_node(
        &mut self,
        cat_idx: usize,
        subcat: VlcConfigSubcat,
    ) -> (usize, Option<usize>) {
        let mut item = PrefsTreeItem::new(PrefsTreeItemType::SubcategoryNode);
        item.cat_id = VlcConfigCat::Unknown;
        item.subcat_id = subcat;
        item.module_config = self.main_module.config.clone();
        item.name = vlc_config_subcat_get_name(subcat).to_owned();
        item.help = vlc_config_subcat_get_help(subcat).to_owned();
        item.label = item.name.clone();

        let sub_idx = self.top_level_items[cat_idx].children.len();
        self.top_level_items[cat_idx].children.push(item);
        let path = (cat_idx, Some(sub_idx));
        self.subcat_map.insert(subcat, path);
        path
    }

    fn create_plugin_node(
        &mut self,
        parent_path: (usize, Option<usize>),
        module: &ModuleDescriptor,
    ) {
        let mut item = PrefsTreeItem::new(PrefsTreeItemType::PluginNode);
        item.cat_id = VlcConfigCat::Unknown;
        item.subcat_id = VlcConfigSubcat::Unknown;
        item.module_name = Some(module.object_name.clone());
        item.module_long_name = Some(module.long_name.clone());
        item.module_config = module.config.clone();
        item.name = module.short_name.clone();
        if let Some(help) = &module.help {
            item.help = help.clone();
        }
        if let Some(help_html) = &module.help_html {
            item.help_html = help_html.clone();
        }
        item.label = item.name.clone();

        match parent_path {
            (cat_idx, None) => self.top_level_items[cat_idx].children.push(item),
            (cat_idx, Some(sub_idx)) => {
                self.top_level_items[cat_idx].children[sub_idx]
                    .children
                    .push(item);
            }
        }
    }

    /// Instantiates (if needed) and returns the `AdvPrefsPanel` for a category, subcategory, or plugin node.
    pub fn ensure_panel(&mut self, cat_idx: usize, child_path: &[usize]) -> VlcResult<&mut AdvPrefsPanel> {
        let mut node = self.top_level_items.get_mut(cat_idx).ok_or_else(|| {
            VlcError::NotFound(format!("category index {cat_idx} out of bounds"))
        })?;
        for &idx in child_path {
            node = node.children.get_mut(idx).ok_or_else(|| {
                VlcError::NotFound(format!("child index {idx} out of bounds"))
            })?;
        }
        if node.panel.is_none() {
            node.panel = Some(AdvPrefsPanel::from_tree_item(node));
        }
        node.panel
            .as_mut()
            .ok_or_else(|| VlcError::Generic("panel creation failed".to_owned()))
    }

    /// Applies all instantiated panels across plugins, subcategories, and categories (`PrefsTree::applyAll`).
    pub fn apply_all(&mut self) -> Vec<(String, VlcValue)> {
        let mut applied = Vec::new();
        for cat_item in &mut self.top_level_items {
            for subcat_item in &mut cat_item.children {
                for mod_item in &mut subcat_item.children {
                    if let Some(panel) = &mut mod_item.panel {
                        applied.extend(panel.apply());
                    }
                }
                if let Some(panel) = &mut subcat_item.panel {
                    applied.extend(panel.apply());
                }
            }
            if let Some(panel) = &mut cat_item.panel {
                applied.extend(panel.apply());
            }
        }
        applied
    }

    /// Updates `module_is_loaded` flags across the tree (`PrefsTree::updateLoadedStatus`).
    pub fn update_loaded_status(&mut self, loaded: &HashSet<String>) {
        for cat_item in &mut self.top_level_items {
            update_loaded_item(cat_item, loaded);
        }
    }

    /// Applies a search/loaded filter to the preferences tree (`PrefsTree::filter`).
    pub fn filter(&mut self, text: &str, loaded: &HashSet<String>) {
        let clear_filter = text.is_empty() && !self.show_only_loaded;
        self.update_loaded_status(loaded);

        let only_loaded = self.show_only_loaded;
        for cat_item in &mut self.top_level_items {
            if clear_filter {
                unfilter_items(cat_item);
            } else {
                filter_items(cat_item, text, CaseSensitivity::Insensitive, only_loaded);
            }
        }
    }

    /// Sets loaded-only filtering and immediately reapplies an empty-text filter (`PrefsTree::setLoadedOnly`).
    pub fn set_loaded_only(&mut self, only: bool, loaded: &HashSet<String>) {
        self.show_only_loaded = only;
        self.filter("", loaded);
    }

    /// Looks up a category item by `VlcConfigCat` (`PrefsTree::findCatItem`).
    pub fn find_cat_item(&self, cat: VlcConfigCat) -> Option<&PrefsTreeItem> {
        self.find_cat_index(cat)
            .and_then(|idx| self.top_level_items.get(idx))
    }

    /// Looks up a subcategory item (or parent category item if general subcat) (`PrefsTree::findSubcatItem`).
    pub fn find_subcat_item(&self, subcat: VlcConfigSubcat) -> Option<&PrefsTreeItem> {
        match self.find_subcat_path(subcat)? {
            (cat_idx, None) => self.top_level_items.get(cat_idx),
            (cat_idx, Some(sub_idx)) => self
                .top_level_items
                .get(cat_idx)
                .and_then(|cat| cat.children.get(sub_idx)),
        }
    }
}

fn update_loaded_item(item: &mut PrefsTreeItem, loaded: &HashSet<String>) {
    if item.node_type == PrefsTreeItemType::PluginNode {
        item.module_is_loaded = item
            .module_name
            .as_deref()
            .is_some_and(|name| loaded.contains(name));
    }
    for child in &mut item.children {
        update_loaded_item(child, loaded);
    }
}

fn filter_items(
    item: &mut PrefsTreeItem,
    text: &str,
    cs: CaseSensitivity,
    show_only_loaded: bool,
) -> bool {
    let mut sub_filtered = true;
    for child in &mut item.children {
        if !filter_items(child, text, cs, show_only_loaded) {
            sub_filtered = false;
        }
    }

    let mut filtered = sub_filtered && !item.contains(text, cs);
    if show_only_loaded && sub_filtered && !item.module_is_loaded {
        filtered = true;
    }
    item.hidden = filtered;
    filtered
}

fn unfilter_items(item: &mut PrefsTreeItem) {
    item.hidden = false;
    for child in &mut item.children {
        unfilter_items(child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_main_module() -> ModuleDescriptor {
        ModuleDescriptor {
            object_name: "core".to_owned(),
            short_name: "core".to_owned(),
            long_name: "VLC core".to_owned(),
            help: None,
            help_html: None,
            is_main: true,
            config: vec![
                ModuleConfigItem::subcategory(VlcConfigSubcat::VideoGeneral),
                ModuleConfigItem::option(
                    CONFIG_ITEM_BOOL,
                    "fullscreen",
                    "Fullscreen video output",
                    VlcValue::Bool(false),
                ),
                ModuleConfigItem::subcategory(VlcConfigSubcat::AudioGeneral),
                ModuleConfigItem::option(
                    CONFIG_ITEM_INTEGER,
                    "volume",
                    "Default audio volume",
                    VlcValue::Int(256),
                ),
                ModuleConfigItem::subcategory(VlcConfigSubcat::AudioAfilter),
                ModuleConfigItem::section("Resampling"),
                ModuleConfigItem::option(
                    CONFIG_ITEM_STRING,
                    "audio-resampler",
                    "Audio resampler",
                    VlcValue::String("soxr".to_owned()),
                ),
                ModuleConfigItem::subcategory(VlcConfigSubcat::InterfaceHotkeys),
                ModuleConfigItem::option(
                    CONFIG_ITEM_KEY,
                    "key-play-pause",
                    "Play/Pause",
                    VlcValue::String("Space".to_owned()),
                ),
                ModuleConfigItem::option(
                    CONFIG_ITEM_KEY,
                    "key-stop",
                    "Stop",
                    VlcValue::String("s".to_owned()),
                ),
            ],
        }
    }

    fn sample_plugins() -> Vec<ModuleDescriptor> {
        vec![
            ModuleDescriptor {
                object_name: "equalizer".to_owned(),
                short_name: "Equalizer".to_owned(),
                long_name: "Equalizer with 10 bands".to_owned(),
                help: Some("Graphic equalizer audio filter".to_owned()),
                help_html: None,
                is_main: false,
                config: vec![
                    ModuleConfigItem::subcategory(VlcConfigSubcat::AudioAfilter),
                    ModuleConfigItem::option(
                        CONFIG_ITEM_STRING,
                        "equalizer-preset",
                        "Equalizer preset",
                        VlcValue::String("flat".to_owned()),
                    ),
                ],
            },
            ModuleDescriptor {
                object_name: "empty_mod".to_owned(),
                short_name: "Empty".to_owned(),
                long_name: "Empty plugin".to_owned(),
                help: None,
                help_html: None,
                is_main: false,
                config: vec![ModuleConfigItem::subcategory(VlcConfigSubcat::VideoVout)],
            },
        ]
    }

    #[test]
    fn tree_ordering_general_subcat_merge_and_plugin_skip() {
        let tree = PrefsTree::new(sample_main_module(), &sample_plugins()).expect("tree builds");
        // Preferred order from cat.c: Interface (1), Audio (2), Video (3).
        let cat_ids: Vec<VlcConfigCat> = tree.top_level_items.iter().map(|c| c.cat_id).collect();
        assert_eq!(
            cat_ids,
            vec![
                VlcConfigCat::Interface,
                VlcConfigCat::Audio,
                VlcConfigCat::Video,
            ]
        );
        // General subcats merge into parent category node; Audio has child Filters (AudioAfilter) with Equalizer.
        let audio = tree.find_cat_item(VlcConfigCat::Audio).expect("audio cat");
        assert_eq!(audio.subcat_id, VlcConfigSubcat::AudioGeneral);
        assert_eq!(audio.icon.as_deref(), Some(":/prefsmenu/advprefs_audio.svg"));
        assert_eq!(audio.children.len(), 1);
        assert_eq!(audio.children[0].subcat_id, VlcConfigSubcat::AudioAfilter);
        assert_eq!(audio.children[0].children.len(), 1);
        assert_eq!(
            audio.children[0].children[0].module_name.as_deref(),
            Some("equalizer")
        );
        // Plugin with no real config items (empty_mod) is excluded, so VideoVout was not created.
        assert!(tree.find_subcat_item(VlcConfigSubcat::VideoVout).is_none());
    }

    #[test]
    fn filter_by_text_and_loaded_only() {
        let mut tree = PrefsTree::new(sample_main_module(), &sample_plugins()).expect("tree builds");
        let mut loaded = HashSet::new();
        loaded.insert("equalizer".to_owned());

        tree.filter("10 BANDS", &loaded);
        assert!(!tree.find_cat_item(VlcConfigCat::Audio).unwrap().hidden);
        assert!(tree.find_cat_item(VlcConfigCat::Video).unwrap().hidden);

        // Loaded-only should hide core nodes (which are not loaded plugins) and show Audio->Filters->Equalizer.
        tree.set_loaded_only(true, &loaded);
        assert!(!tree.find_cat_item(VlcConfigCat::Audio).unwrap().hidden);
        assert!(tree.find_cat_item(VlcConfigCat::Video).unwrap().hidden);
        let eq = &tree.find_cat_item(VlcConfigCat::Audio).unwrap().children[0].children[0];
        assert!(eq.module_is_loaded);
        assert!(!eq.hidden);

        // Clearing loaded-only unhides everything.
        tree.set_loaded_only(false, &loaded);
        assert!(!tree.find_cat_item(VlcConfigCat::Video).unwrap().hidden);
    }

    #[test]
    fn panel_sections_single_hotkey_and_apply_all() {
        let mut tree = PrefsTree::new(sample_main_module(), &sample_plugins()).expect("tree builds");

        // Interface -> Hotkeys (only one hotkey control should be created per panel).
        let intf_idx = tree
            .top_level_items
            .iter()
            .position(|c| c.cat_id == VlcConfigCat::Interface)
            .unwrap();
        let hk_panel = tree.ensure_panel(intf_idx, &[0]).expect("hotkey panel");
        assert_eq!(hk_panel.controls.len(), 1);
        assert_eq!(hk_panel.controls[0].option_name, "key-play-pause");

        // Audio -> Filters section grouping & apply_all.
        let audio_idx = tree
            .top_level_items
            .iter()
            .position(|c| c.cat_id == VlcConfigCat::Audio)
            .unwrap();
        let af_panel = tree.ensure_panel(audio_idx, &[0]).expect("afilter panel");
        assert_eq!(af_panel.group_boxes.len(), 1);
        assert_eq!(af_panel.group_boxes[0].title, "Resampling");
        assert!(af_panel.group_boxes[0].visible);
        assert_eq!(af_panel.controls.len(), 1);
        af_panel.controls[0].pending_value = VlcValue::String("speex".to_owned());

        let committed = tree.apply_all();
        assert!(committed.iter().any(|(k, v)| {
            k == "audio-resampler" && *v == VlcValue::String("speex".to_owned())
        }));
    }

    #[test]
    fn populate_loaded_set_collects_non_empty_names() {
        let root = VlcObjectNode {
            name: Some("vlc".to_owned()),
            children: vec![
                VlcObjectNode {
                    name: Some(String::new()),
                    children: vec![VlcObjectNode {
                        name: Some("equalizer".to_owned()),
                        children: Vec::new(),
                    }],
                },
                VlcObjectNode {
                    name: None,
                    children: Vec::new(),
                },
            ],
        };
        let mut set = HashSet::new();
        populate_loaded_set(&mut set, &root);
        assert_eq!(set.len(), 2);
        assert!(set.contains("vlc"));
        assert!(set.contains("equalizer"));
    }
}
