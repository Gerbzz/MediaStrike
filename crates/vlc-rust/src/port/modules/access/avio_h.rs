//! Pure-Rust port of `videolan/vlc` `modules/access/avio.h`.
//!
//! Upstream provenance:
//! - File: `modules/access/avio.h`
//! - Copyright (C) 2009 Laurent Aimar
//! - Author: Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the VLC module descriptor constants, configuration option keys,
//! shortcut schemes, object state, and lifecycle callback interfaces (`OpenAvio`,
//! `CloseAvio`, `OutOpenAvio`, `OutCloseAvio`) corresponding to `AVIO_MODULE`.

use std::fmt;

use crate::prelude::*;

/// Module short name used by both the input access and stream-output access descriptors.
pub const AVIO_SHORTNAME: &str = "AVIO";

/// Human-readable description of the primary `access` module.
pub const AVIO_INPUT_DESCRIPTION: &str = "libavformat AVIO access";

/// Human-readable description of the `sout access` submodule.
pub const AVIO_OUTPUT_DESCRIPTION: &str = "libavformat AVIO access output";

/// VLC module capability string for the input access module.
pub const AVIO_INPUT_CAPABILITY: &str = "access";

/// VLC module capability string for the stream-output access submodule.
pub const AVIO_OUTPUT_CAPABILITY: &str = "sout access";

/// Capability priority score (`-1` disables automatic probing unless explicitly requested).
pub const AVIO_CAPABILITY_SCORE: i32 = -1;

/// Configuration section name for the input access module.
pub const AVIO_INPUT_SECTION: &str = "Input";

/// Configuration section name for the stream-output access submodule.
pub const AVIO_OUTPUT_SECTION: &str = "Stream output";

/// Configuration option name for input AVIO options (`add_string("avio-options", NULL, ...)`).
pub const AVIO_OPTIONS_VAR: &str = "avio-options";

/// Configuration option name for output AVIO options (`add_string("sout-avio-options", NULL, ...)`).
pub const SOUT_AVIO_OPTIONS_VAR: &str = "sout-avio-options";

/// Translation key / identifier for the option short help text (`AV_OPTIONS_TEXT`).
pub const AV_OPTIONS_TEXT_KEY: &str = "AV_OPTIONS_TEXT";

/// Translation key / identifier for the option long help text (`AV_OPTIONS_LONGTEXT`).
pub const AV_OPTIONS_LONGTEXT_KEY: &str = "AV_OPTIONS_LONGTEXT";

/// URI/module shortcuts registered on the input `access` module.
pub const AVIO_INPUT_SHORTCUTS: &[&str] = &[
    "avio",
    "rtmp",
    "rtmpe",
    "rtmps",
    "rtmpt",
    "rtmpte",
    "rtmpts",
];

/// URI/module shortcuts registered on the `sout access` submodule.
pub const AVIO_OUTPUT_SHORTCUTS: &[&str] = &["avio", "rtmp"];

/// VLC module subcategory identifiers referenced by `AVIO_MODULE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvioSubcategory {
    /// Mirrors `SUBCAT_INPUT_ACCESS`.
    InputAccess,
    /// Mirrors `SUBCAT_SOUT_ACO`.
    SoutAco,
}

impl AvioSubcategory {
    /// Returns the upstream C macro identifier for this subcategory.
    pub const fn as_c_macro(self) -> &'static str {
        match self {
            Self::InputAccess => "SUBCAT_INPUT_ACCESS",
            Self::SoutAco => "SUBCAT_SOUT_ACO",
        }
    }
}

impl fmt::Display for AvioSubcategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_c_macro())
    }
}

/// Direction / role of an AVIO module entry within `AVIO_MODULE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvioDirection {
    /// Primary input access module (`OpenAvio` / `CloseAvio`).
    Input,
    /// Stream-output submodule (`OutOpenAvio` / `OutCloseAvio`).
    Output,
}

/// String option declaration mirrored from `add_string(...)` in `AVIO_MODULE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvioStringOption {
    pub name: &'static str,
    pub default_value: Option<&'static str>,
    pub text_key: &'static str,
    pub longtext_key: &'static str,
}

/// Static descriptor of an AVIO module or submodule defined by `AVIO_MODULE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvioModuleDescriptor {
    pub direction: AvioDirection,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: AvioSubcategory,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
    pub section: &'static str,
    pub option: AvioStringOption,
    pub open_symbol: &'static str,
    pub close_symbol: &'static str,
}

impl AvioModuleDescriptor {
    /// Checks whether `shortcut` matches one of this descriptor's registered shortcuts
    /// (ASCII case-insensitive, matching VLC module shortcut lookup).
    pub fn matches_shortcut(&self, shortcut: &str) -> bool {
        self.shortcuts
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(shortcut))
    }

    /// Extracts the scheme (if present before `"://"`) or treats `input` as a bare
    /// shortcut name and checks whether this descriptor handles it.
    pub fn matches_scheme_or_url(&self, input: &str) -> bool {
        let trimmed = input.trim();
        let scheme = match trimmed.split_once("://") {
            Some((prefix, _)) => prefix,
            None => trimmed,
        };
        !scheme.is_empty() && self.matches_shortcut(scheme)
    }

    /// Returns the VLC configuration variable name associated with this descriptor.
    pub const fn option_var_name(&self) -> &'static str {
        self.option.name
    }
}

/// Primary input access descriptor from `AVIO_MODULE`.
pub const AVIO_INPUT_DESCRIPTOR: AvioModuleDescriptor = AvioModuleDescriptor {
    direction: AvioDirection::Input,
    shortname: AVIO_SHORTNAME,
    description: AVIO_INPUT_DESCRIPTION,
    subcategory: AvioSubcategory::InputAccess,
    capability: AVIO_INPUT_CAPABILITY,
    score: AVIO_CAPABILITY_SCORE,
    shortcuts: AVIO_INPUT_SHORTCUTS,
    section: AVIO_INPUT_SECTION,
    option: AvioStringOption {
        name: AVIO_OPTIONS_VAR,
        default_value: None,
        text_key: AV_OPTIONS_TEXT_KEY,
        longtext_key: AV_OPTIONS_LONGTEXT_KEY,
    },
    open_symbol: "OpenAvio",
    close_symbol: "CloseAvio",
};

/// Stream-output submodule descriptor (`add_submodule()`) from `AVIO_MODULE`.
pub const AVIO_OUTPUT_DESCRIPTOR: AvioModuleDescriptor = AvioModuleDescriptor {
    direction: AvioDirection::Output,
    shortname: AVIO_SHORTNAME,
    description: AVIO_OUTPUT_DESCRIPTION,
    subcategory: AvioSubcategory::SoutAco,
    capability: AVIO_OUTPUT_CAPABILITY,
    score: AVIO_CAPABILITY_SCORE,
    shortcuts: AVIO_OUTPUT_SHORTCUTS,
    section: AVIO_OUTPUT_SECTION,
    option: AvioStringOption {
        name: SOUT_AVIO_OPTIONS_VAR,
        default_value: None,
        text_key: AV_OPTIONS_TEXT_KEY,
        longtext_key: AV_OPTIONS_LONGTEXT_KEY,
    },
    open_symbol: "OutOpenAvio",
    close_symbol: "OutCloseAvio",
};

/// Complete module table expanded from the upstream `AVIO_MODULE` macro.
pub const AVIO_MODULE: [AvioModuleDescriptor; 2] =
    [AVIO_INPUT_DESCRIPTOR, AVIO_OUTPUT_DESCRIPTOR];

/// Looks up the matching AVIO module descriptor for a scheme/URL and direction.
pub fn select_avio_descriptor(
    scheme_or_url: &str,
    direction: AvioDirection,
) -> Option<&'static AvioModuleDescriptor> {
    AVIO_MODULE
        .iter()
        .find(|desc| desc.direction == direction && desc.matches_scheme_or_url(scheme_or_url))
}

/// Pure-Rust stand-in for the `vlc_object_t *` state passed to `OpenAvio`, `CloseAvio`,
/// `OutOpenAvio`, and `OutCloseAvio`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvioObject {
    pub url: String,
    pub direction: AvioDirection,
    pub raw_options: Option<String>,
    pub meta: VlcMeta,
    pub is_open: bool,
    pub opened_tick: VlcTick,
    pub closed_tick: VlcTick,
}

impl AvioObject {
    /// Creates an unopened input access object (`vlc_object_t *` for `OpenAvio`).
    pub fn new_input(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            direction: AvioDirection::Input,
            raw_options: None,
            meta: VlcMeta::new(),
            is_open: false,
            opened_tick: VLC_TICK_INVALID,
            closed_tick: VLC_TICK_INVALID,
        }
    }

    /// Creates an unopened stream-output access object (`vlc_object_t *` for `OutOpenAvio`).
    pub fn new_output(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            direction: AvioDirection::Output,
            raw_options: None,
            meta: VlcMeta::new(),
            is_open: false,
            opened_tick: VLC_TICK_INVALID,
            closed_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns the option variable name (`"avio-options"` or `"sout-avio-options"`)
    /// matching this object's direction.
    pub const fn option_var_name(&self) -> &'static str {
        match self.direction {
            AvioDirection::Input => AVIO_OPTIONS_VAR,
            AvioDirection::Output => SOUT_AVIO_OPTIONS_VAR,
        }
    }

    /// Sets the raw AVIO option string from a `VlcValue` (`String` or `Void` to clear).
    pub fn set_options_value(&mut self, value: VlcValue) -> VlcResult<()> {
        let var_name = self.option_var_name();
        match value {
            VlcValue::String(s) => {
                if s.is_empty() {
                    self.raw_options = None;
                    self.meta.fields.remove(var_name);
                } else {
                    self.meta.set(var_name, s.clone());
                    self.raw_options = Some(s);
                }
                Ok(())
            }
            VlcValue::Void => {
                self.raw_options = None;
                self.meta.fields.remove(var_name);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Reads the raw AVIO option string as a `VlcValue` (`String` or `Void` when unset).
    pub fn options_value(&self) -> VlcValue {
        match &self.raw_options {
            Some(s) => VlcValue::String(s.clone()),
            None => VlcValue::Void,
        }
    }
}

/// Callback contract corresponding to the four C prototypes declared in `modules/access/avio.h`:
/// `OpenAvio`, `CloseAvio`, `OutOpenAvio`, and `OutCloseAvio`.
pub trait AvioModuleCallbacks {
    /// Opens an input AVIO stream (`int OpenAvio(vlc_object_t *)`).
    fn open_avio(&mut self, obj: &mut AvioObject) -> VlcResult<()>;

    /// Closes an input AVIO stream (`void CloseAvio(vlc_object_t *)`).
    fn close_avio(&mut self, obj: &mut AvioObject);

    /// Opens an output AVIO stream (`int OutOpenAvio(vlc_object_t *)`).
    fn out_open_avio(&mut self, obj: &mut AvioObject) -> VlcResult<()>;

    /// Closes an output AVIO stream (`void OutCloseAvio(vlc_object_t *)`).
    fn out_close_avio(&mut self, obj: &mut AvioObject);
}

/// Stateful pure-Rust lifecycle tracker implementing `AvioModuleCallbacks` for
/// validating and managing AVIO input and output open/close transitions.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AvioLifecycleState {
    pub active_input_opens: usize,
    pub active_output_opens: usize,
}

impl AvioLifecycleState {
    /// Creates a new idle lifecycle tracker with zero active streams.
    pub const fn new() -> Self {
        Self {
            active_input_opens: 0,
            active_output_opens: 0,
        }
    }

    fn validate_open(obj: &AvioObject, expected: AvioDirection) -> VlcResult<()> {
        if obj.direction != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {:?} AVIO object, got {:?}",
                expected, obj.direction
            )));
        }
        if obj.url.trim().is_empty() {
            return Err(VlcError::InvalidArg("AVIO URL must not be empty".into()));
        }
        if obj.is_open {
            return Err(VlcError::Generic("AVIO object is already open".into()));
        }
        Ok(())
    }
}

impl AvioModuleCallbacks for AvioLifecycleState {
    fn open_avio(&mut self, obj: &mut AvioObject) -> VlcResult<()> {
        Self::validate_open(obj, AvioDirection::Input)?;
        obj.is_open = true;
        obj.opened_tick = VLC_TICK_0;
        obj.closed_tick = VLC_TICK_INVALID;
        self.active_input_opens += 1;
        Ok(())
    }

    fn close_avio(&mut self, obj: &mut AvioObject) {
        if obj.direction == AvioDirection::Input && obj.is_open {
            obj.is_open = false;
            obj.closed_tick = VLC_TICK_0;
            self.active_input_opens = self.active_input_opens.saturating_sub(1);
        }
    }

    fn out_open_avio(&mut self, obj: &mut AvioObject) -> VlcResult<()> {
        Self::validate_open(obj, AvioDirection::Output)?;
        obj.is_open = true;
        obj.opened_tick = VLC_TICK_0;
        obj.closed_tick = VLC_TICK_INVALID;
        self.active_output_opens += 1;
        Ok(())
    }

    fn out_close_avio(&mut self, obj: &mut AvioObject) {
        if obj.direction == AvioDirection::Output && obj.is_open {
            obj.is_open = false;
            obj.closed_tick = VLC_TICK_0;
            self.active_output_opens = self.active_output_opens.saturating_sub(1);
        }
    }
}

/// Rust entrypoint mirroring `int OpenAvio(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn OpenAvio(callbacks: &mut impl AvioModuleCallbacks, obj: &mut AvioObject) -> VlcResult<()> {
    callbacks.open_avio(obj)
}

/// Rust entrypoint mirroring `void CloseAvio(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn CloseAvio(callbacks: &mut impl AvioModuleCallbacks, obj: &mut AvioObject) {
    callbacks.close_avio(obj);
}

/// Rust entrypoint mirroring `int OutOpenAvio(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn OutOpenAvio(callbacks: &mut impl AvioModuleCallbacks, obj: &mut AvioObject) -> VlcResult<()> {
    callbacks.out_open_avio(obj)
}

/// Rust entrypoint mirroring `void OutCloseAvio(vlc_object_t *)`.
#[allow(non_snake_case)]
pub fn OutCloseAvio(callbacks: &mut impl AvioModuleCallbacks, obj: &mut AvioObject) {
    callbacks.out_close_avio(obj);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_match_upstream_avio_module_macro() {
        assert_eq!(AVIO_MODULE.len(), 2);

        assert_eq!(AVIO_INPUT_DESCRIPTOR.shortname, "AVIO");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.description, "libavformat AVIO access");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.subcategory, AvioSubcategory::InputAccess);
        assert_eq!(AVIO_INPUT_DESCRIPTOR.capability, "access");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.score, -1);
        assert_eq!(
            AVIO_INPUT_DESCRIPTOR.shortcuts,
            &["avio", "rtmp", "rtmpe", "rtmps", "rtmpt", "rtmpte", "rtmpts"]
        );
        assert_eq!(AVIO_INPUT_DESCRIPTOR.section, "Input");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.option_var_name(), "avio-options");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.option.default_value, None);
        assert_eq!(AVIO_INPUT_DESCRIPTOR.open_symbol, "OpenAvio");
        assert_eq!(AVIO_INPUT_DESCRIPTOR.close_symbol, "CloseAvio");

        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.shortname, "AVIO");
        assert_eq!(
            AVIO_OUTPUT_DESCRIPTOR.description,
            "libavformat AVIO access output"
        );
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.subcategory, AvioSubcategory::SoutAco);
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.capability, "sout access");
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.score, -1);
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.shortcuts, &["avio", "rtmp"]);
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.section, "Stream output");
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.option_var_name(), "sout-avio-options");
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.option.default_value, None);
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.open_symbol, "OutOpenAvio");
        assert_eq!(AVIO_OUTPUT_DESCRIPTOR.close_symbol, "OutCloseAvio");
    }

    #[test]
    fn scheme_and_shortcut_selection_respects_direction() {
        assert_eq!(
            select_avio_descriptor("rtmps://stream.example.com/live", AvioDirection::Input),
            Some(&AVIO_INPUT_DESCRIPTOR)
        );
        assert_eq!(
            select_avio_descriptor("rtmps://stream.example.com/live", AvioDirection::Output),
            None
        );
        assert_eq!(
            select_avio_descriptor("RTMP://localhost/app", AvioDirection::Output),
            Some(&AVIO_OUTPUT_DESCRIPTOR)
        );
        assert_eq!(
            select_avio_descriptor("avio", AvioDirection::Input),
            Some(&AVIO_INPUT_DESCRIPTOR)
        );
        assert_eq!(
            select_avio_descriptor("http://example.com", AvioDirection::Input),
            None
        );
    }

    #[test]
    fn options_value_validation_and_storage() {
        let mut obj = AvioObject::new_input("rtmp://example.com/live");
        assert_eq!(obj.options_value(), VlcValue::Void);

        obj.set_options_value(VlcValue::String("rtmp_live=live".to_string()))
            .expect("string option should succeed");
        assert_eq!(
            obj.options_value(),
            VlcValue::String("rtmp_live=live".to_string())
        );
        assert_eq!(obj.meta.get("avio-options"), Some("rtmp_live=live"));

        assert_eq!(obj.set_options_value(VlcValue::Int(42)), Err(VlcError::BadVar));

        obj.set_options_value(VlcValue::Void)
            .expect("void clears option");
        assert_eq!(obj.options_value(), VlcValue::Void);
        assert_eq!(obj.meta.get("avio-options"), None);
    }

    #[test]
    fn open_and_close_lifecycle_transitions() {
        let mut state = AvioLifecycleState::new();
        let mut input = AvioObject::new_input("rtmpe://example.com/stream");
        let mut output = AvioObject::new_output("rtmp://example.com/publish");

        OpenAvio(&mut state, &mut input).expect("input open should succeed");
        assert!(input.is_open);
        assert_eq!(state.active_input_opens, 1);

        // Direction mismatch and duplicate open must fail cleanly.
        assert!(OutOpenAvio(&mut state, &mut input).is_err());
        assert!(OpenAvio(&mut state, &mut input).is_err());

        OutOpenAvio(&mut state, &mut output).expect("output open should succeed");
        assert!(output.is_open);
        assert_eq!(state.active_output_opens, 1);

        CloseAvio(&mut state, &mut input);
        OutCloseAvio(&mut state, &mut output);
        assert!(!input.is_open);
        assert!(!output.is_open);
        assert_eq!(state.active_input_opens, 0);
        assert_eq!(state.active_output_opens, 0);
    }
}
