//! Pure-Rust port of `videolan/vlc` `modules/demux/avformat/avformat.c`.
//!
//! Upstream provenance:
//! - File: `modules/demux/avformat/avformat.c`
//! - Copyright (C) 1999-2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module defines the VLC plugin metadata, option declarations, capability
//! scores, shortcuts, file extensions, and demux/mux submodule descriptors for
//! the `avformat` (libavformat) demuxer and stream-output muxer.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;

/// Module shortcuts registered by both the demuxer and muxer (`add_shortcut`).
pub const MODULE_SHORTCUTS: &[&str] = &["ffmpeg", "avformat"];

/// File extensions advertised by the avformat demuxer (`add_file_extension`).
pub const DEMUX_FILE_EXTENSIONS: &[&str] = &["rm"];

/// Upstream subcategory identifier (`SUBCAT_INPUT_DEMUX`).
pub const SUBCAT_INPUT_DEMUX: &str = "input/demux";

/// Primary demuxer capability name and priority score (`set_capability("demux", 5)`).
pub const DEMUX_CAPABILITY: &str = "demux";
pub const DEMUX_CAPABILITY_SCORE: i32 = 5;

/// Primary demuxer human-readable metadata (`set_description`, `set_shortname`, `set_section`).
pub const DEMUX_DESCRIPTION: &str = "Avformat demuxer";
pub const DEMUX_SHORTNAME: &str = "Avformat";
pub const DEMUX_SECTION: &str = "Demuxer";

/// Stream-output muxer capability name and priority score (`set_capability("sout mux", 5)`).
pub const MUX_CAPABILITY: &str = "sout mux";
pub const MUX_CAPABILITY_SCORE: i32 = 5;

/// Stream-output muxer human-readable metadata.
pub const MUX_DESCRIPTION: &str = "Avformat muxer";
pub const MUX_SECTION: &str = "Muxer";

/// Demuxer configuration variable names.
pub const OPT_AVFORMAT_FORMAT: &str = "avformat-format";
pub const OPT_AVFORMAT_OPTIONS: &str = "avformat-options";

/// Muxer configuration variable names (`ENABLE_SOUT`).
pub const OPT_SOUT_AVFORMAT_MUX: &str = "sout-avformat-mux";
pub const OPT_SOUT_AVFORMAT_OPTIONS: &str = "sout-avformat-options";
pub const OPT_SOUT_AVFORMAT_RESET_TS: &str = "sout-avformat-reset-ts";

/// Option descriptions from `avformat.h` and `codec/avcodec/avcommon.h`.
pub const FORMAT_TEXT: &str = "Format name";
pub const FORMAT_LONGTEXT: &str = "Internal libavcodec format name";
pub const MUX_TEXT: &str = "Avformat mux";
pub const MUX_LONGTEXT: &str = "Force use of a specific avformat muxer.";
pub const AV_OPTIONS_TEXT: &str = "Advanced options";
pub const AV_OPTIONS_LONGTEXT: &str = "Advanced options, in the form {opt=val,opt2=val2}.";
pub const AV_RESET_TS_TEXT: &str = "Reset timestamps";
pub const AV_RESET_TS_LONGTEXT: &str = "The muxed content will start near a 0 timestamp.";

/// Type of a VLC module configuration option declared in `avformat.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvformatOptionKind {
    String,
    Bool,
}

/// Specification of a single module option (`add_string` / `add_bool`).
#[derive(Debug, Clone, PartialEq)]
pub struct AvformatOptionSpec {
    pub name: &'static str,
    pub section: &'static str,
    pub kind: AvformatOptionKind,
    pub default_value: VlcValue,
    pub short_text: &'static str,
    pub long_text: &'static str,
}

/// Canonical callback symbol identifiers wired via `set_callbacks(...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvformatCallbackSymbol {
    OpenDemux,
    CloseDemux,
    OpenMux,
    CloseMux,
}

impl AvformatCallbackSymbol {
    /// Returns the exact upstream C function symbol name.
    pub const fn as_c_name(self) -> &'static str {
        match self {
            Self::OpenDemux => "avformat_OpenDemux",
            Self::CloseDemux => "avformat_CloseDemux",
            Self::OpenMux => "avformat_OpenMux",
            Self::CloseMux => "avformat_CloseMux",
        }
    }
}

/// Submodule descriptor (corresponds to `add_submodule()` in `avformat.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct AvformatSubmoduleDescriptor {
    pub shortcuts: &'static [&'static str],
    pub description: &'static str,
    pub capability: &'static str,
    pub capability_score: i32,
    pub section: &'static str,
    pub open_callback: AvformatCallbackSymbol,
    pub close_callback: AvformatCallbackSymbol,
    pub options: Vec<AvformatOptionSpec>,
}

/// Complete VLC module descriptor corresponding to `vlc_module_begin() .. vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvformatModuleDescriptor {
    pub shortcuts: &'static [&'static str],
    pub file_extensions: &'static [&'static str],
    pub subcategory: &'static str,
    pub description: &'static str,
    pub shortname: &'static str,
    pub capability: &'static str,
    pub capability_score: i32,
    pub section: &'static str,
    pub open_callback: AvformatCallbackSymbol,
    pub close_callback: AvformatCallbackSymbol,
    pub options: Vec<AvformatOptionSpec>,
    pub submodules: Vec<AvformatSubmoduleDescriptor>,
}

impl AvformatModuleDescriptor {
    /// Returns `true` if `name` matches any registered shortcut (case-insensitive).
    pub fn matches_shortcut(&self, name: &str) -> bool {
        self.shortcuts
            .iter()
            .any(|s| s.eq_ignore_ascii_case(name))
    }

    /// Returns `true` if `ext` (with or without leading `.`) matches `add_file_extension`.
    pub fn supports_extension(&self, ext: &str) -> bool {
        let normalized = ext.strip_prefix('.').unwrap_or(ext);
        self.file_extensions
            .iter()
            .any(|e| e.eq_ignore_ascii_case(normalized))
    }

    /// Looks up a demuxer or submodule option specification by variable name.
    pub fn find_option(&self, name: &str) -> Option<&AvformatOptionSpec> {
        self.options
            .iter()
            .find(|opt| opt.name == name)
            .or_else(|| {
                self.submodules
                    .iter()
                    .flat_map(|sub| sub.options.iter())
                    .find(|opt| opt.name == name)
            })
    }
}

/// Constructs the module descriptor defined in `modules/demux/avformat/avformat.c`.
///
/// When `enable_sout` is `true` (matching `#ifdef ENABLE_SOUT`), the `"sout mux"`
/// submodule is included alongside the primary `"demux"` module.
pub fn build_avformat_module_descriptor(enable_sout: bool) -> AvformatModuleDescriptor {
    let demux_options = vec![
        AvformatOptionSpec {
            name: OPT_AVFORMAT_FORMAT,
            section: DEMUX_SECTION,
            kind: AvformatOptionKind::String,
            default_value: VlcValue::Void,
            short_text: FORMAT_TEXT,
            long_text: FORMAT_LONGTEXT,
        },
        AvformatOptionSpec {
            name: OPT_AVFORMAT_OPTIONS,
            section: DEMUX_SECTION,
            kind: AvformatOptionKind::String,
            default_value: VlcValue::Void,
            short_text: AV_OPTIONS_TEXT,
            long_text: AV_OPTIONS_LONGTEXT,
        },
    ];

    let submodules = if enable_sout {
        vec![AvformatSubmoduleDescriptor {
            shortcuts: MODULE_SHORTCUTS,
            description: MUX_DESCRIPTION,
            capability: MUX_CAPABILITY,
            capability_score: MUX_CAPABILITY_SCORE,
            section: MUX_SECTION,
            open_callback: AvformatCallbackSymbol::OpenMux,
            close_callback: AvformatCallbackSymbol::CloseMux,
            options: vec![
                AvformatOptionSpec {
                    name: OPT_SOUT_AVFORMAT_MUX,
                    section: MUX_SECTION,
                    kind: AvformatOptionKind::String,
                    default_value: VlcValue::Void,
                    short_text: MUX_TEXT,
                    long_text: MUX_LONGTEXT,
                },
                AvformatOptionSpec {
                    name: OPT_SOUT_AVFORMAT_OPTIONS,
                    section: MUX_SECTION,
                    kind: AvformatOptionKind::String,
                    default_value: VlcValue::Void,
                    short_text: AV_OPTIONS_TEXT,
                    long_text: AV_OPTIONS_LONGTEXT,
                },
                AvformatOptionSpec {
                    name: OPT_SOUT_AVFORMAT_RESET_TS,
                    section: MUX_SECTION,
                    kind: AvformatOptionKind::Bool,
                    default_value: VlcValue::Bool(false),
                    short_text: AV_RESET_TS_TEXT,
                    long_text: AV_RESET_TS_LONGTEXT,
                },
            ],
        }]
    } else {
        Vec::new()
    };

    AvformatModuleDescriptor {
        shortcuts: MODULE_SHORTCUTS,
        file_extensions: DEMUX_FILE_EXTENSIONS,
        subcategory: SUBCAT_INPUT_DEMUX,
        description: DEMUX_DESCRIPTION,
        shortname: DEMUX_SHORTNAME,
        capability: DEMUX_CAPABILITY,
        capability_score: DEMUX_CAPABILITY_SCORE,
        section: DEMUX_SECTION,
        open_callback: AvformatCallbackSymbol::OpenDemux,
        close_callback: AvformatCallbackSymbol::CloseDemux,
        options: demux_options,
        submodules,
    }
}

/// Typed configuration extracted from the demuxer module variables.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvformatDemuxConfig {
    pub format: Option<String>,
    pub options: Option<String>,
}

impl AvformatDemuxConfig {
    /// Extracts demuxer options from a VLC variable map, validating types.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        Ok(Self {
            format: read_optional_string(vars, OPT_AVFORMAT_FORMAT)?,
            options: read_optional_string(vars, OPT_AVFORMAT_OPTIONS)?,
        })
    }
}

/// Typed configuration extracted from the muxer submodule variables (`ENABLE_SOUT`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvformatMuxConfig {
    pub mux: Option<String>,
    pub options: Option<String>,
    pub reset_ts: bool,
}

impl AvformatMuxConfig {
    /// Extracts muxer options from a VLC variable map, validating types.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let reset_ts = match vars.get(OPT_SOUT_AVFORMAT_RESET_TS) {
            None | Some(VlcValue::Void) => false,
            Some(VlcValue::Bool(b)) => *b,
            Some(_) => return Err(VlcError::BadVar),
        };
        Ok(Self {
            mux: read_optional_string(vars, OPT_SOUT_AVFORMAT_MUX)?,
            options: read_optional_string(vars, OPT_SOUT_AVFORMAT_OPTIONS)?,
            reset_ts,
        })
    }
}

/// Safe lifecycle interface corresponding to the four callbacks declared in `avformat.c`:
/// `avformat_OpenDemux`, `avformat_CloseDemux`, `avformat_OpenMux`, `avformat_CloseMux`.
pub trait AvformatModuleCallbacks {
    type DemuxHandle;
    type MuxHandle;

    fn open_demux(&self, config: &AvformatDemuxConfig) -> VlcResult<Self::DemuxHandle>;
    fn close_demux(&self, handle: Self::DemuxHandle);
    fn open_mux(&self, config: &AvformatMuxConfig) -> VlcResult<Self::MuxHandle>;
    fn close_mux(&self, handle: Self::MuxHandle);
}

fn read_optional_string(vars: &HashMap<String, VlcValue>, key: &str) -> VlcResult<Option<String>> {
    match vars.get(key) {
        None | Some(VlcValue::Void) => Ok(None),
        Some(VlcValue::String(s)) => {
            if s.is_empty() {
                Ok(None)
            } else {
                Ok(Some(s.clone()))
            }
        }
        Some(_) => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_with_sout_matches_upstream_layout() {
        let desc = build_avformat_module_descriptor(true);
        assert_eq!(desc.shortcuts, &["ffmpeg", "avformat"]);
        assert_eq!(desc.file_extensions, &["rm"]);
        assert_eq!(desc.subcategory, SUBCAT_INPUT_DEMUX);
        assert_eq!(desc.capability, "demux");
        assert_eq!(desc.capability_score, 5);
        assert_eq!(desc.open_callback.as_c_name(), "avformat_OpenDemux");
        assert_eq!(desc.close_callback.as_c_name(), "avformat_CloseDemux");
        assert_eq!(desc.options.len(), 2);
        assert_eq!(desc.submodules.len(), 1);

        let mux = &desc.submodules[0];
        assert_eq!(mux.shortcuts, &["ffmpeg", "avformat"]);
        assert_eq!(mux.capability, "sout mux");
        assert_eq!(mux.capability_score, 5);
        assert_eq!(mux.open_callback.as_c_name(), "avformat_OpenMux");
        assert_eq!(mux.close_callback.as_c_name(), "avformat_CloseMux");
        assert_eq!(mux.options.len(), 3);
        assert_eq!(
            desc.find_option(OPT_SOUT_AVFORMAT_RESET_TS)
                .map(|o| &o.default_value),
            Some(&VlcValue::Bool(false))
        );
    }

    #[test]
    fn descriptor_without_sout_omits_mux_submodule() {
        let desc = build_avformat_module_descriptor(false);
        assert!(desc.submodules.is_empty());
        assert!(desc.find_option(OPT_AVFORMAT_FORMAT).is_some());
        assert!(desc.find_option(OPT_SOUT_AVFORMAT_MUX).is_none());
    }

    #[test]
    fn shortcut_and_extension_matching() {
        let desc = build_avformat_module_descriptor(true);
        assert!(desc.matches_shortcut("ffmpeg"));
        assert!(desc.matches_shortcut("AVFORMAT"));
        assert!(!desc.matches_shortcut("mkv"));

        assert!(desc.supports_extension("rm"));
        assert!(desc.supports_extension(".RM"));
        assert!(!desc.supports_extension("mp4"));
    }

    #[test]
    fn config_extraction_validates_types_and_defaults() {
        let mut vars = HashMap::new();
        vars.insert(
            OPT_AVFORMAT_FORMAT.to_string(),
            VlcValue::String("matroska".to_string()),
        );
        vars.insert(
            OPT_SOUT_AVFORMAT_RESET_TS.to_string(),
            VlcValue::Bool(true),
        );

        let demux_cfg = AvformatDemuxConfig::from_vars(&vars).expect("valid demux vars");
        assert_eq!(demux_cfg.format.as_deref(), Some("matroska"));
        assert_eq!(demux_cfg.options, None);

        let mux_cfg = AvformatMuxConfig::from_vars(&vars).expect("valid mux vars");
        assert_eq!(mux_cfg.mux, None);
        assert!(mux_cfg.reset_ts);

        vars.insert(OPT_SOUT_AVFORMAT_RESET_TS.to_string(), VlcValue::Int(1));
        assert_eq!(AvformatMuxConfig::from_vars(&vars), Err(VlcError::BadVar));
    }
}
