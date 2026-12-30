//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/prefs.m`
//! (and its companion interface in `modules/gui/macosx/preferences/prefs.h`).
//!
//! Copyright (C) 2002-2018 VLC authors and VideoLAN
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! This module models the macOS advanced preferences dialog controller (`VLCPrefs`),
//! the flipped container view (`VLCFlippedView`), and the hierarchical configuration
//! tree (`VLCTreeItem`, `VLCTreeMainItem`, `VLCTreeBranchItem`, `VLCTreeLeafItem`)
//! along with widget layout positioning, change application, and view reset logic.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Left horizontal margin (in points) for preference widgets inside the scroll document view.
pub const LEFT_MARGIN: i32 = 18;
/// Right horizontal margin (in points) for preference widgets inside the scroll document view.
pub const RIGHT_MARGIN: i32 = 18;

/// Minimum divider coordinate for the preferences split view (`constrainMinCoordinate`).
pub const SPLIT_VIEW_MIN_COORD: f64 = 100.0;
/// Maximum divider coordinate for the preferences split view (`constrainMaxCoordinate`).
pub const SPLIT_VIEW_MAX_COORD: f64 = 300.0;

/// Vertical content height reduction applied when laying out the scroll document view.
pub const SCROLL_VIEW_HEIGHT_ADJUST: f64 = 4.0;
/// Initial Y cursor offset used during vertical widget layout.
pub const INITIAL_LAYOUT_Y_POS: i32 = -2;

/// Notification posted when configuration changes are saved.
pub const VLC_CONFIGURATION_CHANGED_NOTIFICATION: &str = "VLCConfigurationChangedNotification";
/// Window nib name for the macOS advanced preferences window.
pub const PREFS_WINDOW_NIB_NAME: &str = "Preferences";

/// Configuration hint and item type constants mirroring `include/vlc_plugin.h`.
pub mod config_type {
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

    /// Returns `true` if `item_type` represents a proper configuration option (`CONFIG_ITEM(x)`).
    pub const fn is_config_item(item_type: u8) -> bool {
        (item_type & !0x0F) != 0
    }
}

/// Top-level VLC configuration category (`enum vlc_config_cat`).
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

/// Preferred display order of top-level categories (`categories_array` in `src/config/cat.c`).
pub const PREFERRED_CATEGORY_ORDER: [VlcConfigCat; 7] = [
    VlcConfigCat::Playlist,
    VlcConfigCat::Interface,
    VlcConfigCat::Audio,
    VlcConfigCat::Video,
    VlcConfigCat::Input,
    VlcConfigCat::Sout,
    VlcConfigCat::Advanced,
];

impl VlcConfigCat {
    /// Returns the general subcategory associated with this category (`vlc_config_cat_GetGeneralSubcat`).
    pub const fn general_subcat(self) -> VlcConfigSubcat {
        match self {
            Self::Playlist => VlcConfigSubcat::PlaylistGeneral,
            Self::Interface => VlcConfigSubcat::InterfaceGeneral,
            Self::Audio => VlcConfigSubcat::AudioGeneral,
            Self::Video => VlcConfigSubcat::VideoGeneral,
            Self::Input => VlcConfigSubcat::InputGeneral,
            Self::Sout => VlcConfigSubcat::SoutGeneral,
            Self::Advanced => VlcConfigSubcat::AdvancedMisc,
            Self::Hidden => VlcConfigSubcat::Hidden,
            Self::Unknown => VlcConfigSubcat::Unknown,
        }
    }

    /// Returns the display name of this category (`vlc_config_cat_GetName`), or `None` if hidden/unknown.
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::Hidden | Self::Unknown => None,
            _ => self.general_subcat().name(),
        }
    }

    /// Returns the help text of this category (`vlc_config_cat_GetHelp`).
    pub const fn help(self) -> Option<&'static str> {
        match self {
            Self::Playlist => Some(
                "Settings related to play queue behaviour (e.g. playback mode) and to modules \
                 that automatically add items to the play queue (\"service discovery\" modules).",
            ),
            Self::Interface => Some("Settings for VLC's interfaces"),
            Self::Audio => Some("Audio settings"),
            Self::Video => Some("Video settings"),
            Self::Input => Some("Settings for input, demultiplexing, decoding and encoding"),
            Self::Sout => Some(
                "Stream output settings are used when acting as a streaming server or when saving incoming streams.",
            ),
            Self::Advanced => Some("Advanced settings. Use with care..."),
            Self::Hidden | Self::Unknown => None,
        }
    }
}

/// VLC configuration subcategory (`enum vlc_config_subcat`).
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
    /// Converts a raw integer value (e.g. from `module_config_t.value.i`) to `VlcConfigSubcat`.
    pub const fn from_i64(raw: i64) -> Self {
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

    /// Returns the parent category (`vlc_config_cat_FromSubcat`).
    pub const fn cat(self) -> VlcConfigCat {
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

    /// Returns `true` if this subcategory is the "general" subcategory of its parent category.
    pub const fn is_general(self) -> bool {
        if matches!(self, Self::Unknown) {
            return false;
        }
        let parent = self.cat();
        let general = parent.general_subcat();
        (self as i32) == (general as i32)
    }

    /// Returns the human-readable name for this subcategory (`vlc_config_subcat_GetName`).
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::Hidden | Self::Unknown => None,
            Self::PlaylistGeneral => Some("Play Queue"),
            Self::PlaylistExport => Some("Export"),
            Self::PlaylistSd => Some("Services discovery"),
            Self::InterfaceGeneral => Some("Interface"),
            Self::InterfaceControl => Some("Control interfaces"),
            Self::InterfaceHotkeys => Some("Hotkeys settings"),
            Self::InterfaceMain => Some("Main interfaces"),
            Self::AudioGeneral => Some("Audio"),
            Self::AudioResampler => Some("Audio resampler"),
            Self::AudioAfilter => Some("Filters"),
            Self::AudioAout => Some("Output modules"),
            Self::AudioVisual => Some("Visualizations"),
            Self::VideoGeneral => Some("Video"),
            Self::VideoVfilter => Some("Filters"),
            Self::VideoVout => Some("Output modules"),
            Self::VideoSplitter => Some("Splitters"),
            Self::VideoSubpic => Some("Subtitles / OSD"),
            Self::InputGeneral => Some("Input / Codecs"),
            Self::InputAccess => Some("Access modules"),
            Self::InputAcodec => Some("Audio codecs"),
            Self::InputDemux => Some("Demuxers"),
            Self::InputStreamFilter => Some("Stream filters"),
            Self::InputScodec => Some("Subtitle codecs"),
            Self::InputVcodec => Some("Video codecs"),
            Self::SoutGeneral => Some("Stream output"),
            Self::SoutAco => Some("Access output"),
            Self::SoutMux => Some("Muxers"),
            Self::SoutPacketizer => Some("Packetizers"),
            Self::SoutRenderer => Some("Renderers"),
            Self::SoutStream => Some("Sout stream"),
            Self::SoutVod => Some("VOD"),
            Self::AdvancedMisc => Some("Advanced"),
            Self::AdvancedNetwork => Some("Network"),
        }
    }
}

/// Branch discriminant (`enum VLCTreeBranchType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VlcTreeBranchType {
    CategoryBranch = 0,
    SubcategoryBranch = 1,
    PluginBranch = 2,
}

/// 2D rectangle matching `NSRect` layout geometry used by `VLCTreeItem::showView`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl VlcRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Flipped NSView equivalent (`VLCFlippedView`) where `is_flipped()` is always `true`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcFlippedView {
    pub frame: VlcRect,
    pub autoresizing_mask: u32,
    pub subview_count: usize,
}

impl VlcFlippedView {
    /// Creates a new flipped view with the given frame.
    pub fn with_frame(frame: VlcRect) -> Self {
        Self {
            frame,
            autoresizing_mask: 0,
            subview_count: 0,
        }
    }

    /// Mirrors `-[VLCFlippedView isFlipped]` returning `YES`.
    pub const fn is_flipped(&self) -> bool {
        true
    }

    /// Adds a subview reference count (used during layout).
    pub fn add_subview(&mut self) {
        self.subview_count += 1;
    }
}

/// Representation of a single `module_config_t` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfigItem {
    pub item_type: u8,
    pub name: String,
    pub text: String,
    pub longtext: String,
    pub value: VlcValue,
    pub orig: VlcValue,
    pub min: Option<VlcValue>,
    pub max: Option<VlcValue>,
    pub has_list: bool,
}

impl ModuleConfigItem {
    /// Creates a subcategory hint entry (`CONFIG_SUBCATEGORY`).
    pub fn subcategory_hint(subcat: VlcConfigSubcat) -> Self {
        Self {
            item_type: config_type::CONFIG_SUBCATEGORY,
            name: String::new(),
            text: String::new(),
            longtext: String::new(),
            value: VlcValue::Int(subcat as i32 as i64),
            orig: VlcValue::Int(subcat as i32 as i64),
            min: None,
            max: None,
            has_list: false,
        }
    }

    /// Creates a typed configuration item.
    pub fn option(
        item_type: u8,
        name: impl Into<String>,
        text: impl Into<String>,
        value: VlcValue,
    ) -> Self {
        Self {
            item_type,
            name: name.into(),
            text: text.into(),
            longtext: String::new(),
            orig: value.clone(),
            value,
            min: None,
            max: None,
            has_list: false,
        }
    }
}

/// Representation of a VLC module (`module_t`) with its configuration list.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcModule {
    pub name: String,
    pub is_main: bool,
    pub configs: Vec<ModuleConfigItem>,
}

impl VlcModule {
    pub fn new(name: impl Into<String>, is_main: bool, configs: Vec<ModuleConfigItem>) -> Self {
        Self {
            name: name.into(),
            is_main,
            configs,
        }
    }
}

/// Abstraction over VLC's global configuration store (`config_Put*` / `config_SaveConfigFile` / `config_ResetAll`).
pub trait ConfigStore {
    fn put_value(&mut self, name: &str, value: VlcValue) -> VlcResult<()>;
    fn get_value(&self, name: &str) -> Option<&VlcValue>;
    fn save_config_file(&mut self) -> VlcResult<()>;
    fn reset_all(&mut self) -> VlcResult<()>;
}

/// Simple in-memory implementation of [`ConfigStore`] useful for standalone operation and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryConfigStore {
    pub values: HashMap<String, VlcValue>,
    pub defaults: HashMap<String, VlcValue>,
    pub saved_snapshots: usize,
}

impl InMemoryConfigStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_default(&mut self, name: impl Into<String>, default_val: VlcValue) {
        let key = name.into();
        self.values.insert(key.clone(), default_val.clone());
        self.defaults.insert(key, default_val);
    }
}

impl ConfigStore for InMemoryConfigStore {
    fn put_value(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("empty config item name".to_string()));
        }
        self.values.insert(name.to_string(), value);
        Ok(())
    }

    fn get_value(&self, name: &str) -> Option<&VlcValue> {
        self.values.get(name)
    }

    fn save_config_file(&mut self) -> VlcResult<()> {
        self.saved_snapshots += 1;
        Ok(())
    }

    fn reset_all(&mut self) -> VlcResult<()> {
        for (k, v) in &self.defaults {
            self.values.insert(k.clone(), v.clone());
        }
        Ok(())
    }
}

/// Individual preference control widget (`VLCConfigControl`) managed inside a tree item's view.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcConfigControl {
    pub item: ModuleConfigItem,
    pub view_type: i32,
    pub label_size: i32,
    pub frame: VlcRect,
    pub aligned_x: i32,
    pub current_value: VlcValue,
    pub autoresizing_mask: u32,
}

impl VlcConfigControl {
    /// Creates a new widget control for `item`, mirroring `[VLCConfigControl newControl:withView:]`.
    /// Returns `None` for non-widget hint types.
    pub fn new_control(item: &ModuleConfigItem) -> Option<Self> {
        if !config_type::is_config_item(item.item_type)
            && item.item_type != config_type::CONFIG_SECTION
        {
            return None;
        }
        let view_type = item.item_type as i32;
        let label_len = if item.text.is_empty() {
            item.name.len()
        } else {
            item.text.len()
        };
        let label_size = (label_len as i32).saturating_mul(7).max(40);
        let default_height = match item.item_type {
            config_type::CONFIG_SECTION => 24.0,
            config_type::CONFIG_ITEM_BOOL => 18.0,
            _ => 22.0,
        };
        Some(Self {
            item: item.clone(),
            view_type,
            label_size,
            frame: VlcRect::new(0.0, 0.0, 0.0, default_height),
            aligned_x: 0,
            current_value: item.value.clone(),
            autoresizing_mask: 0,
        })
    }

    /// Mirrors `[VLCConfigControl calcVerticalMargin:lastItem:]` for spacing between consecutive widgets.
    pub const fn calc_vertical_margin(cur_item: i32, last_item: i32) -> i32 {
        use config_type::*;
        let cur = cur_item as u8;
        let last = last_item as u8;
        match cur {
            CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => match last {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => 8,
                CONFIG_ITEM_MODULE => 4,
                CONFIG_ITEM_INTEGER | CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_KEY => 6,
                CONFIG_ITEM_MODULE_LIST => 8,
                _ => 20,
            },
            CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => match last {
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 13,
                CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE | CONFIG_ITEM_MODULE => 9,
                CONFIG_ITEM_INTEGER => 10,
                _ => 20,
            },
            CONFIG_ITEM_INTEGER | CONFIG_ITEM_BOOL => match last {
                CONFIG_ITEM_INTEGER | CONFIG_ITEM_BOOL => 7,
                CONFIG_ITEM_STRING | CONFIG_ITEM_PASSWORD => 8,
                _ => 12,
            },
            CONFIG_SECTION => 16,
            _ => 10,
        }
    }

    pub fn set_y_pos(&mut self, y_pos: i32) {
        self.frame.y = y_pos as f64;
    }

    pub fn align_with_x_position(&mut self, x_pos: i32) {
        self.aligned_x = x_pos;
    }

    /// Applies the widget's pending value to the backing configuration item and store.
    pub fn apply_changes(&mut self, store: &mut dyn ConfigStore) -> VlcResult<()> {
        self.item.value = self.current_value.clone();
        if !self.item.name.is_empty() {
            store.put_value(&self.item.name, self.current_value.clone())?;
        }
        Ok(())
    }

    /// Resets the widget's displayed value back to the configuration item's stored value.
    pub fn reset_values(&mut self) {
        self.current_value = self.item.value.clone();
    }
}

/// Individual option leaf (`VLCTreeLeafItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTreeLeafItem {
    pub name: String,
    pub config_item: ModuleConfigItem,
}

impl VlcTreeLeafItem {
    /// Mirrors `+[VLCTreeLeafItem newTreeLeaf:]`.
    pub fn new(config_item: ModuleConfigItem) -> Self {
        Self {
            name: config_item.name.clone(),
            config_item,
        }
    }
}

/// Branch item in the preferences tree (`VLCTreeBranchItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTreeBranchItem {
    pub name: String,
    pub branch_type: VlcTreeBranchType,
    pub category: VlcConfigCat,
    pub subcategory: VlcConfigSubcat,
    pub config_items: Vec<ModuleConfigItem>,
    pub children: Vec<VlcTreeBranchItem>,
    pub options: Vec<VlcTreeLeafItem>,
    pub subviews: Option<Vec<VlcConfigControl>>,
}

impl VlcTreeBranchItem {
    /// Mirrors `+[VLCTreeBranchItem newCategoryTreeBranch:]`.
    pub fn new_category(category: VlcConfigCat) -> Option<Self> {
        let name = category.name()?;
        Some(Self {
            name: name.to_string(),
            branch_type: VlcTreeBranchType::CategoryBranch,
            category,
            subcategory: VlcConfigSubcat::Unknown,
            config_items: Vec::new(),
            children: Vec::new(),
            options: Vec::new(),
            subviews: None,
        })
    }

    /// Mirrors `+[VLCTreeBranchItem newSubcategoryTreeBranch:]`.
    pub fn new_subcategory(subcategory: VlcConfigSubcat) -> Option<Self> {
        let name = subcategory.name()?;
        Some(Self {
            name: name.to_string(),
            branch_type: VlcTreeBranchType::SubcategoryBranch,
            category: VlcConfigCat::Unknown,
            subcategory,
            config_items: Vec::new(),
            children: Vec::new(),
            options: Vec::new(),
            subviews: None,
        })
    }

    /// Mirrors `+[VLCTreeBranchItem newPluginTreeBranch:]`.
    pub fn new_plugin(plugin: &VlcModule) -> Self {
        Self {
            name: plugin.name.clone(),
            branch_type: VlcTreeBranchType::PluginBranch,
            category: VlcConfigCat::Unknown,
            subcategory: VlcConfigSubcat::Unknown,
            config_items: plugin.configs.clone(),
            children: Vec::new(),
            options: Vec::new(),
            subviews: None,
        }
    }

    /// Finds the index of the child branch representing `subcategory`.
    pub fn child_index_representing_subcategory(
        &self,
        subcategory: VlcConfigSubcat,
    ) -> Option<usize> {
        self.children.iter().position(|item| {
            item.branch_type == VlcTreeBranchType::SubcategoryBranch
                && item.subcategory == subcategory
        })
    }

    /// Returns a reference to the child branch representing `subcategory`.
    pub fn child_representing_subcategory(
        &self,
        subcategory: VlcConfigSubcat,
    ) -> Option<&VlcTreeBranchItem> {
        self.child_index_representing_subcategory(subcategory)
            .map(|idx| &self.children[idx])
    }

    /// Returns a mutable reference to the child branch representing `subcategory`.
    pub fn child_representing_subcategory_mut(
        &mut self,
        subcategory: VlcConfigSubcat,
    ) -> Option<&mut VlcTreeBranchItem> {
        self.child_index_representing_subcategory(subcategory)
            .map(|idx| &mut self.children[idx])
    }

    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }

    pub fn child_at_index(&self, index: usize) -> Option<&VlcTreeBranchItem> {
        self.children.get(index)
    }

    /// Builds or refreshes the flipped view layout for this item (`-[VLCTreeItem showView]`).
    pub fn show_view(&mut self, content_bounds: VlcRect) -> (String, VlcFlippedView) {
        let mut s_vrc = content_bounds;
        s_vrc.height = (s_vrc.height - SCROLL_VIEW_HEIGHT_ADJUST).max(0.0);
        let mut view = VlcFlippedView::with_frame(s_vrc);

        if self.subviews.is_none() {
            let mut controls = Vec::with_capacity(self.options.len().min(10));
            for leaf in &self.options {
                if let Some(control) = VlcConfigControl::new_control(&leaf.config_item) {
                    controls.push(control);
                }
            }
            self.subviews = Some(controls);
        }

        let mut last_item: i32 = 0;
        let mut y_pos: i32 = INITIAL_LAYOUT_Y_POS;
        let mut max_label: i32 = 0;

        if let Some(subviews) = &mut self.subviews {
            for widget in subviews.iter() {
                if max_label < widget.label_size {
                    max_label = widget.label_size;
                }
            }

            let target_width = (view.frame.width - (LEFT_MARGIN + RIGHT_MARGIN) as f64).max(0.0);
            for widget in subviews.iter_mut() {
                let widget_type = widget.view_type;
                y_pos += VlcConfigControl::calc_vertical_margin(widget_type, last_item);
                widget.set_y_pos(y_pos);
                widget.frame.width = target_width;
                widget.align_with_x_position(max_label);
                y_pos += widget.frame.height as i32;
                last_item = widget_type;
                view.add_subview();
            }
        }

        view.frame.height = y_pos.max(0) as f64;
        (self.name.clone(), view)
    }

    /// Recursively applies changes in this node's widgets and all descendant nodes (`applyChanges`).
    pub fn apply_changes(&mut self, store: &mut dyn ConfigStore) -> VlcResult<()> {
        if let Some(subviews) = &mut self.subviews {
            for widget in subviews.iter_mut() {
                widget.apply_changes(store)?;
            }
        }
        for child in &mut self.children {
            child.apply_changes(store)?;
        }
        Ok(())
    }

    /// Recursively resets widget values in this node and all descendants (`resetView`).
    pub fn reset_view(&mut self) {
        if let Some(subviews) = &mut self.subviews {
            for widget in subviews.iter_mut() {
                widget.reset_values();
            }
        }
        for child in &mut self.children {
            child.reset_view();
        }
    }
}

impl fmt::Display for VlcTreeBranchItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcTreeBranchItem: name: {}, number of children {}",
            self.name,
            self.number_of_children()
        )
    }
}

/// Root preferences tree node (`VLCTreeMainItem`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcTreeMainItem {
    pub name: String,
    pub children: Vec<VlcTreeBranchItem>,
    pub options: Vec<VlcTreeLeafItem>,
    pub initialized: bool,
}

impl VlcTreeMainItem {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            children: Vec::new(),
            options: Vec::new(),
            initialized: false,
        }
    }

    /// Finds the index of the top-level category branch matching `category`.
    pub fn child_index_representing_category(&self, category: VlcConfigCat) -> Option<usize> {
        self.children.iter().position(|item| {
            item.branch_type == VlcTreeBranchType::CategoryBranch && item.category == category
        })
    }

    /// Mirrors `-[VLCTreeMainItem childRepresentingCategory:]`.
    pub fn child_representing_category(
        &self,
        category: VlcConfigCat,
    ) -> Option<&VlcTreeBranchItem> {
        self.child_index_representing_category(category)
            .map(|idx| &self.children[idx])
    }

    /// Mirrors `-[VLCTreeMainItem children]` incremental construction, category sorting,
    /// and alphabetical sorting of second/third level nodes.
    pub fn build_children(&mut self, modules: &[VlcModule]) -> &[VlcTreeBranchItem] {
        if self.initialized {
            return &self.children;
        }
        self.children.clear();

        for module in modules {
            let mut cat = VlcConfigCat::Unknown;
            let mut subcat = VlcConfigSubcat::Unknown;
            let mut subcat_is_general = false;
            let mut plugin_node_added = false;
            let mut pending_tree_node_creation = false;

            let mut cat_idx: Option<usize> = None;
            let mut subcat_idx: Option<usize> = None;
            let mut plugin_loc: Option<(usize, Option<usize>, usize)> = None;

            let mut plugin_item = if module.is_main {
                None
            } else {
                Some(VlcTreeBranchItem::new_plugin(module))
            };

            for cfg in &module.configs {
                if cfg.item_type == config_type::CONFIG_SUBCATEGORY {
                    let raw = match cfg.value {
                        VlcValue::Int(i) => i,
                        _ => 0,
                    };
                    subcat = VlcConfigSubcat::from_i64(raw);
                    cat = subcat.cat();
                    subcat_is_general = subcat.is_general();
                    pending_tree_node_creation = true;
                    continue;
                }

                if matches!(cat, VlcConfigCat::Hidden | VlcConfigCat::Unknown) {
                    continue;
                }

                if !config_type::is_config_item(cfg.item_type)
                    && cfg.item_type != config_type::CONFIG_SECTION
                {
                    continue;
                }

                let new_leaf = VlcTreeLeafItem::new(cfg.clone());

                if !plugin_node_added && pending_tree_node_creation {
                    let resolved_cat_idx = match self.child_index_representing_category(cat) {
                        Some(idx) => idx,
                        None => match VlcTreeBranchItem::new_category(cat) {
                            Some(branch) => {
                                self.children.push(branch);
                                self.children.len() - 1
                            }
                            None => continue,
                        },
                    };
                    cat_idx = Some(resolved_cat_idx);

                    if !subcat_is_general {
                        let resolved_subcat_idx = match self.children[resolved_cat_idx]
                            .child_index_representing_subcategory(subcat)
                        {
                            Some(idx) => idx,
                            None => match VlcTreeBranchItem::new_subcategory(subcat) {
                                Some(branch) => {
                                    self.children[resolved_cat_idx].children.push(branch);
                                    self.children[resolved_cat_idx].children.len() - 1
                                }
                                None => continue,
                            },
                        };
                        subcat_idx = Some(resolved_subcat_idx);
                    } else {
                        subcat_idx = None;
                    }

                    if !module.is_main {
                        if let Some(pi) = plugin_item.take() {
                            if subcat_is_general {
                                let p_idx = self.children[resolved_cat_idx].children.len();
                                self.children[resolved_cat_idx].children.push(pi);
                                plugin_loc = Some((resolved_cat_idx, None, p_idx));
                            } else if let Some(s_idx) = subcat_idx {
                                let p_idx =
                                    self.children[resolved_cat_idx].children[s_idx].children.len();
                                self.children[resolved_cat_idx].children[s_idx]
                                    .children
                                    .push(pi);
                                plugin_loc = Some((resolved_cat_idx, Some(s_idx), p_idx));
                            }
                            plugin_node_added = true;
                        }
                    }

                    pending_tree_node_creation = false;
                }

                if module.is_main && subcat_is_general {
                    if let Some(c_idx) = cat_idx {
                        self.children[c_idx].options.push(new_leaf);
                    }
                } else if module.is_main {
                    if let (Some(c_idx), Some(s_idx)) = (cat_idx, subcat_idx) {
                        self.children[c_idx].children[s_idx].options.push(new_leaf);
                    }
                } else if let Some(pi) = plugin_item.as_mut() {
                    // Fallback if plugin options appear before placement
                    pi.options.push(new_leaf);
                } else if let Some((c_idx, maybe_s_idx, p_idx)) = plugin_loc {
                    match maybe_s_idx {
                        None => self.children[c_idx].children[p_idx].options.push(new_leaf),
                        Some(s_idx) => self.children[c_idx].children[s_idx].children[p_idx]
                            .options
                            .push(new_leaf),
                    }
                }
            }
        }

        // Sort top-level category items into preferred order (`PREFERRED_CATEGORY_ORDER`).
        let mut index = 0usize;
        let children_count = self.children.len();
        for &target_cat in &PREFERRED_CATEGORY_ORDER {
            for j in index..children_count {
                if self.children[j].category == target_cat {
                    if j != index {
                        self.children.swap(j, index);
                    }
                    index += 1;
                    break;
                }
            }
        }

        // Sort second and third level nodes (mix of subcat and plugin nodes) alphabetically.
        for item_i in &mut self.children {
            item_i.children.sort_by(|a, b| a.name.cmp(&b.name));
            for item_j in &mut item_i.children {
                item_j.children.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }

        self.initialized = true;
        &self.children
    }

    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }

    pub fn child_at_index(&self, index: usize) -> Option<&VlcTreeBranchItem> {
        self.children.get(index)
    }

    pub fn apply_changes(&mut self, store: &mut dyn ConfigStore) -> VlcResult<()> {
        for child in &mut self.children {
            child.apply_changes(store)?;
        }
        Ok(())
    }

    pub fn reset_view(&mut self) {
        for child in &mut self.children {
            child.reset_view();
        }
    }
}

/// Pure-Rust controller mirroring `VLCPrefs` (`prefs.h` / `prefs.m`).
#[derive(Debug, Clone)]
pub struct VlcPrefs {
    pub root_tree_item: VlcTreeMainItem,
    pub empty_view: VlcFlippedView,
    pub document_view: VlcFlippedView,
    pub scroll_content_bounds: VlcRect,
    pub window_title: String,
    pub title_label: String,
    pub save_button_title: String,
    pub cancel_button_title: String,
    pub reset_button_title: String,
    pub show_basic_button_title: String,
    pub window_level: i64,
    pub window_visible: bool,
    pub selected_path: Option<Vec<usize>>,
    pub expanded_paths: Vec<Vec<usize>>,
    pub posted_notifications: Vec<String>,
    pub simple_prefs_requested: bool,
    pub reset_all_requested: bool,
    pub has_vertical_scroller: bool,
    pub draws_background: bool,
}

impl Default for VlcPrefs {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPrefs {
    /// Mirrors `-[VLCPrefs init]`.
    pub fn new() -> Self {
        let empty_view = VlcFlippedView::default();
        Self {
            root_tree_item: VlcTreeMainItem::new(),
            document_view: empty_view.clone(),
            empty_view,
            scroll_content_bounds: VlcRect::new(0.0, 0.0, 560.0, 420.0),
            window_title: String::new(),
            title_label: String::new(),
            save_button_title: String::new(),
            cancel_button_title: String::new(),
            reset_button_title: String::new(),
            show_basic_button_title: String::new(),
            window_level: 0,
            window_visible: false,
            selected_path: None,
            expanded_paths: Vec::new(),
            posted_notifications: Vec::new(),
            simple_prefs_requested: false,
            reset_all_requested: false,
            has_vertical_scroller: false,
            draws_background: true,
        }
    }

    /// Mirrors `-[VLCPrefs windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.window_title = "Preferences".to_string();
        self.save_button_title = "Save".to_string();
        self.cancel_button_title = "Cancel".to_string();
        self.reset_button_title = "Reset All".to_string();
        self.show_basic_button_title = "Show Basic".to_string();

        self.has_vertical_scroller = true;
        self.draws_background = false;
        self.document_view = self.empty_view.clone();

        if self.root_tree_item.number_of_children() > 0 {
            self.outline_view_selection_did_change(&[0]);
        }
    }

    /// Mirrors `-[VLCPrefs setTitle:]`.
    pub fn set_title(&mut self, title_name: impl Into<String>) {
        self.title_label = title_name.into();
    }

    /// Mirrors `-[VLCPrefs showPrefsWithLevel:]`.
    pub fn show_prefs_with_level(&mut self, window_level: i64) {
        self.window_level = window_level;
        self.window_visible = true;
        self.root_tree_item.reset_view();
    }

    /// Mirrors `-[VLCPrefs savePrefs:]`.
    pub fn save_prefs(&mut self, store: &mut dyn ConfigStore) -> VlcResult<()> {
        self.root_tree_item.apply_changes(store)?;
        store.save_config_file()?;
        self.posted_notifications
            .push(VLC_CONFIGURATION_CHANGED_NOTIFICATION.to_string());
        self.window_visible = false;
        Ok(())
    }

    /// Mirrors `-[VLCPrefs closePrefs:]`.
    pub fn close_prefs(&mut self) {
        self.window_visible = false;
    }

    /// Mirrors `-[VLCPrefs showSimplePrefs:]`.
    pub fn show_simple_prefs(&mut self) {
        self.window_visible = false;
        self.simple_prefs_requested = true;
    }

    /// Mirrors `-[VLCPrefs resetPrefs:]`.
    pub fn reset_prefs(&mut self, store: &mut dyn ConfigStore) -> VlcResult<()> {
        self.reset_all_requested = true;
        store.reset_all()?;
        self.root_tree_item.reset_view();
        Ok(())
    }

    /// Populates the tree from the supplied module descriptors.
    pub fn load_config_tree(&mut self, modules: &[VlcModule]) {
        self.root_tree_item.initialized = false;
        self.root_tree_item.build_children(modules);
    }

    fn resolve_branch_mut(&mut self, path: &[usize]) -> Option<&mut VlcTreeBranchItem> {
        let (&first, rest) = path.split_first()?;
        let mut current = self.root_tree_item.children.get_mut(first)?;
        for &idx in rest {
            current = current.children.get_mut(idx)?;
        }
        Some(current)
    }

    fn resolve_branch(&self, path: &[usize]) -> Option<&VlcTreeBranchItem> {
        let (&first, rest) = path.split_first()?;
        let mut current = self.root_tree_item.children.get(first)?;
        for &idx in rest {
            current = current.children.get(idx)?;
        }
        Some(current)
    }

    /// Mirrors `-[VLCPrefs outlineViewSelectionDidChange:]`.
    pub fn outline_view_selection_did_change(&mut self, path: &[usize]) -> bool {
        let bounds = self.scroll_content_bounds;
        let Some(item) = self.resolve_branch_mut(path) else {
            return false;
        };
        let (title, doc_view) = item.show_view(bounds);
        self.set_title(title);
        self.document_view = doc_view;
        self.selected_path = Some(path.to_vec());
        if !self.expanded_paths.iter().any(|p| p.as_slice() == path) {
            self.expanded_paths.push(path.to_vec());
        }
        true
    }

    /// Mirrors `outlineView:numberOfChildrenOfItem:`.
    pub fn outline_view_number_of_children(&self, path: Option<&[usize]>) -> usize {
        match path {
            None | Some([]) => self.root_tree_item.number_of_children(),
            Some(p) => self
                .resolve_branch(p)
                .map_or(0, |b| b.number_of_children()),
        }
    }

    /// Mirrors `outlineView:isItemExpandable:`.
    pub fn outline_view_is_item_expandable(&self, path: Option<&[usize]>) -> bool {
        self.outline_view_number_of_children(path) > 0
    }

    /// Mirrors `outlineView:child:ofItem:`.
    pub fn outline_view_child(
        &self,
        path: Option<&[usize]>,
        index: usize,
    ) -> Option<&VlcTreeBranchItem> {
        match path {
            None | Some([]) => self.root_tree_item.child_at_index(index),
            Some(p) => self
                .resolve_branch(p)
                .and_then(|b| b.child_at_index(index)),
        }
    }

    /// Mirrors `outlineView:objectValueForTableColumn:byItem:`.
    pub fn outline_view_object_value(&self, path: Option<&[usize]>) -> &str {
        match path {
            None | Some([]) => "",
            Some(p) => self.resolve_branch(p).map_or("", |b| b.name.as_str()),
        }
    }

    /// Mirrors `splitView:constrainMaxCoordinate:ofSubviewAt:`.
    pub const fn split_view_constrain_max_coordinate(
        &self,
        _proposed_max: f64,
        _divider_index: usize,
    ) -> f64 {
        SPLIT_VIEW_MAX_COORD
    }

    /// Mirrors `splitView:constrainMinCoordinate:ofSubviewAt:`.
    pub const fn split_view_constrain_min_coordinate(
        &self,
        _proposed_min: f64,
        _divider_index: usize,
    ) -> f64 {
        SPLIT_VIEW_MIN_COORD
    }

    /// Mirrors `splitView:canCollapseSubview:`.
    pub const fn split_view_can_collapse_subview(&self, _subview_index: usize) -> bool {
        false
    }

    /// Mirrors `splitView:shouldAdjustSizeOfSubview:`.
    pub const fn split_view_should_adjust_size_of_subview(&self, subview_index: usize) -> bool {
        subview_index != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_modules() -> Vec<VlcModule> {
        vec![
            VlcModule::new(
                "main",
                true,
                vec![
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::VideoGeneral),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_BOOL,
                        "fullscreen",
                        "Fullscreen",
                        VlcValue::Bool(false),
                    ),
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::VideoVfilter),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_STRING,
                        "video-filter",
                        "Video filter module",
                        VlcValue::String("deinterlace".to_string()),
                    ),
                    // Hidden category items must be skipped
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::Hidden),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_INTEGER,
                        "hidden-opt",
                        "Hidden",
                        VlcValue::Int(42),
                    ),
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::PlaylistGeneral),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_BOOL,
                        "random",
                        "Random",
                        VlcValue::Bool(true),
                    ),
                ],
            ),
            VlcModule::new(
                "zeta_filter",
                false,
                vec![
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::VideoVfilter),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_INTEGER,
                        "zeta-strength",
                        "Zeta strength",
                        VlcValue::Int(5),
                    ),
                ],
            ),
            VlcModule::new(
                "alpha_filter",
                false,
                vec![
                    ModuleConfigItem::subcategory_hint(VlcConfigSubcat::VideoVfilter),
                    ModuleConfigItem::option(
                        config_type::CONFIG_ITEM_INTEGER,
                        "alpha-strength",
                        "Alpha strength",
                        VlcValue::Int(3),
                    ),
                ],
            ),
        ]
    }

    #[test]
    fn tree_builds_category_order_and_sorts_subnodes() {
        let mut root = VlcTreeMainItem::new();
        let cats = root.build_children(&sample_modules());

        // Playlist comes before Video in PREFERRED_CATEGORY_ORDER even though Video appeared first.
        assert_eq!(cats.len(), 2);
        assert_eq!(cats[0].category, VlcConfigCat::Playlist);
        assert_eq!(cats[1].category, VlcConfigCat::Video);

        // Hidden items were filtered out; general video option sits directly on CategoryBranch.
        assert_eq!(cats[1].options.len(), 1);
        assert_eq!(cats[1].options[0].name, "fullscreen");

        // Second-level subcategory node has plugin children sorted alphabetically: alpha_filter then zeta_filter.
        assert_eq!(cats[1].children.len(), 1);
        let vfilter_subcat = &cats[1].children[0];
        assert_eq!(vfilter_subcat.subcategory, VlcConfigSubcat::VideoVfilter);
        assert_eq!(vfilter_subcat.options.len(), 1);
        assert_eq!(vfilter_subcat.children.len(), 2);
        assert_eq!(vfilter_subcat.children[0].name, "alpha_filter");
        assert_eq!(vfilter_subcat.children[1].name, "zeta_filter");
    }

    #[test]
    fn prefs_selection_layout_save_and_reset_flow() {
        let mut prefs = VlcPrefs::new();
        prefs.load_config_tree(&sample_modules());
        prefs.window_did_load();

        assert_eq!(prefs.window_title, "Preferences");
        assert_eq!(prefs.save_button_title, "Save");
        assert_eq!(prefs.selected_path, Some(vec![0]));
        assert_eq!(prefs.title_label, "Play Queue");

        // Select Video -> Filters -> alpha_filter: path [1, 0, 0]
        assert!(prefs.outline_view_selection_did_change(&[1, 0, 0]));
        assert_eq!(prefs.title_label, "alpha_filter");
        assert!(prefs.document_view.is_flipped());
        assert_eq!(prefs.document_view.subview_count, 1);

        // Mutate the widget value and save
        let branch = &mut prefs.root_tree_item.children[1].children[0].children[0];
        branch.subviews.as_mut().unwrap()[0].current_value = VlcValue::Int(99);

        let mut store = InMemoryConfigStore::new();
        store.register_default("alpha-strength", VlcValue::Int(3));
        prefs.show_prefs_with_level(5);
        assert!(prefs.window_visible);

        // show_prefs_with_level calls reset_view(), resetting pending widget back to item.value (3)
        assert_eq!(
            prefs.root_tree_item.children[1].children[0].children[0]
                .subviews
                .as_ref()
                .unwrap()[0]
                .current_value,
            VlcValue::Int(3)
        );

        // Now modify again and save
        prefs.root_tree_item.children[1].children[0].children[0]
            .subviews
            .as_mut()
            .unwrap()[0]
            .current_value = VlcValue::Int(77);
        prefs.save_prefs(&mut store).unwrap();
        assert!(!prefs.window_visible);
        assert_eq!(store.get_value("alpha-strength"), Some(&VlcValue::Int(77)));
        assert_eq!(store.saved_snapshots, 1);
        assert_eq!(
            prefs.posted_notifications,
            vec![VLC_CONFIGURATION_CHANGED_NOTIFICATION.to_string()]
        );
    }

    #[test]
    fn split_view_constraints_and_outline_datasource() {
        let mut prefs = VlcPrefs::new();
        prefs.load_config_tree(&sample_modules());

        assert_eq!(prefs.split_view_constrain_min_coordinate(10.0, 0), 100.0);
        assert_eq!(prefs.split_view_constrain_max_coordinate(999.0, 0), 300.0);
        assert!(!prefs.split_view_can_collapse_subview(0));
        assert!(!prefs.split_view_should_adjust_size_of_subview(0));
        assert!(prefs.split_view_should_adjust_size_of_subview(1));

        assert_eq!(prefs.outline_view_number_of_children(None), 2);
        assert!(prefs.outline_view_is_item_expandable(None));
        assert_eq!(prefs.outline_view_object_value(None), "");
        assert_eq!(prefs.outline_view_object_value(Some(&[1])), "Video");
        assert_eq!(
            prefs.outline_view_child(Some(&[1, 0]), 1).map(|c| c.name.as_str()),
            Some("zeta_filter")
        );
    }
}
