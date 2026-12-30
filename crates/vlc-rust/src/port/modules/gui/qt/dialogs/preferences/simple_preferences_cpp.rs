//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/simple_preferences.cpp`
//! (with companion constants/types from `simple_preferences.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/preferences/simple_preferences.cpp`
//! - Copyright (C) 2006-2010 the VideoLAN team
//! - Authors: Clément Stenac, Antoine Cellerier, Jean-Baptiste Kempf
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::prelude::*;

/// Category icon height in logical pixels (`ICON_HEIGHT`).
pub const ICON_HEIGHT: i32 = 48;
/// Category icon width in logical pixels (`ICON_WIDTH`).
pub const ICON_WIDTH: i32 = 48;

/// Default audio output volume scale matching `AOUT_VOLUME_DEFAULT` (`vlc_aout.h`).
pub const AOUT_VOLUME_DEFAULT: f32 = 256.0;

/// Settings key used to persist the selected Qt widget style on non-Windows platforms.
pub const STYLE_SETTINGS_KEY: &str = "MainWindow/QtStyle";

/// URL advertised in the skins hint label.
pub const VLC_SKINS_URL: &str = "https://www.videolan.org/vlc/skins.php";

/// Windows registry path for VLC user language preference.
pub const VLC_REG_KEY_PATH: &str = "Software\\VideoLAN\\VLC\\";
/// Windows registry value name for VLC user language preference.
pub const VLC_REG_LANG_VALUE: &str = "Lang";
/// Windows registry path for VLC installation command lookup.
pub const VLC_REG_INSTALL_KEY: &str = "Software\\VideoLAN\\VLC";

/// Scale slider/spinbox integer percentage multiplier (`intfScaleFloatFactor`).
pub const INTF_SCALE_FLOAT_FACTOR: f64 = 100.0;

/// Simple preferences panel category identifiers (`simple_preferences.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum SPrefsCat {
    Interface = 0,
    Audio = 1,
    Video = 2,
    Subtitles = 3,
    InputAndCodecs = 4,
    Hotkeys = 5,
    MediaLibrary = 6,
    Max = 7,
}

/// Default category selected when opening Simple Preferences (`SPrefsDefaultCat`).
pub const SPREFS_DEFAULT_CAT: SPrefsCat = SPrefsCat::Interface;

impl SPrefsCat {
    /// Converts a raw category index into `SPrefsCat` (excluding `Max`).
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Interface),
            1 => Some(Self::Audio),
            2 => Some(Self::Video),
            3 => Some(Self::Subtitles),
            4 => Some(Self::InputAndCodecs),
            5 => Some(Self::Hotkeys),
            6 => Some(Self::MediaLibrary),
            _ => None,
        }
    }
}

/// Caching latency presets in milliseconds (`simple_preferences.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum CachingPreset {
    Custom = 0,
    Lowest = 100,
    Low = 200,
    Normal = 300,
    High = 500,
    Higher = 1000,
}

impl CachingPreset {
    /// Maps an integer `file-caching` value to a known preset.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Custom),
            100 => Some(Self::Lowest),
            200 => Some(Self::Low),
            300 => Some(Self::Normal),
            500 => Some(Self::High),
            1000 => Some(Self::Higher),
            _ => None,
        }
    }

    /// Returns the human-readable UI label for this preset.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::Lowest => "Lowest latency",
            Self::Low => "Low latency",
            Self::Normal => "Normal",
            Self::High => "High latency",
            Self::Higher => "Higher latency",
        }
    }

    /// All caching presets in combo-box insertion order.
    pub const ALL: [Self; 6] = [
        Self::Custom,
        Self::Lowest,
        Self::Low,
        Self::Normal,
        Self::High,
        Self::Higher,
    ];
}

/// Target platform selector for platform-conditional preferences logic.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TargetPlatform {
    Windows,
    Linux,
    MacOs,
    Os2,
    Other,
}

impl TargetPlatform {
    /// Detects the host compile target.
    pub const fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        {
            Self::Other
        }
    }
}

/// Interface layout mode radio/image selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum InterfaceLayout {
    Modern = 0,
    Classic = 1,
    Skins = 2,
}

impl InterfaceLayout {
    /// Converts a radio/button-group ID into `InterfaceLayout`.
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Modern),
            1 => Some(Self::Classic),
            2 => Some(Self::Skins),
            _ => None,
        }
    }
}

/// Tri-state checkbox state matching `Qt::CheckState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckState {
    Unchecked,
    PartiallyChecked,
    Checked,
}

/// Entry in `language_map` (`simple_preferences.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LanguageEntry {
    pub iso: &'static str,
    pub name: &'static str,
}

/// Complete 60-entry `language_map` preserved verbatim from `simple_preferences.cpp`.
pub const LANGUAGE_MAP: [LanguageEntry; 60] = [
    LanguageEntry { iso: "auto", name: "Auto" },
    LanguageEntry { iso: "en", name: "American English" },
    LanguageEntry { iso: "ar", name: "عربي" },
    LanguageEntry { iso: "bn", name: "বাংলা" },
    LanguageEntry { iso: "pt_BR", name: "Português Brasileiro" },
    LanguageEntry { iso: "en_GB", name: "British English" },
    LanguageEntry { iso: "el", name: "Νέα Ελληνικά" },
    LanguageEntry { iso: "bg", name: "български език" },
    LanguageEntry { iso: "ca", name: "Català" },
    LanguageEntry { iso: "zh_TW", name: "正體中文" },
    LanguageEntry { iso: "cs", name: "Čeština" },
    LanguageEntry { iso: "cy", name: "Cymraeg" },
    LanguageEntry { iso: "da", name: "Dansk" },
    LanguageEntry { iso: "nl", name: "Nederlands" },
    LanguageEntry { iso: "fi", name: "Suomi" },
    LanguageEntry { iso: "et", name: "eesti keel" },
    LanguageEntry { iso: "eu", name: "Euskara" },
    LanguageEntry { iso: "fr", name: "Français" },
    LanguageEntry { iso: "ga", name: "Gaeilge" },
    LanguageEntry { iso: "gd", name: "Gàidhlig" },
    LanguageEntry { iso: "gl", name: "Galego" },
    LanguageEntry { iso: "ka", name: "ქართული" },
    LanguageEntry { iso: "de", name: "Deutsch" },
    LanguageEntry { iso: "he", name: "עברית" },
    LanguageEntry { iso: "hr", name: "hrvatski" },
    LanguageEntry { iso: "hu", name: "Magyar" },
    LanguageEntry { iso: "hy", name: "հայերեն" },
    LanguageEntry { iso: "is", name: "íslenska" },
    LanguageEntry { iso: "id", name: "Bahasa Indonesia" },
    LanguageEntry { iso: "it", name: "Italiano" },
    LanguageEntry { iso: "ja", name: "日本語" },
    LanguageEntry { iso: "ko", name: "한국어" },
    LanguageEntry { iso: "lt", name: "lietuvių" },
    LanguageEntry { iso: "mn", name: "Монгол хэл" },
    LanguageEntry { iso: "ms", name: "Melayu" },
    LanguageEntry { iso: "nb", name: "Bokmål" },
    LanguageEntry { iso: "nn", name: "Nynorsk" },
    LanguageEntry { iso: "kk", name: "Қазақ тілі" },
    LanguageEntry { iso: "km", name: "ភាសាខ្មែរ" },
    LanguageEntry { iso: "ne", name: "नेपाली" },
    LanguageEntry { iso: "oc", name: "Occitan" },
    LanguageEntry { iso: "fa", name: "فارسی" },
    LanguageEntry { iso: "pl", name: "Polski" },
    LanguageEntry { iso: "pt_PT", name: "Português" },
    LanguageEntry { iso: "pa", name: "ਪੰਜਾਬੀ" },
    LanguageEntry { iso: "ro", name: "Română" },
    LanguageEntry { iso: "ru", name: "Русский" },
    LanguageEntry { iso: "zh_CN", name: "简体中文" },
    LanguageEntry { iso: "si", name: "සිංහල" },
    LanguageEntry { iso: "sr", name: "српски" },
    LanguageEntry { iso: "sk", name: "Slovensky" },
    LanguageEntry { iso: "sl", name: "slovenščina" },
    LanguageEntry { iso: "ckb", name: "کوردیی سۆرانی" },
    LanguageEntry { iso: "es", name: "Español" },
    LanguageEntry { iso: "sv", name: "Svenska" },
    LanguageEntry { iso: "te", name: "తెలుగు" },
    LanguageEntry { iso: "tr", name: "Türkçe" },
    LanguageEntry { iso: "uk", name: "украї́нська мо́ва" },
    LanguageEntry { iso: "vi", name: "tiếng Việt" },
    LanguageEntry { iso: "wa", name: "Walon" },
];

/// Looks up a language entry index by ISO code.
pub fn lookup_language_index(iso: &str) -> Option<usize> {
    LANGUAGE_MAP.iter().position(|entry| entry.iso == iso)
}

/// Looks up the display name for an ISO language code.
pub fn lookup_language_name(iso: &str) -> Option<&'static str> {
    LANGUAGE_MAP
        .iter()
        .find(|entry| entry.iso == iso)
        .map(|entry| entry.name)
}

/// Windows audio file association extensions (`aTa(...)` in `assoDialog`).
pub const AUDIO_ASSOC_EXTENSIONS: [&str; 48] = [
    ".3ga", ".669", ".a52", ".aac", ".ac3", ".adt", ".adts", ".aif", ".aifc", ".aiff", ".au",
    ".amr", ".aob", ".ape", ".caf", ".cda", ".dts", ".flac", ".it", ".m4a", ".m4p", ".mid", ".mka",
    ".mlp", ".mod", ".mp1", ".mp2", ".mp3", ".mpc", ".mpga", ".oga", ".oma", ".opus", ".qcp",
    ".ra", ".rmi", ".snd", ".s3m", ".spx", ".tta", ".voc", ".vqf", ".w64", ".wav", ".wma", ".wv",
    ".xa", ".xm",
];

/// Windows video file association extensions (`aTv(...)` in `assoDialog`).
pub const VIDEO_ASSOC_EXTENSIONS: [&str; 56] = [
    ".3g2", ".3gp", ".3gp2", ".3gpp", ".amrec", ".amv", ".asf", ".avi", ".bik", ".divx", ".drc",
    ".dv", ".f4v", ".flv", ".gvi", ".gxf", ".m1v", ".m2t", ".m2v", ".m2ts", ".m4v", ".mkv", ".mov",
    ".mp2v", ".mp4", ".mp4v", ".mpa", ".mpe", ".mpeg", ".mpeg1", ".mpeg2", ".mpeg4", ".mpg",
    ".mpv2", ".mts", ".mtv", ".mxf", ".nsv", ".nuv", ".ogg", ".ogm", ".ogx", ".ogv", ".rec", ".rm",
    ".rmvb", ".rpl", ".thp", ".tod", ".ts", ".tts", ".vob", ".vro", ".webm", ".wmv", ".xesc",
];

/// Windows playlist file association extensions (`aTo(...)` in `assoDialog`).
pub const PLAYLIST_ASSOC_EXTENSIONS: [&str; 12] = [
    ".asx", ".b4s", ".cue", ".ifo", ".m3u", ".m3u8", ".pls", ".ram", ".sdp", ".vlc", ".wvx",
    ".xspf",
];

/// Metadata for a category button in `SPrefsCatList`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SPrefsCategoryMeta {
    pub category: SPrefsCat,
    pub title: &'static str,
    pub tooltip: &'static str,
    pub icon_path: &'static str,
    pub min_button_width: i32,
}

/// Category selector list matching `SPrefsCatList`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SPrefsCatList {
    pub items: Vec<SPrefsCategoryMeta>,
    pub selected: SPrefsCat,
    pub min_width: i32,
    pub spacing: i32,
}

impl SPrefsCatList {
    /// Builds the category list, optionally including Media Library if an ML instance exists.
    pub fn new(has_medialibrary: bool) -> Self {
        let min_btn_width = 40 + ICON_WIDTH;
        let mut items = vec![
            SPrefsCategoryMeta {
                category: SPrefsCat::Interface,
                title: "Interface",
                tooltip: "Interface Settings",
                icon_path: ":/prefsmenu/spref_interface.png",
                min_button_width: min_btn_width,
            },
            SPrefsCategoryMeta {
                category: SPrefsCat::Audio,
                title: "Audio",
                tooltip: "Audio Settings",
                icon_path: ":/prefsmenu/spref_audio.png",
                min_button_width: min_btn_width,
            },
            SPrefsCategoryMeta {
                category: SPrefsCat::Video,
                title: "Video",
                tooltip: "Video Settings",
                icon_path: ":/prefsmenu/spref_video.png",
                min_button_width: min_btn_width,
            },
            SPrefsCategoryMeta {
                category: SPrefsCat::Subtitles,
                title: "Subtitles / OSD",
                tooltip: "Subtitle & On Screen Display Settings",
                icon_path: ":/prefsmenu/spref_subtitles.png",
                min_button_width: min_btn_width,
            },
            SPrefsCategoryMeta {
                category: SPrefsCat::InputAndCodecs,
                title: "Input / Codecs",
                tooltip: "Input & Codecs Settings",
                icon_path: ":/prefsmenu/spref_input.png",
                min_button_width: min_btn_width,
            },
            SPrefsCategoryMeta {
                category: SPrefsCat::Hotkeys,
                title: "Hotkeys",
                tooltip: "Configure Hotkeys",
                icon_path: ":/prefsmenu/spref_hotkeys.png",
                min_button_width: min_btn_width,
            },
        ];

        if has_medialibrary {
            items.push(SPrefsCategoryMeta {
                category: SPrefsCat::MediaLibrary,
                title: "Media Library",
                tooltip: "Media Library Settings",
                icon_path: ":/prefsmenu/spref_medialibrary.png",
                min_button_width: min_btn_width,
            });
        }

        Self {
            items,
            selected: SPREFS_DEFAULT_CAT,
            min_width: ICON_HEIGHT * 6 + 10,
            spacing: 1,
        }
    }

    /// Switches the active panel (`SPrefsCatList::switchPanel`) and returns its numeric index.
    pub fn switch_panel(&mut self, index: i32) -> Option<i32> {
        let cat = SPrefsCat::from_i32(index)?;
        if self.items.iter().any(|item| item.category == cat) {
            self.selected = cat;
            Some(index)
        } else {
            None
        }
    }
}

/// Abstract backend providing VLC configuration, module presence, and interface state.
pub trait PrefBackend {
    fn config_exists(&self, option: &str) -> bool;
    fn get_int(&self, option: &str) -> Option<i64>;
    fn put_int(&mut self, option: &str, value: i64) -> VlcResult<()>;
    fn get_float(&self, option: &str) -> Option<f32>;
    fn put_float(&mut self, option: &str, value: f32) -> VlcResult<()>;
    fn get_str(&self, option: &str) -> Option<String>;
    fn put_str(&mut self, option: &str, value: &str) -> VlcResult<()>;
    fn module_exists(&self, module_name: &str) -> bool;
    fn exist_intf(&self, intf_name: &str) -> bool;
    fn add_intf(&mut self, intf_name: &str);
    fn remove_intf(&mut self, intf_name: &str);
}

/// In-memory pure-Rust `PrefBackend` implementation for deterministic operation and testing.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPrefBackend {
    pub configs: HashMap<String, VlcValue>,
    pub modules: HashSet<String>,
    pub interfaces: HashSet<String>,
    pub settings: HashMap<String, String>,
}

impl InMemoryPrefBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_config(&mut self, option: impl Into<String>, value: VlcValue) {
        self.configs.insert(option.into(), value);
    }

    pub fn register_module(&mut self, module_name: impl Into<String>) {
        self.modules.insert(module_name.into());
    }

    pub fn register_intf(&mut self, intf_name: impl Into<String>) {
        self.interfaces.insert(intf_name.into());
    }

    /// Reads a Qt-settings key/value pair (`getSettings()->value(...)`).
    pub fn get_setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(|s| s.as_str())
    }

    /// Writes a Qt-settings key/value pair (`getSettings()->setValue(...)`).
    pub fn set_setting(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.settings.insert(key.into(), val.into());
    }

    /// Removes a Qt-settings key (`getSettings()->remove(...)`).
    pub fn remove_setting(&mut self, key: &str) {
        self.settings.remove(key);
    }
}

impl PrefBackend for InMemoryPrefBackend {
    fn config_exists(&self, option: &str) -> bool {
        self.configs.contains_key(option)
    }

    fn get_int(&self, option: &str) -> Option<i64> {
        match self.configs.get(option) {
            Some(VlcValue::Int(v)) => Some(*v),
            Some(VlcValue::Bool(b)) => Some(if *b { 1 } else { 0 }),
            _ => None,
        }
    }

    fn put_int(&mut self, option: &str, value: i64) -> VlcResult<()> {
        if let Some(slot) = self.configs.get_mut(option) {
            match slot {
                VlcValue::Bool(_) => *slot = VlcValue::Bool(value != 0),
                _ => *slot = VlcValue::Int(value),
            }
        } else {
            self.configs.insert(option.to_string(), VlcValue::Int(value));
        }
        Ok(())
    }

    fn get_float(&self, option: &str) -> Option<f32> {
        match self.configs.get(option) {
            Some(VlcValue::Float(v)) => Some(*v),
            Some(VlcValue::Int(v)) => Some(*v as f32),
            _ => None,
        }
    }

    fn put_float(&mut self, option: &str, value: f32) -> VlcResult<()> {
        self.configs
            .insert(option.to_string(), VlcValue::Float(value));
        Ok(())
    }

    fn get_str(&self, option: &str) -> Option<String> {
        match self.configs.get(option) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn put_str(&mut self, option: &str, value: &str) -> VlcResult<()> {
        self.configs
            .insert(option.to_string(), VlcValue::String(value.to_string()));
        Ok(())
    }

    fn module_exists(&self, module_name: &str) -> bool {
        self.modules.contains(module_name)
    }

    fn exist_intf(&self, intf_name: &str) -> bool {
        self.interfaces.contains(intf_name)
    }

    fn add_intf(&mut self, intf_name: &str) {
        self.interfaces.insert(intf_name.to_string());
    }

    fn remove_intf(&mut self, intf_name: &str) {
        self.interfaces.remove(intf_name);
    }
}

/// Captures an initial control property so it can be reverted if preferences are canceled
/// (`PropertyResetter` in `simple_preferences.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyResetter {
    pub control: String,
    pub property: String,
    pub initial_value: VlcValue,
}

impl PropertyResetter {
    pub fn new(
        control: impl Into<String>,
        property: impl Into<String>,
        initial_value: VlcValue,
    ) -> Self {
        Self {
            control: control.into(),
            property: property.into(),
            initial_value,
        }
    }

    /// Applies the initial property value back into a property store.
    pub fn reset(&self, properties: &mut HashMap<(String, String), VlcValue>) -> VlcResult<()> {
        let key = (self.control.clone(), self.property.clone());
        if properties.contains_key(&key) {
            properties.insert(key, self.initial_value.clone());
            Ok(())
        } else {
            Err(VlcError::NoVar)
        }
    }
}

/// Computes the default audio volume percentage (`0..`) for the given audio output module
/// (`getDefaultAudioVolume` in `simple_preferences.cpp`), returning `-1` when unavailable.
pub fn get_default_audio_volume(
    backend: &dyn PrefBackend,
    aout: &str,
    platform: TargetPlatform,
) -> i32 {
    if aout.is_empty() || aout == "any" {
        return match platform {
            TargetPlatform::Windows => {
                let vol = backend.get_float("mmdevice-volume").unwrap_or(0.0);
                (vol * 100.0 + 0.5) as i32
            }
            _ => -1,
        };
    }

    if aout == "pulse" {
        return -1;
    }

    if platform == TargetPlatform::Linux && aout == "alsa" && backend.module_exists("alsa") {
        let gain = backend.get_float("alsa-gain").unwrap_or(0.0);
        return (gain.cbrt() * 100.0 + 0.5) as i32;
    }

    if platform == TargetPlatform::Windows && aout == "mmdevice" {
        let vol = backend.get_float("mmdevice-volume").unwrap_or(0.0);
        return (vol * 100.0 + 0.5) as i32;
    }

    if platform == TargetPlatform::MacOs && aout == "auhal" && backend.module_exists("auhal") {
        let vol = backend.get_float("auhal-volume").unwrap_or(0.0);
        return ((vol * 100.0 + 0.5) / AOUT_VOLUME_DEFAULT) as i32;
    }

    if aout == "jack" {
        let gain = backend.get_float("jack-gain").unwrap_or(0.0);
        return (gain.cbrt() * 100.0 + 0.5) as i32;
    }

    if platform == TargetPlatform::Os2 && aout == "kai" {
        let gain = backend.get_float("kai-gain").unwrap_or(0.0);
        return (gain.cbrt() * 100.0 + 0.5) as i32;
    }

    if platform == TargetPlatform::Windows && aout == "waveout" {
        let vol = backend.get_float("waveout-volume").unwrap_or(0.0);
        return (vol * 100.0 + 0.5) as i32;
    }

    -1
}

/// Parses a colon-separated `audio-filter` string, skipping empty segments.
pub fn parse_audio_filters(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or("")
        .split(':')
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

/// Adds or removes `"normvol"` from `filters` and returns the serialized `:`-joined string.
pub fn update_normvol_filter(filters: &mut Vec<String>, enabled: bool) -> String {
    if enabled && !filters.iter().any(|f| f == "normvol") {
        filters.push("normvol".to_string());
    } else if !enabled {
        filters.retain(|f| f != "normvol");
    }
    filters.join(":")
}

/// Detects whether `file-caching`, `network-caching`, `disc-caching`, and `live-caching`
/// match one of the predefined `CachingPreset` levels.
///
/// Preserves upstream C integer arithmetic `10 / 3 == 3` for `network-caching`.
pub fn detect_caching_preset(backend: &dyn PrefBackend) -> Option<CachingPreset> {
    let i_cache = backend.get_int("file-caching")?;
    let network = backend.get_int("network-caching")?;
    let disc = backend.get_int("disc-caching")?;
    let live = backend.get_int("live-caching")?;

    let net_factor: i64 = 10 / 3;
    let equal = (i_cache * net_factor == network) && (i_cache == disc) && (i_cache == live);
    if equal {
        i32::try_from(i_cache).ok().and_then(CachingPreset::from_i32)
    } else {
        None
    }
}

/// Applies a non-zero caching preset across `file-caching`, `network-caching`,
/// `disc-caching`, and `live-caching` (`CaC` macro in `SPrefsPanel::apply`).
pub fn apply_caching_preset(backend: &mut dyn PrefBackend, combo_value: i32) -> VlcResult<()> {
    if combo_value != 0 {
        let v = i64::from(combo_value);
        let net_factor: i64 = 10 / 3;
        backend.put_int("file-caching", v)?;
        backend.put_int("network-caching", v * net_factor)?;
        backend.put_int("disc-caching", v)?;
        backend.put_int("live-caching", v)?;
    }
    Ok(())
}

/// Detects if `dvd`, `vcd`, and (when `cdda` exists) `cd-audio` share the exact same disc path.
pub fn detect_unified_disc_device(backend: &dyn PrefBackend) -> Option<String> {
    let have_cdda = backend.module_exists("cdda");
    let dvd = backend.get_str("dvd")?;
    let vcd = backend.get_str("vcd")?;
    let cdda = if have_cdda {
        Some(backend.get_str("cd-audio")?)
    } else {
        None
    };

    if dvd == vcd && cdda.as_deref().is_none_or(|c| c == dvd) {
        Some(dvd)
    } else {
        None
    }
}

/// Applies a unified disc device path across `dvd`, `vcd`, and optionally `cd-audio`.
pub fn apply_unified_disc_device(backend: &mut dyn PrefBackend, device_path: &str) -> VlcResult<()> {
    if !device_path.is_empty() {
        backend.put_str("dvd", device_path)?;
        backend.put_str("vcd", device_path)?;
        if backend.module_exists("cdda") {
            backend.put_str("cd-audio", device_path)?;
        }
    }
    Ok(())
}

/// Filters available Qt style names for the style combobox (`SPrefsInterface`).
///
/// Mirrors upstream behavior: prepends `"System's default (<initial_style>)"`,
/// inserts separator marker semantics at index 1, and excludes `"windows11"` on Windows < 10.
pub fn build_style_combo_entries(
    initial_style: &str,
    available_styles: &[&str],
    is_windows_below_10: bool,
) -> Vec<(String, String)> {
    let mut entries = Vec::with_capacity(available_styles.len() + 1);
    entries.push((
        format!("System's default ({initial_style})"),
        initial_style.to_string(),
    ));
    for &style in available_styles {
        if is_windows_below_10 && style == "windows11" {
            continue;
        }
        entries.push((style.to_string(), style.to_string()));
    }
    entries
}

/// Generic config control binding kind used by `SPrefsPanel`.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigControlKind {
    Bool,
    Integer,
    IntegerList,
    Float,
    String,
    StringList,
    File,
    Directory,
    Font,
    Color,
    KeySelector,
}

/// Pure-Rust representation of a `ConfigControl` entry managed by `SPrefsPanel`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigBinding {
    pub option: String,
    pub kind: ConfigControlKind,
    pub enabled: bool,
    pub visible: bool,
    pub label_enabled: bool,
    pub button_enabled: bool,
    pub value: VlcValue,
}

impl ConfigBinding {
    /// Creates a standard generic control binding (`configGeneric`), disabling controls if missing.
    pub fn generic(backend: &dyn PrefBackend, option: &str, kind: ConfigControlKind) -> Self {
        let exists = backend.config_exists(option);
        let value = Self::read_initial_value(backend, option, &kind);
        Self {
            option: option.to_string(),
            kind,
            enabled: exists,
            visible: true,
            label_enabled: exists,
            button_enabled: exists,
            value,
        }
    }

    /// Creates a control binding hidden from UI when missing (`configGenericNoUi`).
    pub fn generic_no_ui(
        backend: &dyn PrefBackend,
        option: &str,
        kind: ConfigControlKind,
    ) -> Self {
        let exists = backend.config_exists(option);
        let value = Self::read_initial_value(backend, option, &kind);
        Self {
            option: option.to_string(),
            kind,
            enabled: true,
            visible: exists,
            label_enabled: exists,
            button_enabled: exists,
            value,
        }
    }

    fn read_initial_value(
        backend: &dyn PrefBackend,
        option: &str,
        kind: &ConfigControlKind,
    ) -> VlcValue {
        match kind {
            ConfigControlKind::Bool => VlcValue::Bool(backend.get_int(option).unwrap_or(0) != 0),
            ConfigControlKind::Integer | ConfigControlKind::IntegerList => {
                VlcValue::Int(backend.get_int(option).unwrap_or(0))
            }
            ConfigControlKind::Float => VlcValue::Float(backend.get_float(option).unwrap_or(0.0)),
            ConfigControlKind::String
            | ConfigControlKind::StringList
            | ConfigControlKind::File
            | ConfigControlKind::Directory
            | ConfigControlKind::Font => VlcValue::String(backend.get_str(option).unwrap_or_default()),
            ConfigControlKind::Color => VlcValue::Int(backend.get_int(option).unwrap_or(0)),
            ConfigControlKind::KeySelector => VlcValue::Void,
        }
    }

    /// Commits this binding's current value back to `PrefBackend` (`doApply`).
    pub fn do_apply(&self, backend: &mut dyn PrefBackend) -> VlcResult<()> {
        if !self.enabled || !self.visible {
            return Ok(());
        }
        match &self.value {
            VlcValue::Bool(b) => backend.put_int(&self.option, if *b { 1 } else { 0 }),
            VlcValue::Int(v) => backend.put_int(&self.option, *v),
            VlcValue::Float(f) => backend.put_float(&self.option, *f),
            VlcValue::String(s) => backend.put_str(&self.option, s),
            VlcValue::Coords { .. } | VlcValue::Void => Ok(()),
        }
    }
}

/// Per-aout audio device widget group (`AudioControlGroup` in `simple_preferences.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioControlGroup {
    pub key: String,
    pub property: String,
    pub has_browse_button: bool,
    pub label_visible: bool,
    pub widget_visible: bool,
    pub button_visible: bool,
}

/// Visibility and volume state computed by `SPrefsPanel::updateAudioOptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioUiState {
    pub enable_audio: bool,
    pub audio_zone_enabled: bool,
    pub selected_aout: String,
    pub control_groups: BTreeMap<String, AudioControlGroup>,
    pub mmdevice_passthrough_visible: bool,
    pub file_control_visible: bool,
    pub spdif_box_visible: bool,
    pub reset_volume_checked: bool,
    pub reset_volume_enabled: bool,
    pub default_volume: i32,
    pub default_volume_enabled: bool,
    pub volume_value_display: i32,
    pub max_volume: i32,
    pub vol_norm_checked: bool,
    pub vol_norm_enabled: bool,
    pub vol_norm_spin_enabled: bool,
    pub filters: Vec<String>,
    pub lastfm_visible: bool,
    pub lastfm_checked: bool,
    pub lastfm_zone_visible: bool,
}

/// Video panel UI state (`SPrefsVideo`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoUiState {
    pub enable_video: bool,
    pub video_zone_enabled: bool,
    pub fullscreen_screens: Vec<(String, i32)>,
    pub fullscreen_screen_index: usize,
    pub directx_box_visible: bool,
    pub kva_box_visible: bool,
}

/// Input & Codecs panel UI state (`SPrefsInputAndCodecs`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputCodecUiState {
    pub dvd_device_text: String,
    pub live555_visible: bool,
    pub caching_preset: Option<CachingPreset>,
}

/// Interface panel UI state (`SPrefsInterface`).
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceUiState {
    pub lang_box_visible: bool,
    pub lang_combo_index: Option<usize>,
    pub os_group_box_visible: bool,
    pub skins_visible: bool,
    pub skins_checked: bool,
    pub styles: Vec<(String, String)>,
    pub selected_style_index: usize,
    pub selected_layout: Option<InterfaceLayout>,
    pub style_stacked_index: usize,
    pub menu_bar_checked: bool,
    pub title_bar_checked: bool,
    pub pin_video_controls_checked: bool,
    pub embed_video_checked: bool,
    pub resizing_box_enabled: bool,
    pub systray_checked: bool,
    pub notification_combo_enabled: bool,
    pub intf_scale_percent: i32,
    pub intf_scale_min_percent: i32,
    pub intf_scale_max_percent: i32,
    pub intf_user_scale_factor: f64,
    pub updates_visible: bool,
    pub updates_checked: bool,
    pub updates_days_enabled: bool,
    pub one_instance_visible: bool,
    pub one_instance_checked: bool,
    pub enqueue_one_instance_enabled: bool,
    pub has_medialibrary: bool,
    pub recent_controls_visible: bool,
}

impl InterfaceUiState {
    /// Applies layout radio/image selection (`SPrefsPanel::handleLayoutChange`).
    pub fn handle_layout_change(&mut self, layout: InterfaceLayout) {
        self.selected_layout = Some(layout);
        match layout {
            InterfaceLayout::Modern => {
                self.style_stacked_index = 0;
                self.menu_bar_checked = false;
                self.title_bar_checked = false;
                self.pin_video_controls_checked = false;
                self.skins_checked = false;
            }
            InterfaceLayout::Classic => {
                self.style_stacked_index = 0;
                self.menu_bar_checked = true;
                self.title_bar_checked = true;
                self.pin_video_controls_checked = true;
                self.skins_checked = false;
            }
            InterfaceLayout::Skins => {
                self.style_stacked_index = 1;
                self.skins_checked = true;
            }
        }
    }

    /// Recomputes radio selection from checkbox states (`SPrefsPanel::updateLayoutSelection`).
    pub fn update_layout_selection(&mut self) {
        let is_modern =
            !self.menu_bar_checked && !self.title_bar_checked && !self.pin_video_controls_checked;
        let is_classic =
            self.menu_bar_checked && self.title_bar_checked && self.pin_video_controls_checked;

        if is_modern {
            self.selected_layout = Some(InterfaceLayout::Modern);
            self.skins_checked = false;
        } else if is_classic {
            self.selected_layout = Some(InterfaceLayout::Classic);
            self.skins_checked = false;
        } else {
            self.selected_layout = None;
        }
    }

    /// Synchronizes slider and spinbox percentage with `intfUserScaleFactor`.
    pub fn set_scale_percent(&mut self, value: i32) {
        let clamped = value.clamp(self.intf_scale_min_percent, self.intf_scale_max_percent);
        self.intf_scale_percent = clamped;
        self.intf_user_scale_factor = f64::from(clamped) / INTF_SCALE_FLOAT_FACTOR;
    }
}

/// Subtitles panel UI state (`SPrefsSubtitles`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitlesUiState {
    pub spu_active: bool,
    pub spu_zone_enabled: bool,
    pub shadow_checked: bool,
    pub shadow_enabled: bool,
    pub background_checked: bool,
    pub background_enabled: bool,
}

/// Media Library panel UI state (`SPrefsMediaLibrary`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaLibraryUiState {
    pub has_medialibrary: bool,
    pub entry_points: Vec<String>,
    pub banned_entry_points: Vec<String>,
    pub committed_entry_points: Vec<String>,
    pub committed_banned_entry_points: Vec<String>,
}

impl MediaLibraryUiState {
    /// Queues a new folder entry point if non-empty (`MLaddNewFolder`).
    pub fn add_folder(&mut self, folder_url: &str) {
        if !folder_url.is_empty() && !self.entry_points.iter().any(|p| p == folder_url) {
            self.entry_points.push(folder_url.to_string());
        }
    }

    /// Queues a banned folder entry point if non-empty (`MLBanFolder`).
    pub fn ban_folder(&mut self, folder_url: &str) {
        if !folder_url.is_empty() && !self.banned_entry_points.iter().any(|p| p == folder_url) {
            self.banned_entry_points.push(folder_url.to_string());
        }
    }

    /// Commits pending folder lists (`mlFoldersEditor->commit()`, `mlBannedFoldersEditor->commit()`).
    pub fn commit(&mut self) {
        self.committed_entry_points = self.entry_points.clone();
        self.committed_banned_entry_points = self.banned_entry_points.clone();
    }
}

/// Windows registry hive abstraction (`HKEY_CLASSES_ROOT`, `HKEY_CURRENT_USER`, `HKEY_LOCAL_MACHINE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum RegistryHive {
    ClassesRoot,
    CurrentUser,
    LocalMachine,
}

/// Pure-Rust in-memory simulation of `QVLCRegistry` used by Windows language/association logic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryStore {
    pub entries: BTreeMap<(RegistryHive, String, String), String>,
    pub keys: HashSet<(RegistryHive, String)>,
}

impl RegistryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read_registry(&self, hive: RegistryHive, path: &str, value_name: &str) -> Option<String> {
        self.entries
            .get(&(hive, path.to_string(), value_name.to_string()))
            .cloned()
    }

    pub fn write_registry(
        &mut self,
        hive: RegistryHive,
        path: &str,
        value_name: &str,
        data: &str,
    ) {
        self.keys.insert((hive, path.to_string()));
        self.entries.insert(
            (hive, path.to_string(), value_name.to_string()),
            data.to_string(),
        );
    }

    pub fn delete_value(&mut self, hive: RegistryHive, path: &str, value_name: &str) {
        self.entries
            .remove(&(hive, path.to_string(), value_name.to_string()));
    }

    pub fn delete_key(&mut self, hive: RegistryHive, parent_path: &str, subkey: &str) {
        let full = if parent_path.ends_with('\\') {
            format!("{parent_path}{subkey}")
        } else {
            format!("{parent_path}\\{subkey}")
        };
        self.keys.remove(&(hive, full.clone()));
        self.keys.remove(&(hive, format!("{full}\\")));
        self.entries
            .retain(|(h, p, _), _| !(*h == hive && (p == &full || p == &format!("{full}\\"))));
    }

    pub fn key_exists(&self, hive: RegistryHive, path: &str) -> bool {
        self.keys.contains(&(hive, path.to_string()))
            || self
                .entries
                .keys()
                .any(|(h, p, _)| *h == hive && p == path)
    }
}

/// File association category (`Audio`, `Video`, `Playlist`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum AssocCategory {
    Audio,
    Video,
    Playlist,
}

/// Single file extension item in the Windows file-association tree.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AssocItem {
    pub category: AssocCategory,
    pub extension: String,
    pub check_state: CheckState,
}

/// Tree widget state model for `SPrefsPanel::assoDialog` / `updateCheckBoxes` / `saveAsso`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileAssociationTree {
    pub audio_state: CheckState,
    pub video_state: CheckState,
    pub playlist_state: CheckState,
    pub items: Vec<AssocItem>,
}

impl FileAssociationTree {
    /// Builds the association tree from `HKEY_CLASSES_ROOT` (`addType` + parent summaries).
    pub fn from_registry(reg: &RegistryStore) -> Self {
        let mut items = Vec::with_capacity(
            AUDIO_ASSOC_EXTENSIONS.len()
                + VIDEO_ASSOC_EXTENSIONS.len()
                + PLAYLIST_ASSOC_EXTENSIONS.len(),
        );

        let mut load_group = |cat: AssocCategory, exts: &[&str]| -> CheckState {
            let mut checked_count = 0usize;
            for &ext in exts {
                let is_vlc = reg
                    .read_registry(RegistryHive::ClassesRoot, ext, "")
                    .is_some_and(|val| val.contains("VLC"));
                let state = if is_vlc {
                    checked_count += 1;
                    CheckState::Checked
                } else {
                    CheckState::Unchecked
                };
                items.push(AssocItem {
                    category: cat,
                    extension: ext.to_string(),
                    check_state: state,
                });
            }
            Self::parent_state_from_counts(checked_count, exts.len())
        };

        let audio_state = load_group(AssocCategory::Audio, &AUDIO_ASSOC_EXTENSIONS);
        let video_state = load_group(AssocCategory::Video, &VIDEO_ASSOC_EXTENSIONS);
        let playlist_state = load_group(AssocCategory::Playlist, &PLAYLIST_ASSOC_EXTENSIONS);

        Self {
            audio_state,
            video_state,
            playlist_state,
            items,
        }
    }

    fn parent_state_from_counts(checked: usize, total: usize) -> CheckState {
        if checked == 0 {
            CheckState::Unchecked
        } else if checked == total {
            CheckState::Checked
        } else {
            CheckState::PartiallyChecked
        }
    }

    /// Propagates a parent category checkbox change to all child extensions (`updateCheckBoxes`).
    pub fn set_category_state(&mut self, category: AssocCategory, state: CheckState) {
        match category {
            AssocCategory::Audio => self.audio_state = state,
            AssocCategory::Video => self.video_state = state,
            AssocCategory::Playlist => self.playlist_state = state,
        }
        for item in &mut self.items {
            if item.category == category {
                item.check_state = state;
            }
        }
    }

    /// Updates a single extension checkbox and recalculates its parent category state
    /// (`updateCheckBoxes` child branch).
    pub fn set_extension_state(&mut self, extension: &str, state: CheckState) -> bool {
        let Some(cat) = self
            .items
            .iter_mut()
            .find(|item| item.extension == extension)
            .map(|item| {
                item.check_state = state;
                item.category
            })
        else {
            return false;
        };

        let mut first_state: Option<CheckState> = None;
        let mut diff = false;
        for item in self.items.iter().filter(|item| item.category == cat) {
            match first_state {
                None => first_state = Some(item.check_state),
                Some(first) if item.check_state != first => {
                    diff = true;
                    break;
                }
                _ => {}
            }
        }

        let parent_state = if diff {
            CheckState::PartiallyChecked
        } else {
            first_state.unwrap_or(CheckState::Unchecked)
        };

        match cat {
            AssocCategory::Audio => self.audio_state = parent_state,
            AssocCategory::Video => self.video_state = parent_state,
            AssocCategory::Playlist => self.playlist_state = parent_state,
        }
        true
    }

    /// Persists all checked/unchecked extensions into `RegistryStore` (`saveAsso`).
    pub fn save_to_registry(&self, reg: &mut RegistryStore) {
        for item in &self.items {
            if item.check_state != CheckState::Unchecked {
                add_asso(reg, &item.extension);
            } else {
                del_asso(reg, &item.extension);
            }
        }
    }
}

/// Associates `ext` with VLC in `HKEY_CLASSES_ROOT`, backing up any existing handler (`addAsso`).
pub fn add_asso(reg: &mut RegistryStore, ext: &str) {
    let mut s_path = format!("VLC{ext}");
    let mut s_path2 = s_path.clone();

    if let Some(existing) = reg.read_registry(RegistryHive::ClassesRoot, ext, "") {
        if !existing.is_empty() && existing != s_path {
            reg.write_registry(RegistryHive::ClassesRoot, ext, "VLC.backup", &existing);
        }
    }

    reg.write_registry(RegistryHive::ClassesRoot, ext, "", &s_path);

    if !reg.key_exists(RegistryHive::ClassesRoot, &s_path) {
        reg.write_registry(RegistryHive::ClassesRoot, ext, "", &s_path);
        reg.write_registry(RegistryHive::ClassesRoot, &s_path, "", "Media file");
        s_path.push_str("\\shell");
        reg.write_registry(RegistryHive::ClassesRoot, &s_path, "", "Play");

        if let Some(mut install_cmd) =
            reg.read_registry(RegistryHive::LocalMachine, VLC_REG_INSTALL_KEY, "")
        {
            if !install_cmd.is_empty() {
                s_path.push_str("\\Play\\command");
                install_cmd.push_str(" --started-from-file \"%1\"");
                reg.write_registry(RegistryHive::ClassesRoot, &s_path, "", &install_cmd);

                s_path2.push_str("\\DefaultIcon");
                install_cmd.push_str(",0");
                reg.write_registry(RegistryHive::ClassesRoot, &s_path2, "", &install_cmd);
            }
        }
    }
}

/// Restores any backed-up handler for `ext` if currently associated with VLC (`delAsso`).
pub fn del_asso(reg: &mut RegistryStore, ext: &str) {
    let s_path = format!("VLC{ext}");
    if let Some(existing) = reg.read_registry(RegistryHive::ClassesRoot, ext, "") {
        if existing == s_path {
            if let Some(backup) = reg.read_registry(RegistryHive::ClassesRoot, ext, "VLC.backup") {
                reg.write_registry(RegistryHive::ClassesRoot, ext, "", &backup);
            }
            reg.delete_value(RegistryHive::ClassesRoot, ext, "VLC.backup");
        }
    }
}

/// Clears Windows user language registry entries (`SPrefsPanel::cleanLang`).
pub fn clean_lang(reg: &mut RegistryStore) {
    reg.delete_value(RegistryHive::CurrentUser, VLC_REG_KEY_PATH, VLC_REG_LANG_VALUE);
    reg.delete_key(RegistryHive::CurrentUser, "Software\\VideoLAN\\", "VLC");
    reg.delete_key(RegistryHive::CurrentUser, "Software\\", "VideoLAN");
}

/// Saves or clears the Windows user language preference (`SPrefsPanel::saveLang`).
pub fn save_lang(reg: &mut RegistryStore, lang: Option<&str>) {
    let Some(lang) = lang else {
        return;
    };
    if lang.starts_with("auto") {
        clean_lang(reg);
    } else {
        reg.write_registry(
            RegistryHive::CurrentUser,
            VLC_REG_KEY_PATH,
            VLC_REG_LANG_VALUE,
            lang,
        );
    }
}

/// Panel-specific UI payload inside `SPrefsPanel`.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelUiState {
    Interface(InterfaceUiState),
    Audio(AudioUiState),
    Video(VideoUiState),
    Subtitles(SubtitlesUiState),
    InputAndCodecs(InputCodecUiState),
    Hotkeys,
    MediaLibrary(MediaLibraryUiState),
}

/// Initialization parameters passed when constructing an `SPrefsPanel`.
#[derive(Debug, Clone)]
pub struct PanelInitParams {
    pub platform: TargetPlatform,
    pub is_windows_below_10: bool,
    pub update_check_enabled: bool,
    pub has_medialibrary: bool,
    pub screens: Vec<String>,
    pub initial_style: String,
    pub available_styles: Vec<String>,
    pub min_scale_factor: f64,
    pub max_scale_factor: f64,
    pub current_scale_factor: f64,
}

impl Default for PanelInitParams {
    fn default() -> Self {
        Self {
            platform: TargetPlatform::current(),
            is_windows_below_10: false,
            update_check_enabled: false,
            has_medialibrary: false,
            screens: Vec::new(),
            initial_style: "Fusion".to_string(),
            available_styles: vec!["Fusion".to_string()],
            min_scale_factor: 0.5,
            max_scale_factor: 3.0,
            current_scale_factor: 1.0,
        }
    }
}

/// Pure-Rust port of `SPrefsPanel` (`simple_preferences.cpp`).
#[derive(Debug, Clone)]
pub struct SPrefsPanel {
    pub number: SPrefsCat,
    pub platform: TargetPlatform,
    pub controls: Vec<ConfigBinding>,
    pub resetters: Vec<PropertyResetter>,
    pub properties: HashMap<(String, String), VlcValue>,
    pub lang: Option<String>,
    pub is_applied: bool,
    pub ui: PanelUiState,
}

impl SPrefsPanel {
    /// Constructs and initializes a Simple Preferences panel for `category`.
    pub fn new(
        category: SPrefsCat,
        backend: &InMemoryPrefBackend,
        registry: Option<&RegistryStore>,
        params: &PanelInitParams,
    ) -> VlcResult<Self> {
        let mut controls = Vec::new();
        let mut resetters = Vec::new();
        let mut properties = HashMap::new();
        let mut lang = None;

        let push_generic = |controls: &mut Vec<ConfigBinding>, option: &str, kind: ConfigControlKind| {
            controls.push(ConfigBinding::generic(backend, option, kind));
        };
        let push_generic_no_ui =
            |controls: &mut Vec<ConfigBinding>, option: &str, kind: ConfigControlKind| {
                controls.push(ConfigBinding::generic_no_ui(backend, option, kind));
            };
        let push_bool = |controls: &mut Vec<ConfigBinding>, option: &str| {
            controls.push(ConfigBinding::generic(backend, option, ConfigControlKind::Bool));
        };

        let ui = match category {
            SPrefsCat::Video => {
                push_bool(&mut controls, "video");
                let enable_video = controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));

                push_bool(&mut controls, "fullscreen");
                push_bool(&mut controls, "video-deco");
                push_generic(&mut controls, "vout", ConfigControlKind::StringList);

                let mut fullscreen_screens = vec![("Automatic".to_string(), -1)];
                for (idx, name) in params.screens.iter().enumerate() {
                    fullscreen_screens.push((name.clone(), idx as i32));
                }
                let default_screen = backend.get_int("qt-fullscreen-screennumber").unwrap_or(-1);
                let idx_candidate = default_screen + 1;
                let fullscreen_screen_index = if idx_candidate < 0
                    || idx_candidate as usize >= fullscreen_screens.len()
                {
                    0
                } else {
                    idx_candidate as usize
                };

                let directx_box_visible = params.platform == TargetPlatform::Windows;
                if directx_box_visible {
                    push_bool(&mut controls, "directx-hw-yuv");
                }
                let kva_box_visible = params.platform == TargetPlatform::Os2;
                if kva_box_visible {
                    push_bool(&mut controls, "kva-fixt23");
                    push_generic(&mut controls, "kva-video-mode", ConfigControlKind::StringList);
                }

                push_generic(&mut controls, "deinterlace", ConfigControlKind::IntegerList);
                push_generic(&mut controls, "deinterlace-mode", ConfigControlKind::StringList);
                push_generic(&mut controls, "aspect-ratio", ConfigControlKind::String);
                push_generic(&mut controls, "snapshot-path", ConfigControlKind::Directory);
                push_generic(&mut controls, "snapshot-prefix", ConfigControlKind::String);
                push_bool(&mut controls, "snapshot-sequential");
                push_generic(&mut controls, "snapshot-format", ConfigControlKind::StringList);

                PanelUiState::Video(VideoUiState {
                    enable_video,
                    video_zone_enabled: enable_video,
                    fullscreen_screens,
                    fullscreen_screen_index,
                    directx_box_visible,
                    kva_box_visible,
                })
            }

            SPrefsCat::Audio => {
                push_bool(&mut controls, "audio");
                let enable_audio = controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));

                let mut control_groups = BTreeMap::new();
                let mut add_audio_control =
                    |key: &str, prop: &str, has_browse: bool, kind: ConfigControlKind| {
                        let visible = backend.config_exists(prop);
                        control_groups.insert(
                            key.to_string(),
                            AudioControlGroup {
                                key: key.to_string(),
                                property: prop.to_string(),
                                has_browse_button: has_browse,
                                label_visible: visible,
                                widget_visible: visible,
                                button_visible: visible && has_browse,
                            },
                        );
                        push_generic_no_ui(&mut controls, prop, kind);
                    };

                match params.platform {
                    TargetPlatform::Windows => {
                        add_audio_control(
                            "directx",
                            "directx-audio-device",
                            false,
                            ConfigControlKind::StringList,
                        );
                        add_audio_control(
                            "waveout",
                            "waveout-audio-device",
                            false,
                            ConfigControlKind::StringList,
                        );
                    }
                    TargetPlatform::Os2 => {
                        add_audio_control(
                            "kai",
                            "kai-audio-device",
                            false,
                            ConfigControlKind::StringList,
                        );
                    }
                    _ => {
                        if backend.module_exists("alsa") {
                            add_audio_control(
                                "alsa",
                                "alsa-audio-device",
                                false,
                                ConfigControlKind::StringList,
                            );
                        }
                        if backend.module_exists("oss") {
                            add_audio_control(
                                "oss",
                                "oss-audio-device",
                                true,
                                ConfigControlKind::File,
                            );
                        }
                    }
                }

                if params.platform == TargetPlatform::Windows {
                    add_audio_control(
                        "mmdevice",
                        "mmdevice-audio-device",
                        false,
                        ConfigControlKind::StringList,
                    );
                    push_generic(
                        &mut controls,
                        "mmdevice-passthrough",
                        ConfigControlKind::IntegerList,
                    );
                }

                let max_volume = backend.get_int("qt-max-volume").unwrap_or(125) as i32;

                push_generic(&mut controls, "audio-language", ConfigControlKind::String);
                push_bool(&mut controls, "spdif");

                let normvol_exists = backend.module_exists("normvol");
                if normvol_exists {
                    push_generic(&mut controls, "norm-max-level", ConfigControlKind::Float);
                }
                push_generic(
                    &mut controls,
                    "audio-replay-gain-mode",
                    ConfigControlKind::StringList,
                );
                push_generic(&mut controls, "audio-visual", ConfigControlKind::StringList);
                push_bool(&mut controls, "audio-time-stretch");
                push_generic(&mut controls, "aout", ConfigControlKind::StringList);
                let selected_aout = backend.get_str("aout").unwrap_or_default();
                push_generic(&mut controls, "audiofile-file", ConfigControlKind::File);

                let lastfm_visible = backend.module_exists("audioscrobbler");
                let lastfm_checked = if lastfm_visible {
                    push_generic(&mut controls, "lastfm-username", ConfigControlKind::String);
                    push_generic(&mut controls, "lastfm-password", ConfigControlKind::String);
                    backend.exist_intf("audioscrobbler")
                } else {
                    false
                };

                let raw_filter = backend.get_str("audio-filter");
                let filters = parse_audio_filters(raw_filter.as_deref());
                let vol_norm_checked = filters.iter().any(|f| f == "normvol");

                let mut audio_ui = AudioUiState {
                    enable_audio,
                    audio_zone_enabled: enable_audio,
                    selected_aout: selected_aout.clone(),
                    control_groups,
                    mmdevice_passthrough_visible: false,
                    file_control_visible: false,
                    spdif_box_visible: false,
                    reset_volume_checked: false,
                    reset_volume_enabled: false,
                    default_volume: 100,
                    default_volume_enabled: false,
                    volume_value_display: 100,
                    max_volume,
                    vol_norm_checked,
                    vol_norm_enabled: normvol_exists,
                    vol_norm_spin_enabled: vol_norm_checked && normvol_exists,
                    filters,
                    lastfm_visible,
                    lastfm_checked,
                    lastfm_zone_visible: lastfm_checked,
                };
                Self::refresh_audio_options(&mut audio_ui, backend, params.platform, &selected_aout);
                PanelUiState::Audio(audio_ui)
            }

            SPrefsCat::InputAndCodecs => {
                let dvd_device_text = detect_unified_disc_device(backend).unwrap_or_default();
                push_generic(&mut controls, "dvd", ConfigControlKind::String);
                push_generic(&mut controls, "input-record-path", ConfigControlKind::Directory);
                push_generic(&mut controls, "http-proxy", ConfigControlKind::String);
                push_generic(&mut controls, "postproc-q", ConfigControlKind::Integer);
                push_generic(&mut controls, "avi-index", ConfigControlKind::IntegerList);
                push_bool(&mut controls, "rtsp-tcp");
                let live555_visible = backend.module_exists("live555");
                push_generic(&mut controls, "dec-dev", ConfigControlKind::StringList);
                push_bool(&mut controls, "input-fast-seek");
                push_generic(
                    &mut controls,
                    "avcodec-skiploopfilter",
                    ConfigControlKind::IntegerList,
                );
                push_generic(&mut controls, "sout-x264-tune", ConfigControlKind::StringList);
                push_generic(&mut controls, "sout-x264-preset", ConfigControlKind::StringList);
                push_generic(&mut controls, "sout-x264-profile", ConfigControlKind::StringList);
                push_generic(&mut controls, "sout-x264-level", ConfigControlKind::String);
                push_bool(&mut controls, "mkv-preload-local-dir");

                let caching_preset = detect_caching_preset(backend);
                PanelUiState::InputAndCodecs(InputCodecUiState {
                    dvd_device_text,
                    live555_visible,
                    caching_preset,
                })
            }

            SPrefsCat::Interface => {
                let is_win = params.platform == TargetPlatform::Windows;
                let lang_combo_index = if is_win {
                    if let Some(reg) = registry {
                        if let Some(reg_lang) = reg.read_registry(
                            RegistryHive::CurrentUser,
                            VLC_REG_KEY_PATH,
                            VLC_REG_LANG_VALUE,
                        ) {
                            lang = Some(reg_lang.clone());
                            lookup_language_index(&reg_lang)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };

                let skins_visible = backend.module_exists("skins2");
                let skins_checked = if skins_visible {
                    backend
                        .get_str("intf")
                        .is_some_and(|intf| intf.contains("skin"))
                } else {
                    false
                };

                let style_refs: Vec<&str> =
                    params.available_styles.iter().map(String::as_str).collect();
                let styles = build_style_combo_entries(
                    &params.initial_style,
                    &style_refs,
                    is_win && params.is_windows_below_10,
                );
                let selected_style_index = backend
                    .get_setting(STYLE_SETTINGS_KEY)
                    .and_then(|s| styles.iter().position(|(label, _)| label == s))
                    .unwrap_or(0);

                properties.insert(
                    ("stylesCombo".into(), "currentIndex".into()),
                    VlcValue::Int(selected_style_index as i64),
                );
                resetters.push(PropertyResetter::new(
                    "stylesCombo",
                    "currentIndex",
                    VlcValue::Int(selected_style_index as i64),
                ));

                push_bool(&mut controls, "qt-minimal-view");
                push_bool(&mut controls, "embedded-video");
                let embed_video_checked =
                    controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));
                push_bool(&mut controls, "qt-video-autoresize");
                push_bool(&mut controls, "qt-fs-controller");
                push_bool(&mut controls, "qt-system-tray");
                let systray_checked =
                    controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));
                push_generic(&mut controls, "qt-notification", ConfigControlKind::IntegerList);
                push_bool(&mut controls, "qt-pause-minimized");
                push_bool(&mut controls, "playlist-tree");
                push_bool(&mut controls, "play-and-pause");
                push_generic(&mut controls, "skins2-last", ConfigControlKind::File);
                push_bool(&mut controls, "metadata-network-access");
                push_bool(&mut controls, "qt-menubar");
                let menu_bar_checked =
                    controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));
                push_bool(&mut controls, "qt-pin-controls");
                let pin_video_controls_checked =
                    controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));

                properties.insert(
                    ("pinVideoControlsCheckbox".into(), "checked".into()),
                    VlcValue::Bool(pin_video_controls_checked),
                );
                resetters.push(PropertyResetter::new(
                    "pinVideoControlsCheckbox",
                    "checked",
                    VlcValue::Bool(pin_video_controls_checked),
                ));

                properties.insert(
                    ("colorSchemeComboBox".into(), "currentIndex".into()),
                    VlcValue::Int(0),
                );
                resetters.push(PropertyResetter::new(
                    "colorSchemeComboBox",
                    "currentIndex",
                    VlcValue::Int(0),
                ));

                let intf_scale_min_percent =
                    (params.min_scale_factor * INTF_SCALE_FLOAT_FACTOR) as i32;
                let intf_scale_max_percent =
                    (params.max_scale_factor * INTF_SCALE_FLOAT_FACTOR) as i32;
                let intf_scale_percent = ((params.current_scale_factor * INTF_SCALE_FLOAT_FACTOR)
                    as i32)
                    .clamp(intf_scale_min_percent, intf_scale_max_percent);

                properties.insert(
                    ("intfScaleFactorSlider".into(), "value".into()),
                    VlcValue::Int(i64::from(intf_scale_percent)),
                );
                resetters.push(PropertyResetter::new(
                    "intfScaleFactorSlider",
                    "value",
                    VlcValue::Int(i64::from(intf_scale_percent)),
                ));

                push_bool(&mut controls, "qt-titlebar");
                let title_bar_checked =
                    controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));

                let updates_checked = if params.update_check_enabled {
                    push_bool(&mut controls, "qt-updates-notif");
                    let checked = controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));
                    push_generic(&mut controls, "qt-updates-days", ConfigControlKind::Integer);
                    checked
                } else {
                    false
                };

                let one_instance_visible = matches!(
                    params.platform,
                    TargetPlatform::Windows | TargetPlatform::MacOs | TargetPlatform::Os2
                ) || backend.module_exists("dbus");
                let one_instance_checked = if one_instance_visible {
                    push_bool(&mut controls, "one-instance");
                    let checked = controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));
                    push_bool(&mut controls, "playlist-enqueue");
                    push_bool(&mut controls, "one-instance-when-started-from-file");
                    checked
                } else {
                    false
                };

                push_generic(&mut controls, "qt-auto-raise", ConfigControlKind::IntegerList);

                if params.has_medialibrary {
                    push_generic(
                        &mut controls,
                        "restore-playback-pos",
                        ConfigControlKind::IntegerList,
                    );
                    push_bool(&mut controls, "save-recentplay");
                }

                let mut iface_ui = InterfaceUiState {
                    lang_box_visible: is_win,
                    lang_combo_index,
                    os_group_box_visible: is_win,
                    skins_visible,
                    skins_checked,
                    styles,
                    selected_style_index,
                    selected_layout: None,
                    style_stacked_index: if skins_checked { 1 } else { 0 },
                    menu_bar_checked,
                    title_bar_checked,
                    pin_video_controls_checked,
                    embed_video_checked,
                    resizing_box_enabled: embed_video_checked,
                    systray_checked,
                    notification_combo_enabled: systray_checked,
                    intf_scale_percent,
                    intf_scale_min_percent,
                    intf_scale_max_percent,
                    intf_user_scale_factor: f64::from(intf_scale_percent) / INTF_SCALE_FLOAT_FACTOR,
                    updates_visible: params.update_check_enabled,
                    updates_checked,
                    updates_days_enabled: updates_checked,
                    one_instance_visible,
                    one_instance_checked,
                    enqueue_one_instance_enabled: one_instance_checked,
                    has_medialibrary: params.has_medialibrary,
                    recent_controls_visible: params.has_medialibrary,
                };
                iface_ui.update_layout_selection();
                PanelUiState::Interface(iface_ui)
            }

            SPrefsCat::Subtitles => {
                push_bool(&mut controls, "osd");
                push_bool(&mut controls, "video-title-show");
                push_generic(
                    &mut controls,
                    "video-title-position",
                    ConfigControlKind::IntegerList,
                );
                push_bool(&mut controls, "spu");
                let spu_active = controls.last().is_some_and(|c| c.value == VlcValue::Bool(true));

                push_generic(&mut controls, "subsdec-encoding", ConfigControlKind::StringList);
                push_generic(&mut controls, "sub-language", ConfigControlKind::String);
                push_generic(
                    &mut controls,
                    "freetype-rel-fontsize",
                    ConfigControlKind::IntegerList,
                );
                push_generic(&mut controls, "freetype-font", ConfigControlKind::Font);
                push_generic(&mut controls, "freetype-color", ConfigControlKind::Color);
                push_generic(
                    &mut controls,
                    "freetype-outline-thickness",
                    ConfigControlKind::IntegerList,
                );
                push_generic(
                    &mut controls,
                    "freetype-outline-color",
                    ConfigControlKind::Color,
                );
                push_generic(&mut controls, "sub-margin", ConfigControlKind::Integer);

                let freetype_exists = backend.module_exists("freetype");
                let (shadow_checked, background_checked) = if freetype_exists {
                    (
                        backend.get_int("freetype-shadow-opacity").unwrap_or(0) > 0,
                        backend.get_int("freetype-background-opacity").unwrap_or(0) > 0,
                    )
                } else {
                    (false, false)
                };

                push_generic(
                    &mut controls,
                    "secondary-sub-alignment",
                    ConfigControlKind::IntegerList,
                );
                push_generic(
                    &mut controls,
                    "secondary-sub-margin",
                    ConfigControlKind::Integer,
                );

                PanelUiState::Subtitles(SubtitlesUiState {
                    spu_active,
                    spu_zone_enabled: spu_active,
                    shadow_checked,
                    shadow_enabled: freetype_exists,
                    background_checked,
                    background_enabled: freetype_exists,
                })
            }

            SPrefsCat::Hotkeys => {
                controls.push(ConfigBinding {
                    option: "hotkeys-key-selector".to_string(),
                    kind: ConfigControlKind::KeySelector,
                    enabled: true,
                    visible: true,
                    label_enabled: true,
                    button_enabled: false,
                    value: VlcValue::Void,
                });
                push_generic(
                    &mut controls,
                    "hotkeys-y-wheel-mode",
                    ConfigControlKind::IntegerList,
                );
                push_generic(
                    &mut controls,
                    "hotkeys-x-wheel-mode",
                    ConfigControlKind::IntegerList,
                );
                if params.platform == TargetPlatform::Windows {
                    push_bool(&mut controls, "qt-disable-volume-keys");
                }
                PanelUiState::Hotkeys
            }

            SPrefsCat::MediaLibrary => PanelUiState::MediaLibrary(MediaLibraryUiState {
                has_medialibrary: params.has_medialibrary,
                entry_points: Vec::new(),
                banned_entry_points: Vec::new(),
                committed_entry_points: Vec::new(),
                committed_banned_entry_points: Vec::new(),
            }),

            SPrefsCat::Max => {
                return Err(VlcError::InvalidArg(
                    "SPrefsCat::Max is not a valid panel category".to_string(),
                ));
            }
        };

        Ok(Self {
            number: category,
            platform: params.platform,
            controls,
            resetters,
            properties,
            lang,
            is_applied: false,
            ui,
        })
    }

    /// Updates audio panel control visibility & default volume (`SPrefsPanel::updateAudioOptions`).
    pub fn update_audio_options(&mut self, backend: &dyn PrefBackend, aout_value: &str) {
        let platform = self.platform;
        if let PanelUiState::Audio(ref mut audio_ui) = self.ui {
            Self::refresh_audio_options(audio_ui, backend, platform, aout_value);
        }
    }

    fn refresh_audio_options(
        audio_ui: &mut AudioUiState,
        backend: &dyn PrefBackend,
        platform: TargetPlatform,
        aout_value: &str,
    ) {
        audio_ui.selected_aout = aout_value.to_string();
        let set_group_vis = |groups: &mut BTreeMap<String, AudioControlGroup>, key: &str, vis: bool| {
            if let Some(group) = groups.get_mut(key) {
                group.widget_visible = vis;
                group.label_visible = vis;
                group.button_visible = vis && group.has_browse_button;
            }
        };

        match platform {
            TargetPlatform::Windows => {
                let mm_enabled = aout_value == "mmdevice" || aout_value == "any";
                audio_ui.mmdevice_passthrough_visible = mm_enabled;
                set_group_vis(&mut audio_ui.control_groups, "mmdevice", mm_enabled);
                set_group_vis(&mut audio_ui.control_groups, "waveout", aout_value == "waveout");
            }
            TargetPlatform::Os2 => {
                set_group_vis(&mut audio_ui.control_groups, "kai", aout_value == "kai");
            }
            _ => {
                set_group_vis(&mut audio_ui.control_groups, "oss", aout_value == "oss");
                set_group_vis(&mut audio_ui.control_groups, "alsa", aout_value == "alsa");
            }
        }

        audio_ui.file_control_visible = aout_value == "afile";
        audio_ui.spdif_box_visible = matches!(aout_value, "alsa" | "oss" | "auhal" | "waveout");

        let volume = get_default_audio_volume(backend, aout_value, platform);
        let save = if volume >= 0 {
            backend.get_int("volume-save").unwrap_or(1) != 0
        } else {
            true
        };

        audio_ui.reset_volume_checked = !save;
        audio_ui.reset_volume_enabled = volume >= 0;
        let resolved_vol = if volume >= 0 { volume } else { 100 };
        audio_ui.default_volume = resolved_vol;
        audio_ui.default_volume_enabled = volume >= 0;
        audio_ui.volume_value_display = resolved_vol;
    }

    /// Updates displayed volume label (`SPrefsPanel::updateAudioVolume`).
    pub fn update_audio_volume(&mut self, volume: i32) {
        if let PanelUiState::Audio(ref mut audio_ui) = self.ui {
            audio_ui.default_volume = volume;
            audio_ui.volume_value_display = volume;
        }
    }

    /// Toggles `audioscrobbler` interface registration (`SPrefsPanel::lastfm_Changed`).
    pub fn lastfm_changed(backend: &mut dyn PrefBackend, checked: bool) {
        if checked {
            backend.add_intf("audioscrobbler");
        } else {
            backend.remove_intf("audioscrobbler");
        }
    }

    /// Selects a language index from `LANGUAGE_MAP` (`SPrefsPanel::langChanged`).
    pub fn lang_changed(&mut self, index: usize) -> Option<&'static str> {
        let entry = LANGUAGE_MAP.get(index)?;
        self.lang = Some(entry.iso.to_string());
        if let PanelUiState::Interface(ref mut iface_ui) = self.ui {
            iface_ui.lang_combo_index = Some(index);
        }
        Some(entry.iso)
    }

    /// Reverts tracked immediate properties (`SPrefsPanel::clean`).
    pub fn clean(&mut self) -> VlcResult<()> {
        for resetter in &self.resetters {
            resetter.reset(&mut self.properties)?;
        }
        Ok(())
    }

    /// Applies all generic controls and category-specific settings (`SPrefsPanel::apply`).
    pub fn apply(
        &mut self,
        backend: &mut InMemoryPrefBackend,
        mut registry: Option<&mut RegistryStore>,
    ) -> VlcResult<()> {
        self.is_applied = true;

        for control in &self.controls {
            control.do_apply(backend)?;
        }

        match &mut self.ui {
            PanelUiState::InputAndCodecs(input_ui) => {
                apply_unified_disc_device(backend, &input_ui.dvd_device_text)?;
                if let Some(preset) = input_ui.caching_preset {
                    apply_caching_preset(backend, preset as i32)?;
                }
            }

            PanelUiState::Interface(iface_ui) => {
                if iface_ui.skins_checked {
                    backend.put_str("intf", "skins2,any")?;
                } else {
                    backend.put_str("intf", "")?;
                }

                if self.platform != TargetPlatform::Windows {
                    if iface_ui.selected_style_index > 0 {
                        if let Some((_, style_data)) =
                            iface_ui.styles.get(iface_ui.selected_style_index)
                        {
                            backend.set_setting(STYLE_SETTINGS_KEY, style_data.clone());
                        }
                    } else {
                        backend.remove_setting(STYLE_SETTINGS_KEY);
                    }
                } else if let Some(ref mut reg) = registry {
                    save_lang(reg, self.lang.as_deref());
                }
            }

            PanelUiState::Video(video_ui) => {
                let screen_num = video_ui
                    .fullscreen_screens
                    .get(video_ui.fullscreen_screen_index)
                    .map(|(_, num)| i64::from(*num))
                    .unwrap_or(-1);
                backend.put_int("qt-fullscreen-screennumber", screen_num)?;
            }

            PanelUiState::Audio(audio_ui) => {
                let filter_str =
                    update_normvol_filter(&mut audio_ui.filters, audio_ui.vol_norm_checked);
                backend.put_str("audio-filter", &filter_str)?;

                let i_volume = audio_ui.default_volume;
                let b_reset_volume = audio_ui.reset_volume_checked;
                let psz_aout = backend.get_str("aout");
                let f_gain = (i_volume as f32 / 100.0).powi(3);

                let save_vol_aout = |backend_ref: &InMemoryPrefBackend, name: &str| -> bool {
                    backend_ref.module_exists(name)
                        && match psz_aout.as_deref() {
                            None => true,
                            Some(a) => a == name || a == "any",
                        }
                };

                match self.platform {
                    TargetPlatform::Windows => {
                        if save_vol_aout(backend, "mmdevice") {
                            backend.put_float("mmdevice-volume", i_volume as f32 / 100.0)?;
                        }
                        if save_vol_aout(backend, "waveout") {
                            backend.put_float("waveout-volume", i_volume as f32 / 100.0)?;
                        }
                    }
                    TargetPlatform::MacOs => {
                        if save_vol_aout(backend, "auhal") {
                            backend.put_float(
                                "auhal-volume",
                                (i_volume as f32 / 100.0) * AOUT_VOLUME_DEFAULT,
                            )?;
                        }
                    }
                    TargetPlatform::Os2 => {
                        if save_vol_aout(backend, "kai") {
                            backend.put_float("kai-gain", f_gain)?;
                        }
                    }
                    TargetPlatform::Linux | TargetPlatform::Other => {
                        if save_vol_aout(backend, "alsa") {
                            backend.put_float("alsa-gain", f_gain)?;
                        }
                        if save_vol_aout(backend, "jack") {
                            backend.put_float("jack-gain", f_gain)?;
                        }
                    }
                }

                backend.put_int("volume-save", if b_reset_volume { 0 } else { 1 })?;
            }

            PanelUiState::Subtitles(sub_ui) => {
                if sub_ui.shadow_checked {
                    if backend.get_int("freetype-shadow-opacity").unwrap_or(0) == 0 {
                        backend.put_int("freetype-shadow-opacity", 128)?;
                    }
                } else {
                    backend.put_int("freetype-shadow-opacity", 0)?;
                }

                if sub_ui.background_checked {
                    if backend.get_int("freetype-background-opacity").unwrap_or(0) == 0 {
                        backend.put_int("freetype-background-opacity", 128)?;
                    }
                } else {
                    backend.put_int("freetype-background-opacity", 0)?;
                }
            }

            PanelUiState::MediaLibrary(ml_ui) => {
                ml_ui.commit();
            }

            PanelUiState::Hotkeys => {}
        }

        Ok(())
    }
}

impl Drop for SPrefsPanel {
    fn drop(&mut self) {
        if !self.is_applied {
            let _ = self.clean();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_map_and_category_list_match_upstream() {
        assert_eq!(LANGUAGE_MAP.len(), 60);
        assert_eq!(LANGUAGE_MAP[0].iso, "auto");
        assert_eq!(LANGUAGE_MAP[59].iso, "wa");
        assert_eq!(lookup_language_name("ja"), Some("日本語"));

        let mut list_no_ml = SPrefsCatList::new(false);
        assert_eq!(list_no_ml.items.len(), 6);
        assert_eq!(list_no_ml.selected, SPrefsCat::Interface);
        assert_eq!(list_no_ml.switch_panel(SPrefsCat::MediaLibrary as i32), None);

        let mut list_with_ml = SPrefsCatList::new(true);
        assert_eq!(list_with_ml.items.len(), 7);
        assert_eq!(
            list_with_ml.switch_panel(SPrefsCat::MediaLibrary as i32),
            Some(SPrefsCat::MediaLibrary as i32)
        );
        assert_eq!(list_with_ml.selected, SPrefsCat::MediaLibrary);
    }

    #[test]
    fn caching_presets_and_audio_volume_math() {
        let mut backend = InMemoryPrefBackend::new();
        apply_caching_preset(&mut backend, CachingPreset::Normal as i32).unwrap();
        assert_eq!(backend.get_int("file-caching"), Some(300));
        assert_eq!(backend.get_int("network-caching"), Some(900));
        assert_eq!(backend.get_int("disc-caching"), Some(300));
        assert_eq!(backend.get_int("live-caching"), Some(300));
        assert_eq!(detect_caching_preset(&backend), Some(CachingPreset::Normal));

        backend.register_module("alsa");
        backend.put_float("alsa-gain", 0.5_f32.powi(3)).unwrap();
        assert_eq!(
            get_default_audio_volume(&backend, "alsa", TargetPlatform::Linux),
            50
        );

        backend.put_float("mmdevice-volume", 0.75).unwrap();
        assert_eq!(
            get_default_audio_volume(&backend, "any", TargetPlatform::Windows),
            75
        );

        backend.register_module("auhal");
        backend
            .put_float("auhal-volume", 0.5 * AOUT_VOLUME_DEFAULT)
            .unwrap();
        assert_eq!(
            get_default_audio_volume(&backend, "auhal", TargetPlatform::MacOs),
            50
        );
    }

    #[test]
    fn layout_selection_and_panel_apply_revert() {
        let mut backend = InMemoryPrefBackend::new();
        backend.insert_config("audio", VlcValue::Bool(true));
        backend.insert_config("aout", VlcValue::String("alsa".into()));
        backend.insert_config("audio-filter", VlcValue::String("scaletempo:normvol".into()));
        backend.insert_config("volume-save", VlcValue::Int(1));
        backend.register_module("alsa");
        backend.register_module("normvol");

        let params = PanelInitParams {
            platform: TargetPlatform::Linux,
            ..PanelInitParams::default()
        };
        let mut panel = SPrefsPanel::new(SPrefsCat::Audio, &backend, None, &params).unwrap();
        if let PanelUiState::Audio(ref mut audio) = panel.ui {
            assert!(audio.vol_norm_checked);
            audio.vol_norm_checked = false;
            audio.default_volume = 80;
            audio.reset_volume_checked = true;
        }
        panel.apply(&mut backend, None).unwrap();

        assert_eq!(backend.get_str("audio-filter").as_deref(), Some("scaletempo"));
        assert_eq!(backend.get_int("volume-save"), Some(0));
        let alsa_gain = backend.get_float("alsa-gain").unwrap();
        assert!((alsa_gain - 0.512).abs() < 1e-5);

        let mut iface = InterfaceUiState {
            lang_box_visible: false,
            lang_combo_index: None,
            os_group_box_visible: false,
            skins_visible: true,
            skins_checked: false,
            styles: vec![("Default".into(), "Fusion".into())],
            selected_style_index: 0,
            selected_layout: None,
            style_stacked_index: 0,
            menu_bar_checked: false,
            title_bar_checked: false,
            pin_video_controls_checked: false,
            embed_video_checked: true,
            resizing_box_enabled: true,
            systray_checked: false,
            notification_combo_enabled: false,
            intf_scale_percent: 100,
            intf_scale_min_percent: 50,
            intf_scale_max_percent: 300,
            intf_user_scale_factor: 1.0,
            updates_visible: false,
            updates_checked: false,
            updates_days_enabled: false,
            one_instance_visible: false,
            one_instance_checked: false,
            enqueue_one_instance_enabled: false,
            has_medialibrary: false,
            recent_controls_visible: false,
        };
        iface.handle_layout_change(InterfaceLayout::Classic);
        assert!(iface.menu_bar_checked && iface.title_bar_checked && iface.pin_video_controls_checked);
        iface.menu_bar_checked = false;
        iface.update_layout_selection();
        assert_eq!(iface.selected_layout, None);
    }

    #[test]
    fn windows_file_associations_and_lang_registry() {
        let mut reg = RegistryStore::new();
        reg.write_registry(RegistryHive::ClassesRoot, ".mp3", "", "FooPlayer.mp3");
        reg.write_registry(
            RegistryHive::LocalMachine,
            VLC_REG_INSTALL_KEY,
            "",
            "C:\\Program Files\\VideoLAN\\VLC\\vlc.exe",
        );

        let mut tree = FileAssociationTree::from_registry(&reg);
        assert_eq!(tree.audio_state, CheckState::Unchecked);
        assert!(tree.set_extension_state(".mp3", CheckState::Checked));
        assert_eq!(tree.audio_state, CheckState::PartiallyChecked);

        tree.save_to_registry(&mut reg);
        assert_eq!(
            reg.read_registry(RegistryHive::ClassesRoot, ".mp3", "").as_deref(),
            Some("VLC.mp3")
        );
        assert_eq!(
            reg.read_registry(RegistryHive::ClassesRoot, ".mp3", "VLC.backup")
                .as_deref(),
            Some("FooPlayer.mp3")
        );

        del_asso(&mut reg, ".mp3");
        assert_eq!(
            reg.read_registry(RegistryHive::ClassesRoot, ".mp3", "").as_deref(),
            Some("FooPlayer.mp3")
        );

        save_lang(&mut reg, Some("fr"));
        assert_eq!(
            reg.read_registry(RegistryHive::CurrentUser, VLC_REG_KEY_PATH, VLC_REG_LANG_VALUE)
                .as_deref(),
            Some("fr")
        );
        save_lang(&mut reg, Some("auto"));
        assert_eq!(
            reg.read_registry(RegistryHive::CurrentUser, VLC_REG_KEY_PATH, VLC_REG_LANG_VALUE),
            None
        );
    }
}
