//! Pure-Rust port of `videolan/vlc` `src/input/var.c` (object variables for input thread).
//!
//! Upstream provenance:
//! - File: `src/input/var.c`
//! - Copyright (C) 2004-2007 VLC authors and VideoLAN (Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later compatible.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Variable type mask (`VLC_VAR_TYPE`).
pub const VLC_VAR_TYPE: u32 = 0x00ff;
/// Variable class mask (`VLC_VAR_CLASS`).
pub const VLC_VAR_CLASS: u32 = 0x00f0;
/// Variable flags mask (`VLC_VAR_FLAGS`).
pub const VLC_VAR_FLAGS: u32 = 0xff00;

/// Void variable type (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: u32 = 0x0010;
/// Boolean variable type (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: u32 = 0x0020;
/// Integer variable type (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: u32 = 0x0030;
/// String variable type (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: u32 = 0x0040;
/// Float variable type (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: u32 = 0x0050;
/// Coords variable type (`VLC_VAR_COORDS`).
pub const VLC_VAR_COORDS: u32 = 0x00A0;

/// Inherit initial value from parent objects or module config (`VLC_VAR_DOINHERIT`).
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// Typed representation of a VLC variable class.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputVarType {
    Void,
    Bool,
    Integer,
    String,
    Float,
    Coords,
}

impl InputVarType {
    /// Parses the base VLC variable type from raw `VLC_VAR_*` flags.
    pub fn from_flags(flags: u32) -> VlcResult<Self> {
        match flags & VLC_VAR_CLASS {
            VLC_VAR_VOID => Ok(Self::Void),
            VLC_VAR_BOOL => Ok(Self::Bool),
            VLC_VAR_INTEGER => Ok(Self::Integer),
            VLC_VAR_STRING => Ok(Self::String),
            VLC_VAR_FLOAT => Ok(Self::Float),
            VLC_VAR_COORDS => Ok(Self::Coords),
            _ => Err(VlcError::BadVar),
        }
    }

    /// Returns the raw `VLC_VAR_*` type constant.
    pub const fn to_flag(self) -> u32 {
        match self {
            Self::Void => VLC_VAR_VOID,
            Self::Bool => VLC_VAR_BOOL,
            Self::Integer => VLC_VAR_INTEGER,
            Self::String => VLC_VAR_STRING,
            Self::Float => VLC_VAR_FLOAT,
            Self::Coords => VLC_VAR_COORDS,
        }
    }

    /// Returns the zero-initialized default [`VlcValue`] for this variable type.
    pub fn default_value(self) -> VlcValue {
        match self {
            Self::Void => VlcValue::Void,
            Self::Bool => VlcValue::Bool(false),
            Self::Integer => VlcValue::Int(0),
            Self::String => VlcValue::String(String::new()),
            Self::Float => VlcValue::Float(0.0),
            Self::Coords => VlcValue::Coords { x: 0, y: 0 },
        }
    }

    /// Returns whether `value` matches this variable type.
    pub fn matches_value(self, value: &VlcValue) -> bool {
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

/// Static descriptor for an input object variable declared in `src/input/var.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputVarSpec {
    pub name: &'static str,
    pub var_type: u32,
    pub allow_inherit: bool,
}

/// Playback-only object variables created when `playback == true`.
pub const PLAYBACK_INPUT_VARS: &[InputVarSpec] = &[
    InputVarSpec { name: "video", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "audio", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "spu", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "video-track", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "audio-track", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "sub-track", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "audio-language", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sub-language", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "menu-language", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "video-track-id", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "audio-track-id", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sub-track-id", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sub-file", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sub-autodetect-file", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "sub-autodetect-path", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sub-autodetect-fuzzy", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "sout", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "sout-all", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "sout-audio", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "sout-video", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "sout-spu", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "sout-keep", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "start-time", var_type: VLC_VAR_FLOAT, allow_inherit: true },
    InputVarSpec { name: "stop-time", var_type: VLC_VAR_FLOAT, allow_inherit: true },
    InputVarSpec { name: "run-time", var_type: VLC_VAR_FLOAT, allow_inherit: true },
    InputVarSpec { name: "input-fast-seek", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "input-slave", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "audio-desync", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "cr-average", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "clock-synchro", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "bookmarks", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "programs", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "program", var_type: VLC_VAR_INTEGER, allow_inherit: true },
    InputVarSpec { name: "rate", var_type: VLC_VAR_FLOAT, allow_inherit: true },
];

/// Common object variables always created regardless of `playback`.
pub const COMMON_INPUT_VARS: &[InputVarSpec] = &[
    InputVarSpec { name: "input-record-native", var_type: VLC_VAR_BOOL, allow_inherit: true },
    InputVarSpec { name: "demux", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "demux-filter", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "stream-filter", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-title", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-author", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-artist", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-genre", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-copyright", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-description", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-date", var_type: VLC_VAR_STRING, allow_inherit: true },
    InputVarSpec { name: "meta-url", var_type: VLC_VAR_STRING, allow_inherit: true },
    // Inherited by demux/subtitle.c (upstream intentionally omits inherit_flag here).
    InputVarSpec { name: "sub-original-fps", var_type: VLC_VAR_FLOAT, allow_inherit: false },
    // Used by Medialibrary.
    InputVarSpec { name: "save-recentplay", var_type: VLC_VAR_BOOL, allow_inherit: true },
];

/// Stored entry for a VLC object variable.
#[derive(Debug, Clone, PartialEq)]
pub struct InputVarEntry {
    pub name: String,
    pub flags: u32,
    pub var_type: InputVarType,
    pub value: VlcValue,
    pub ref_count: usize,
}

/// Safe pure-Rust container modeling VLC object variables (`vlc_object_t` variable dictionary).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputVarStore {
    vars: BTreeMap<String, InputVarEntry>,
    inherited_defaults: BTreeMap<String, VlcValue>,
}

impl InputVarStore {
    /// Creates an empty object variable store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a store pre-seeded with parent/config defaults used when `VLC_VAR_DOINHERIT` is set.
    pub fn with_inherited_defaults(inherited_defaults: BTreeMap<String, VlcValue>) -> Self {
        Self {
            vars: BTreeMap::new(),
            inherited_defaults,
        }
    }

    /// Registers a parent/config default value for inheritance resolution.
    pub fn set_inherited_default(&mut self, name: impl Into<String>, value: VlcValue) {
        self.inherited_defaults.insert(name.into(), value);
    }

    /// Mirrors `var_Create(obj, name, flags)`: creates a variable or increments its refcount.
    pub fn var_create(&mut self, name: &str, flags: u32) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("variable name must not be empty".to_owned()));
        }

        let var_type = InputVarType::from_flags(flags)?;
        if let Some(existing) = self.vars.get_mut(name) {
            if existing.var_type != var_type {
                return Err(VlcError::BadVar);
            }
            existing.flags |= flags & VLC_VAR_FLAGS;
            existing.ref_count = existing.ref_count.saturating_add(1);
            return Ok(());
        }

        let mut value = var_type.default_value();
        if (flags & VLC_VAR_DOINHERIT) != 0 {
            if let Some(inherited) = self.inherited_defaults.get(name) {
                if var_type.matches_value(inherited) {
                    value = inherited.clone();
                }
            }
        }

        self.vars.insert(
            name.to_owned(),
            InputVarEntry {
                name: name.to_owned(),
                flags,
                var_type,
                value,
                ref_count: 1,
            },
        );
        Ok(())
    }

    /// Returns an immutable reference to a variable entry if present.
    pub fn get_entry(&self, name: &str) -> Option<&InputVarEntry> {
        self.vars.get(name)
    }

    /// Mirrors `var_Get`: returns the current value of `name`.
    pub fn var_get(&self, name: &str) -> VlcResult<&VlcValue> {
        self.vars.get(name).map(|e| &e.value).ok_or(VlcError::NoVar)
    }

    /// Mirrors `var_Set`: updates `name` if it exists and `value` matches its type.
    pub fn var_set(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        let entry = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        if !entry.var_type.matches_value(&value) {
            return Err(VlcError::BadVar);
        }
        entry.value = value;
        Ok(())
    }

    /// Returns the number of registered variables.
    pub fn len(&self) -> usize {
        self.vars.len()
    }

    /// Returns `true` if no variables are registered.
    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }

    /// Returns `true` if `name` has been created in this store.
    pub fn contains(&self, name: &str) -> bool {
        self.vars.contains_key(name)
    }

    /// Returns `true` if `name` was created with `VLC_VAR_DOINHERIT`.
    pub fn is_inherited(&self, name: &str) -> bool {
        self.vars
            .get(name)
            .is_some_and(|e| (e.flags & VLC_VAR_DOINHERIT) != 0)
    }

    /// Iterates over all variable entries in sorted name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &InputVarEntry)> {
        self.vars.iter().map(|(k, v)| (k.as_str(), v))
    }
}

/// Applies a slice of [`InputVarSpec`] entries to `store` with the given `inherit_flag`.
fn create_var_specs(
    store: &mut InputVarStore,
    specs: &[InputVarSpec],
    inherit_flag: u32,
) -> VlcResult<()> {
    for spec in specs {
        let flags = if spec.allow_inherit {
            spec.var_type | inherit_flag
        } else {
            spec.var_type
        };
        store.var_create(spec.name, flags)?;
    }
    Ok(())
}

/// Creates all input configuration object variables on `obj`.
///
/// Exact pure-Rust port of `vlc_object_InitInputConfig(vlc_object_t *obj, bool playback, bool do_inherit)`.
pub fn vlc_object_init_input_config(
    obj: &mut InputVarStore,
    playback: bool,
    do_inherit: bool,
) -> VlcResult<()> {
    let inherit_flag = if do_inherit { VLC_VAR_DOINHERIT } else { 0 };

    if playback {
        create_var_specs(obj, PLAYBACK_INPUT_VARS, inherit_flag)?;
    }

    create_var_specs(obj, COMMON_INPUT_VARS, inherit_flag)
}

/// C-named alias for [`vlc_object_init_input_config`].
pub fn vlc_object_InitInputConfig(
    obj: &mut InputVarStore,
    playback: bool,
    do_inherit: bool,
) -> VlcResult<()> {
    vlc_object_init_input_config(obj, playback, do_inherit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_and_common_vars_created_with_inherit() {
        let mut store = InputVarStore::new();
        vlc_object_InitInputConfig(&mut store, true, true).unwrap();

        assert_eq!(
            store.len(),
            PLAYBACK_INPUT_VARS.len() + COMMON_INPUT_VARS.len()
        );
        assert_eq!(store.len(), 48);

        assert_eq!(
            store.get_entry("video").unwrap().var_type,
            InputVarType::Bool
        );
        assert!(store.is_inherited("video"));
        assert!(store.is_inherited("rate"));
        assert!(store.is_inherited("save-recentplay"));

        // Upstream explicitly creates "sub-original-fps" without inherit_flag.
        let sub_fps = store.get_entry("sub-original-fps").unwrap();
        assert_eq!(sub_fps.var_type, InputVarType::Float);
        assert!(!store.is_inherited("sub-original-fps"));
    }

    #[test]
    fn non_playback_mode_skips_playback_vars() {
        let mut store = InputVarStore::new();
        vlc_object_init_input_config(&mut store, false, false).unwrap();

        assert_eq!(store.len(), COMMON_INPUT_VARS.len());
        assert_eq!(store.len(), 14);
        assert!(!store.contains("video"));
        assert!(!store.contains("rate"));
        assert!(store.contains("input-record-native"));
        assert!(store.contains("demux"));
        assert!(store.contains("meta-title"));
        assert!(store.contains("sub-original-fps"));
        assert!(store.contains("save-recentplay"));
        assert!(!store.is_inherited("demux"));
    }

    #[test]
    fn inherit_defaults_apply_only_when_allowed_and_type_matches() {
        let mut defaults = BTreeMap::new();
        defaults.insert("rate".to_owned(), VlcValue::Float(1.5));
        defaults.insert("audio-desync".to_owned(), VlcValue::Int(-120));
        defaults.insert("sub-original-fps".to_owned(), VlcValue::Float(23.976));
        defaults.insert("demux".to_owned(), VlcValue::String("mkv".to_owned()));

        let mut store = InputVarStore::with_inherited_defaults(defaults);
        vlc_object_init_input_config(&mut store, true, true).unwrap();

        assert_eq!(store.var_get("rate").unwrap(), &VlcValue::Float(1.5));
        assert_eq!(store.var_get("audio-desync").unwrap(), &VlcValue::Int(-120));
        assert_eq!(
            store.var_get("demux").unwrap(),
            &VlcValue::String("mkv".to_owned())
        );
        // "sub-original-fps" never sets VLC_VAR_DOINHERIT so default stays 0.0.
        assert_eq!(
            store.var_get("sub-original-fps").unwrap(),
            &VlcValue::Float(0.0)
        );
    }

    #[test]
    fn var_set_and_type_validation() {
        let mut store = InputVarStore::new();
        vlc_object_init_input_config(&mut store, true, false).unwrap();

        store.var_set("video", VlcValue::Bool(true)).unwrap();
        assert_eq!(store.var_get("video").unwrap(), &VlcValue::Bool(true));

        assert_eq!(
            store.var_set("video", VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert_eq!(store.var_get("missing"), Err(VlcError::NoVar));
        assert_eq!(
            store.var_create("bad-type", 0x00f0),
            Err(VlcError::BadVar)
        );
    }
}
