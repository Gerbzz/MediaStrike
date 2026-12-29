//! Pure-Rust port of `videolan/vlc` `include/vlc_plugin.h` (plugin/module & config macros).
//!
//! Upstream source: `include/vlc_plugin.h`
//! Copyright (C) 2001-2006 VLC authors and VideoLAN
//! Copyright (C) 2007-2009 Rémi Denis-Courmont
//! Authors: Samuel Hocevar <sam@zoy.org>
//!
//! Licensed under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Current plugin ABI version string (`VLC_API_VERSION_STRING`).
///
/// Must match upstream `include/vlc_plugin.h` and `src/rust/vlcrs-macros/module.rs`.
pub const VLC_API_VERSION_STRING: &str = "4.0.6";

/// Default VideoLAN copyright notice (`VLC_COPYRIGHT_VIDEOLAN`).
pub const VLC_COPYRIGHT_VIDEOLAN: &str = "Copyright (C) the VideoLAN VLC media player developers";

/// LGPL-2.1-or-later license string (`VLC_LICENSE_LGPL_2_1_PLUS`).
pub const VLC_LICENSE_LGPL_2_1_PLUS: &str =
    "Licensed under the terms of the GNU Lesser General Public License, version 2.1 or later.";

/// GPL-2.0-or-later license string (`VLC_LICENSE_GPL_2_PLUS`).
pub const VLC_LICENSE_GPL_2_PLUS: &str =
    "Licensed under the terms of the GNU General Public License, version 2 or later.";

/// Default internal module copyright (`VLC_MODULE_COPYRIGHT`).
pub const VLC_MODULE_COPYRIGHT: &str = VLC_COPYRIGHT_VIDEOLAN;

/// Default internal module license (`VLC_MODULE_LICENSE`).
pub const VLC_MODULE_LICENSE: &str = VLC_LICENSE_LGPL_2_1_PLUS;

// ---------------------------------------------------------------------------
// Module & config property opcodes (`enum vlc_module_properties`)
// ---------------------------------------------------------------------------

pub const VLC_MODULE_CREATE: i32 = 0;
pub const VLC_CONFIG_CREATE: i32 = 1;

pub const VLC_MODULE_CPU_REQUIREMENT: i32 = 0x100;
pub const VLC_MODULE_SHORTCUT: i32 = 0x101;
pub const VLC_MODULE_CAPABILITY: i32 = 0x102;
pub const VLC_MODULE_SCORE: i32 = 0x103;
pub const VLC_MODULE_CB_OPEN: i32 = 0x104;
pub const VLC_MODULE_CB_CLOSE: i32 = 0x105;
pub const VLC_MODULE_NO_UNLOAD: i32 = 0x106;
pub const VLC_MODULE_NAME: i32 = 0x107;
pub const VLC_MODULE_SHORTNAME: i32 = 0x108;
pub const VLC_MODULE_DESCRIPTION: i32 = 0x109;
pub const VLC_MODULE_HELP: i32 = 0x10A;
pub const VLC_MODULE_TEXTDOMAIN: i32 = 0x10B;
pub const VLC_MODULE_HELP_HTML: i32 = 0x10C;

pub const VLC_CONFIG_NAME: i32 = 0x1000;
pub const VLC_CONFIG_VALUE: i32 = 0x1001;
pub const VLC_CONFIG_RANGE: i32 = 0x1002;
pub const VLC_CONFIG_ADVANCED_RESERVED: i32 = 0x1003;
pub const VLC_CONFIG_VOLATILE: i32 = 0x1004;
pub const VLC_CONFIG_PERSISTENT_OBSOLETE: i32 = 0x1005;
pub const VLC_CONFIG_PRIVATE: i32 = 0x1006;
pub const VLC_CONFIG_REMOVED: i32 = 0x1007;
pub const VLC_CONFIG_CAPABILITY: i32 = 0x1008;
pub const VLC_CONFIG_SHORTCUT: i32 = 0x1009;
pub const VLC_CONFIG_OLDNAME_OBSOLETE: i32 = 0x100A;
pub const VLC_CONFIG_SAFE: i32 = 0x100B;
pub const VLC_CONFIG_DESC: i32 = 0x100C;
pub const VLC_CONFIG_LIST_OBSOLETE: i32 = 0x100D;
pub const VLC_CONFIG_ADD_ACTION_OBSOLETE: i32 = 0x100E;
pub const VLC_CONFIG_LIST: i32 = 0x100F;
pub const VLC_CONFIG_LIST_CB_OBSOLETE: i32 = 0x1010;

/// Strongly-typed property opcode matching `enum vlc_module_properties`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcModuleProperty {
    ModuleCreate = VLC_MODULE_CREATE,
    ConfigCreate = VLC_CONFIG_CREATE,

    ModuleCpuRequirement = VLC_MODULE_CPU_REQUIREMENT,
    ModuleShortcut = VLC_MODULE_SHORTCUT,
    ModuleCapability = VLC_MODULE_CAPABILITY,
    ModuleScore = VLC_MODULE_SCORE,
    ModuleCbOpen = VLC_MODULE_CB_OPEN,
    ModuleCbClose = VLC_MODULE_CB_CLOSE,
    ModuleNoUnload = VLC_MODULE_NO_UNLOAD,
    ModuleName = VLC_MODULE_NAME,
    ModuleShortname = VLC_MODULE_SHORTNAME,
    ModuleDescription = VLC_MODULE_DESCRIPTION,
    ModuleHelp = VLC_MODULE_HELP,
    ModuleTextdomain = VLC_MODULE_TEXTDOMAIN,
    ModuleHelpHtml = VLC_MODULE_HELP_HTML,

    ConfigName = VLC_CONFIG_NAME,
    ConfigValue = VLC_CONFIG_VALUE,
    ConfigRange = VLC_CONFIG_RANGE,
    ConfigAdvancedReserved = VLC_CONFIG_ADVANCED_RESERVED,
    ConfigVolatile = VLC_CONFIG_VOLATILE,
    ConfigPersistentObsolete = VLC_CONFIG_PERSISTENT_OBSOLETE,
    ConfigPrivate = VLC_CONFIG_PRIVATE,
    ConfigRemoved = VLC_CONFIG_REMOVED,
    ConfigCapability = VLC_CONFIG_CAPABILITY,
    ConfigShortcut = VLC_CONFIG_SHORTCUT,
    ConfigOldnameObsolete = VLC_CONFIG_OLDNAME_OBSOLETE,
    ConfigSafe = VLC_CONFIG_SAFE,
    ConfigDesc = VLC_CONFIG_DESC,
    ConfigListObsolete = VLC_CONFIG_LIST_OBSOLETE,
    ConfigAddActionObsolete = VLC_CONFIG_ADD_ACTION_OBSOLETE,
    ConfigList = VLC_CONFIG_LIST,
    ConfigListCbObsolete = VLC_CONFIG_LIST_CB_OBSOLETE,
}

impl VlcModuleProperty {
    /// Returns the raw ABI integer code.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns `true` if this opcode is an obsolete/reserved no-op in VLC 4.x.
    pub const fn is_obsolete(self) -> bool {
        matches!(
            self,
            Self::ConfigAdvancedReserved
                | Self::ConfigPersistentObsolete
                | Self::ConfigOldnameObsolete
                | Self::ConfigListObsolete
                | Self::ConfigAddActionObsolete
                | Self::ConfigListCbObsolete
        )
    }
}

impl TryFrom<i32> for VlcModuleProperty {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VLC_MODULE_CREATE => Ok(Self::ModuleCreate),
            VLC_CONFIG_CREATE => Ok(Self::ConfigCreate),
            VLC_MODULE_CPU_REQUIREMENT => Ok(Self::ModuleCpuRequirement),
            VLC_MODULE_SHORTCUT => Ok(Self::ModuleShortcut),
            VLC_MODULE_CAPABILITY => Ok(Self::ModuleCapability),
            VLC_MODULE_SCORE => Ok(Self::ModuleScore),
            VLC_MODULE_CB_OPEN => Ok(Self::ModuleCbOpen),
            VLC_MODULE_CB_CLOSE => Ok(Self::ModuleCbClose),
            VLC_MODULE_NO_UNLOAD => Ok(Self::ModuleNoUnload),
            VLC_MODULE_NAME => Ok(Self::ModuleName),
            VLC_MODULE_SHORTNAME => Ok(Self::ModuleShortname),
            VLC_MODULE_DESCRIPTION => Ok(Self::ModuleDescription),
            VLC_MODULE_HELP => Ok(Self::ModuleHelp),
            VLC_MODULE_TEXTDOMAIN => Ok(Self::ModuleTextdomain),
            VLC_MODULE_HELP_HTML => Ok(Self::ModuleHelpHtml),
            VLC_CONFIG_NAME => Ok(Self::ConfigName),
            VLC_CONFIG_VALUE => Ok(Self::ConfigValue),
            VLC_CONFIG_RANGE => Ok(Self::ConfigRange),
            VLC_CONFIG_ADVANCED_RESERVED => Ok(Self::ConfigAdvancedReserved),
            VLC_CONFIG_VOLATILE => Ok(Self::ConfigVolatile),
            VLC_CONFIG_PERSISTENT_OBSOLETE => Ok(Self::ConfigPersistentObsolete),
            VLC_CONFIG_PRIVATE => Ok(Self::ConfigPrivate),
            VLC_CONFIG_REMOVED => Ok(Self::ConfigRemoved),
            VLC_CONFIG_CAPABILITY => Ok(Self::ConfigCapability),
            VLC_CONFIG_SHORTCUT => Ok(Self::ConfigShortcut),
            VLC_CONFIG_OLDNAME_OBSOLETE => Ok(Self::ConfigOldnameObsolete),
            VLC_CONFIG_SAFE => Ok(Self::ConfigSafe),
            VLC_CONFIG_DESC => Ok(Self::ConfigDesc),
            VLC_CONFIG_LIST_OBSOLETE => Ok(Self::ConfigListObsolete),
            VLC_CONFIG_ADD_ACTION_OBSOLETE => Ok(Self::ConfigAddActionObsolete),
            VLC_CONFIG_LIST => Ok(Self::ConfigList),
            VLC_CONFIG_LIST_CB_OBSOLETE => Ok(Self::ConfigListCbObsolete),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_module_properties code: 0x{value:x}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// Configuration hint and item types
// ---------------------------------------------------------------------------

/// Start of new category (`CONFIG_HINT_CATEGORY`).
pub const CONFIG_HINT_CATEGORY: u32 = 0x02;
/// Set subcategory (`CONFIG_SUBCATEGORY`).
pub const CONFIG_SUBCATEGORY: u32 = 0x07;
/// Start of new section (`CONFIG_SECTION`).
pub const CONFIG_SECTION: u32 = 0x08;

/// Float option (`CONFIG_ITEM_FLOAT`).
pub const CONFIG_ITEM_FLOAT: u32 = 1 << 5;
/// Integer option (`CONFIG_ITEM_INTEGER`).
pub const CONFIG_ITEM_INTEGER: u32 = 2 << 5;
/// RGB color option (`CONFIG_ITEM_RGB`).
pub const CONFIG_ITEM_RGB: u32 = CONFIG_ITEM_INTEGER | 0x01;
/// Boolean option (`CONFIG_ITEM_BOOL`).
pub const CONFIG_ITEM_BOOL: u32 = 3 << 5;
/// String option (`CONFIG_ITEM_STRING`).
pub const CONFIG_ITEM_STRING: u32 = 4 << 5;
/// Password option (`CONFIG_ITEM_PASSWORD`).
pub const CONFIG_ITEM_PASSWORD: u32 = CONFIG_ITEM_STRING | 0x01;
/// Hot key option (`CONFIG_ITEM_KEY`).
pub const CONFIG_ITEM_KEY: u32 = CONFIG_ITEM_STRING | 0x02;
/// Module option (`CONFIG_ITEM_MODULE`).
pub const CONFIG_ITEM_MODULE: u32 = CONFIG_ITEM_STRING | 0x04;
/// Module-by-category option (`CONFIG_ITEM_MODULE_CAT`).
pub const CONFIG_ITEM_MODULE_CAT: u32 = CONFIG_ITEM_STRING | 0x05;
/// Module list option (`CONFIG_ITEM_MODULE_LIST`).
pub const CONFIG_ITEM_MODULE_LIST: u32 = CONFIG_ITEM_STRING | 0x06;
/// Module list by category option (`CONFIG_ITEM_MODULE_LIST_CAT`).
pub const CONFIG_ITEM_MODULE_LIST_CAT: u32 = CONFIG_ITEM_STRING | 0x07;
/// Read file option (`CONFIG_ITEM_LOADFILE`).
pub const CONFIG_ITEM_LOADFILE: u32 = CONFIG_ITEM_STRING | 0x0C;
/// Written file option (`CONFIG_ITEM_SAVEFILE`).
pub const CONFIG_ITEM_SAVEFILE: u32 = CONFIG_ITEM_STRING | 0x0D;
/// Directory option (`CONFIG_ITEM_DIRECTORY`).
pub const CONFIG_ITEM_DIRECTORY: u32 = CONFIG_ITEM_STRING | 0x0E;
/// Font option (`CONFIG_ITEM_FONT`).
pub const CONFIG_ITEM_FONT: u32 = CONFIG_ITEM_STRING | 0x0F;

/// Reduce specific config item type to its base type class (`CONFIG_CLASS`).
pub const fn config_class(x: u32) -> u32 {
    x & !0x1F
}

/// Returns `true` if `x` is a proper option rather than a special hint (`CONFIG_ITEM`).
pub const fn config_item(x: u32) -> bool {
    (x & !0x0F) != 0
}

/// Returns `true` if `ty` belongs to the string configuration type family (`IsConfigStringType`).
pub const fn is_config_string_type(ty: u32) -> bool {
    (ty & CONFIG_ITEM_STRING) != 0
}

/// Returns `true` if `ty` has the integer bit set (`IsConfigIntegerType`).
///
/// Mirrors the exact C macro `(((type) & CONFIG_ITEM_INTEGER) != 0)` (note that
/// `CONFIG_ITEM_BOOL` = `3 << 5` also has bit `2 << 5` set).
pub const fn is_config_integer_type(ty: u32) -> bool {
    (ty & CONFIG_ITEM_INTEGER) != 0
}

/// Returns `true` if `ty` is `CONFIG_ITEM_FLOAT` (`IsConfigFloatType`).
pub const fn is_config_float_type(ty: u32) -> bool {
    ty == CONFIG_ITEM_FLOAT
}

/// Strongly-typed configuration hint or item kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcConfigType {
    HintCategory = CONFIG_HINT_CATEGORY,
    Subcategory = CONFIG_SUBCATEGORY,
    Section = CONFIG_SECTION,
    Float = CONFIG_ITEM_FLOAT,
    Integer = CONFIG_ITEM_INTEGER,
    Rgb = CONFIG_ITEM_RGB,
    Bool = CONFIG_ITEM_BOOL,
    String = CONFIG_ITEM_STRING,
    Password = CONFIG_ITEM_PASSWORD,
    Key = CONFIG_ITEM_KEY,
    Module = CONFIG_ITEM_MODULE,
    ModuleCat = CONFIG_ITEM_MODULE_CAT,
    ModuleList = CONFIG_ITEM_MODULE_LIST,
    ModuleListCat = CONFIG_ITEM_MODULE_LIST_CAT,
    LoadFile = CONFIG_ITEM_LOADFILE,
    SaveFile = CONFIG_ITEM_SAVEFILE,
    Directory = CONFIG_ITEM_DIRECTORY,
    Font = CONFIG_ITEM_FONT,
}

impl VlcConfigType {
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    pub const fn class(self) -> u32 {
        config_class(self as u32)
    }

    pub const fn is_item(self) -> bool {
        config_item(self as u32)
    }

    pub const fn is_string_type(self) -> bool {
        is_config_string_type(self as u32)
    }

    pub const fn is_integer_type(self) -> bool {
        is_config_integer_type(self as u32)
    }

    pub const fn is_float_type(self) -> bool {
        is_config_float_type(self as u32)
    }

    pub const fn is_bool_type(self) -> bool {
        matches!(self, Self::Bool)
    }
}

impl TryFrom<u32> for VlcConfigType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            CONFIG_HINT_CATEGORY => Ok(Self::HintCategory),
            CONFIG_SUBCATEGORY => Ok(Self::Subcategory),
            CONFIG_SECTION => Ok(Self::Section),
            CONFIG_ITEM_FLOAT => Ok(Self::Float),
            CONFIG_ITEM_INTEGER => Ok(Self::Integer),
            CONFIG_ITEM_RGB => Ok(Self::Rgb),
            CONFIG_ITEM_BOOL => Ok(Self::Bool),
            CONFIG_ITEM_STRING => Ok(Self::String),
            CONFIG_ITEM_PASSWORD => Ok(Self::Password),
            CONFIG_ITEM_KEY => Ok(Self::Key),
            CONFIG_ITEM_MODULE => Ok(Self::Module),
            CONFIG_ITEM_MODULE_CAT => Ok(Self::ModuleCat),
            CONFIG_ITEM_MODULE_LIST => Ok(Self::ModuleList),
            CONFIG_ITEM_MODULE_LIST_CAT => Ok(Self::ModuleListCat),
            CONFIG_ITEM_LOADFILE => Ok(Self::LoadFile),
            CONFIG_ITEM_SAVEFILE => Ok(Self::SaveFile),
            CONFIG_ITEM_DIRECTORY => Ok(Self::Directory),
            CONFIG_ITEM_FONT => Ok(Self::Font),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown VLC config type: 0x{value:x}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// Configuration categories and subcategories
// ---------------------------------------------------------------------------

pub const CAT_HIDDEN: i32 = -1;
pub const CAT_UNKNOWN: i32 = 0;
pub const CAT_INTERFACE: i32 = 1;
pub const CAT_AUDIO: i32 = 2;
pub const CAT_VIDEO: i32 = 3;
pub const CAT_INPUT: i32 = 4;
pub const CAT_SOUT: i32 = 5;
pub const CAT_ADVANCED: i32 = 6;
pub const CAT_PLAYLIST: i32 = 7;

/// Config category (`enum vlc_config_cat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcConfigCat {
    Hidden = CAT_HIDDEN,
    #[default]
    Unknown = CAT_UNKNOWN,
    Interface = CAT_INTERFACE,
    Audio = CAT_AUDIO,
    Video = CAT_VIDEO,
    Input = CAT_INPUT,
    Sout = CAT_SOUT,
    Advanced = CAT_ADVANCED,
    Playlist = CAT_PLAYLIST,
}

impl TryFrom<i32> for VlcConfigCat {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            CAT_HIDDEN => Ok(Self::Hidden),
            CAT_UNKNOWN => Ok(Self::Unknown),
            CAT_INTERFACE => Ok(Self::Interface),
            CAT_AUDIO => Ok(Self::Audio),
            CAT_VIDEO => Ok(Self::Video),
            CAT_INPUT => Ok(Self::Input),
            CAT_SOUT => Ok(Self::Sout),
            CAT_ADVANCED => Ok(Self::Advanced),
            CAT_PLAYLIST => Ok(Self::Playlist),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_config_cat: {value}"
            ))),
        }
    }
}

pub const SUBCAT_HIDDEN: i32 = -1;
pub const SUBCAT_UNKNOWN: i32 = 0;

pub const SUBCAT_INTERFACE_GENERAL: i32 = 101;
pub const SUBCAT_INTERFACE_MAIN: i32 = 102;
pub const SUBCAT_INTERFACE_CONTROL: i32 = 103;
pub const SUBCAT_INTERFACE_HOTKEYS: i32 = 104;

pub const SUBCAT_AUDIO_GENERAL: i32 = 201;
pub const SUBCAT_AUDIO_AOUT: i32 = 202;
pub const SUBCAT_AUDIO_AFILTER: i32 = 203;
pub const SUBCAT_AUDIO_VISUAL: i32 = 204;
pub const SUBCAT_AUDIO_RESAMPLER: i32 = 206;

pub const SUBCAT_VIDEO_GENERAL: i32 = 301;
pub const SUBCAT_VIDEO_VOUT: i32 = 302;
pub const SUBCAT_VIDEO_VFILTER: i32 = 303;
pub const SUBCAT_VIDEO_SUBPIC: i32 = 305;
pub const SUBCAT_VIDEO_SPLITTER: i32 = 306;

pub const SUBCAT_INPUT_GENERAL: i32 = 401;
pub const SUBCAT_INPUT_ACCESS: i32 = 402;
pub const SUBCAT_INPUT_DEMUX: i32 = 403;
pub const SUBCAT_INPUT_VCODEC: i32 = 404;
pub const SUBCAT_INPUT_ACODEC: i32 = 405;
pub const SUBCAT_INPUT_SCODEC: i32 = 406;
pub const SUBCAT_INPUT_STREAM_FILTER: i32 = 407;

pub const SUBCAT_SOUT_GENERAL: i32 = 501;
pub const SUBCAT_SOUT_STREAM: i32 = 502;
pub const SUBCAT_SOUT_MUX: i32 = 503;
pub const SUBCAT_SOUT_ACO: i32 = 504;
pub const SUBCAT_SOUT_PACKETIZER: i32 = 505;
pub const SUBCAT_SOUT_VOD: i32 = 507;
pub const SUBCAT_SOUT_RENDERER: i32 = 508;

pub const SUBCAT_ADVANCED_MISC: i32 = 602;
pub const SUBCAT_ADVANCED_NETWORK: i32 = 603;

pub const SUBCAT_PLAYLIST_GENERAL: i32 = 701;
pub const SUBCAT_PLAYLIST_SD: i32 = 702;
pub const SUBCAT_PLAYLIST_EXPORT: i32 = 703;

/// Config subcategory (`enum vlc_config_subcat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcConfigSubcat {
    Hidden = SUBCAT_HIDDEN,
    #[default]
    Unknown = SUBCAT_UNKNOWN,

    InterfaceGeneral = SUBCAT_INTERFACE_GENERAL,
    InterfaceMain = SUBCAT_INTERFACE_MAIN,
    InterfaceControl = SUBCAT_INTERFACE_CONTROL,
    InterfaceHotkeys = SUBCAT_INTERFACE_HOTKEYS,

    AudioGeneral = SUBCAT_AUDIO_GENERAL,
    AudioAout = SUBCAT_AUDIO_AOUT,
    AudioAfilter = SUBCAT_AUDIO_AFILTER,
    AudioVisual = SUBCAT_AUDIO_VISUAL,
    AudioResampler = SUBCAT_AUDIO_RESAMPLER,

    VideoGeneral = SUBCAT_VIDEO_GENERAL,
    VideoVout = SUBCAT_VIDEO_VOUT,
    VideoVfilter = SUBCAT_VIDEO_VFILTER,
    VideoSubpic = SUBCAT_VIDEO_SUBPIC,
    VideoSplitter = SUBCAT_VIDEO_SPLITTER,

    InputGeneral = SUBCAT_INPUT_GENERAL,
    InputAccess = SUBCAT_INPUT_ACCESS,
    InputDemux = SUBCAT_INPUT_DEMUX,
    InputVcodec = SUBCAT_INPUT_VCODEC,
    InputAcodec = SUBCAT_INPUT_ACODEC,
    InputScodec = SUBCAT_INPUT_SCODEC,
    InputStreamFilter = SUBCAT_INPUT_STREAM_FILTER,

    SoutGeneral = SUBCAT_SOUT_GENERAL,
    SoutStream = SUBCAT_SOUT_STREAM,
    SoutMux = SUBCAT_SOUT_MUX,
    SoutAco = SUBCAT_SOUT_ACO,
    SoutPacketizer = SUBCAT_SOUT_PACKETIZER,
    SoutVod = SUBCAT_SOUT_VOD,
    SoutRenderer = SUBCAT_SOUT_RENDERER,

    AdvancedMisc = SUBCAT_ADVANCED_MISC,
    AdvancedNetwork = SUBCAT_ADVANCED_NETWORK,

    PlaylistGeneral = SUBCAT_PLAYLIST_GENERAL,
    PlaylistSd = SUBCAT_PLAYLIST_SD,
    PlaylistExport = SUBCAT_PLAYLIST_EXPORT,
}

impl VlcConfigSubcat {
    /// Returns the parent [`VlcConfigCat`] corresponding to this subcategory.
    pub const fn category(self) -> VlcConfigCat {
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
}

impl TryFrom<i32> for VlcConfigSubcat {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            SUBCAT_HIDDEN => Ok(Self::Hidden),
            SUBCAT_UNKNOWN => Ok(Self::Unknown),
            SUBCAT_INTERFACE_GENERAL => Ok(Self::InterfaceGeneral),
            SUBCAT_INTERFACE_MAIN => Ok(Self::InterfaceMain),
            SUBCAT_INTERFACE_CONTROL => Ok(Self::InterfaceControl),
            SUBCAT_INTERFACE_HOTKEYS => Ok(Self::InterfaceHotkeys),
            SUBCAT_AUDIO_GENERAL => Ok(Self::AudioGeneral),
            SUBCAT_AUDIO_AOUT => Ok(Self::AudioAout),
            SUBCAT_AUDIO_AFILTER => Ok(Self::AudioAfilter),
            SUBCAT_AUDIO_VISUAL => Ok(Self::AudioVisual),
            SUBCAT_AUDIO_RESAMPLER => Ok(Self::AudioResampler),
            SUBCAT_VIDEO_GENERAL => Ok(Self::VideoGeneral),
            SUBCAT_VIDEO_VOUT => Ok(Self::VideoVout),
            SUBCAT_VIDEO_VFILTER => Ok(Self::VideoVfilter),
            SUBCAT_VIDEO_SUBPIC => Ok(Self::VideoSubpic),
            SUBCAT_VIDEO_SPLITTER => Ok(Self::VideoSplitter),
            SUBCAT_INPUT_GENERAL => Ok(Self::InputGeneral),
            SUBCAT_INPUT_ACCESS => Ok(Self::InputAccess),
            SUBCAT_INPUT_DEMUX => Ok(Self::InputDemux),
            SUBCAT_INPUT_VCODEC => Ok(Self::InputVcodec),
            SUBCAT_INPUT_ACODEC => Ok(Self::InputAcodec),
            SUBCAT_INPUT_SCODEC => Ok(Self::InputScodec),
            SUBCAT_INPUT_STREAM_FILTER => Ok(Self::InputStreamFilter),
            SUBCAT_SOUT_GENERAL => Ok(Self::SoutGeneral),
            SUBCAT_SOUT_STREAM => Ok(Self::SoutStream),
            SUBCAT_SOUT_MUX => Ok(Self::SoutMux),
            SUBCAT_SOUT_ACO => Ok(Self::SoutAco),
            SUBCAT_SOUT_PACKETIZER => Ok(Self::SoutPacketizer),
            SUBCAT_SOUT_VOD => Ok(Self::SoutVod),
            SUBCAT_SOUT_RENDERER => Ok(Self::SoutRenderer),
            SUBCAT_ADVANCED_MISC => Ok(Self::AdvancedMisc),
            SUBCAT_ADVANCED_NETWORK => Ok(Self::AdvancedNetwork),
            SUBCAT_PLAYLIST_GENERAL => Ok(Self::PlaylistGeneral),
            SUBCAT_PLAYLIST_SD => Ok(Self::PlaylistSd),
            SUBCAT_PLAYLIST_EXPORT => Ok(Self::PlaylistExport),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_config_subcat: {value}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// Symbol mangling helpers (`CONCATENATE`, `VLC_MODULE_ENTRY`, `VLC_SYMBOL`)
// ---------------------------------------------------------------------------

/// Mirrors C `CONCATENATE(y, z)` (`y__z`).
pub fn vlc_concatenate(prefix: &str, suffix: &str) -> String {
    format!("{prefix}__{suffix}")
}

/// Mirrors C `VLC_MODULE_ENTRY(name)` (`vlc_entry__<name>`).
pub fn vlc_module_entry_name(name: &str) -> String {
    vlc_concatenate("vlc_entry", name)
}

/// Mirrors C `VLC_SYMBOL(symbol)`: returns `symbol` for dynamic plugins, or
/// `symbol__<module_name>` for static/built-in plugins.
pub fn vlc_symbol_name(symbol: &str, static_module_name: Option<&str>) -> String {
    match static_module_name {
        Some(module_name) => vlc_concatenate(symbol, module_name),
        None => symbol.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Plugin / module / configuration descriptor model & `vlc_set_cb` state machine
// ---------------------------------------------------------------------------

/// Default/configured value of a `vlc_param` configuration item.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum VlcConfigValue {
    #[default]
    Unset,
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
}

impl From<VlcConfigValue> for VlcValue {
    fn from(val: VlcConfigValue) -> Self {
        match val {
            VlcConfigValue::Unset => VlcValue::Void,
            VlcConfigValue::Int(i) => VlcValue::Int(i),
            VlcConfigValue::Float(f) => VlcValue::Float(f as f32),
            VlcConfigValue::Bool(b) => VlcValue::Bool(b),
            VlcConfigValue::String(s) => VlcValue::String(s),
        }
    }
}

/// Numeric bounds associated with an integer or float config item (`VLC_CONFIG_RANGE`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum VlcConfigRange {
    #[default]
    None,
    Int { min: i64, max: i64 },
    Float { min: f64, max: f64 },
}

/// Suggested choice list associated with a config item (`VLC_CONFIG_LIST`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcConfigList {
    #[default]
    None,
    Int(Vec<(i64, String)>),
    String(Vec<(String, String)>),
}

/// Safe pure-Rust representation of a module's configuration parameter (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcConfigParam {
    pub item_type: VlcConfigType,
    pub name: Option<String>,
    pub text: Option<String>,
    pub longtext: Option<String>,
    pub value: VlcConfigValue,
    pub range: VlcConfigRange,
    pub capability: Option<String>,
    pub shortcut: Option<char>,
    pub list: VlcConfigList,
    pub is_private: bool,
    pub is_volatile: bool,
    pub is_safe: bool,
    pub is_removed: bool,
}

impl VlcConfigParam {
    /// Creates a new config item with the specified `VlcConfigType`.
    pub fn new(item_type: VlcConfigType) -> Self {
        let default_value = match item_type {
            VlcConfigType::Bool => VlcConfigValue::Bool(false),
            _ => VlcConfigValue::Unset,
        };
        Self {
            item_type,
            name: None,
            text: None,
            longtext: None,
            value: default_value,
            range: VlcConfigRange::None,
            capability: None,
            shortcut: None,
            list: VlcConfigList::None,
            is_private: false,
            is_volatile: false,
            is_safe: false,
            is_removed: false,
        }
    }

    /// Validates a candidate `VlcConfigValue` against this parameter's type and range.
    pub fn validate_value(&self, candidate: &VlcConfigValue) -> VlcResult<()> {
        if self.is_removed {
            return Err(VlcError::Unsupported(format!(
                "configuration option '{}' has been removed",
                self.name.as_deref().unwrap_or("<unnamed>")
            )));
        }
        match self.item_type {
            VlcConfigType::Bool => match candidate {
                VlcConfigValue::Bool(_) => Ok(()),
                _ => Err(VlcError::BadVar),
            },
            VlcConfigType::Integer | VlcConfigType::Rgb => match candidate {
                VlcConfigValue::Int(v) => {
                    if let VlcConfigRange::Int { min, max } = self.range {
                        if *v < min || *v > max {
                            return Err(VlcError::InvalidArg(format!(
                                "integer value {v} out of range [{min}, {max}]"
                            )));
                        }
                    }
                    Ok(())
                }
                _ => Err(VlcError::BadVar),
            },
            VlcConfigType::Float => match candidate {
                VlcConfigValue::Float(v) => {
                    if !v.is_finite() {
                        return Err(VlcError::InvalidArg(
                            "float value must be finite".to_string(),
                        ));
                    }
                    if let VlcConfigRange::Float { min, max } = self.range {
                        if *v < min || *v > max {
                            return Err(VlcError::InvalidArg(format!(
                                "float value {v} out of range [{min}, {max}]"
                            )));
                        }
                    }
                    Ok(())
                }
                _ => Err(VlcError::BadVar),
            },
            ty if ty.is_string_type() => match candidate {
                VlcConfigValue::String(_) | VlcConfigValue::Unset => Ok(()),
                _ => Err(VlcError::BadVar),
            },
            _ => Err(VlcError::InvalidArg(
                "hint config entry does not hold a user value".to_string(),
            )),
        }
    }
}

/// Safe pure-Rust representation of a VLC module (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcModuleDescriptor {
    pub name: String,
    pub shortname: Option<String>,
    pub description: Option<String>,
    pub help: Option<String>,
    pub help_html: Option<String>,
    pub shortcuts: Vec<String>,
    pub capability: Option<String>,
    pub score: i32,
    pub cpu_requirement: u32,
    pub no_unload: bool,
    pub cb_open_name: Option<String>,
    pub cb_close_name: Option<String>,
}

impl fmt::Display for VlcModuleDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "module '{}' (cap={:?}, score={})",
            self.name, self.capability, self.score
        )
    }
}

/// Plugin-level metadata exports (`VLC_METADATA_EXPORTS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPluginMetadata {
    pub api_version: String,
    pub copyright: String,
    pub license: String,
    pub textdomain: Option<String>,
}

impl Default for VlcPluginMetadata {
    fn default() -> Self {
        Self {
            api_version: VLC_API_VERSION_STRING.to_string(),
            copyright: VLC_MODULE_COPYRIGHT.to_string(),
            license: VLC_MODULE_LICENSE.to_string(),
            textdomain: None,
        }
    }
}

/// Dynamic integer choice enumerator (`vlc_entry_cfg_int_enum`).
pub type VlcCfgIntEnumFn = fn(name: &str) -> VlcResult<Vec<(i64, String)>>;

/// Dynamic string choice enumerator (`vlc_entry_cfg_str_enum`).
pub type VlcCfgStrEnumFn = fn(name: &str) -> VlcResult<Vec<(String, String)>>;

/// Plugin entry point function type (`vlc_plugin_cb`).
pub type VlcPluginEntryFn = fn(&mut VlcPluginBuilder) -> VlcResult<()>;

/// Complete immutable plugin descriptor emitted by [`VlcPluginBuilder::vlc_module_end`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPluginDescriptor {
    pub metadata: VlcPluginMetadata,
    pub modules: Vec<VlcModuleDescriptor>,
    pub configs: Vec<VlcConfigParam>,
    pub cfg_int_enum: Option<VlcCfgIntEnumFn>,
    pub cfg_str_enum: Option<VlcCfgStrEnumFn>,
}

impl VlcPluginDescriptor {
    /// Returns the primary (root) module of the plugin.
    pub fn primary_module(&self) -> Option<&VlcModuleDescriptor> {
        self.modules.first()
    }

    /// Finds a module or submodule by exact name or shortcut.
    pub fn find_module(&self, name: &str) -> Option<&VlcModuleDescriptor> {
        self.modules
            .iter()
            .find(|m| m.name == name || m.shortcuts.iter().any(|s| s == name))
    }

    /// Finds a configuration parameter by option name.
    pub fn find_config(&self, name: &str) -> Option<&VlcConfigParam> {
        self.configs
            .iter()
            .find(|c| c.name.as_deref() == Some(name))
    }

    /// Iterates over all non-removed configuration items.
    pub fn active_configs(&self) -> impl Iterator<Item = &VlcConfigParam> {
        self.configs.iter().filter(|c| !c.is_removed)
    }
}

/// Typed property command mirroring the variadic `vlc_set_cb` arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcSetCommand<'a> {
    ModuleCreate,
    ConfigCreate(VlcConfigType),

    ModuleCpuRequirement(u32),
    ModuleShortcut(&'a [&'a str]),
    ModuleCapability(&'a str),
    ModuleScore(i32),
    ModuleCbOpen(&'a str),
    ModuleCbClose(&'a str),
    ModuleNoUnload,
    ModuleName(&'a str),
    ModuleShortname(&'a str),
    ModuleDescription(&'a str),
    ModuleHelp(&'a str),
    ModuleTextdomain(&'a str),
    ModuleHelpHtml(&'a str),

    ConfigName(&'a str),
    ConfigValue(VlcConfigValue),
    ConfigRange(VlcConfigRange),
    ConfigVolatile,
    ConfigPrivate,
    ConfigRemoved,
    ConfigCapability(&'a str),
    ConfigShortcut(char),
    ConfigSafe,
    ConfigDesc {
        text: Option<&'a str>,
        longtext: Option<&'a str>,
    },
    ConfigList(VlcConfigList),
    Obsolete(VlcModuleProperty),
}

impl VlcSetCommand<'_> {
    /// Returns the corresponding [`VlcModuleProperty`] opcode.
    pub const fn property(&self) -> VlcModuleProperty {
        match self {
            Self::ModuleCreate => VlcModuleProperty::ModuleCreate,
            Self::ConfigCreate(_) => VlcModuleProperty::ConfigCreate,
            Self::ModuleCpuRequirement(_) => VlcModuleProperty::ModuleCpuRequirement,
            Self::ModuleShortcut(_) => VlcModuleProperty::ModuleShortcut,
            Self::ModuleCapability(_) => VlcModuleProperty::ModuleCapability,
            Self::ModuleScore(_) => VlcModuleProperty::ModuleScore,
            Self::ModuleCbOpen(_) => VlcModuleProperty::ModuleCbOpen,
            Self::ModuleCbClose(_) => VlcModuleProperty::ModuleCbClose,
            Self::ModuleNoUnload => VlcModuleProperty::ModuleNoUnload,
            Self::ModuleName(_) => VlcModuleProperty::ModuleName,
            Self::ModuleShortname(_) => VlcModuleProperty::ModuleShortname,
            Self::ModuleDescription(_) => VlcModuleProperty::ModuleDescription,
            Self::ModuleHelp(_) => VlcModuleProperty::ModuleHelp,
            Self::ModuleTextdomain(_) => VlcModuleProperty::ModuleTextdomain,
            Self::ModuleHelpHtml(_) => VlcModuleProperty::ModuleHelpHtml,
            Self::ConfigName(_) => VlcModuleProperty::ConfigName,
            Self::ConfigValue(_) => VlcModuleProperty::ConfigValue,
            Self::ConfigRange(_) => VlcModuleProperty::ConfigRange,
            Self::ConfigVolatile => VlcModuleProperty::ConfigVolatile,
            Self::ConfigPrivate => VlcModuleProperty::ConfigPrivate,
            Self::ConfigRemoved => VlcModuleProperty::ConfigRemoved,
            Self::ConfigCapability(_) => VlcModuleProperty::ConfigCapability,
            Self::ConfigShortcut(_) => VlcModuleProperty::ConfigShortcut,
            Self::ConfigSafe => VlcModuleProperty::ConfigSafe,
            Self::ConfigDesc { .. } => VlcModuleProperty::ConfigDesc,
            Self::ConfigList(_) => VlcModuleProperty::ConfigList,
            Self::Obsolete(prop) => *prop,
        }
    }
}

/// Safe pure-Rust builder implementing the `vlc_module_begin()` .. `vlc_module_end()`
/// and `vlc_set_cb` plugin registration protocol.
#[derive(Debug, Clone)]
pub struct VlcPluginBuilder {
    metadata: VlcPluginMetadata,
    modules: Vec<VlcModuleDescriptor>,
    configs: Vec<VlcConfigParam>,
    current_module: Option<usize>,
    current_config: Option<usize>,
    cfg_int_enum: Option<VlcCfgIntEnumFn>,
    cfg_str_enum: Option<VlcCfgStrEnumFn>,
    ended: bool,
}

impl Default for VlcPluginBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPluginBuilder {
    /// Creates an empty builder. Call [`Self::vlc_module_begin`] to begin registration.
    pub fn new() -> Self {
        Self {
            metadata: VlcPluginMetadata::default(),
            modules: Vec::new(),
            configs: Vec::new(),
            current_module: None,
            current_config: None,
            cfg_int_enum: None,
            cfg_str_enum: None,
            ended: false,
        }
    }

    /// Mirrors `vlc_module_begin()` with `MODULE_STRING = module_name`.
    pub fn vlc_module_begin(module_name: &str) -> VlcResult<Self> {
        let mut builder = Self::new();
        builder.vlc_set(VlcSetCommand::ModuleCreate)?;
        builder.vlc_set(VlcSetCommand::ModuleName(module_name))?;
        Ok(builder)
    }

    /// Overrides copyright metadata (`VLC_MODULE_COPYRIGHT`).
    pub fn set_copyright(&mut self, copyright: &str) -> &mut Self {
        self.metadata.copyright = copyright.to_string();
        self
    }

    /// Overrides license metadata (`VLC_MODULE_LICENSE`).
    pub fn set_license(&mut self, license: &str) -> &mut Self {
        self.metadata.license = license.to_string();
        self
    }

    /// Registers `VLC_CONFIG_INTEGER_ENUM` callback.
    pub fn set_integer_enum_cb(&mut self, cb: VlcCfgIntEnumFn) -> &mut Self {
        self.cfg_int_enum = Some(cb);
        self
    }

    /// Registers `VLC_CONFIG_STRING_ENUM` callback.
    pub fn set_string_enum_cb(&mut self, cb: VlcCfgStrEnumFn) -> &mut Self {
        self.cfg_str_enum = Some(cb);
        self
    }

    /// Core state-machine dispatcher mirroring `vlc_set(opaque, target, prop, ...)`.
    pub fn vlc_set(&mut self, cmd: VlcSetCommand<'_>) -> VlcResult<()> {
        if self.ended {
            return Err(VlcError::InvalidArg(
                "cannot mutate plugin after vlc_module_end()".to_string(),
            ));
        }

        match cmd {
            VlcSetCommand::ModuleCreate => {
                let idx = self.modules.len();
                self.modules.push(VlcModuleDescriptor::default());
                self.current_module = Some(idx);
                Ok(())
            }
            VlcSetCommand::ConfigCreate(item_type) => {
                let idx = self.configs.len();
                self.configs.push(VlcConfigParam::new(item_type));
                self.current_config = Some(idx);
                Ok(())
            }
            VlcSetCommand::ModuleTextdomain(dom) => {
                self.metadata.textdomain = Some(dom.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleCpuRequirement(req) => {
                self.active_module_mut()?.cpu_requirement = req;
                Ok(())
            }
            VlcSetCommand::ModuleShortcut(shortcuts) => {
                let m = self.active_module_mut()?;
                m.shortcuts.extend(shortcuts.iter().map(|s| (*s).to_string()));
                Ok(())
            }
            VlcSetCommand::ModuleCapability(cap) => {
                self.active_module_mut()?.capability = Some(cap.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleScore(score) => {
                self.active_module_mut()?.score = score;
                Ok(())
            }
            VlcSetCommand::ModuleCbOpen(name) => {
                self.active_module_mut()?.cb_open_name = Some(name.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleCbClose(name) => {
                self.active_module_mut()?.cb_close_name = Some(name.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleNoUnload => {
                self.active_module_mut()?.no_unload = true;
                Ok(())
            }
            VlcSetCommand::ModuleName(name) => {
                self.active_module_mut()?.name = name.to_string();
                Ok(())
            }
            VlcSetCommand::ModuleShortname(shortname) => {
                self.active_module_mut()?.shortname = Some(shortname.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleDescription(desc) => {
                self.active_module_mut()?.description = Some(desc.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleHelp(help) => {
                self.active_module_mut()?.help = Some(help.to_string());
                Ok(())
            }
            VlcSetCommand::ModuleHelpHtml(help_html) => {
                self.active_module_mut()?.help_html = Some(help_html.to_string());
                Ok(())
            }
            VlcSetCommand::ConfigName(name) => {
                self.active_config_mut()?.name = Some(name.to_string());
                Ok(())
            }
            VlcSetCommand::ConfigValue(value) => {
                self.active_config_mut()?.value = value;
                Ok(())
            }
            VlcSetCommand::ConfigRange(range) => {
                self.active_config_mut()?.range = range;
                Ok(())
            }
            VlcSetCommand::ConfigVolatile => {
                self.active_config_mut()?.is_volatile = true;
                Ok(())
            }
            VlcSetCommand::ConfigPrivate => {
                self.active_config_mut()?.is_private = true;
                Ok(())
            }
            VlcSetCommand::ConfigRemoved => {
                self.active_config_mut()?.is_removed = true;
                Ok(())
            }
            VlcSetCommand::ConfigCapability(cap) => {
                self.active_config_mut()?.capability = Some(cap.to_string());
                Ok(())
            }
            VlcSetCommand::ConfigShortcut(ch) => {
                self.active_config_mut()?.shortcut = Some(ch);
                Ok(())
            }
            VlcSetCommand::ConfigSafe => {
                self.active_config_mut()?.is_safe = true;
                Ok(())
            }
            VlcSetCommand::ConfigDesc { text, longtext } => {
                let cfg = self.active_config_mut()?;
                cfg.text = text.map(str::to_string);
                cfg.longtext = longtext.map(str::to_string);
                Ok(())
            }
            VlcSetCommand::ConfigList(list) => {
                self.active_config_mut()?.list = list;
                Ok(())
            }
            VlcSetCommand::Obsolete(prop) => {
                if prop.is_obsolete() {
                    Ok(())
                } else {
                    Err(VlcError::InvalidArg(format!(
                        "property {prop:?} requires explicit payload"
                    )))
                }
            }
        }
    }

    fn active_module_mut(&mut self) -> VlcResult<&mut VlcModuleDescriptor> {
        let idx = self
            .current_module
            .ok_or_else(|| VlcError::InvalidArg("no active module (call vlc_module_begin first)".to_string()))?;
        Ok(&mut self.modules[idx])
    }

    fn active_config_mut(&mut self) -> VlcResult<&mut VlcConfigParam> {
        let idx = self
            .current_config
            .ok_or_else(|| VlcError::InvalidArg("no active config item".to_string()))?;
        Ok(&mut self.configs[idx])
    }

    // -- Module DSL methods --

    pub fn add_submodule(&mut self) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleCreate)?;
        Ok(self)
    }

    pub fn add_shortcut(&mut self, shortcuts: &[&str]) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleShortcut(shortcuts))?;
        Ok(self)
    }

    pub fn set_shortname(&mut self, shortname: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleShortname(shortname))?;
        Ok(self)
    }

    pub fn set_description(&mut self, desc: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleDescription(desc))?;
        Ok(self)
    }

    pub fn set_help(&mut self, help: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleHelp(help))?;
        Ok(self)
    }

    pub fn set_help_html(&mut self, help_html: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleHelpHtml(help_html))?;
        Ok(self)
    }

    pub fn set_capability(&mut self, cap: &str, score: i32) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleCapability(cap))?;
        self.vlc_set(VlcSetCommand::ModuleScore(score))?;
        Ok(self)
    }

    pub fn set_callback(&mut self, activate_name: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleCbOpen(activate_name))?;
        Ok(self)
    }

    pub fn set_callbacks(
        &mut self,
        activate_name: &str,
        deactivate_name: &str,
    ) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleCbOpen(activate_name))?;
        self.vlc_set(VlcSetCommand::ModuleCbClose(deactivate_name))?;
        Ok(self)
    }

    pub fn cannot_unload_broken_library(&mut self) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleNoUnload)?;
        Ok(self)
    }

    pub fn set_text_domain(&mut self, dom: &str) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ModuleTextdomain(dom))?;
        Ok(self)
    }

    // -- Config item DSL helpers (`add_*_inner`) --

    fn add_type_inner(&mut self, ty: VlcConfigType) -> VlcResult<()> {
        self.vlc_set(VlcSetCommand::ConfigCreate(ty))
    }

    fn add_typedesc_inner(
        &mut self,
        ty: VlcConfigType,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<()> {
        self.add_type_inner(ty)?;
        self.vlc_set(VlcSetCommand::ConfigDesc { text, longtext })
    }

    fn add_typename_inner(
        &mut self,
        ty: VlcConfigType,
        name: &str,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<()> {
        self.add_typedesc_inner(ty, text, longtext)?;
        self.vlc_set(VlcSetCommand::ConfigName(name))
    }

    fn add_string_inner(
        &mut self,
        ty: VlcConfigType,
        name: &str,
        text: Option<&str>,
        longtext: Option<&str>,
        value: Option<&str>,
    ) -> VlcResult<()> {
        self.add_typename_inner(ty, name, text, longtext)?;
        let val = match value {
            Some(s) => VlcConfigValue::String(s.to_string()),
            None => VlcConfigValue::Unset,
        };
        self.vlc_set(VlcSetCommand::ConfigValue(val))
    }

    fn add_int_inner(
        &mut self,
        ty: VlcConfigType,
        name: &str,
        text: Option<&str>,
        longtext: Option<&str>,
        value: i64,
    ) -> VlcResult<()> {
        self.add_typename_inner(ty, name, text, longtext)?;
        self.vlc_set(VlcSetCommand::ConfigValue(VlcConfigValue::Int(value)))
    }

    // -- Public config item DSL --

    pub fn set_subcategory(&mut self, id: VlcConfigSubcat) -> VlcResult<&mut Self> {
        self.add_type_inner(VlcConfigType::Subcategory)?;
        self.vlc_set(VlcSetCommand::ConfigValue(VlcConfigValue::Int(id as i32 as i64)))?;
        Ok(self)
    }

    pub fn set_section(
        &mut self,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_typedesc_inner(VlcConfigType::Section, text, longtext)?;
        Ok(self)
    }

    pub fn add_string(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::String, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_password(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::Password, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_loadfile(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::LoadFile, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_savefile(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::SaveFile, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_directory(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::Directory, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_font(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::Font, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_module(
        &mut self,
        name: &str,
        cap: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::Module, name, text, longtext, value)?;
        self.vlc_set(VlcSetCommand::ConfigCapability(cap))?;
        Ok(self)
    }

    pub fn add_module_list(
        &mut self,
        name: &str,
        cap: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_string_inner(VlcConfigType::ModuleList, name, text, longtext, value)?;
        self.vlc_set(VlcSetCommand::ConfigCapability(cap))?;
        Ok(self)
    }

    pub fn add_integer(
        &mut self,
        name: &str,
        value: i64,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_int_inner(VlcConfigType::Integer, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_rgb(
        &mut self,
        name: &str,
        value: i64,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_int_inner(VlcConfigType::Rgb, name, text, longtext, value)?;
        self.change_integer_range(0, 0x00FF_FFFF)?;
        Ok(self)
    }

    /// Registers both `"global-{name}"` (unset `KEY_UNSET`) and `"{name}"` with `value`.
    pub fn add_key(
        &mut self,
        name: &str,
        value: Option<&str>,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        let global_name = format!("global-{name}");
        self.add_string_inner(VlcConfigType::Key, &global_name, text, longtext, None)?;
        self.add_string_inner(VlcConfigType::Key, name, text, longtext, value)?;
        Ok(self)
    }

    pub fn add_integer_with_range(
        &mut self,
        name: &str,
        value: i64,
        min: i64,
        max: i64,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_integer(name, value, text, longtext)?;
        self.change_integer_range(min, max)?;
        Ok(self)
    }

    pub fn add_float(
        &mut self,
        name: &str,
        value: f64,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_typename_inner(VlcConfigType::Float, name, text, longtext)?;
        self.vlc_set(VlcSetCommand::ConfigValue(VlcConfigValue::Float(value)))?;
        Ok(self)
    }

    pub fn add_float_with_range(
        &mut self,
        name: &str,
        value: f64,
        min: f64,
        max: f64,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_float(name, value, text, longtext)?;
        self.change_float_range(min, max)?;
        Ok(self)
    }

    pub fn add_bool(
        &mut self,
        name: &str,
        value: bool,
        text: Option<&str>,
        longtext: Option<&str>,
    ) -> VlcResult<&mut Self> {
        self.add_typename_inner(VlcConfigType::Bool, name, text, longtext)?;
        if value {
            self.vlc_set(VlcSetCommand::ConfigValue(VlcConfigValue::Bool(true)))?;
        }
        Ok(self)
    }

    // -- Obsolete option helpers --

    fn add_obsolete_inner(&mut self, name: &str, ty: VlcConfigType) -> VlcResult<&mut Self> {
        self.add_type_inner(ty)?;
        self.vlc_set(VlcSetCommand::ConfigName(name))?;
        self.vlc_set(VlcSetCommand::ConfigRemoved)?;
        Ok(self)
    }

    pub fn add_obsolete_bool(&mut self, name: &str) -> VlcResult<&mut Self> {
        self.add_obsolete_inner(name, VlcConfigType::Bool)
    }

    pub fn add_obsolete_integer(&mut self, name: &str) -> VlcResult<&mut Self> {
        self.add_obsolete_inner(name, VlcConfigType::Integer)
    }

    pub fn add_obsolete_float(&mut self, name: &str) -> VlcResult<&mut Self> {
        self.add_obsolete_inner(name, VlcConfigType::Float)
    }

    pub fn add_obsolete_string(&mut self, name: &str) -> VlcResult<&mut Self> {
        self.add_obsolete_inner(name, VlcConfigType::String)
    }

    // -- Modifier methods for active config option --

    pub fn change_short(&mut self, ch: char) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ConfigShortcut(ch))?;
        Ok(self)
    }

    pub fn change_string_list(
        &mut self,
        values: &[&str],
        labels: &[&str],
    ) -> VlcResult<&mut Self> {
        if values.len() != labels.len() {
            return Err(VlcError::InvalidArg(format!(
                "change_string_list length mismatch: {} values vs {} labels",
                values.len(),
                labels.len()
            )));
        }
        let pairs = values
            .iter()
            .zip(labels.iter())
            .map(|(v, l)| ((*v).to_string(), (*l).to_string()))
            .collect();
        self.vlc_set(VlcSetCommand::ConfigList(VlcConfigList::String(pairs)))?;
        Ok(self)
    }

    pub fn change_integer_list(
        &mut self,
        values: &[i64],
        labels: &[&str],
    ) -> VlcResult<&mut Self> {
        if values.len() != labels.len() {
            return Err(VlcError::InvalidArg(format!(
                "change_integer_list length mismatch: {} values vs {} labels",
                values.len(),
                labels.len()
            )));
        }
        let pairs = values
            .iter()
            .zip(labels.iter())
            .map(|(v, l)| (*v, (*l).to_string()))
            .collect();
        self.vlc_set(VlcSetCommand::ConfigList(VlcConfigList::Int(pairs)))?;
        Ok(self)
    }

    pub fn change_integer_range(&mut self, minv: i64, maxv: i64) -> VlcResult<&mut Self> {
        if minv > maxv {
            return Err(VlcError::InvalidArg(format!(
                "invalid integer range: min {minv} > max {maxv}"
            )));
        }
        self.vlc_set(VlcSetCommand::ConfigRange(VlcConfigRange::Int {
            min: minv,
            max: maxv,
        }))?;
        Ok(self)
    }

    pub fn change_float_range(&mut self, minv: f64, maxv: f64) -> VlcResult<&mut Self> {
        if !(minv <= maxv) {
            return Err(VlcError::InvalidArg(format!(
                "invalid float range: min {minv} > max {maxv}"
            )));
        }
        self.vlc_set(VlcSetCommand::ConfigRange(VlcConfigRange::Float {
            min: minv,
            max: maxv,
        }))?;
        Ok(self)
    }

    pub fn change_private(&mut self) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ConfigPrivate)?;
        Ok(self)
    }

    /// Marks the active option both private and volatile, mirroring C `change_volatile()`.
    pub fn change_volatile(&mut self) -> VlcResult<&mut Self> {
        self.change_private()?;
        self.vlc_set(VlcSetCommand::ConfigVolatile)?;
        Ok(self)
    }

    pub fn change_safe(&mut self) -> VlcResult<&mut Self> {
        self.vlc_set(VlcSetCommand::ConfigSafe)?;
        Ok(self)
    }

    /// Finalizes registration (`vlc_module_end()`) and returns the built [`VlcPluginDescriptor`].
    pub fn vlc_module_end(mut self) -> VlcResult<VlcPluginDescriptor> {
        if self.modules.is_empty() {
            return Err(VlcError::InvalidArg(
                "plugin must define at least one module".to_string(),
            ));
        }
        self.ended = true;
        Ok(VlcPluginDescriptor {
            metadata: self.metadata,
            modules: self.modules,
            configs: self.configs,
            cfg_int_enum: self.cfg_int_enum,
            cfg_str_enum: self.cfg_str_enum,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abi_constants_and_type_classifiers() {
        assert_eq!(VLC_API_VERSION_STRING, "4.0.6");
        assert_eq!(VLC_MODULE_CREATE, 0);
        assert_eq!(VLC_CONFIG_CREATE, 1);
        assert_eq!(VLC_MODULE_CPU_REQUIREMENT, 0x100);
        assert_eq!(VLC_MODULE_HELP_HTML, 0x10C);
        assert_eq!(VLC_CONFIG_NAME, 0x1000);
        assert_eq!(VLC_CONFIG_LIST_CB_OBSOLETE, 0x1010);

        assert_eq!(VlcModuleProperty::try_from(0x102), Ok(VlcModuleProperty::ModuleCapability));
        assert!(VlcModuleProperty::try_from(0x9999).is_err());

        assert!(!config_item(CONFIG_HINT_CATEGORY));
        assert!(!config_item(CONFIG_SUBCATEGORY));
        assert!(!config_item(CONFIG_SECTION));
        assert!(config_item(CONFIG_ITEM_FLOAT));
        assert!(config_item(CONFIG_ITEM_RGB));
        assert!(config_item(CONFIG_ITEM_FONT));

        assert_eq!(config_class(CONFIG_ITEM_PASSWORD), CONFIG_ITEM_STRING);
        assert_eq!(config_class(CONFIG_ITEM_RGB), CONFIG_ITEM_INTEGER);
        assert!(is_config_string_type(CONFIG_ITEM_MODULE_LIST_CAT));
        assert!(!is_config_string_type(CONFIG_ITEM_INTEGER));
        assert!(is_config_integer_type(CONFIG_ITEM_RGB));
        assert!(is_config_float_type(CONFIG_ITEM_FLOAT));
        assert!(!is_config_float_type(CONFIG_ITEM_INTEGER));
    }

    #[test]
    fn test_categories_subcategories_and_symbol_names() {
        assert_eq!(VlcConfigSubcat::Hidden.category(), VlcConfigCat::Hidden);
        assert_eq!(VlcConfigSubcat::Unknown.category(), VlcConfigCat::Unknown);
        assert_eq!(VlcConfigSubcat::InterfaceHotkeys.category(), VlcConfigCat::Interface);
        assert_eq!(VlcConfigSubcat::AudioResampler.category(), VlcConfigCat::Audio);
        assert_eq!(VlcConfigSubcat::VideoSplitter.category(), VlcConfigCat::Video);
        assert_eq!(VlcConfigSubcat::InputDemux.category(), VlcConfigCat::Input);
        assert_eq!(VlcConfigSubcat::SoutRenderer.category(), VlcConfigCat::Sout);
        assert_eq!(VlcConfigSubcat::AdvancedNetwork.category(), VlcConfigCat::Advanced);
        assert_eq!(VlcConfigSubcat::PlaylistExport.category(), VlcConfigCat::Playlist);

        assert_eq!(VlcConfigSubcat::try_from(403), Ok(VlcConfigSubcat::InputDemux));
        assert!(VlcConfigSubcat::try_from(999).is_err());

        assert_eq!(vlc_module_entry_name("mp4"), "vlc_entry__mp4");
        assert_eq!(vlc_symbol_name("vlc_entry", None), "vlc_entry");
        assert_eq!(vlc_symbol_name("vlc_entry", Some("avcodec")), "vlc_entry__avcodec");
        assert_eq!(
            VLC_COPYRIGHT_VIDEOLAN,
            "Copyright (C) the VideoLAN VLC media player developers"
        );
        assert_eq!(
            VLC_LICENSE_LGPL_2_1_PLUS,
            "Licensed under the terms of the GNU Lesser General Public License, version 2.1 or later."
        );
        assert_eq!(
            VLC_LICENSE_GPL_2_PLUS,
            "Licensed under the terms of the GNU General Public License, version 2 or later."
        );
    }

    #[test]
    fn test_plugin_builder_dsl_and_modifiers() {
        let mut b = VlcPluginBuilder::vlc_module_begin("dummy_plugin").unwrap();
        b.set_shortname("Dummy")
            .unwrap()
            .set_description("Dummy decoder")
            .unwrap()
            .set_capability("video decoder", 100)
            .unwrap()
            .set_callbacks("Open", "Close")
            .unwrap()
            .add_shortcut(&["dum", "dummy2"])
            .unwrap()
            .set_subcategory(VlcConfigSubcat::InputVcodec)
            .unwrap()
            .add_integer_with_range("threads", 4, 1, 64, Some("Threads"), None)
            .unwrap()
            .change_safe()
            .unwrap()
            .add_rgb("tint", 0x112233, Some("Tint"), None)
            .unwrap()
            .change_volatile()
            .unwrap()
            .add_key("snapshot-key", Some("Shift+S"), Some("Snapshot"), None)
            .unwrap()
            .add_string("mode", Some("auto"), Some("Mode"), None)
            .unwrap()
            .change_string_list(&["auto", "fast"], &["Automatic", "Fast"])
            .unwrap()
            .add_obsolete_bool("old-flag")
            .unwrap()
            .add_submodule()
            .unwrap()
            .set_capability("audio decoder", 50)
            .unwrap();

        let desc = b.vlc_module_end().unwrap();
        assert_eq!(desc.modules.len(), 2);
        let primary = desc.primary_module().unwrap();
        assert_eq!(primary.name, "dummy_plugin");
        assert_eq!(primary.score, 100);
        assert_eq!(primary.cb_open_name.as_deref(), Some("Open"));
        assert_eq!(primary.cb_close_name.as_deref(), Some("Close"));
        assert!(desc.find_module("dum").is_some());

        let threads = desc.find_config("threads").unwrap();
        assert!(threads.is_safe);
        assert_eq!(threads.range, VlcConfigRange::Int { min: 1, max: 64 });

        let tint = desc.find_config("tint").unwrap();
        assert!(tint.is_private);
        assert!(tint.is_volatile);
        assert_eq!(tint.range, VlcConfigRange::Int { min: 0, max: 0x00FF_FFFF });

        let global_key = desc.find_config("global-snapshot-key").unwrap();
        assert_eq!(global_key.value, VlcConfigValue::Unset);
        let local_key = desc.find_config("snapshot-key").unwrap();
        assert_eq!(local_key.value, VlcConfigValue::String("Shift+S".into()));

        assert!(desc.find_config("old-flag").unwrap().is_removed);
        assert!(desc.active_configs().all(|c| c.name.as_deref() != Some("old-flag")));
    }

    #[test]
    fn test_config_validation_and_error_guards() {
        let mut empty = VlcPluginBuilder::new();
        assert!(empty.set_capability("demux", 10).is_err());
        assert!(empty.change_safe().is_err());
        assert!(empty.vlc_module_end().is_err());

        let mut b = VlcPluginBuilder::vlc_module_begin("validator").unwrap();
        b.add_float_with_range("gain", 1.0, 0.0, 2.0, Some("Gain"), None)
            .unwrap()
            .add_obsolete_integer("legacy-int")
            .unwrap();
        let desc = b.vlc_module_end().unwrap();

        let gain = desc.find_config("gain").unwrap();
        assert!(gain.validate_value(&VlcConfigValue::Float(1.5)).is_ok());
        assert!(gain.validate_value(&VlcConfigValue::Float(3.0)).is_err());
        assert!(gain.validate_value(&VlcConfigValue::Float(f64::NAN)).is_err());
        assert!(gain.validate_value(&VlcConfigValue::Int(1)).is_err());

        let legacy = desc.find_config("legacy-int").unwrap();
        assert!(legacy.validate_value(&VlcConfigValue::Int(0)).is_err());
    }
}
