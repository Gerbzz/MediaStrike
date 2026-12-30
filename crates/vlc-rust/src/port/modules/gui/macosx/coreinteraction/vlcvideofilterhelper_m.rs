//! Pure-Rust port of `modules/gui/macosx/coreinteraction/VLCVideoFilterHelper.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2006-2019 VLC authors and VideoLAN
//! Original author: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Provides helpers for resolving VLC video/subpicture filter module categories,
//! enabling or disabling filters inside colon-separated vout filter chains, and
//! updating typed filter properties on the active video output (`vout`) object.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// VLC module capability string for video splitters.
pub const CAPABILITY_VIDEO_SPLITTER: &str = "video splitter";
/// VLC module capability string for video filters.
pub const CAPABILITY_VIDEO_FILTER: &str = "video filter";
/// VLC module capability string for subpicture sources.
pub const CAPABILITY_SUB_SOURCE: &str = "sub source";
/// VLC module capability string for subpicture filters.
pub const CAPABILITY_SUB_FILTER: &str = "sub filter";

/// Vout variable name holding the active video splitter chain.
pub const VAR_VIDEO_SPLITTER: &str = "video-splitter";
/// Vout variable name holding the active video filter chain.
pub const VAR_VIDEO_FILTER: &str = "video-filter";
/// Vout variable name holding the active subpicture source chain.
pub const VAR_SUB_SOURCE: &str = "sub-source";
/// Vout variable name holding the active subpicture filter chain.
pub const VAR_SUB_FILTER: &str = "sub-filter";

/// Separator used by VLC filter chain strings (`"filter1:filter2"`).
pub const FILTER_CHAIN_SEPARATOR: char = ':';

/// Bitmask for the full VLC variable type (`VLC_VAR_TYPE` in `vlc_variables.h`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Bitmask for the VLC variable class (`VLC_VAR_CLASS` in `vlc_variables.h`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Bitmask for VLC variable flags (`VLC_VAR_FLAGS` in `vlc_variables.h`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// VLC variable type classes from `vlc_variables.h`.
pub const VLC_VAR_VOID: u32 = 0x0010;
pub const VLC_VAR_BOOL: u32 = 0x0020;
pub const VLC_VAR_INTEGER: u32 = 0x0030;
pub const VLC_VAR_STRING: u32 = 0x0040;
pub const VLC_VAR_FLOAT: u32 = 0x0050;
pub const VLC_VAR_ADDRESS: u32 = 0x0070;
pub const VLC_VAR_COORDS: u32 = 0x00a0;

/// Filter category resolved by `+ [VLCVideoFilterHelper getFilterType:]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoFilterType {
    /// `"video splitter"` -> `"video-splitter"`
    VideoSplitter,
    /// `"video filter"` -> `"video-filter"`
    VideoFilter,
    /// `"sub source"` -> `"sub-source"`
    SubSource,
    /// `"sub filter"` -> `"sub-filter"`
    SubFilter,
}

impl VideoFilterType {
    /// All supported filter categories in upstream lookup priority order.
    pub const ALL: [Self; 4] = [
        Self::VideoSplitter,
        Self::VideoFilter,
        Self::SubSource,
        Self::SubFilter,
    ];

    /// Returns the VLC module capability string checked via `module_provides`.
    pub const fn capability_name(self) -> &'static str {
        match self {
            Self::VideoSplitter => CAPABILITY_VIDEO_SPLITTER,
            Self::VideoFilter => CAPABILITY_VIDEO_FILTER,
            Self::SubSource => CAPABILITY_SUB_SOURCE,
            Self::SubFilter => CAPABILITY_SUB_FILTER,
        }
    }

    /// Returns the corresponding VLC `vout_thread_t` variable name.
    pub const fn var_name(self) -> &'static str {
        match self {
            Self::VideoSplitter => VAR_VIDEO_SPLITTER,
            Self::VideoFilter => VAR_VIDEO_FILTER,
            Self::SubSource => VAR_SUB_SOURCE,
            Self::SubFilter => VAR_SUB_FILTER,
        }
    }

    /// Maps a VLC module capability string to a `VideoFilterType`.
    pub fn from_capability(capability: &str) -> Option<Self> {
        match capability {
            CAPABILITY_VIDEO_SPLITTER => Some(Self::VideoSplitter),
            CAPABILITY_VIDEO_FILTER => Some(Self::VideoFilter),
            CAPABILITY_SUB_SOURCE => Some(Self::SubSource),
            CAPABILITY_SUB_FILTER => Some(Self::SubFilter),
            _ => None,
        }
    }

    /// Maps a VLC vout variable name (`"video-filter"`, etc.) to a `VideoFilterType`.
    pub fn from_var_name(var_name: &str) -> Option<Self> {
        match var_name {
            VAR_VIDEO_SPLITTER => Some(Self::VideoSplitter),
            VAR_VIDEO_FILTER => Some(Self::VideoFilter),
            VAR_SUB_SOURCE => Some(Self::SubSource),
            VAR_SUB_FILTER => Some(Self::SubFilter),
            _ => None,
        }
    }
}

impl fmt::Display for VideoFilterType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.var_name())
    }
}

/// Typed representation of the masked `VLC_VAR_CLASS` value.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarClass {
    Void,
    Bool,
    Integer,
    String,
    Float,
    Address,
    Coords,
    Unknown(u32),
}

impl VlcVarClass {
    /// Extracts the class bits (`raw_type & VLC_VAR_CLASS`).
    pub const fn from_raw(raw_type: u32) -> Self {
        match raw_type & VLC_VAR_CLASS {
            VLC_VAR_VOID => Self::Void,
            VLC_VAR_BOOL => Self::Bool,
            VLC_VAR_INTEGER => Self::Integer,
            VLC_VAR_STRING => Self::String,
            VLC_VAR_FLOAT => Self::Float,
            VLC_VAR_ADDRESS => Self::Address,
            VLC_VAR_COORDS => Self::Coords,
            other => Self::Unknown(other),
        }
    }

    /// Returns the raw `VLC_VAR_*` class bits.
    pub const fn to_raw(self) -> u32 {
        match self {
            Self::Void => VLC_VAR_VOID,
            Self::Bool => VLC_VAR_BOOL,
            Self::Integer => VLC_VAR_INTEGER,
            Self::String => VLC_VAR_STRING,
            Self::Float => VLC_VAR_FLOAT,
            Self::Address => VLC_VAR_ADDRESS,
            Self::Coords => VLC_VAR_COORDS,
            Self::Unknown(raw) => raw & VLC_VAR_CLASS,
        }
    }

    /// Infers the VLC variable class corresponding to a `VlcValue`.
    pub const fn from_value(value: &VlcValue) -> Self {
        match value {
            VlcValue::Void => Self::Void,
            VlcValue::Bool(_) => Self::Bool,
            VlcValue::Int(_) => Self::Integer,
            VlcValue::String(_) => Self::String,
            VlcValue::Float(_) => Self::Float,
            VlcValue::Coords { .. } => Self::Coords,
        }
    }

    /// Returns `true` if `value` is compatible with this variable class.
    pub const fn matches_value(self, value: &VlcValue) -> bool {
        matches!(
            (self, value),
            (Self::Void, VlcValue::Void)
                | (Self::Bool, VlcValue::Bool(_))
                | (Self::Integer, VlcValue::Int(_))
                | (Self::String, VlcValue::String(_))
                | (Self::Float, VlcValue::Float(_))
                | (Self::Coords, VlcValue::Coords { .. })
        )
    }
}

/// Severity level for messages emitted by `VLCVideoFilterHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterLogLevel {
    Debug,
    Error,
}

/// Recorded log message corresponding to `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterLogEntry {
    pub level: FilterLogLevel,
    pub message: String,
}

/// Host abstraction providing VLC interface state, module discovery,
/// configuration type lookup, vout variable access, and logging.
pub trait VideoFilterHost {
    /// Returns `true` if an active interface thread (`getIntf()`) is available.
    fn has_intf(&self) -> bool;

    /// Returns `true` if a main `vout_thread_t` is currently available.
    fn has_main_vout(&self) -> bool;

    /// Finds a module by name (`module_find`).
    fn module_exists(&self, name: &str) -> bool;

    /// Checks whether module `name` provides `capability` (`module_provides`).
    fn module_provides(&self, name: &str, capability: &str) -> bool;

    /// Looks up a configuration item type (`config_GetType`).
    fn config_get_type(&self, property: &str) -> u32;

    /// Reads an inherited string variable from the main vout (`var_InheritString`).
    fn vout_var_inherit_string(&self, name: &str) -> Option<String>;

    /// Writes a string variable on the main vout (`var_SetString`).
    fn vout_var_set_string(&mut self, name: &str, value: &str) -> VlcResult<()>;

    /// Queries the type flags of a variable on the main vout (`var_Type`).
    fn vout_var_type(&self, name: &str) -> u32;

    /// Sets a typed variable on the main vout (`var_SetChecked`).
    fn vout_var_set_checked(
        &mut self,
        name: &str,
        var_class: u32,
        value: VlcValue,
    ) -> VlcResult<()>;

    /// Emits a `msg_Dbg` or `msg_Err` log message.
    fn log(&mut self, level: FilterLogLevel, message: String);
}

/// Pure-Rust equivalent of the Objective-C `VLCVideoFilterHelper` class.
pub struct VlcVideoFilterHelper;

impl VlcVideoFilterHelper {
    /// Resolves the vout filter category for module `name`, mirroring
    /// `+ [VLCVideoFilterHelper getFilterType:]`.
    pub fn get_filter_type<H: VideoFilterHost>(
        host: &mut H,
        name: &str,
    ) -> Option<VideoFilterType> {
        if name.is_empty() || !host.module_exists(name) {
            return None;
        }

        for filter_type in VideoFilterType::ALL {
            if host.module_provides(name, filter_type.capability_name()) {
                return Some(filter_type);
            }
        }

        host.log(
            FilterLogLevel::Error,
            "Unknown video filter type.".to_owned(),
        );
        None
    }

    /// Resolves the upstream VLC vout variable name (`"video-splitter"`,
    /// `"video-filter"`, `"sub-source"`, or `"sub-filter"`) for `name`.
    pub fn get_filter_type_name<H: VideoFilterHost>(
        host: &mut H,
        name: &str,
    ) -> Option<&'static str> {
        Self::get_filter_type(host, name).map(VideoFilterType::var_name)
    }

    /// Enables or disables a video/subpicture filter on the main video output,
    /// mirroring `+ [VLCVideoFilterHelper setVideoFilter:on:]`.
    pub fn set_video_filter<H: VideoFilterHost>(
        host: &mut H,
        name: &str,
        on: bool,
    ) -> VlcResult<()> {
        if !host.has_intf() {
            return Err(VlcError::NoObj);
        }
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "filter name must not be empty".to_owned(),
            ));
        }

        let Some(filter_type) = Self::get_filter_type(host, name) else {
            host.log(
                FilterLogLevel::Error,
                format!("Unable to find filter module \"{name}\"."),
            );
            return Err(VlcError::NotFound(name.to_owned()));
        };

        if !host.has_main_vout() {
            return Err(VlcError::NoObj);
        }

        host.log(
            FilterLogLevel::Debug,
            format!(
                "will turn filter '{name}' {}",
                if on { "on" } else { "off" }
            ),
        );

        let var_name = filter_type.var_name();
        let current = host.vout_var_inherit_string(var_name);

        let Some(updated) = toggle_filter_in_chain(current.as_deref(), name, on) else {
            return Ok(());
        };

        host.vout_var_set_string(var_name, &updated)
    }

    /// Sets a typed property variable on the main video output for a filter,
    /// mirroring `+ [VLCVideoFilterHelper setVideoFilterProperty:forFilter:withValue:]`.
    pub fn set_video_filter_property<H: VideoFilterHost>(
        host: &mut H,
        property: &str,
        filter: &str,
        value: VlcValue,
    ) -> VlcResult<()> {
        if !host.has_intf() {
            return Err(VlcError::NoObj);
        }
        if property.is_empty() {
            return Err(VlcError::InvalidArg(
                "property name must not be empty".to_owned(),
            ));
        }

        if Self::get_filter_type(host, filter).is_none() {
            host.log(
                FilterLogLevel::Error,
                format!("Unable to find filter module \"{filter}\"."),
            );
            return Err(VlcError::NotFound(filter.to_owned()));
        }

        if !host.has_main_vout() {
            return Err(VlcError::NoObj);
        }

        let mut var_type = host.vout_var_type(property);
        if var_type == 0 {
            var_type = host.config_get_type(property);
        }

        let var_class = var_type & VLC_VAR_CLASS;
        host.vout_var_set_checked(property, var_class, value)
    }
}

/// Applies the upstream `VLCVideoFilterHelper.m` filter-chain update logic.
///
/// Returns `Some(new_chain)` when the chain string should be written back via
/// `var_SetString`, or `None` when disabling a filter that is not present (or
/// when no prior chain existed), matching the early-return path in upstream C.
pub fn toggle_filter_in_chain(current: Option<&str>, name: &str, on: bool) -> Option<String> {
    if name.is_empty() {
        return None;
    }

    if on {
        match current {
            None | Some("") => Some(name.to_owned()),
            Some(existing) => {
                if chain_contains_filter(existing, name) {
                    Some(existing.to_owned())
                } else {
                    Some(format!("{existing}{FILTER_CHAIN_SEPARATOR}{name}"))
                }
            }
        }
    } else {
        let existing = current?;
        let idx = find_filter_token(existing, name)?;
        let after = idx + name.len();
        let bytes = existing.as_bytes();

        let mut out = if after < bytes.len() && bytes[after] == FILTER_CHAIN_SEPARATOR as u8 {
            let mut s = String::with_capacity(existing.len().saturating_sub(name.len() + 1));
            s.push_str(&existing[..idx]);
            s.push_str(&existing[after + 1..]);
            s
        } else {
            existing[..idx].to_owned()
        };

        if out.ends_with(FILTER_CHAIN_SEPARATOR) {
            out.pop();
        }
        Some(out)
    }
}

/// Splits a colon-separated VLC filter chain into non-empty filter names.
pub fn parse_filter_chain(chain: &str) -> Vec<&str> {
    chain
        .split(FILTER_CHAIN_SEPARATOR)
        .filter(|part| !part.is_empty())
        .collect()
}

/// Formats filter names into a colon-separated VLC filter chain string.
pub fn format_filter_chain(filters: &[&str]) -> String {
    let mut out = String::new();
    for filter in filters.iter().copied().filter(|s| !s.is_empty()) {
        if !out.is_empty() {
            out.push(FILTER_CHAIN_SEPARATOR);
        }
        out.push_str(filter);
    }
    out
}

fn chain_contains_filter(chain: &str, name: &str) -> bool {
    find_filter_token(chain, name).is_some()
}

fn find_filter_token(chain: &str, name: &str) -> Option<usize> {
    let mut offset = 0usize;
    for part in chain.split(FILTER_CHAIN_SEPARATOR) {
        if part == name {
            return Some(offset);
        }
        offset += part.len() + 1;
    }
    None
}

/// Entry stored inside [`InMemoryVideoFilterHost`] for a vout variable.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutVarEntry {
    pub var_type: u32,
    pub value: VlcValue,
}

/// Self-contained in-memory [`VideoFilterHost`] implementation for pure-Rust
/// consumers and deterministic tests.
#[derive(Debug, Clone)]
pub struct InMemoryVideoFilterHost {
    pub intf_available: bool,
    pub main_vout_available: bool,
    modules: HashMap<String, HashSet<String>>,
    config_types: HashMap<String, u32>,
    vout_vars: HashMap<String, VoutVarEntry>,
    logs: Vec<FilterLogEntry>,
}

impl Default for InMemoryVideoFilterHost {
    fn default() -> Self {
        Self {
            intf_available: true,
            main_vout_available: true,
            modules: HashMap::new(),
            config_types: HashMap::new(),
            vout_vars: HashMap::new(),
            logs: Vec::new(),
        }
    }
}

impl InMemoryVideoFilterHost {
    /// Creates an initialized host with active interface and main vout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a VLC module with one or more capability strings.
    pub fn register_module<'a>(
        &mut self,
        name: impl Into<String>,
        capabilities: impl IntoIterator<Item = &'a str>,
    ) {
        let caps = capabilities.into_iter().map(str::to_owned).collect();
        self.modules.insert(name.into(), caps);
    }

    /// Registers a global configuration item type (`config_GetType`).
    pub fn register_config_type(&mut self, property: impl Into<String>, var_type: u32) {
        self.config_types.insert(property.into(), var_type);
    }

    /// Seeds or updates a vout variable directly.
    pub fn set_vout_var(&mut self, name: impl Into<String>, var_type: u32, value: VlcValue) {
        self.vout_vars
            .insert(name.into(), VoutVarEntry { var_type, value });
    }

    /// Reads the current value of a vout variable if present.
    pub fn get_vout_var(&self, name: &str) -> Option<&VoutVarEntry> {
        self.vout_vars.get(name)
    }

    /// Returns all captured log entries.
    pub fn logs(&self) -> &[FilterLogEntry] {
        &self.logs
    }
}

impl VideoFilterHost for InMemoryVideoFilterHost {
    fn has_intf(&self) -> bool {
        self.intf_available
    }

    fn has_main_vout(&self) -> bool {
        self.main_vout_available
    }

    fn module_exists(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }

    fn module_provides(&self, name: &str, capability: &str) -> bool {
        self.modules
            .get(name)
            .is_some_and(|caps| caps.contains(capability))
    }

    fn config_get_type(&self, property: &str) -> u32 {
        self.config_types.get(property).copied().unwrap_or(0)
    }

    fn vout_var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vout_vars.get(name).map(|entry| &entry.value) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn vout_var_set_string(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if !self.main_vout_available {
            return Err(VlcError::NoObj);
        }
        self.vout_vars.insert(
            name.to_owned(),
            VoutVarEntry {
                var_type: VLC_VAR_STRING,
                value: VlcValue::String(value.to_owned()),
            },
        );
        Ok(())
    }

    fn vout_var_type(&self, name: &str) -> u32 {
        self.vout_vars
            .get(name)
            .map(|entry| entry.var_type)
            .unwrap_or(0)
    }

    fn vout_var_set_checked(
        &mut self,
        name: &str,
        var_class: u32,
        value: VlcValue,
    ) -> VlcResult<()> {
        if !self.main_vout_available {
            return Err(VlcError::NoObj);
        }

        let class = VlcVarClass::from_raw(var_class);
        if matches!(class, VlcVarClass::Unknown(0)) {
            return Err(VlcError::NoVar);
        }
        if !class.matches_value(&value) {
            return Err(VlcError::BadVar);
        }

        self.vout_vars.insert(
            name.to_owned(),
            VoutVarEntry {
                var_type: class.to_raw(),
                value,
            },
        );
        Ok(())
    }

    fn log(&mut self, level: FilterLogLevel, message: String) {
        self.logs.push(FilterLogEntry { level, message });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_host() -> InMemoryVideoFilterHost {
        let mut host = InMemoryVideoFilterHost::new();
        host.register_module("wall", [CAPABILITY_VIDEO_SPLITTER]);
        host.register_module("adjust", [CAPABILITY_VIDEO_FILTER]);
        host.register_module("sharpen", [CAPABILITY_VIDEO_FILTER]);
        host.register_module("marq", [CAPABILITY_SUB_SOURCE]);
        host.register_module("subsdelay", [CAPABILITY_SUB_FILTER]);
        host.register_module("demux_only", ["demux"]);
        host
    }

    #[test]
    fn resolves_all_four_filter_categories_and_rejects_unknowns() {
        let mut host = sample_host();

        assert_eq!(
            VlcVideoFilterHelper::get_filter_type(&mut host, "wall"),
            Some(VideoFilterType::VideoSplitter)
        );
        assert_eq!(
            VlcVideoFilterHelper::get_filter_type_name(&mut host, "adjust"),
            Some("video-filter")
        );
        assert_eq!(
            VlcVideoFilterHelper::get_filter_type_name(&mut host, "marq"),
            Some("sub-source")
        );
        assert_eq!(
            VlcVideoFilterHelper::get_filter_type_name(&mut host, "subsdelay"),
            Some("sub-filter")
        );

        assert_eq!(VlcVideoFilterHelper::get_filter_type(&mut host, "missing"), None);
        assert_eq!(
            VlcVideoFilterHelper::get_filter_type(&mut host, "demux_only"),
            None
        );
        assert_eq!(
            host.logs().last(),
            Some(&FilterLogEntry {
                level: FilterLogLevel::Error,
                message: "Unknown video filter type.".to_owned(),
            })
        );
    }

    #[test]
    fn enables_and_disables_filters_in_chain_without_trailing_colons() {
        let mut host = sample_host();

        VlcVideoFilterHelper::set_video_filter(&mut host, "adjust", true).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust")
        );

        VlcVideoFilterHelper::set_video_filter(&mut host, "sharpen", true).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust:sharpen")
        );

        // Idempotent enable does not duplicate entries.
        VlcVideoFilterHelper::set_video_filter(&mut host, "adjust", true).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust:sharpen")
        );

        // Remove middle/trailing/leading elements cleanly.
        assert_eq!(
            toggle_filter_in_chain(Some("adjust:sharpen:invert"), "sharpen", false).as_deref(),
            Some("adjust:invert")
        );
        VlcVideoFilterHelper::set_video_filter(&mut host, "sharpen", false).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust")
        );

        VlcVideoFilterHelper::set_video_filter(&mut host, "adjust", false).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("")
        );

        // Re-enabling after clearing produces clean single entry.
        VlcVideoFilterHelper::set_video_filter(&mut host, "adjust", true).unwrap();
        assert_eq!(
            host.vout_var_inherit_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust")
        );
    }

    #[test]
    fn sets_filter_property_using_vout_type_or_config_fallback_with_class_mask() {
        let mut host = sample_host();
        // Present on vout with extra flags (VLC_VAR_DOINHERIT | VLC_VAR_HASCHOICE).
        host.set_vout_var("contrast", VLC_VAR_FLOAT | 0x8100, VlcValue::Float(1.0));
        // Absent on vout, falls back to config_GetType.
        host.register_config_type("gamma", VLC_VAR_FLOAT | 0x8000);

        VlcVideoFilterHelper::set_video_filter_property(
            &mut host,
            "contrast",
            "adjust",
            VlcValue::Float(1.45),
        )
        .unwrap();
        assert_eq!(
            host.get_vout_var("contrast").map(|e| &e.value),
            Some(&VlcValue::Float(1.45))
        );

        VlcVideoFilterHelper::set_video_filter_property(
            &mut host,
            "gamma",
            "adjust",
            VlcValue::Float(1.2),
        )
        .unwrap();
        assert_eq!(
            host.get_vout_var("gamma"),
            Some(&VoutVarEntry {
                var_type: VLC_VAR_FLOAT,
                value: VlcValue::Float(1.2),
            })
        );

        // Type mismatch fails cleanly with BadVar.
        let err = VlcVideoFilterHelper::set_video_filter_property(
            &mut host,
            "gamma",
            "adjust",
            VlcValue::Int(2),
        )
        .unwrap_err();
        assert_eq!(err, VlcError::BadVar);
    }

    #[test]
    fn chain_parsing_and_formatting_roundtrip_and_missing_intf_guard() {
        assert_eq!(
            parse_filter_chain("adjust::sharpen:"),
            vec!["adjust", "sharpen"]
        );
        assert_eq!(
            format_filter_chain(&["adjust", "", "sharpen"]),
            "adjust:sharpen"
        );

        let mut host = sample_host();
        host.intf_available = false;
        assert_eq!(
            VlcVideoFilterHelper::set_video_filter(&mut host, "adjust", true),
            Err(VlcError::NoObj)
        );
    }
}
