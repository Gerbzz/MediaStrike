//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/complete_preferences.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/preferences/complete_preferences.hpp`
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Design notes preserved from upstream:
//! 1. Core's use of `set_subcategory()` defines the base tree, with its options
//!    spread across it.
//! 2. Certain subcategories ("general" type) are not given a child node under
//!    their category; they represent the top-level category's own option panel.
//! 3. Plugins have their option sets located under a single tree node attached
//!    to one of the core category/subcategory nodes, chosen from the first
//!    subcategory encountered in the plugin's option set (subsequent ones are
//!    ignored). Plugins with no options or no valid category/subcategory hint
//!    are omitted from the tree.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Default row height (in pixels) for preference tree items (`ITEM_HEIGHT`).
pub const PREFS_ITEM_HEIGHT: i32 = 25;

/// Base type discriminator matching `QTreeWidgetItem::UserType` (`1000`).
pub const QT_TREE_WIDGET_USER_TYPE: i32 = 1000;

/// Case-sensitivity mode for preference tree search filtering (`Qt::CaseSensitivity`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum CaseSensitivity {
    CaseSensitive,
    #[default]
    CaseInsensitive,
}

/// Top-level VLC preference categories (`enum vlc_config_cat` from `vlc_plugin.h`).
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

impl VlcConfigCat {
    /// Canonical display ordering of top-level preference categories.
    pub const CANONICAL_ORDER: [Self; 7] = [
        Self::Interface,
        Self::Audio,
        Self::Video,
        Self::Input,
        Self::Sout,
        Self::Advanced,
        Self::Playlist,
    ];

    /// Converts a raw integer discriminant into `VlcConfigCat`.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            -1 => Self::Hidden,
            1 => Self::Interface,
            2 => Self::Audio,
            3 => Self::Video,
            4 => Self::Input,
            5 => Self::Sout,
            6 => Self::Advanced,
            7 => Self::Playlist,
            _ => Self::Unknown,
        }
    }

    /// Returns the general subcategory merged into this category node (`vlc_config_cat_GetGeneralSubcat`).
    pub const fn general_subcat(self) -> VlcConfigSubcat {
        match self {
            Self::Hidden => VlcConfigSubcat::Hidden,
            Self::Unknown => VlcConfigSubcat::Unknown,
            Self::Interface => VlcConfigSubcat::InterfaceGeneral,
            Self::Audio => VlcConfigSubcat::AudioGeneral,
            Self::Video => VlcConfigSubcat::VideoGeneral,
            Self::Input => VlcConfigSubcat::InputGeneral,
            Self::Sout => VlcConfigSubcat::SoutGeneral,
            Self::Advanced => VlcConfigSubcat::AdvancedMisc,
            Self::Playlist => VlcConfigSubcat::PlaylistGeneral,
        }
    }

    /// Returns the human-readable category title (`vlc_config_cat_GetName`).
    pub const fn title(self) -> &'static str {
        match self {
            Self::Hidden => "Hidden",
            Self::Unknown => "Unknown",
            Self::Interface => "Interface",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Input => "Input / Codecs",
            Self::Sout => "Stream output",
            Self::Advanced => "Advanced",
            Self::Playlist => "Play Queue",
        }
    }

    /// Returns the Qt resource path for the category icon, if defined.
    pub const fn icon_resource(self) -> Option<&'static str> {
        match self {
            Self::Audio => Some(":/prefsmenu/advprefs_audio.svg"),
            Self::Video => Some(":/prefsmenu/advprefs_video.svg"),
            Self::Input => Some(":/prefsmenu/advprefs_codec.svg"),
            Self::Sout => Some(":/prefsmenu/advprefs_sout.svg"),
            Self::Advanced => Some(":/prefsmenu/advprefs_extended.svg"),
            Self::Playlist => Some(":/prefsmenu/advprefs_playlist.svg"),
            Self::Interface => Some(":/prefsmenu/advprefs_intf.svg"),
            Self::Hidden | Self::Unknown => None,
        }
    }
}

/// VLC preference subcategories (`enum vlc_config_subcat` from `vlc_plugin.h`).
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

impl VlcConfigSubcat {
    /// Converts a raw integer discriminant into `VlcConfigSubcat`.
    pub const fn from_raw(raw: i32) -> Self {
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

    /// Returns the parent category for this subcategory (`vlc_config_cat_FromSubcat`).
    pub const fn parent_cat(self) -> VlcConfigCat {
        match self {
            Self::Hidden => VlcConfigCat::Hidden,
            Self::Unknown => VlcConfigCat::Unknown,
            Self::InterfaceGeneral
            | Self::InterfaceMain
            | Self::InterfaceControl
            | Self::InterfaceHotkeys => VlcConfigCat::Interface,
            Self::AudioGeneral
            | Self::AudioAout
            | Self::AudioAfilter
            | Self::AudioVisual
            | Self::AudioResampler => VlcConfigCat::Audio,
            Self::VideoGeneral
            | Self::VideoVout
            | Self::VideoVfilter
            | Self::VideoSubpic
            | Self::VideoSplitter => VlcConfigCat::Video,
            Self::InputGeneral
            | Self::InputAccess
            | Self::InputDemux
            | Self::InputVcodec
            | Self::InputAcodec
            | Self::InputScodec
            | Self::InputStreamFilter => VlcConfigCat::Input,
            Self::SoutGeneral
            | Self::SoutStream
            | Self::SoutMux
            | Self::SoutAco
            | Self::SoutPacketizer
            | Self::SoutVod
            | Self::SoutRenderer => VlcConfigCat::Sout,
            Self::AdvancedMisc | Self::AdvancedNetwork => VlcConfigCat::Advanced,
            Self::PlaylistGeneral | Self::PlaylistSd | Self::PlaylistExport => {
                VlcConfigCat::Playlist
            }
        }
    }

    /// Returns the display name for this subcategory (`vlc_config_subcat_GetName`).
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Hidden => "Hidden",
            Self::Unknown => "Unknown",
            Self::InterfaceGeneral => "Interface",
            Self::InterfaceMain => "Main interfaces",
            Self::InterfaceControl => "Control interfaces",
            Self::InterfaceHotkeys => "Hotkeys settings",
            Self::AudioGeneral => "Audio",
            Self::AudioAout => "Output modules",
            Self::AudioAfilter => "Filters",
            Self::AudioVisual => "Visualizations",
            Self::AudioResampler => "Audio resampler",
            Self::VideoGeneral => "Video",
            Self::VideoVout => "Output modules",
            Self::VideoVfilter => "Filters",
            Self::VideoSubpic => "Subtitles / OSD",
            Self::VideoSplitter => "Splitters",
            Self::InputGeneral => "Input / Codecs",
            Self::InputAccess => "Access modules",
            Self::InputDemux => "Demuxers",
            Self::InputVcodec => "Video codecs",
            Self::InputAcodec => "Audio codecs",
            Self::InputScodec => "Subtitle codecs",
            Self::InputStreamFilter => "Stream filters",
            Self::SoutGeneral => "Stream output",
            Self::SoutStream => "Sout stream",
            Self::SoutMux => "Muxers",
            Self::SoutAco => "Access output",
            Self::SoutPacketizer => "Packetizers",
            Self::SoutVod => "VOD",
            Self::SoutRenderer => "Renderer discovery",
            Self::AdvancedMisc => "Advanced",
            Self::AdvancedNetwork => "Network",
            Self::PlaylistGeneral => "Play Queue",
            Self::PlaylistSd => "Services discovery",
            Self::PlaylistExport => "Export",
        }
    }

    /// Returns help text associated with this subcategory (`vlc_config_subcat_GetHelp`).
    pub const fn help_text(self) -> &'static str {
        match self {
            Self::Hidden => "",
            Self::Unknown => "",
            Self::InterfaceGeneral => "Main interfaces settings",
            Self::InterfaceMain => "Settings for the main interface",
            Self::InterfaceControl => "Settings for VLC's control interfaces",
            Self::InterfaceHotkeys => "Hotkeys settings",
            Self::AudioGeneral => "General audio settings",
            Self::AudioAout => "General settings for audio output modules.",
            Self::AudioAfilter => "Audio filters are used to process the audio stream.",
            Self::AudioVisual => "Audio visualizations",
            Self::AudioResampler => "Audio resampler modules",
            Self::VideoGeneral => "General video settings",
            Self::VideoVout => "General settings for video output modules.",
            Self::VideoVfilter => "Video filters are used to process the video stream.",
            Self::VideoSubpic => {
                "Settings related to On-Screen-Display, subtitles and \"overlay subpictures\""
            }
            Self::VideoSplitter => "Video splitters separate the stream into multiple videos.",
            Self::InputGeneral => "Settings for input, demultiplexing, decoding and encoding",
            Self::InputAccess => {
                "Settings related to the various access methods. Common settings you may want to alter are HTTP proxy or caching settings."
            }
            Self::InputDemux => "Demuxers are used to separate audio and video streams.",
            Self::InputVcodec => {
                "Settings for the video, images or video+audio decoders and encoders."
            }
            Self::InputAcodec => "Settings for the audio-only decoders and encoders.",
            Self::InputScodec => "Settings for subtitle, teletext and CC decoders and encoders.",
            Self::InputStreamFilter => {
                "Stream filters are special modules that allow advanced operations on the input side of VLC. Use with care..."
            }
            Self::SoutGeneral => "General stream output settings",
            Self::SoutStream => "Sout stream modules allow to build a sout processing chain.",
            Self::SoutMux => "Muxers create the encapsulation formats for elementary streams.",
            Self::SoutAco => "Access output modules control the ways the muxed streams are sent.",
            Self::SoutPacketizer => "Packetizers preprocess elementary streams before muxing.",
            Self::SoutVod => "VLC's implementation of Video On Demand",
            Self::SoutRenderer => "External renderer discovery related settings.",
            Self::AdvancedMisc => "Advanced settings. Use with care...",
            Self::AdvancedNetwork => "Advanced network settings.",
            Self::PlaylistGeneral => "General play queue behaviour",
            Self::PlaylistSd => {
                "Services discovery modules are facilities that automatically add items to play queue."
            }
            Self::PlaylistExport => "Settings relating to exporting playlists.",
        }
    }
}

/// Configuration item / hint types (`CONFIG_*` constants from `vlc_plugin.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ConfigItemType {
    HintCategory = 0x02,
    Subcategory = 0x07,
    Section = 0x08,
    Float = 1 << 5,
    Integer = 2 << 5,
    Rgb = (2 << 5) | 0x01,
    Bool = 3 << 5,
    String = 4 << 5,
    Password = (4 << 5) | 0x01,
    Key = (4 << 5) | 0x02,
    Module = (4 << 5) | 0x04,
    ModuleCat = (4 << 5) | 0x05,
    ModuleList = (4 << 5) | 0x06,
    ModuleListCat = (4 << 5) | 0x07,
    LoadFile = (4 << 5) | 0x0C,
    SaveFile = (4 << 5) | 0x0D,
    Directory = (4 << 5) | 0x0E,
    Font = (4 << 5) | 0x0F,
}

impl ConfigItemType {
    /// Mirrors `CONFIG_ITEM(x)` (`((x) & ~0xF) != 0`): true for actual options, false for structural hints.
    pub const fn is_config_item(self) -> bool {
        ((self as u32) & !0x0F) != 0
    }
}

/// A single configuration item entry (`module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub item_type: ConfigItemType,
    pub name: String,
    pub text: Option<String>,
    pub longtext: Option<String>,
    pub value: VlcValue,
    pub subcat: VlcConfigSubcat,
}

impl ModuleConfigItem {
    /// Creates a `CONFIG_SUBCATEGORY` hint entry.
    pub fn subcategory(subcat: VlcConfigSubcat) -> Self {
        Self {
            item_type: ConfigItemType::Subcategory,
            name: String::new(),
            text: None,
            longtext: None,
            value: VlcValue::Int(subcat as i32 as i64),
            subcat,
        }
    }

    /// Creates a `CONFIG_SECTION` grouping entry.
    pub fn section(title: impl Into<String>) -> Self {
        Self {
            item_type: ConfigItemType::Section,
            name: String::new(),
            text: Some(title.into()),
            longtext: None,
            value: VlcValue::Void,
            subcat: VlcConfigSubcat::Unknown,
        }
    }

    /// Creates a typed option entry.
    pub fn option(
        item_type: ConfigItemType,
        name: impl Into<String>,
        text: impl Into<String>,
        value: VlcValue,
    ) -> Self {
        Self {
            item_type,
            name: name.into(),
            text: Some(text.into()),
            longtext: None,
            value,
            subcat: VlcConfigSubcat::Unknown,
        }
    }

    /// Extracts the subcategory referenced by a `Subcategory` hint item.
    pub fn resolved_subcat(&self) -> VlcConfigSubcat {
        if self.subcat != VlcConfigSubcat::Unknown {
            return self.subcat;
        }
        match self.value {
            VlcValue::Int(v) => VlcConfigSubcat::from_raw(v as i32),
            _ => VlcConfigSubcat::Unknown,
        }
    }
}

/// Pure-Rust representation of a VLC module descriptor (`module_t`).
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

impl ModuleDescriptor {
    /// Creates a new module descriptor.
    pub fn new(
        object_name: impl Into<String>,
        short_name: impl Into<String>,
        long_name: impl Into<String>,
        is_main: bool,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            short_name: short_name.into(),
            long_name: long_name.into(),
            help: None,
            help_html: None,
            is_main,
            config: Vec::new(),
        }
    }
}

/// Node discriminator matching `PrefsTreeItem::PrefsTreeItemType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum PrefsTreeItemType {
    CategoryNode = QT_TREE_WIDGET_USER_TYPE,
    SubcategoryNode = QT_TREE_WIDGET_USER_TYPE + 1,
    PluginNode = QT_TREE_WIDGET_USER_TYPE + 2,
}

/// Configuration UI control bound to a single preference item (`ConfigControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigControl {
    pub option_name: String,
    pub label: String,
    pub item_type: ConfigItemType,
    pub section: Option<String>,
    pub grid_row: i32,
    pub pending_value: VlcValue,
    pub applied_value: VlcValue,
    pub dirty: bool,
}

impl ConfigControl {
    /// Creates a control for a `ModuleConfigItem`, returning `None` for non-option items.
    pub fn create_control(
        item: &ModuleConfigItem,
        section: Option<String>,
        grid_row: i32,
    ) -> Option<Self> {
        if !item.item_type.is_config_item() {
            return None;
        }
        Some(Self {
            option_name: item.name.clone(),
            label: item.text.clone().unwrap_or_else(|| item.name.clone()),
            item_type: item.item_type,
            section,
            grid_row,
            pending_value: item.value.clone(),
            applied_value: item.value.clone(),
            dirty: false,
        })
    }

    /// Stages a new pending value for this control.
    pub fn set_pending(&mut self, value: VlcValue) {
        self.dirty = self.applied_value != value;
        self.pending_value = value;
    }

    /// Applies the pending value (`ConfigControl::doApply`).
    pub fn do_apply(&mut self) {
        self.applied_value = self.pending_value.clone();
        self.dirty = false;
    }
}

/// Advanced preferences panel for a selected tree node (`AdvPrefsPanel`).
#[derive(Debug, Clone, PartialEq)]
pub struct AdvPrefsPanel {
    pub config: Vec<ModuleConfigItem>,
    pub heading: String,
    pub help_text: String,
    pub help_is_rich_text: bool,
    pub controls: Vec<ConfigControl>,
    pub sections: Vec<String>,
    pub global_layout_margins: [i32; 4],
}

impl AdvPrefsPanel {
    /// Constructs an `AdvPrefsPanel` from a `PrefsTreeItem`, mirroring `AdvPrefsPanel::AdvPrefsPanel`.
    pub fn new(node: &PrefsTreeItem) -> Self {
        let config = node
            .module
            .as_ref()
            .map(|m| m.config.clone())
            .unwrap_or_default();

        let is_plugin = node.node_type == PrefsTreeItemType::PluginNode;
        let heading = if !is_plugin {
            node.name.clone()
        } else {
            node.module
                .as_ref()
                .map(|m| m.long_name.clone())
                .unwrap_or_else(|| node.name.clone())
        };

        let (help_text, help_is_rich_text) = if node.help_html.is_empty() {
            (node.help.clone(), false)
        } else {
            (node.help_html.clone(), true)
        };

        let mut start_idx = 0usize;
        if !is_plugin {
            while start_idx < config.len() {
                let item = &config[start_idx];
                if item.item_type == ConfigItemType::Subcategory
                    && item.resolved_subcat() == node.subcat_id
                {
                    start_idx += 1;
                    break;
                }
                start_idx += 1;
            }
        }

        let mut controls = Vec::new();
        let mut sections = Vec::new();
        let mut active_section: Option<String> = None;
        let mut box_has_items = false;
        let mut i_line: i32 = 0;
        let mut i_boxline: i32 = 0;
        let mut has_hotkey = false;

        for item in config.iter().skip(start_idx) {
            if item.item_type == ConfigItemType::Subcategory {
                if is_plugin {
                    continue;
                } else {
                    break;
                }
            }

            if item.item_type == ConfigItemType::Section {
                if active_section.is_some() && box_has_items {
                    i_line += 1;
                }
                i_boxline = 0;
                box_has_items = false;
                let sec_title = item.text.clone().unwrap_or_default();
                active_section = Some(sec_title.clone());
                sections.push(sec_title);
                continue;
            }

            if item.item_type == ConfigItemType::Key {
                if has_hotkey {
                    continue;
                }
                has_hotkey = true;
            }

            let row = if active_section.is_some() {
                i_boxline
            } else {
                i_line
            };
            if let Some(ctrl) = ConfigControl::create_control(item, active_section.clone(), row) {
                if active_section.is_some() {
                    i_boxline += 1;
                    box_has_items = true;
                } else {
                    i_line += 1;
                }
                controls.push(ctrl);
            }
        }

        Self {
            config,
            heading,
            help_text,
            help_is_rich_text,
            controls,
            sections,
            global_layout_margins: [2, 2, 2, 2],
        }
    }

    /// Applies all controls in this panel (`AdvPrefsPanel::apply`).
    pub fn apply(&mut self) {
        for cfg in &mut self.controls {
            cfg.do_apply();
        }
    }

    /// Cleans transient panel state (`AdvPrefsPanel::clean`).
    pub fn clean(&mut self) {}
}

/// Tree item node in `PrefsTree` (`PrefsTreeItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct PrefsTreeItem {
    pub node_type: PrefsTreeItemType,
    pub panel: Option<AdvPrefsPanel>,
    pub name: String,
    pub help: String,
    pub help_html: String,
    pub cat_id: VlcConfigCat,
    pub subcat_id: VlcConfigSubcat,
    pub module: Option<ModuleDescriptor>,
    pub module_name: Option<String>,
    pub module_is_loaded: bool,
    pub text: String,
    pub icon_resource: Option<String>,
    pub hidden: bool,
    pub expanded: bool,
    pub children: Vec<PrefsTreeItem>,
}

impl PrefsTreeItem {
    /// Creates a new `PrefsTreeItem` (`PrefsTreeItem::PrefsTreeItem`).
    pub fn new(node_type: PrefsTreeItemType) -> Self {
        Self {
            node_type,
            panel: None,
            name: String::new(),
            help: String::new(),
            help_html: String::new(),
            cat_id: VlcConfigCat::Unknown,
            subcat_id: VlcConfigSubcat::Unknown,
            module: None,
            module_name: None,
            module_is_loaded: false,
            text: String::new(),
            icon_resource: None,
            hidden: false,
            expanded: false,
            children: Vec::new(),
        }
    }

    /// Returns a child item at `index` (`PrefsTreeItem::child`).
    pub fn child(&self, index: usize) -> Option<&PrefsTreeItem> {
        self.children.get(index)
    }

    /// Returns a mutable child item at `index`.
    pub fn child_mut(&mut self, index: usize) -> Option<&mut PrefsTreeItem> {
        self.children.get_mut(index)
    }

    /// Returns the number of direct children (`QTreeWidgetItem::childCount`).
    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    /// Appends a child node (`QTreeWidgetItem::addChild`).
    pub fn add_child(&mut self, child: PrefsTreeItem) {
        self.children.push(child);
    }

    /// Returns the associated `AdvPrefsPanel`, creating it lazily if absent.
    pub fn ensure_panel(&mut self) -> &mut AdvPrefsPanel {
        if self.panel.is_none() {
            let built = AdvPrefsPanel::new(self);
            self.panel = Some(built);
        }
        self.panel.as_mut().expect("panel initialized above")
    }

    /// Search filter helper (`PrefsTreeItem::contains`).
    ///
    /// Checks the node's own name, plugin long name, help/HTML help text, and
    /// then scans the associated core subcategory or plugin config items.
    pub fn contains(&self, text: &str, cs: CaseSensitivity) -> bool {
        let is_core = self.node_type != PrefsTreeItemType::PluginNode;
        let head = if !is_core {
            self.module
                .as_ref()
                .map(|m| m.long_name.as_str())
                .unwrap_or("")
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

        let Some(module) = self.module.as_ref() else {
            return false;
        };

        let mut idx = 0usize;
        if is_core {
            while idx < module.config.len() {
                let item = &module.config[idx];
                if item.item_type == ConfigItemType::Subcategory
                    && item.resolved_subcat() == self.subcat_id
                {
                    break;
                }
                idx += 1;
            }
            idx += 1;
            if idx >= module.config.len() {
                return false;
            }
        }

        while idx < module.config.len() {
            let item = &module.config[idx];
            if item.item_type == ConfigItemType::Subcategory {
                if is_core {
                    break;
                }
                idx += 1;
                continue;
            }

            if item.item_type == ConfigItemType::HintCategory {
                idx += 1;
                continue;
            }

            if item
                .text
                .as_deref()
                .is_some_and(|psz_text| str_contains(psz_text, text, cs))
            {
                return true;
            }

            idx += 1;
        }

        false
    }
}

/// Complete preferences category/subcategory/plugin tree (`PrefsTree`).
#[derive(Debug, Clone, PartialEq)]
pub struct PrefsTree {
    top_level_items: Vec<PrefsTreeItem>,
    main_module: ModuleDescriptor,
    show_only_loaded: bool,
    cat_map: HashMap<VlcConfigCat, usize>,
    subcat_map: HashMap<VlcConfigSubcat, (usize, Option<usize>)>,
    column_width: usize,
}

impl PrefsTree {
    /// Builds the complete preferences tree from `main_module` and plugin descriptors
    /// (`PrefsTree::PrefsTree`).
    pub fn new(main_module: ModuleDescriptor, plugins: &[ModuleDescriptor]) -> VlcResult<Self> {
        if !main_module.is_main {
            return Err(VlcError::InvalidArg(
                "PrefsTree requires the core main module".to_string(),
            ));
        }

        let mut tree = Self {
            top_level_items: Vec::new(),
            main_module,
            show_only_loaded: false,
            cat_map: HashMap::new(),
            subcat_map: HashMap::new(),
            column_width: 0,
        };

        // Create base cat/subcat tree from core config set.
        let core_config = tree.main_module.config.clone();
        for item in &core_config {
            if item.item_type != ConfigItemType::Subcategory {
                continue;
            }

            let subcat = item.resolved_subcat();
            let cat = subcat.parent_cat();
            if cat == VlcConfigCat::Unknown || cat == VlcConfigCat::Hidden {
                continue;
            }

            let cat_idx = match tree.cat_map.get(&cat).copied() {
                Some(idx) => idx,
                None => tree.create_cat_node(cat)?,
            };

            if !tree.subcat_map.contains_key(&subcat) {
                tree.create_subcat_node(cat_idx, subcat);
            }
        }

        // Add nodes for plugins, placed under their first used subcategory.
        for plugin in plugins {
            if plugin.is_main {
                continue;
            }

            let mut cat = VlcConfigCat::Unknown;
            let mut subcat = VlcConfigSubcat::Unknown;
            let mut has_options = false;

            for item in &plugin.config {
                if item.item_type == ConfigItemType::Subcategory {
                    subcat = item.resolved_subcat();
                    cat = subcat.parent_cat();
                    continue;
                }
                if item.item_type.is_config_item() {
                    has_options = true;
                    if cat != VlcConfigCat::Unknown {
                        break;
                    }
                }
            }

            if !has_options || cat == VlcConfigCat::Unknown || cat == VlcConfigCat::Hidden {
                continue;
            }

            let cat_idx = match tree.cat_map.get(&cat).copied() {
                Some(idx) => idx,
                None => tree.create_cat_node(cat)?,
            };

            let subcat_loc = match tree.subcat_map.get(&subcat).copied() {
                Some(loc) => loc,
                None => tree.create_subcat_node(cat_idx, subcat),
            };

            tree.create_plugin_node(subcat_loc, plugin);
        }

        // Sort subcategories and plugin nodes alphabetically, then arrange top-level
        // category nodes in canonical order.
        for cat_item in &mut tree.top_level_items {
            for sub_item in &mut cat_item.children {
                sub_item
                    .children
                    .sort_by(|a, b| a.text.to_lowercase().cmp(&b.text.to_lowercase()));
            }
            cat_item
                .children
                .sort_by(|a, b| a.text.to_lowercase().cmp(&b.text.to_lowercase()));
        }

        tree.top_level_items.sort_by_key(|item| {
            VlcConfigCat::CANONICAL_ORDER
                .iter()
                .position(|&c| c == item.cat_id)
                .unwrap_or(usize::MAX)
        });

        for cat_item in &mut tree.top_level_items {
            cat_item.expanded = true;
        }

        tree.rebuild_indices();
        tree.resize_columns();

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
                if sub_item.node_type == PrefsTreeItemType::SubcategoryNode
                    && sub_item.subcat_id != VlcConfigSubcat::Unknown
                {
                    self.subcat_map
                        .insert(sub_item.subcat_id, (cat_idx, Some(sub_idx)));
                }
            }
        }
    }

    fn create_cat_node(&mut self, cat: VlcConfigCat) -> VlcResult<usize> {
        let general_subcat = cat.general_subcat();
        if general_subcat == VlcConfigSubcat::Unknown || general_subcat == VlcConfigSubcat::Hidden {
            return Err(VlcError::InvalidArg(format!(
                "category {:?} has no valid general subcategory",
                cat
            )));
        }

        let mut item = PrefsTreeItem::new(PrefsTreeItemType::CategoryNode);
        item.cat_id = cat;
        item.subcat_id = general_subcat;
        item.module = Some(self.main_module.clone());
        item.name = general_subcat.display_name().to_string();
        item.help = general_subcat.help_text().to_string();
        item.text = cat.title().to_string();
        item.icon_resource = cat.icon_resource().map(str::to_string);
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
        item.module = Some(self.main_module.clone());
        item.name = subcat.display_name().to_string();
        item.help = subcat.help_text().to_string();
        item.text = item.name.clone();

        let sub_idx = self.top_level_items[cat_idx].children.len();
        self.top_level_items[cat_idx].add_child(item);
        let loc = (cat_idx, Some(sub_idx));
        self.subcat_map.insert(subcat, loc);
        loc
    }

    fn create_plugin_node(&mut self, parent_loc: (usize, Option<usize>), mod_desc: &ModuleDescriptor) {
        let mut item = PrefsTreeItem::new(PrefsTreeItemType::PluginNode);
        item.cat_id = VlcConfigCat::Unknown;
        item.subcat_id = VlcConfigSubcat::Unknown;
        item.module = Some(mod_desc.clone());
        item.module_name = Some(mod_desc.object_name.clone());
        item.name = mod_desc.short_name.clone();
        if let Some(ref help) = mod_desc.help {
            item.help = help.clone();
        }
        if let Some(ref help_html) = mod_desc.help_html {
            item.help_html = help_html.clone();
        }
        item.text = item.name.clone();

        match parent_loc {
            (cat_idx, None) => self.top_level_items[cat_idx].add_child(item),
            (cat_idx, Some(sub_idx)) => self.top_level_items[cat_idx].children[sub_idx].add_child(item),
        }
    }

    /// Finds a top-level category node (`PrefsTree::findCatItem`).
    pub fn find_cat_item(&self, cat: VlcConfigCat) -> Option<&PrefsTreeItem> {
        self.cat_map
            .get(&cat)
            .and_then(|&idx| self.top_level_items.get(idx))
    }

    /// Finds a subcategory node (`PrefsTree::findSubcatItem`).
    ///
    /// For general subcategories, returns the parent category node itself.
    pub fn find_subcat_item(&self, subcat: VlcConfigSubcat) -> Option<&PrefsTreeItem> {
        match self.subcat_map.get(&subcat).copied()? {
            (cat_idx, None) => self.top_level_items.get(cat_idx),
            (cat_idx, Some(sub_idx)) => self
                .top_level_items
                .get(cat_idx)
                .and_then(|c| c.children.get(sub_idx)),
        }
    }

    /// Applies pending changes across all instantiated panels (`PrefsTree::applyAll`).
    pub fn apply_all(&mut self) {
        for cat_item in &mut self.top_level_items {
            for subcat_item in &mut cat_item.children {
                for mod_item in &mut subcat_item.children {
                    if let Some(ref mut panel) = mod_item.panel {
                        panel.apply();
                    }
                }
                if let Some(ref mut panel) = subcat_item.panel {
                    panel.apply();
                }
            }
            if let Some(ref mut panel) = cat_item.panel {
                panel.apply();
            }
        }
    }

    /// Filters the tree by `text` and optional `loaded_modules` (`PrefsTree::filter`).
    pub fn filter(&mut self, text: &str, loaded_modules: &HashSet<String>) {
        let clear_filter = text.is_empty() && !self.show_only_loaded;
        self.update_loaded_status(loaded_modules);

        let show_only_loaded = self.show_only_loaded;
        for cat_item in &mut self.top_level_items {
            if clear_filter {
                Self::unfilter_items(cat_item);
            } else {
                Self::filter_items(
                    cat_item,
                    text,
                    CaseSensitivity::CaseInsensitive,
                    show_only_loaded,
                );
            }
        }
    }

    /// Sets whether only currently loaded modules are shown (`PrefsTree::setLoadedOnly`).
    pub fn set_loaded_only(&mut self, only_loaded: bool, loaded_modules: &HashSet<String>) {
        self.show_only_loaded = only_loaded;
        self.filter("", loaded_modules);
    }

    /// Returns whether `setLoadedOnly` filtering is active.
    pub fn loaded_only(&self) -> bool {
        self.show_only_loaded
    }

    /// Returns the top-level item at `index` (`PrefsTree::topLevelItem`).
    pub fn top_level_item(&self, index: usize) -> Option<&PrefsTreeItem> {
        self.top_level_items.get(index)
    }

    /// Returns a mutable reference to the top-level item at `index`.
    pub fn top_level_item_mut(&mut self, index: usize) -> Option<&mut PrefsTreeItem> {
        self.top_level_items.get_mut(index)
    }

    /// Returns the number of top-level category items (`QTreeWidget::topLevelItemCount`).
    pub fn top_level_item_count(&self) -> usize {
        self.top_level_items.len()
    }

    /// Recomputes column width to fit visible item labels (`PrefsTree::resizeColumns`).
    pub fn resize_columns(&mut self) {
        fn max_label_len(item: &PrefsTreeItem) -> usize {
            let mut best = if item.hidden { 0 } else { item.text.chars().count() };
            if item.expanded || item.node_type != PrefsTreeItemType::CategoryNode {
                for child in &item.children {
                    best = best.max(max_label_len(child));
                }
            }
            best
        }

        self.column_width = self
            .top_level_items
            .iter()
            .map(max_label_len)
            .max()
            .unwrap_or(0);
    }

    /// Returns the computed column width in characters from `resize_columns()`.
    pub fn column_width(&self) -> usize {
        self.column_width
    }

    fn filter_items(
        item: &mut PrefsTreeItem,
        text: &str,
        cs: CaseSensitivity,
        show_only_loaded: bool,
    ) -> bool {
        let mut sub_filtered = true;
        for child in &mut item.children {
            if !Self::filter_items(child, text, cs, show_only_loaded) {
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
            Self::unfilter_items(child);
        }
    }

    fn update_loaded_status(&mut self, loaded: &HashSet<String>) {
        fn update_node(item: &mut PrefsTreeItem, loaded: &HashSet<String>) {
            if item.node_type == PrefsTreeItemType::PluginNode {
                item.module_is_loaded = item
                    .module_name
                    .as_ref()
                    .is_some_and(|name| loaded.contains(name));
            }
            for child in &mut item.children {
                update_node(child, loaded);
            }
        }

        for cat_item in &mut self.top_level_items {
            update_node(cat_item, loaded);
        }
    }
}

fn str_contains(haystack: &str, needle: &str, cs: CaseSensitivity) -> bool {
    if needle.is_empty() {
        return true;
    }
    match cs {
        CaseSensitivity::CaseSensitive => haystack.contains(needle),
        CaseSensitivity::CaseInsensitive => haystack.to_lowercase().contains(&needle.to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_modules() -> (ModuleDescriptor, Vec<ModuleDescriptor>) {
        let mut main_mod = ModuleDescriptor::new("main", "core", "VLC core", true);
        main_mod.config = vec![
            ModuleConfigItem::subcategory(VlcConfigSubcat::AudioGeneral),
            ModuleConfigItem::option(
                ConfigItemType::Bool,
                "audio",
                "Enable audio",
                VlcValue::Bool(true),
            ),
            ModuleConfigItem::subcategory(VlcConfigSubcat::AudioAfilter),
            ModuleConfigItem::option(
                ConfigItemType::String,
                "audio-filter",
                "Audio filters",
                VlcValue::String(String::new()),
            ),
            ModuleConfigItem::subcategory(VlcConfigSubcat::InterfaceGeneral),
            ModuleConfigItem::option(
                ConfigItemType::Bool,
                "quiet",
                "Be quiet",
                VlcValue::Bool(false),
            ),
            ModuleConfigItem::subcategory(VlcConfigSubcat::Hidden),
            ModuleConfigItem::option(
                ConfigItemType::Bool,
                "hidden-opt",
                "Should not appear",
                VlcValue::Bool(false),
            ),
        ];

        let mut eq_mod = ModuleDescriptor::new("equalizer", "Equalizer", "Equalizer with 10 bands", false);
        eq_mod.help = Some("10-band graphic equalizer".to_string());
        eq_mod.config = vec![
            ModuleConfigItem::subcategory(VlcConfigSubcat::AudioAfilter),
            ModuleConfigItem::section("Presets"),
            ModuleConfigItem::option(
                ConfigItemType::String,
                "equalizer-preset",
                "Equalizer preset",
                VlcValue::String("flat".to_string()),
            ),
            ModuleConfigItem::option(
                ConfigItemType::Key,
                "key-eq-toggle",
                "Toggle EQ",
                VlcValue::String("Ctrl+E".to_string()),
            ),
            ModuleConfigItem::option(
                ConfigItemType::Key,
                "key-eq-second",
                "Ignored second hotkey",
                VlcValue::String("Ctrl+Shift+E".to_string()),
            ),
        ];

        let empty_mod = ModuleDescriptor::new("dummy", "Dummy", "Dummy module", false);
        (main_mod, vec![eq_mod, empty_mod])
    }

    #[test]
    fn builds_canonical_tree_and_skips_hidden_or_empty() {
        let (main_mod, plugins) = sample_modules();
        let tree = PrefsTree::new(main_mod, &plugins).expect("valid tree");

        // Interface comes before Audio in canonical order; Hidden is omitted.
        assert_eq!(tree.top_level_item_count(), 2);
        assert_eq!(
            tree.top_level_item(0).expect("interface").cat_id,
            VlcConfigCat::Interface
        );
        assert_eq!(
            tree.top_level_item(1).expect("audio").cat_id,
            VlcConfigCat::Audio
        );

        // General subcategory resolves to the category node itself.
        let audio_cat = tree.find_cat_item(VlcConfigCat::Audio).expect("audio cat");
        let audio_general = tree
            .find_subcat_item(VlcConfigSubcat::AudioGeneral)
            .expect("audio general");
        assert_eq!(audio_cat.name, audio_general.name);

        // Equalizer plugin is placed under Audio -> Filters; dummy plugin is omitted.
        let afilter = tree
            .find_subcat_item(VlcConfigSubcat::AudioAfilter)
            .expect("afilter subcat");
        assert_eq!(afilter.child_count(), 1);
        assert_eq!(
            afilter.child(0).expect("eq").module_name.as_deref(),
            Some("equalizer")
        );
    }

    #[test]
    fn filters_by_option_text_and_loaded_status() {
        let (main_mod, plugins) = sample_modules();
        let mut tree = PrefsTree::new(main_mod, &plugins).expect("valid tree");

        let mut loaded = HashSet::new();
        loaded.insert("equalizer".to_string());

        // Case-insensitive search matching plugin option text keeps parent chain visible.
        tree.filter("PRESET", &loaded);
        assert!(!tree.find_cat_item(VlcConfigCat::Audio).unwrap().hidden);
        assert!(tree.find_cat_item(VlcConfigCat::Interface).unwrap().hidden);

        // Show only loaded hides core-only Interface branch while keeping equalizer branch.
        tree.set_loaded_only(true, &loaded);
        assert!(tree.loaded_only());
        assert!(tree.find_cat_item(VlcConfigCat::Interface).unwrap().hidden);
        let eq = tree
            .find_subcat_item(VlcConfigSubcat::AudioAfilter)
            .unwrap()
            .child(0)
            .unwrap();
        assert!(eq.module_is_loaded);
        assert!(!eq.hidden);
    }

    #[test]
    fn builds_panel_sections_single_hotkey_and_applies_edits() {
        let (main_mod, plugins) = sample_modules();
        let mut tree = PrefsTree::new(main_mod, &plugins).expect("valid tree");

        {
            let audio_cat = tree.top_level_item_mut(1).expect("audio");
            let afilter = audio_cat.child_mut(0).expect("afilter");
            let eq_item = afilter.child_mut(0).expect("eq");
            let panel = eq_item.ensure_panel();

            assert_eq!(panel.heading, "Equalizer with 10 bands");
            assert_eq!(panel.sections, vec!["Presets"]);
            // Only one CONFIG_ITEM_KEY control is allowed per panel.
            assert_eq!(panel.controls.len(), 2);
            assert_eq!(panel.controls[0].option_name, "equalizer-preset");
            assert_eq!(panel.controls[1].option_name, "key-eq-toggle");

            panel.controls[0].set_pending(VlcValue::String("rock".to_string()));
            assert!(panel.controls[0].dirty);
        }

        tree.apply_all();

        let eq_item = tree
            .find_subcat_item(VlcConfigSubcat::AudioAfilter)
            .unwrap()
            .child(0)
            .unwrap();
        let panel = eq_item.panel.as_ref().unwrap();
        assert!(!panel.controls[0].dirty);
        assert_eq!(
            panel.controls[0].applied_value,
            VlcValue::String("rock".to_string())
        );
    }
}
