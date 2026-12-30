//! Pure-Rust port of `videolan/vlc` `modules/access/fs.c` (file system access plugin).
//!
//! Upstream provenance:
//! - Source: `modules/access/fs.c`
//! - Copyright (C) 2001-2006 VLC authors and VideoLAN
//! - Copyright (C) 2006-2007 Rémi Denis-Courmont
//! - Authors: Christophe Massiot, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Input access subcategory identifier (`SUBCAT_INPUT_ACCESS`).
pub const SUBCAT_INPUT_ACCESS: i32 = 402;

/// Capability string for access modules.
pub const ACCESS_CAPABILITY: &str = "access";

/// Module priority score for the file access module (`set_capability("access", 50)`).
pub const FILE_ACCESS_SCORE: u32 = 50;

/// Module priority score for the directory access submodule (`set_capability("access", 55)`).
pub const DIR_ACCESS_SCORE: u32 = 55;

/// Primary module human-readable description (`N_("File input")`).
pub const FILE_MODULE_DESCRIPTION: &str = "File input";

/// Primary module short name (`N_("File")`).
pub const FILE_MODULE_SHORTNAME: &str = "File";

/// Directory submodule section title (`N_("Directory")`).
pub const DIR_SUBMODULE_SECTION: &str = "Directory";

/// Shortcuts registered by the primary file access module.
pub const FILE_SHORTCUTS: &[&str] = &["file", "fd", "stream"];

/// Shortcuts registered by the directory submodule when `HAVE_FDOPENDIR` is enabled.
pub const DIR_SHORTCUTS_WITH_FDOPENDIR: &[&str] = &["directory", "dir"];

/// Shortcuts registered by the directory submodule when `HAVE_FDOPENDIR` is disabled.
pub const DIR_SHORTCUTS_WITHOUT_FDOPENDIR: &[&str] = &["file", "directory", "dir"];

/// Configuration key `"list-special-files"`.
pub const OPT_LIST_SPECIAL_FILES: &str = "list-special-files";

/// Short label for `"list-special-files"`.
pub const OPT_LIST_SPECIAL_FILES_TEXT: &str = "List special files";

/// Long help text for `"list-special-files"`.
pub const OPT_LIST_SPECIAL_FILES_LONGTEXT: &str =
    "Include devices and pipes when listing directories";

/// Default value for `"list-special-files"`.
pub const DEFAULT_LIST_SPECIAL_FILES: bool = false;

/// Obsolete configuration key `"directory-sort"` (deprecated since VLC 3.0.0).
pub const OPT_DIRECTORY_SORT_OBSOLETE: &str = "directory-sort";

/// Lifecycle callback symbols declared by `fs.c` / `fs.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FsCallbackKind {
    FileOpen,
    FileClose,
    DirOpen,
    DirClose,
}

impl FsCallbackKind {
    /// Returns the upstream C symbol name for this callback.
    pub const fn c_symbol(self) -> &'static str {
        match self {
            Self::FileOpen => "FileOpen",
            Self::FileClose => "FileClose",
            Self::DirOpen => "DirOpen",
            Self::DirClose => "DirClose",
        }
    }
}

/// Configuration option kind mirroring `add_bool` and `add_obsolete_string`.
#[derive(Debug, Clone, PartialEq)]
pub enum FsOptionSpec {
    Bool {
        name: &'static str,
        default: bool,
        text: &'static str,
        longtext: &'static str,
    },
    ObsoleteString {
        name: &'static str,
        since: &'static str,
    },
}

/// Descriptor for a VLC module or submodule entry declared inside `vlc_module_begin()..vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FsModuleDescriptor {
    pub is_submodule: bool,
    pub description: Option<&'static str>,
    pub shortname: Option<&'static str>,
    pub section: Option<&'static str>,
    pub subcategory: Option<i32>,
    pub capability: &'static str,
    pub score: u32,
    pub shortcuts: Vec<&'static str>,
    pub open_callback: FsCallbackKind,
    pub close_callback: FsCallbackKind,
}

impl FsModuleDescriptor {
    /// Checks whether this module descriptor matches the given URI scheme / access shortcut.
    pub fn matches_shortcut(&self, shortcut: &str) -> bool {
        self.shortcuts
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(shortcut))
    }
}

/// Complete plugin descriptor produced by `modules/access/fs.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct FsPluginDescriptor {
    pub primary: FsModuleDescriptor,
    pub directory_submodule: FsModuleDescriptor,
    pub options: Vec<FsOptionSpec>,
}

/// Builds the module descriptor corresponding to `modules/access/fs.c`.
///
/// Set `has_fdopendir = true` to match builds with `HAVE_FDOPENDIR` defined,
/// or `false` to match `#ifndef HAVE_FDOPENDIR` (where `"file"` is also added
/// to the directory submodule's shortcuts).
pub fn fs_module_descriptor(has_fdopendir: bool) -> FsPluginDescriptor {
    let dir_shortcuts = if has_fdopendir {
        DIR_SHORTCUTS_WITH_FDOPENDIR.to_vec()
    } else {
        DIR_SHORTCUTS_WITHOUT_FDOPENDIR.to_vec()
    };

    FsPluginDescriptor {
        primary: FsModuleDescriptor {
            is_submodule: false,
            description: Some(FILE_MODULE_DESCRIPTION),
            shortname: Some(FILE_MODULE_SHORTNAME),
            section: None,
            subcategory: Some(SUBCAT_INPUT_ACCESS),
            capability: ACCESS_CAPABILITY,
            score: FILE_ACCESS_SCORE,
            shortcuts: FILE_SHORTCUTS.to_vec(),
            open_callback: FsCallbackKind::FileOpen,
            close_callback: FsCallbackKind::FileClose,
        },
        directory_submodule: FsModuleDescriptor {
            is_submodule: true,
            description: None,
            shortname: None,
            section: Some(DIR_SUBMODULE_SECTION),
            subcategory: None,
            capability: ACCESS_CAPABILITY,
            score: DIR_ACCESS_SCORE,
            shortcuts: dir_shortcuts,
            open_callback: FsCallbackKind::DirOpen,
            close_callback: FsCallbackKind::DirClose,
        },
        options: vec![
            FsOptionSpec::Bool {
                name: OPT_LIST_SPECIAL_FILES,
                default: DEFAULT_LIST_SPECIAL_FILES,
                text: OPT_LIST_SPECIAL_FILES_TEXT,
                longtext: OPT_LIST_SPECIAL_FILES_LONGTEXT,
            },
            FsOptionSpec::ObsoleteString {
                name: OPT_DIRECTORY_SORT_OBSOLETE,
                since: "3.0.0",
            },
        ],
    }
}

/// Selects the matching `FsModuleDescriptor` entries for a given capability and shortcut,
/// ordered from highest score to lowest score (matching VLC's module probing order).
pub fn probe_access_modules<'a>(
    plugin: &'a FsPluginDescriptor,
    capability: &str,
    shortcut: Option<&str>,
) -> Vec<&'a FsModuleDescriptor> {
    let mut matches = Vec::new();
    for module in [&plugin.primary, &plugin.directory_submodule] {
        if module.capability != capability {
            continue;
        }
        if let Some(sc) = shortcut {
            if !module.matches_shortcut(sc) {
                continue;
            }
        }
        matches.push(module);
    }
    matches.sort_by(|a, b| b.score.cmp(&a.score));
    matches
}

/// Parsed runtime configuration for the `fs` access plugin.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FsModuleConfig {
    pub list_special_files: bool,
}

impl Default for FsModuleConfig {
    fn default() -> Self {
        Self {
            list_special_files: DEFAULT_LIST_SPECIAL_FILES,
        }
    }
}

impl FsModuleConfig {
    /// Applies a single VLC configuration variable (`VlcValue`) to the `fs` module config.
    ///
    /// - `"list-special-files"` accepts `VlcValue::Bool`.
    /// - `"directory-sort"` is obsolete since 3.0.0 and is accepted as a no-op when
    ///   supplied as `VlcValue::String`.
    pub fn set_option(&mut self, name: &str, value: VlcValue) -> VlcResult<()> {
        match name {
            OPT_LIST_SPECIAL_FILES => match value {
                VlcValue::Bool(v) => {
                    self.list_special_files = v;
                    Ok(())
                }
                _ => Err(VlcError::BadVar),
            },
            OPT_DIRECTORY_SORT_OBSOLETE => match value {
                VlcValue::String(_) => Ok(()),
                _ => Err(VlcError::BadVar),
            },
            _ => Err(VlcError::NoVar),
        }
    }

    /// Reads a configuration option value back as a `VlcValue`.
    pub fn get_option(&self, name: &str) -> VlcResult<VlcValue> {
        match name {
            OPT_LIST_SPECIAL_FILES => Ok(VlcValue::Bool(self.list_special_files)),
            OPT_DIRECTORY_SORT_OBSOLETE => Err(VlcError::Unsupported(format!(
                "option '{OPT_DIRECTORY_SORT_OBSOLETE}' is obsolete since 3.0.0"
            ))),
            _ => Err(VlcError::NoVar),
        }
    }
}

/// Trait representing the four entry/exit callbacks wired in `modules/access/fs.c`.
pub trait FsAccessBackend {
    type Handle;

    fn file_open(&mut self, target: &str, config: &FsModuleConfig) -> VlcResult<Self::Handle>;
    fn file_close(&mut self, handle: Self::Handle);
    fn dir_open(&mut self, target: &str, config: &FsModuleConfig) -> VlcResult<Self::Handle>;
    fn dir_close(&mut self, handle: Self::Handle);
}

/// Dispatches an open callback selected by `FsCallbackKind`.
pub fn dispatch_open<B: FsAccessBackend>(
    backend: &mut B,
    callback: FsCallbackKind,
    target: &str,
    config: &FsModuleConfig,
) -> VlcResult<B::Handle> {
    match callback {
        FsCallbackKind::FileOpen => backend.file_open(target, config),
        FsCallbackKind::DirOpen => backend.dir_open(target, config),
        FsCallbackKind::FileClose | FsCallbackKind::DirClose => Err(VlcError::InvalidArg(format!(
            "{} is a close callback, not an open callback",
            callback.c_symbol()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream_metadata() {
        let plugin = fs_module_descriptor(true);
        assert_eq!(plugin.primary.description, Some("File input"));
        assert_eq!(plugin.primary.shortname, Some("File"));
        assert_eq!(plugin.primary.subcategory, Some(SUBCAT_INPUT_ACCESS));
        assert_eq!(plugin.primary.capability, "access");
        assert_eq!(plugin.primary.score, 50);
        assert_eq!(plugin.primary.shortcuts, vec!["file", "fd", "stream"]);
        assert_eq!(plugin.primary.open_callback, FsCallbackKind::FileOpen);
        assert_eq!(plugin.primary.close_callback, FsCallbackKind::FileClose);

        assert!(plugin.directory_submodule.is_submodule);
        assert_eq!(plugin.directory_submodule.section, Some("Directory"));
        assert_eq!(plugin.directory_submodule.score, 55);
        assert_eq!(plugin.directory_submodule.shortcuts, vec!["directory", "dir"]);
        assert_eq!(plugin.directory_submodule.open_callback, FsCallbackKind::DirOpen);
        assert_eq!(plugin.directory_submodule.close_callback, FsCallbackKind::DirClose);
    }

    #[test]
    fn probe_respects_fdopendir_shortcut_and_score_order() {
        let with_fdopendir = fs_module_descriptor(true);
        let probed_file = probe_access_modules(&with_fdopendir, "access", Some("file"));
        assert_eq!(probed_file.len(), 1);
        assert_eq!(probed_file[0].open_callback, FsCallbackKind::FileOpen);

        let without_fdopendir = fs_module_descriptor(false);
        let probed_no_fd = probe_access_modules(&without_fdopendir, "access", Some("file"));
        assert_eq!(probed_no_fd.len(), 2);
        // Directory submodule has higher capability score (55 > 50).
        assert_eq!(probed_no_fd[0].open_callback, FsCallbackKind::DirOpen);
        assert_eq!(probed_no_fd[1].open_callback, FsCallbackKind::FileOpen);

        let wrong_cap = probe_access_modules(&with_fdopendir, "demux", None);
        assert!(wrong_cap.is_empty());
    }

    #[test]
    fn config_options_and_obsolete_directory_sort() {
        let mut cfg = FsModuleConfig::default();
        assert!(!cfg.list_special_files);
        assert_eq!(
            cfg.get_option(OPT_LIST_SPECIAL_FILES),
            Ok(VlcValue::Bool(false))
        );

        cfg.set_option(OPT_LIST_SPECIAL_FILES, VlcValue::Bool(true))
            .expect("bool option should succeed");
        assert!(cfg.list_special_files);

        // Wrong type returns BadVar.
        assert_eq!(
            cfg.set_option(OPT_LIST_SPECIAL_FILES, VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );

        // Obsolete option is accepted as a no-op when string, unsupported on read.
        assert_eq!(
            cfg.set_option(OPT_DIRECTORY_SORT_OBSOLETE, VlcValue::String("name".into())),
            Ok(())
        );
        assert!(matches!(
            cfg.get_option(OPT_DIRECTORY_SORT_OBSOLETE),
            Err(VlcError::Unsupported(_))
        ));

        // Unknown option returns NoVar.
        assert_eq!(cfg.get_option("nonexistent"), Err(VlcError::NoVar));
    }

    #[test]
    fn dispatch_open_rejects_close_callbacks() {
        struct DummyBackend;
        impl FsAccessBackend for DummyBackend {
            type Handle = String;
            fn file_open(&mut self, target: &str, _cfg: &FsModuleConfig) -> VlcResult<Self::Handle> {
                Ok(format!("file:{target}"))
            }
            fn file_close(&mut self, _handle: Self::Handle) {}
            fn dir_open(&mut self, target: &str, _cfg: &FsModuleConfig) -> VlcResult<Self::Handle> {
                Ok(format!("dir:{target}"))
            }
            fn dir_close(&mut self, _handle: Self::Handle) {}
        }

        let mut backend = DummyBackend;
        let cfg = FsModuleConfig::default();
        assert_eq!(
            dispatch_open(&mut backend, FsCallbackKind::FileOpen, "/tmp/a.mkv", &cfg),
            Ok("file:/tmp/a.mkv".to_string())
        );
        assert_eq!(
            dispatch_open(&mut backend, FsCallbackKind::DirOpen, "/tmp", &cfg),
            Ok("dir:/tmp".to_string())
        );
        assert!(matches!(
            dispatch_open(&mut backend, FsCallbackKind::FileClose, "/tmp", &cfg),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
