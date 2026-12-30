//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/profile_selector.hpp`
//! (and its companion profile selector/editor contracts from `profile_selector.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/sout/profile_selector.hpp`
//! - Copyright (C) 2009 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// Name prefix used by upstream Qt `.ui` value-holder widgets (`valueholder_<cat>_<prop>`).
pub const VALUE_HOLDER_PREFIX: &str = "valueholder_";

/// Legacy regex pattern equivalent: `^\w+;\d+;\d+;\d+;`.
pub const OLD_FORMAT_PATTERN: &str = r"^\w+;\d+;\d+;\d+;";

/// Capability map key for muxer modules in [`VlcProfileEditor::caps`].
pub const CAP_MUXERS_KEY: &str = "muxers";

/// Result set alias mirroring upstream `typedef QSet<QString> resultset`.
pub type ResultSet = HashSet<String>;

/// Option value inside a [`SoutModule`], mirroring `SoutOption` from `util/soutchain.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutOption {
    String(String),
    EscapedString(String),
    Nested(SoutModule),
}

impl SoutOption {
    /// Creates a string option, optionally pre-escaped.
    pub fn new(value: impl Into<String>, escaped: bool) -> Self {
        if escaped {
            Self::EscapedString(value.into())
        } else {
            Self::String(value.into())
        }
    }

    /// Formats the option value using VLC stream-output chain escaping rules.
    pub fn to_sout_string(&self) -> String {
        match self {
            Self::EscapedString(s) => s.clone(),
            Self::String(s) => {
                if s.is_empty() {
                    return String::new();
                }
                let needs_quotes = s.chars().any(|c| matches!(c, '=' | ',' | ' ' | '\t'));
                let escaped = escape_config_string(s);
                if needs_quotes {
                    format!("'{escaped}'")
                } else {
                    escaped
                }
            }
            Self::Nested(module) => module.to_sout_string(),
        }
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// A single stream-output module invocation, mirroring `SoutModule` from `util/soutchain.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoutModule {
    pub module_name: String,
    pub options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    /// Creates a new module with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    /// Appends a typed [`SoutOption`].
    pub fn option_value(&mut self, name: impl Into<String>, value: SoutOption) {
        self.options.push((name.into(), value));
    }

    /// Appends a string option.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        self.options
            .push((name.into(), SoutOption::new(value, escaped)));
    }

    /// Appends a valueless flag option.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options
            .push((name.into(), SoutOption::String(String::new())));
    }

    /// Serializes this module to `name{k=v,flag}` MRL syntax.
    pub fn to_sout_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (k, v)) in self.options.iter().enumerate() {
                s.push_str(k);
                let val = v.to_sout_string();
                if !val.is_empty() {
                    s.push('=');
                    s.push_str(&val);
                }
                if idx + 1 < self.options.len() {
                    s.push(',');
                }
            }
            s.push('}');
        }
        s
    }
}

impl fmt::Display for SoutModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Stream-output MRL chain builder, mirroring `SoutChain` from `util/soutchain.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    /// Creates an empty chain with an optional header (e.g. `":"` or `"#"`).
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    /// Clears the header and all modules.
    pub fn clear(&mut self) {
        self.hdr.clear();
        self.modules.clear();
    }

    /// Sets the chain header prefix.
    pub fn set_header(&mut self, new_header: impl Into<String>) {
        self.hdr = new_header.into();
    }

    /// Returns the chain header prefix.
    pub fn get_header(&self) -> &str {
        &self.hdr
    }

    /// Begins a new module in the chain and returns a mutable reference to it.
    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        self.modules
            .last_mut()
            .expect("module was just pushed to SoutChain")
    }

    /// Kept for compatibility with upstream `SoutChain::end()`.
    pub fn end(&mut self) {}

    /// Appends a pre-built [`SoutModule`].
    pub fn push_module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    /// Returns the modules in this chain.
    pub fn modules(&self) -> &[SoutModule] {
        &self.modules
    }

    /// Appends a string option to the active (last) module, if any.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, false);
        }
    }

    /// Appends an escaped or unescaped string option to the active module.
    pub fn option_escaped(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, escaped);
        }
    }

    /// Appends a flag option (no value) to the active module.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option_flag(name);
        }
    }

    /// Appends an integer option to the active module.
    pub fn option_int(&mut self, name: impl Into<String>, value: i32) {
        self.option(name, value.to_string());
    }

    /// Appends a floating-point option to the active module.
    pub fn option_float(&mut self, name: impl Into<String>, value: f64) {
        self.option(name, value.to_string());
    }

    /// Appends a nested module option to the active module.
    pub fn option_nested(&mut self, name: impl Into<String>, nested: SoutModule) {
        if let Some(last) = self.modules.last_mut() {
            last.option_value(name, SoutOption::Nested(nested));
        }
    }

    /// Serializes the full chain as `HEADERmod1{...}:mod2{...}`.
    pub fn to_sout_string(&self) -> String {
        let mut out = self.hdr.clone();
        for (idx, m) in self.modules.iter().enumerate() {
            out.push_str(&m.to_sout_string());
            if idx + 1 < self.modules.len() {
                out.push(':');
            }
        }
        out
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Stored transcode profile entry `(Profile-Name, Profile-Value)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub name: String,
    pub value: String,
}

impl ProfileEntry {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Built-in default profile table (`profiles.hpp`), populated when persisted settings are empty.
pub const DEFAULT_PROFILES: &[(&str, &str)] = &[
    (
        "Video - H.264 + MP3 (MP4)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - H.264 + AAC (MP4)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - VP80 + Vorbis (Webm)",
        "video_enable=yes;video_codec=VP80;vcodec_bitrate=2000;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=webm",
    ),
    (
        "Video - H.264 + MPGA (TS)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - H.265 + AAC (TS)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - H.265 + AAC (MP4)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - Theora + Vorbis (OGG)",
        "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=theo;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=ogg",
    ),
    (
        "Video - MPEG-2 + MPGA (TS)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=mp2v;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - WMV + WMA (ASF)",
        "audio_enable=yes;audio_codec=wma2;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=WMV2;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    ),
    (
        "Video - DIV3 + MP3 (ASF)",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=DIV3;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    ),
    ("Audio - AAC (MP4A)", "audio_enable=yes;audio_codec=mp4a;muxer_mux=mp4"),
    (
        "Audio - Vorbis (OGG)",
        "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=ogg",
    ),
    (
        "Audio - MP3",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=mp3",
    ),
    (
        "Audio - FLAC",
        "audio_enable=yes;audio_codec=flac;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=flac",
    ),
    (
        "Audio - CD (uncompressed)",
        "audio_enable=yes;audio_codec=s16l;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=wav",
    ),
    (
        "Video for MPEG4 720p TV/device",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for MPEG4 1080p TV/device",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=3500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1920;vcodec_height=1080;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for DivX compatible player",
        "video_enable=yes;video_codec=DIV3;vcodec_bitrate=900;vcodec_framerate=0;vcodec_width=720;vcodec_height=576;audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=avi",
    ),
    (
        "Video for iPod SD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=600;vcodec_qp=0;vcodec_framerate=0;vcodec_width=320;vcodec_height=180;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for iPod HD/iPhone/PSP",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=700;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=272;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android SD Low",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=24;acodec_channels=1;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=56;vcodec_qp=0;vcodec_framerate=12;vcodec_width=176;vcodec_height=144;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android SD High",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=360;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android HD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=2000;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Youtube SD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=640;vcodec_height=480;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Youtube HD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
];

/// Port of `VLCProfileSelector` (`modules/gui/qt/dialogs/sout/profile_selector.hpp`).
///
/// Manages the list of saved transcode profiles, active selection, profile CRUD,
/// and compilation of a selected profile string into `mux` + `SoutChain transcode`.
#[derive(Debug, Clone)]
pub struct VlcProfileSelector {
    profiles: Vec<ProfileEntry>,
    current_index: Option<usize>,
    mux: String,
    transcode: SoutChain,
    options_changed_count: u64,
}

impl Default for VlcProfileSelector {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcProfileSelector {
    /// Creates a new selector pre-populated with VLC's default profiles and selects index 0.
    pub fn new() -> Self {
        let mut selector = Self {
            profiles: Vec::new(),
            current_index: None,
            mux: String::new(),
            transcode: SoutChain::default(),
            options_changed_count: 0,
        };
        selector.fill_profiles_combo(&[], None);
        if !selector.profiles.is_empty() {
            selector.current_index = Some(0);
            selector.update_options(0);
        }
        selector
    }

    /// Mirrors `VLCProfileSelector::getMux()`.
    pub fn get_mux(&self) -> &str {
        &self.mux
    }

    /// Mirrors `VLCProfileSelector::getTranscode()`.
    pub fn get_transcode(&self) -> &SoutChain {
        &self.transcode
    }

    /// Returns all profiles currently in the selector combo box.
    pub fn profiles(&self) -> &[ProfileEntry] {
        &self.profiles
    }

    /// Returns the active profile index, if any.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Returns the active profile name, if any.
    pub fn current_text(&self) -> Option<&str> {
        self.current_index
            .and_then(|idx| self.profiles.get(idx))
            .map(|p| p.name.as_str())
    }

    /// Number of times the `optionsChanged()` signal has fired.
    pub fn options_changed_count(&self) -> u64 {
        self.options_changed_count
    }

    /// Selects a profile by index and updates `mux` / `transcode`.
    pub fn select_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.profiles.len() {
            return Err(VlcError::InvalidArg(format!(
                "profile index {index} out of range ({})",
                self.profiles.len()
            )));
        }
        self.current_index = Some(index);
        self.update_options(index);
        Ok(())
    }

    /// Mirrors `VLCProfileSelector::fillProfilesCombo()`.
    ///
    /// When `saved_profiles` is empty, populates from [`DEFAULT_PROFILES`].
    pub fn fill_profiles_combo(
        &mut self,
        saved_profiles: &[ProfileEntry],
        selected_name: Option<&str>,
    ) {
        self.profiles.clear();
        if saved_profiles.is_empty() {
            for &(name, value) in DEFAULT_PROFILES {
                self.profiles.push(ProfileEntry::new(name, value));
            }
        } else {
            for entry in saved_profiles {
                if !entry.name.is_empty() {
                    self.profiles.push(entry.clone());
                }
            }
        }

        self.current_index = selected_name.and_then(|sel| {
            self.profiles.iter().position(|p| p.name == sel)
        });
    }

    /// Mirrors `VLCProfileSelector::newProfile()` given the accepted editor output.
    pub fn new_profile(&mut self, editor: &VlcProfileEditor) -> VlcResult<()> {
        if editor.name.is_empty() {
            return Err(VlcError::InvalidArg(
                "profile name must not be empty".to_owned(),
            ));
        }
        self.edit_profile_private("", &editor.name, &editor.transcode_value());
        Ok(())
    }

    /// Mirrors `VLCProfileSelector::editProfile()` given the accepted editor output.
    pub fn edit_profile(&mut self, editor: &VlcProfileEditor) -> VlcResult<()> {
        let current_name = self
            .current_text()
            .ok_or_else(|| VlcError::NotFound("no profile currently selected".to_owned()))?
            .to_owned();
        if editor.name.is_empty() {
            return Err(VlcError::InvalidArg(
                "profile name must not be empty".to_owned(),
            ));
        }
        self.edit_profile_private(&current_name, &editor.name, &editor.transcode_value());
        Ok(())
    }

    /// Mirrors `VLCProfileSelector::editProfilePrivate(const QString&, const QString&)`.
    pub fn edit_profile_private(
        &mut self,
        existing_name: &str,
        new_name: &str,
        new_value: &str,
    ) {
        if existing_name.is_empty() {
            self.profiles.push(ProfileEntry::new(new_name, new_value));
            let idx = self.profiles.len() - 1;
            self.current_index = Some(idx);
            self.update_options(idx);
        } else if let Some(idx) = self.profiles.iter().position(|p| p.name == existing_name) {
            self.profiles[idx].name = new_name.to_owned();
            self.profiles[idx].value = new_value.to_owned();
            self.current_index = Some(idx);
            self.update_options(idx);
        }
        self.options_changed_count = self.options_changed_count.saturating_add(1);
    }

    /// Mirrors `VLCProfileSelector::deleteProfile()`.
    pub fn delete_profile(&mut self) -> Option<ProfileEntry> {
        let idx = self.current_index?;
        if idx >= self.profiles.len() {
            self.current_index = None;
            return None;
        }
        let removed = self.profiles.remove(idx);
        self.current_index = if self.profiles.is_empty() {
            None
        } else {
            Some(idx.min(self.profiles.len() - 1))
        };
        if let Some(new_idx) = self.current_index {
            self.update_options(new_idx);
        } else {
            self.mux.clear();
            self.transcode.clear();
        }
        Some(removed)
    }

    /// Mirrors `VLCProfileSelector::saveProfiles()`, returning non-empty profiles for persistence.
    pub fn save_profiles(&self) -> Vec<ProfileEntry> {
        self.profiles.clone()
    }

    /// Mirrors `VLCProfileSelector::updateOptions(int i)`.
    pub fn update_options(&mut self, index: usize) {
        let Some(options) = self.profiles.get(index).map(|p| p.value.clone()) else {
            return;
        };

        if !options.contains(';') {
            return;
        }
        if is_old_format(&options) {
            self.update_options_old_format(index);
            return;
        }

        self.transcode.clear();

        let mut categ_to_prop: HashMap<String, HashMap<String, String>> = HashMap::new();
        for tuple in options.split(';') {
            let mut kv = tuple.split('=');
            let (Some(key), Some(val), None) = (kv.next(), kv.next(), kv.next()) else {
                continue;
            };
            let mut cp = key.split('_');
            let (Some(categ), Some(prop), None) = (cp.next(), cp.next(), cp.next()) else {
                continue;
            };
            categ_to_prop
                .entry(categ.to_owned())
                .or_default()
                .insert(prop.to_owned(), val.to_owned());
        }

        let pick = |map: &mut HashMap<String, HashMap<String, String>>,
                    categ: &str,
                    prop: &str|
         -> String {
            map.get_mut(categ)
                .and_then(|inner| inner.remove(prop))
                .unwrap_or_default()
        };

        self.transcode.begin("transcode");

        // First muxer options
        let mux_val = pick(&mut categ_to_prop, "muxer", "mux");
        if mux_val.is_empty() {
            self.options_changed_count = self.options_changed_count.saturating_add(1);
            return;
        }
        self.mux = mux_val;

        // Video options
        let video_enable = pick(&mut categ_to_prop, "video", "enable");
        if !video_enable.is_empty() {
            let vcodec = pick(&mut categ_to_prop, "video", "codec");
            if !vcodec.is_empty() {
                self.transcode.option("vcodec", &vcodec);

                let vbitrate = pick(&mut categ_to_prop, "vcodec", "bitrate");
                let vbitrate_i = parse_qt_int(&vbitrate);
                if vbitrate_i > 0 {
                    self.transcode.option_int("vb", vbitrate_i);
                }

                let vfilters = pick(&mut categ_to_prop, "video", "filters");
                if !vfilters.is_empty() {
                    let decoded = percent_decode(&vfilters);
                    let joined: Vec<&str> = decoded.split(';').collect();
                    self.transcode.option("vfilter", joined.join(":"));
                }

                // Special encoder options (x264 qp / custom)
                let mut codec_options = Vec::new();
                let qp = pick(&mut categ_to_prop, "vcodec", "qp");
                if parse_qt_int(&qp) > 0 {
                    codec_options.push(format!("qp={qp}"));
                }
                let custom = pick(&mut categ_to_prop, "vcodec", "custom");
                if !custom.is_empty() {
                    codec_options.push(percent_decode(&custom));
                }
                if !codec_options.is_empty() {
                    self.transcode
                        .option("venc", format!("x264{{{}}}", codec_options.join(",")));
                }

                let fps = pick(&mut categ_to_prop, "vcodec", "framerate");
                if !fps.is_empty() && parse_qt_int(&fps) > 0 {
                    self.transcode.option("fps", fps);
                }

                let scale = pick(&mut categ_to_prop, "vcodec", "scale");
                if !scale.is_empty() {
                    self.transcode.option("scale", scale);
                }

                let width = pick(&mut categ_to_prop, "vcodec", "width");
                if !width.is_empty() && parse_qt_int(&width) > 0 {
                    self.transcode.option("width", width);
                }

                let height = pick(&mut categ_to_prop, "vcodec", "height");
                if !height.is_empty() && parse_qt_int(&height) > 0 {
                    self.transcode.option("height", height);
                }
            }
        } else {
            self.transcode.option("vcodec", "none");
        }

        // Audio options
        let audio_enable = pick(&mut categ_to_prop, "audio", "enable");
        if !audio_enable.is_empty() {
            let acodec = pick(&mut categ_to_prop, "audio", "codec");
            if !acodec.is_empty() {
                self.transcode.option("acodec", &acodec);

                let abitrate = pick(&mut categ_to_prop, "acodec", "bitrate");
                self.transcode.option_int("ab", parse_qt_int(&abitrate));

                let channels = pick(&mut categ_to_prop, "acodec", "channels");
                self.transcode
                    .option_int("channels", parse_qt_int(&channels));

                let samplerate = pick(&mut categ_to_prop, "acodec", "samplerate");
                self.transcode
                    .option_int("samplerate", parse_qt_int(&samplerate));

                let mut audio_filters: Vec<String> = Vec::new();
                let afilters = pick(&mut categ_to_prop, "audio", "filters");
                if !afilters.is_empty() {
                    for item in percent_decode(&afilters).split(';') {
                        audio_filters.push(item.to_owned());
                    }
                }

                let gain = pick(&mut categ_to_prop, "acodec", "gain");
                if !gain.is_empty() {
                    let gain_pct = parse_qt_double(&gain);
                    if gain_pct > 0.0 {
                        let gain_mult = gain_pct / 100.0;
                        audio_filters.insert(0, format!("normvol{{max-level={gain_mult:.2}}}"));
                    }
                }

                if !audio_filters.is_empty() {
                    self.transcode.option("afilter", audio_filters.join(":"));
                }
            }
        } else {
            self.transcode.option("acodec", "none");
        }

        // Subtitles options
        let subs_enable = pick(&mut categ_to_prop, "subtitles", "enable");
        if !subs_enable.is_empty() {
            let overlay = pick(&mut categ_to_prop, "subtitles", "overlay");
            if overlay.is_empty() {
                let scodec = pick(&mut categ_to_prop, "subtitles", "codec");
                self.transcode.option("scodec", scodec);
            } else {
                self.transcode.option_flag("soverlay");
            }
        } else {
            self.transcode.option("scodec", "none");
        }

        self.transcode.end();
        self.options_changed_count = self.options_changed_count.saturating_add(1);
    }

    /// Mirrors `VLCProfileSelector::updateOptionsOldFormat(int i)`.
    pub fn update_options_old_format(&mut self, index: usize) {
        let Some(raw) = self.profiles.get(index).map(|p| p.value.clone()) else {
            return;
        };
        let options: Vec<&str> = raw.split(';').collect();
        if options.len() < 16 {
            return;
        }

        self.mux = options[0].to_owned();

        let v_on = parse_qt_int(options[1]) != 0;
        let a_on = parse_qt_int(options[2]) != 0;
        let s_on = parse_qt_int(options[3]) != 0;

        if v_on || a_on || s_on {
            self.transcode.clear();
            self.transcode.begin("transcode");

            if v_on {
                self.transcode.option("vcodec", options[4]);
                if options[4] != "none" {
                    self.transcode.option_int("vb", parse_qt_int(options[5]));
                    if !options[7].is_empty() && parse_qt_int(options[7]) > 0 {
                        self.transcode.option("fps", options[7]);
                    }
                    if !options[6].is_empty() {
                        self.transcode.option("scale", options[6]);
                    }
                    if !options[8].is_empty() && parse_qt_int(options[8]) > 0 {
                        self.transcode
                            .option_int("width", parse_qt_int(options[8]));
                    }
                    if !options[9].is_empty() && parse_qt_int(options[9]) > 0 {
                        self.transcode
                            .option_int("height", parse_qt_int(options[9]));
                    }
                }
            }

            if a_on {
                self.transcode.option("acodec", options[10]);
                if options[10] != "none" {
                    self.transcode.option_int("ab", parse_qt_int(options[11]));
                    self.transcode
                        .option_int("channels", parse_qt_int(options[12]));
                    self.transcode
                        .option_int("samplerate", parse_qt_int(options[13]));
                }
            }

            if s_on {
                self.transcode.option("scodec", options[14]);
                if parse_qt_int(options[15]) != 0 {
                    self.transcode.option_flag("soverlay");
                }
            }

            self.transcode.end();
        } else {
            self.transcode.clear();
        }

        self.options_changed_count = self.options_changed_count.saturating_add(1);
    }
}

/// Descriptor for a muxer option button in [`VlcProfileEditor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuxerDescriptor {
    pub id: &'static str,
    pub sout: &'static str,
    pub module: &'static str,
    pub cap_video: bool,
    pub cap_audio: bool,
    pub cap_menu: bool,
    pub cap_subs: bool,
    pub cap_stream: bool,
    pub cap_chaps: bool,
}

/// Static table of muxers registered by `VLCProfileEditor::registerCodecs()`.
pub const REGISTERED_MUXERS: &[MuxerDescriptor] = &[
    MuxerDescriptor { id: "PSMux", sout: "ps", module: "ps", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: true, cap_stream: false, cap_chaps: true },
    MuxerDescriptor { id: "TSMux", sout: "ts", module: "ts", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: true, cap_stream: true, cap_chaps: false },
    MuxerDescriptor { id: "WEBMux", sout: "webm", module: "avformat", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: true, cap_chaps: false },
    MuxerDescriptor { id: "MPEG1Mux", sout: "mpeg1", module: "ps", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "OggMux", sout: "ogg", module: "ogg", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: true, cap_chaps: true },
    MuxerDescriptor { id: "ASFMux", sout: "asf", module: "asf", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: true, cap_stream: true, cap_chaps: true },
    MuxerDescriptor { id: "MOVMux", sout: "mp4", module: "mp4", cap_video: true, cap_audio: true, cap_menu: true, cap_subs: true, cap_stream: true, cap_chaps: false },
    MuxerDescriptor { id: "WAVMux", sout: "wav", module: "wav", cap_video: false, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "FLACMux", sout: "flac", module: "dummy", cap_video: false, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "MP3Mux", sout: "mp3", module: "dummy", cap_video: false, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "RAWMux", sout: "raw", module: "dummy", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "FLVMux", sout: "flv", module: "avformat", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: true, cap_chaps: false },
    MuxerDescriptor { id: "MKVMux", sout: "mkv", module: "avformat", cap_video: true, cap_audio: true, cap_menu: true, cap_subs: true, cap_stream: true, cap_chaps: true },
    MuxerDescriptor { id: "AVIMux", sout: "avi", module: "avi", cap_video: true, cap_audio: true, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
    MuxerDescriptor { id: "MJPEGMux", sout: "mpjpeg", module: "mpjpeg", cap_video: true, cap_audio: false, cap_menu: false, cap_subs: false, cap_stream: false, cap_chaps: false },
];

/// Codec choice `(display_name, fourcc_str)` registered by `VLCProfileEditor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecDescriptor {
    pub name: String,
    pub fourcc: String,
}

impl CodecDescriptor {
    pub fn new(name: impl Into<String>, fourcc: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fourcc: fourcc.into(),
        }
    }

    /// Converts the 4-byte ASCII codec identifier to a [`VlcFourcc`] when 4 bytes long.
    pub fn as_vlc_fourcc(&self) -> Option<VlcFourcc> {
        let bytes = self.fourcc.as_bytes();
        if bytes.len() == 4 {
            Some(VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        } else {
            None
        }
    }
}

/// Filter list entry registered by `VLCProfileEditor::registerFilters()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterItem {
    pub long_name: String,
    pub object_name: String,
    pub help: String,
    pub category: EsCategory,
    pub checked: bool,
}

/// Active muxer capability flags updated by [`VlcProfileEditor::mux_selected`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MuxerCapabilities {
    pub video: bool,
    pub audio: bool,
    pub menu: bool,
    pub subs: bool,
    pub stream: bool,
    pub chaps: bool,
}

/// Port of `VLCProfileEditor` (`modules/gui/qt/dialogs/sout/profile_selector.hpp`).
///
/// Encapsulates the profile editor dialog state, codec/muxer/filter tables,
/// format parsing/serialization, and slot interactions.
#[derive(Debug, Clone)]
pub struct VlcProfileEditor {
    /// Accepted profile name (`VLCProfileEditor::name`).
    pub name: String,
    /// Selected muxer value (`VLCProfileEditor::muxValue`).
    pub mux_value: String,
    /// Codecs supporting QP quality mode (`VLCProfileEditor::qpcodecsList`).
    pub qp_codecs_list: Vec<String>,

    caps: HashMap<String, ResultSet>,
    profile_line: String,
    profile_line_read_only: bool,

    muxers: Vec<MuxerDescriptor>,
    selected_mux: String,
    active_mux_caps: MuxerCapabilities,
    muxer_warning: String,

    video_codecs: Vec<CodecDescriptor>,
    audio_codecs: Vec<CodecDescriptor>,
    subtitle_codecs: Vec<CodecDescriptor>,
    scaling_factors: Vec<String>,
    sample_rates: Vec<(String, i32)>,

    pub video_enable: bool,
    pub video_copy: bool,
    pub transcode_video_enabled: bool,
    pub video_codec: String,
    pub vcodec_bitrate: i32,
    pub vcodec_qp: i32,
    pub vcodec_qp_enabled: bool,
    pub vcodec_framerate: f64,
    pub vcodec_scale: String,
    pub vcodec_width: i32,
    pub vcodec_height: i32,
    pub vcodec_custom: String,
    pub video_filters: Vec<FilterItem>,

    pub audio_enable: bool,
    pub audio_copy: bool,
    pub transcode_audio_enabled: bool,
    pub audio_codec: String,
    pub acodec_bitrate: i32,
    pub acodec_channels: i32,
    pub acodec_samplerate: i32,
    pub acodec_gain: f64,
    pub audio_filters: Vec<FilterItem>,

    pub subtitles_enable: bool,
    pub subtitles_overlay: bool,
    pub subtitles_codec_enabled: bool,
    pub subtitles_codec: String,

    accepted: bool,
}

impl VlcProfileEditor {
    /// Mirrors `VLCProfileEditor(const QString& qs_name, const QString& value, QWindow*)`.
    ///
    /// Pass `available_muxers` (module names providing `"sout mux"`, e.g. `["ps", "ts", "mp4"]`)
    /// to populate capability checks.
    pub fn new(qs_name: &str, value: &str, available_muxers: &[&str]) -> Self {
        let mut editor = Self {
            name: String::new(),
            mux_value: String::new(),
            qp_codecs_list: Vec::new(),
            caps: HashMap::new(),
            profile_line: qs_name.to_owned(),
            profile_line_read_only: !qs_name.is_empty(),
            muxers: Vec::new(),
            selected_mux: "ps".to_owned(),
            active_mux_caps: MuxerCapabilities::default(),
            muxer_warning: String::new(),
            video_codecs: Vec::new(),
            audio_codecs: Vec::new(),
            subtitle_codecs: Vec::new(),
            scaling_factors: Vec::new(),
            sample_rates: Vec::new(),
            video_enable: false,
            video_copy: false,
            transcode_video_enabled: true,
            video_codec: String::new(),
            vcodec_bitrate: 0,
            vcodec_qp: 0,
            vcodec_qp_enabled: false,
            vcodec_framerate: 0.0,
            vcodec_scale: "Auto".to_owned(),
            vcodec_width: 0,
            vcodec_height: 0,
            vcodec_custom: String::new(),
            video_filters: Vec::new(),
            audio_enable: false,
            audio_copy: false,
            transcode_audio_enabled: true,
            audio_codec: String::new(),
            acodec_bitrate: 0,
            acodec_channels: 0,
            acodec_samplerate: 44100,
            acodec_gain: 0.0,
            audio_filters: Vec::new(),
            subtitles_enable: false,
            subtitles_overlay: false,
            subtitles_codec_enabled: true,
            subtitles_codec: String::new(),
            accepted: false,
        };

        editor.load_capabilities(available_muxers);
        editor.register_codecs();
        editor.reset();
        editor.fill_profile(value);
        editor.mux_selected();
        editor.codec_selected();
        editor
    }

    /// Returns whether the profile name edit field is locked read-only (when editing an existing profile).
    pub fn is_profile_name_read_only(&self) -> bool {
        self.profile_line_read_only
    }

    /// Returns the current profile name field value.
    pub fn profile_line(&self) -> &str {
        &self.profile_line
    }

    /// Sets the profile name field (ignored if read-only).
    pub fn set_profile_line(&mut self, name: impl Into<String>) {
        if !self.profile_line_read_only {
            self.profile_line = name.into();
        }
    }

    /// Returns the selected muxer `sout` identifier.
    pub fn selected_mux(&self) -> &str {
        &self.selected_mux
    }

    /// Selects a muxer by its `sout` string and updates capability flags / warnings.
    pub fn select_mux(&mut self, sout: &str) -> bool {
        if self.muxers.iter().any(|m| m.sout == sout) {
            self.selected_mux = sout.to_owned();
            self.mux_selected();
            true
        } else {
            false
        }
    }

    /// Returns the active muxer capability flags.
    pub fn active_mux_capabilities(&self) -> MuxerCapabilities {
        self.active_mux_caps
    }

    /// Returns the muxer warning message, if any.
    pub fn muxer_warning(&self) -> &str {
        &self.muxer_warning
    }

    /// Returns the registered capability map (`caps`).
    pub fn capabilities(&self) -> &HashMap<String, ResultSet> {
        &self.caps
    }

    /// Returns whether `accept()` succeeded.
    pub fn is_accepted(&self) -> bool {
        self.accepted
    }

    /// Returns registered video codecs.
    pub fn video_codecs(&self) -> &[CodecDescriptor] {
        &self.video_codecs
    }

    /// Returns registered audio codecs.
    pub fn audio_codecs(&self) -> &[CodecDescriptor] {
        &self.audio_codecs
    }

    /// Returns registered subtitle codecs.
    pub fn subtitle_codecs(&self) -> &[CodecDescriptor] {
        &self.subtitle_codecs
    }

    /// Returns registered muxer descriptors.
    pub fn muxers(&self) -> &[MuxerDescriptor] {
        &self.muxers
    }

    /// Returns registered video scaling factor presets.
    pub fn scaling_factors(&self) -> &[String] {
        &self.scaling_factors
    }

    /// Returns registered audio sample-rate presets.
    pub fn sample_rates(&self) -> &[(String, i32)] {
        &self.sample_rates
    }

    /// Mirrors `VLCProfileEditor::loadCapabilities()`.
    pub fn load_capabilities(&mut self, available_muxers: &[&str]) {
        let entry = self
            .caps
            .entry(CAP_MUXERS_KEY.to_owned())
            .or_default();
        entry.clear();
        for &mux in available_muxers {
            entry.insert(mux.to_owned());
        }
    }

    /// Mirrors `VLCProfileEditor::registerCodecs()`.
    pub fn register_codecs(&mut self) {
        self.muxers = REGISTERED_MUXERS.to_vec();

        self.video_codecs = vec![
            CodecDescriptor::new("MPEG-1", "mp1v"),
            CodecDescriptor::new("MPEG-2", "mp2v"),
            CodecDescriptor::new("MPEG-4", "mp4v"),
            CodecDescriptor::new("DIVX 1", "DIV1"),
            CodecDescriptor::new("DIVX 2", "DIV2"),
            CodecDescriptor::new("DIVX 3", "DIV3"),
            CodecDescriptor::new("H-263", "H263"),
            CodecDescriptor::new("H-264 (AVC)", "h264"),
            CodecDescriptor::new("H-265 (HEVC)", "hevc"),
            CodecDescriptor::new("AV1", "av01"),
            CodecDescriptor::new("VP8", "VP80"),
            CodecDescriptor::new("WMV1", "WMV1"),
            CodecDescriptor::new("WMV2", "WMV2"),
            CodecDescriptor::new("M-JPEG", "MJPG"),
            CodecDescriptor::new("Theora", "theo"),
        ];

        self.qp_codecs_list.clear();
        self.qp_codecs_list.push("h264".to_owned());

        self.audio_codecs = vec![
            CodecDescriptor::new("MPEG Audio", "mpga"),
            CodecDescriptor::new("MP3", "mp3"),
            CodecDescriptor::new("MPEG 4 Audio ( AAC )", "mp4a"),
            CodecDescriptor::new("A52/AC-3", "a52"),
            CodecDescriptor::new("Vorbis", "vorb"),
            CodecDescriptor::new("Flac", "flac"),
            CodecDescriptor::new("Opus", "opus"),
            CodecDescriptor::new("Speex", "spx"),
            CodecDescriptor::new("PCM 16-bit", "s16l"),
            CodecDescriptor::new("WMA2", "wma2"),
        ];

        self.scaling_factors = vec![
            "Auto".to_owned(),
            "1".to_owned(),
            "0.25".to_owned(),
            "0.5".to_owned(),
            "0.75".to_owned(),
            "1.25".to_owned(),
            "1.5".to_owned(),
            "1.75".to_owned(),
            "2".to_owned(),
        ];

        self.sample_rates = vec![
            ("8000 Hz".to_owned(), 8000),
            ("11025 Hz".to_owned(), 11025),
            ("22050 Hz".to_owned(), 22050),
            ("44100 Hz".to_owned(), 44100),
            ("48000 Hz".to_owned(), 48000),
        ];

        self.subtitle_codecs = vec![
            CodecDescriptor::new("DVBS (DVB subtitles)", "dvbs"),
            CodecDescriptor::new("tx3g (MPEG-4 timed text)", "tx3g"),
            CodecDescriptor::new("T-REC 140 (for rtp)", "t140"),
        ];
    }

    /// Mirrors `VLCProfileEditor::registerFilters()` using caller-supplied filter descriptors.
    pub fn register_filters(&mut self, filters: &[FilterItem]) {
        self.video_filters.clear();
        self.audio_filters.clear();

        for f in filters {
            let mut item = f.clone();
            item.checked = false;
            match item.category {
                EsCategory::Video => self.video_filters.push(item),
                EsCategory::Audio => self.audio_filters.push(item),
                _ => {}
            }
        }

        self.video_filters
            .sort_by(|a, b| a.long_name.cmp(&b.long_name));
        self.audio_filters
            .sort_by(|a, b| a.long_name.cmp(&b.long_name));
    }

    /// Mirrors `VLCProfileEditor::reset()`.
    pub fn reset(&mut self) {
        self.video_copy = false;
        self.audio_copy = false;
        self.activate_panels();
        self.fix_birate_state();
        self.video_enable = false;
        self.audio_enable = false;
        self.subtitles_enable = false;
    }

    /// Mirrors `VLCProfileEditor::activatePanels()`.
    pub fn activate_panels(&mut self) {
        self.transcode_video_enabled = !self.video_copy;
        self.transcode_audio_enabled = !self.audio_copy;
        self.subtitles_codec_enabled = !self.subtitles_overlay;
    }

    /// Mirrors `VLCProfileEditor::fixBirateState()` (note upstream spelling).
    pub fn fix_birate_state(&mut self) {
        self.vcodec_qp = 0;
    }

    /// Alias for [`Self::fix_birate_state`].
    pub fn fix_bitrate_state(&mut self) {
        self.fix_birate_state();
    }

    /// Mirrors `VLCProfileEditor::fixQPState()`.
    pub fn fix_qp_state(&mut self) {
        self.vcodec_bitrate = 0;
    }

    /// Mirrors `VLCProfileEditor::muxSelected()`.
    pub fn mux_selected(&mut self) {
        let Some(desc) = self
            .muxers
            .iter()
            .find(|m| m.sout == self.selected_mux)
            .cloned()
        else {
            self.active_mux_caps = MuxerCapabilities::default();
            self.muxer_warning.clear();
            return;
        };

        self.mux_value = desc.sout.to_owned();
        self.active_mux_caps = MuxerCapabilities {
            video: desc.cap_video,
            audio: desc.cap_audio,
            menu: desc.cap_menu,
            subs: desc.cap_subs,
            stream: desc.cap_stream,
            chaps: desc.cap_chaps,
        };

        let mux_caps = self.caps.get(CAP_MUXERS_KEY);
        let has_module = mux_caps.is_some_and(|set| {
            set.contains(desc.module) || set.contains(&format!("mux_{}", desc.module))
        });

        if desc.module == "avformat" {
            self.muxer_warning =
                "This muxer is not provided directly by VLC: It could be missing.".to_owned();
        } else if !has_module {
            self.muxer_warning =
                "This muxer is missing. Using this profile will fail".to_owned();
        } else {
            self.muxer_warning.clear();
        }
    }

    /// Mirrors `VLCProfileEditor::codecSelected()`.
    pub fn codec_selected(&mut self) {
        self.vcodec_qp_enabled = self
            .qp_codecs_list
            .iter()
            .any(|c| c == &self.video_codec);
    }

    /// Mirrors `VLCProfileEditor::fillProfile(const QString& qs)`.
    pub fn fill_profile(&mut self, qs: &str) {
        if is_old_format(qs) {
            self.fill_profile_old_format(qs);
            return;
        }

        for tuple in qs.split(';') {
            let mut kv = tuple.split('=');
            let (Some(key), Some(val), None) = (kv.next(), kv.next(), kv.next()) else {
                continue;
            };
            match key {
                "muxer_mux" => {
                    if self.muxers.iter().any(|m| m.sout == val) {
                        self.selected_mux = val.to_owned();
                        self.mux_value = val.to_owned();
                    }
                }
                "video_enable" => self.video_enable = !val.is_empty(),
                "video_copy" => {
                    self.video_copy = !val.is_empty();
                    self.activate_panels();
                }
                "video_codec" => {
                    self.video_codec = val.to_owned();
                    self.codec_selected();
                }
                "vcodec_bitrate" => self.vcodec_bitrate = parse_qt_int(val),
                "vcodec_qp" => self.vcodec_qp = parse_qt_int(val),
                "vcodec_framerate" => self.vcodec_framerate = parse_qt_double(val),
                "vcodec_scale" => self.vcodec_scale = val.to_owned(),
                "vcodec_width" => self.vcodec_width = parse_qt_int(val),
                "vcodec_height" => self.vcodec_height = parse_qt_int(val),
                "vcodec_custom" => self.vcodec_custom = percent_decode(val),
                "video_filters" => {
                    let decoded = percent_decode(val);
                    let selected: HashSet<&str> = decoded.split(';').collect();
                    for item in &mut self.video_filters {
                        item.checked = selected.contains(item.object_name.as_str());
                    }
                }
                "audio_enable" => self.audio_enable = !val.is_empty(),
                "audio_copy" => {
                    self.audio_copy = !val.is_empty();
                    self.activate_panels();
                }
                "audio_codec" => self.audio_codec = val.to_owned(),
                "acodec_bitrate" => self.acodec_bitrate = parse_qt_int(val),
                "acodec_channels" => self.acodec_channels = parse_qt_int(val),
                "acodec_samplerate" => self.acodec_samplerate = parse_qt_int(val),
                "acodec_gain" => self.acodec_gain = parse_qt_double(val),
                "audio_filters" => {
                    let decoded = percent_decode(val);
                    let selected: HashSet<&str> = decoded.split(';').collect();
                    for item in &mut self.audio_filters {
                        item.checked = selected.contains(item.object_name.as_str());
                    }
                }
                "subtitles_enable" => self.subtitles_enable = !val.is_empty(),
                "subtitles_overlay" => {
                    self.subtitles_overlay = !val.is_empty();
                    self.activate_panels();
                }
                "subtitles_codec" => self.subtitles_codec = val.to_owned(),
                _ => {}
            }
        }
    }

    /// Mirrors `VLCProfileEditor::fillProfileOldFormat(const QString& qs)`.
    pub fn fill_profile_old_format(&mut self, qs: &str) {
        let options: Vec<&str> = qs.split(';').collect();
        if options.len() < 16 {
            return;
        }

        let mux = options[0];
        if self.muxers.iter().any(|m| m.sout == mux) {
            self.selected_mux = mux.to_owned();
            self.mux_value = mux.to_owned();
        }

        self.video_copy = parse_qt_int(options[1]) == 0;
        self.video_enable = options[4] != "none";
        self.audio_copy = parse_qt_int(options[2]) == 0;
        self.audio_enable = options[10] != "none";
        self.subtitles_enable = parse_qt_int(options[3]) != 0;

        self.video_codec = options[4].to_owned();
        self.vcodec_bitrate = parse_qt_int(options[5]);
        if parse_qt_int(options[6]) > 0 {
            self.vcodec_scale = options[6].to_owned();
        } else {
            self.vcodec_scale = "Auto".to_owned();
        }
        self.vcodec_framerate = parse_qt_double(options[7]);
        self.vcodec_width = parse_qt_int(options[8]);
        self.vcodec_height = parse_qt_int(options[9]);

        self.audio_codec = options[10].to_owned();
        self.acodec_bitrate = parse_qt_int(options[11]);
        self.acodec_channels = parse_qt_int(options[12]);

        let sr = parse_qt_int(options[13]);
        self.acodec_samplerate = if self.sample_rates.iter().any(|&(_, r)| r == sr) {
            sr
        } else {
            44100
        };

        self.subtitles_codec = options[14].to_owned();
        self.subtitles_overlay = parse_qt_int(options[15]) != 0;

        self.activate_panels();
        self.codec_selected();
    }

    /// Mirrors `VLCProfileEditor::accept()`.
    pub fn accept(&mut self) -> VlcResult<()> {
        if self.profile_line.is_empty() {
            return Err(VlcError::InvalidArg(
                "You must set a name for the profile.".to_owned(),
            ));
        }
        self.name = self.profile_line.clone();
        self.accepted = true;
        Ok(())
    }

    /// Mirrors `VLCProfileEditor::transcodeValue()`.
    ///
    /// Serializes enabled controls in `categ_prop=value` semicolon-delimited form.
    pub fn transcode_value(&self) -> String {
        let mut cfg = Vec::new();

        if !self.selected_mux.is_empty() {
            cfg.push(format!("muxer_mux={}", self.selected_mux));
        }

        if self.video_enable {
            cfg.push("video_enable=yes".to_owned());
            if self.video_copy {
                cfg.push("video_copy=yes".to_owned());
            }
            if self.transcode_video_enabled {
                if !self.video_codec.is_empty() {
                    cfg.push(format!("video_codec={}", self.video_codec));
                }
                cfg.push(format!("vcodec_bitrate={}", self.vcodec_bitrate));
                if self.vcodec_qp_enabled {
                    cfg.push(format!("vcodec_qp={}", self.vcodec_qp));
                }
                cfg.push(format!("vcodec_framerate={}", self.vcodec_framerate));
                if !self.vcodec_scale.is_empty() {
                    cfg.push(format!("vcodec_scale={}", self.vcodec_scale));
                }
                cfg.push(format!("vcodec_width={}", self.vcodec_width));
                cfg.push(format!("vcodec_height={}", self.vcodec_height));
                if !self.vcodec_custom.is_empty() {
                    cfg.push(format!(
                        "vcodec_custom={}",
                        percent_encode_profile_value(&self.vcodec_custom)
                    ));
                }
                let vfilters: Vec<&str> = self
                    .video_filters
                    .iter()
                    .filter(|f| f.checked)
                    .map(|f| f.object_name.as_str())
                    .collect();
                if !vfilters.is_empty() {
                    cfg.push(format!(
                        "video_filters={}",
                        percent_encode_profile_value(&vfilters.join(";"))
                    ));
                }
            }
        }

        if self.audio_enable {
            cfg.push("audio_enable=yes".to_owned());
            if self.audio_copy {
                cfg.push("audio_copy=yes".to_owned());
            }
            if self.transcode_audio_enabled {
                if !self.audio_codec.is_empty() {
                    cfg.push(format!("audio_codec={}", self.audio_codec));
                }
                cfg.push(format!("acodec_bitrate={}", self.acodec_bitrate));
                cfg.push(format!("acodec_channels={}", self.acodec_channels));
                cfg.push(format!("acodec_samplerate={}", self.acodec_samplerate));
                if self.acodec_gain != 0.0 {
                    cfg.push(format!("acodec_gain={}", self.acodec_gain));
                }
                let afilters: Vec<&str> = self
                    .audio_filters
                    .iter()
                    .filter(|f| f.checked)
                    .map(|f| f.object_name.as_str())
                    .collect();
                if !afilters.is_empty() {
                    cfg.push(format!(
                        "audio_filters={}",
                        percent_encode_profile_value(&afilters.join(";"))
                    ));
                }
            }
        }

        if self.subtitles_enable {
            cfg.push("subtitles_enable=yes".to_owned());
            if self.subtitles_overlay {
                cfg.push("subtitles_overlay=yes".to_owned());
            }
            if self.subtitles_codec_enabled && !self.subtitles_codec.is_empty() {
                cfg.push(format!("subtitles_codec={}", self.subtitles_codec));
            }
        }

        cfg.join(";")
    }
}

/// Checks whether a serialized profile string matches upstream `OLDFORMAT` (`^\w+;\d+;\d+;\d+;`).
pub fn is_old_format(s: &str) -> bool {
    let mut parts = s.split(';');
    let (Some(p0), Some(p1), Some(p2), Some(p3)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    !p0.is_empty()
        && p0.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !p1.is_empty()
        && p1.bytes().all(|b| b.is_ascii_digit())
        && !p2.is_empty()
        && p2.bytes().all(|b| b.is_ascii_digit())
        && !p3.is_empty()
        && p3.bytes().all(|b| b.is_ascii_digit())
}

/// Percent-encodes a string following `QUrl::toPercentEncoding(text, "", "_;")`.
pub fn percent_encode_profile_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'~');
        if keep {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

/// Percent-decodes a `%XX`-encoded string following `QUrl::fromPercentEncoding`.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_upper(nibble: u8) -> char {
    match nibble & 0x0f {
        0..=9 => (b'0' + (nibble & 0x0f)) as char,
        v => (b'A' + (v - 10)) as char,
    }
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_qt_int(s: &str) -> i32 {
    s.trim().parse::<i32>().unwrap_or(0)
}

fn parse_qt_double(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

fn escape_config_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '\'' | '"' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_selector_compiles_h264_mp4_profile() {
        let selector = VlcProfileSelector::new();
        assert_eq!(selector.get_mux(), "mp4");
        assert_eq!(
            selector.current_text(),
            Some("Video - H.264 + MP3 (MP4)")
        );
        let mrl = selector.get_transcode().to_sout_string();
        assert!(mrl.starts_with("transcode{"));
        assert!(mrl.contains("vcodec=h264"));
        assert!(mrl.contains("acodec=mpga"));
        assert!(mrl.contains("scodec=tx3g"));
        assert_eq!(selector.options_changed_count(), 1);
    }

    #[test]
    fn new_format_filters_custom_and_gain_encode_and_parse() {
        let mut selector = VlcProfileSelector::new();
        let profile = ProfileEntry::new(
            "Custom Test",
            "muxer_mux=mp4;video_enable=yes;video_codec=h264;vcodec_qp=22;vcodec_custom=profile%3Dbaseline;video_filters=rotate%3Bsharpen;audio_enable=yes;audio_codec=mp4a;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=48000;acodec_gain=150;audio_filters=equalizer;subtitles_enable=yes;subtitles_overlay=yes",
        );
        selector.fill_profiles_combo(&[profile], Some("Custom Test"));
        selector.select_index(0).expect("index 0 exists");

        let mrl = selector.get_transcode().to_sout_string();
        assert_eq!(selector.get_mux(), "mp4");
        assert!(mrl.contains("vfilter=rotate:sharpen"));
        assert!(mrl.contains("venc='x264{qp=22,profile=baseline}'"));
        assert!(mrl.contains("afilter='normvol{max-level=1.50}:equalizer'"));
        assert!(mrl.contains("soverlay"));
    }

    #[test]
    fn old_format_detection_and_transcode_generation() {
        let old = "ts;1;1;1;h264;800;1;25;1280;720;mpga;128;2;44100;dvbs;1";
        assert!(is_old_format(old));
        assert!(!is_old_format("muxer_mux=mp4;video_enable=yes"));

        let mut selector = VlcProfileSelector::new();
        selector.fill_profiles_combo(&[ProfileEntry::new("Legacy", old)], Some("Legacy"));
        selector.select_index(0).expect("index 0 exists");

        assert_eq!(selector.get_mux(), "ts");
        let mrl = selector.get_transcode().to_sout_string();
        assert!(mrl.contains("vcodec=h264,vb=800,fps=25,scale=1,width=1280,height=720"));
        assert!(mrl.contains("acodec=mpga,ab=128,channels=2,samplerate=44100"));
        assert!(mrl.contains("scodec=dvbs,soverlay"));
    }

    #[test]
    fn profile_editor_capabilities_qp_mutual_exclusion_and_roundtrip() {
        let mut editor = VlcProfileEditor::new(
            "",
            "muxer_mux=mp4;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;audio_enable=yes;audio_codec=mp4a",
            &["mp4", "ps", "ts"],
        );
        assert!(!editor.is_profile_name_read_only());
        assert_eq!(editor.mux_value, "mp4");
        assert!(editor.vcodec_qp_enabled);
        assert!(editor.muxer_warning().is_empty());

        assert!(editor.accept().is_err());
        editor.set_profile_line("Studio H264");
        editor.accept().expect("name is non-empty");
        assert_eq!(editor.name, "Studio H264");

        editor.vcodec_qp = 18;
        editor.fix_qp_state();
        assert_eq!(editor.vcodec_bitrate, 0);
        editor.fix_birate_state();
        assert_eq!(editor.vcodec_qp, 0);

        editor.select_mux("mkv");
        assert!(editor.muxer_warning().contains("avformat") || editor.muxer_warning().contains("not provided directly"));

        let encoded = editor.transcode_value();
        assert!(encoded.contains("muxer_mux=mkv"));
        assert!(encoded.contains("video_codec=h264"));
    }
}
