//! Pure-Rust port of `videolan/vlc` `modules/control/dummy.c` (dummy interface plugin).
//!
//! Upstream provenance:
//! - File: `modules/control/dummy.c` (`intf_dummy.c: dummy interface plugin`)
//! - Copyright (C) 2000, 2001 the VideoLAN team
//! - Author: Samuel Hocevar <sam@zoy.org>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::collections::HashMap;

use crate::prelude::*;

/// Canonical VLC plugin name for `modules/control/dummy.c`.
pub const MODULE_NAME: &str = "dummy";

/// Short display name (`set_shortname( N_("Dummy") )`).
pub const MODULE_SHORTNAME: &str = "Dummy";

/// Human-readable description (`set_description( N_("Dummy interface") )`).
pub const MODULE_DESCRIPTION: &str = "Dummy interface";

/// Capability string (`set_capability( "interface", 0 )`).
pub const MODULE_CAPABILITY: &str = "interface";

/// Capability priority score (`0`).
pub const MODULE_SCORE: i32 = 0;

/// Module license (`VLC_MODULE_LICENSE VLC_LICENSE_GPL_2_PLUS`).
pub const MODULE_LICENSE: &str = "GPL-2.0-or-later";

/// Informational log message emitted by `Open()`.
pub const OPEN_INFO_MESSAGE: &str = "using the dummy interface module...";

/// Obsolete Windows-only boolean option (`add_obsolete_bool( "dummy-quiet" )`).
pub const OBSOLETE_BOOL_DUMMY_QUIET: &str = "dummy-quiet";

/// VLC version in which `dummy-quiet` was marked obsolete.
pub const OBSOLETE_DUMMY_QUIET_SINCE: &str = "4.0.0";

/// Metadata for an obsolete module configuration option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObsoleteOption {
    pub name: &'static str,
    pub since: &'static str,
    pub windows_only: bool,
}

/// Obsolete options declared by `modules/control/dummy.c`.
pub const OBSOLETE_OPTIONS: &[ObsoleteOption] = &[ObsoleteOption {
    name: OBSOLETE_BOOL_DUMMY_QUIET,
    since: OBSOLETE_DUMMY_QUIET_SINCE,
    windows_only: true,
}];

/// Static plugin descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub license: &'static str,
    pub obsolete_options: &'static [ObsoleteOption],
}

/// Constant descriptor for the dummy interface plugin.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    name: MODULE_NAME,
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    license: MODULE_LICENSE,
    obsolete_options: OBSOLETE_OPTIONS,
};

/// Returns the static descriptor for the dummy interface plugin.
pub const fn module_descriptor() -> ModuleDescriptor {
    MODULE_DESCRIPTOR
}

/// Returns the obsolete option entry matching `name`, if declared by this module.
pub fn find_obsolete_option(name: &str) -> Option<&'static ObsoleteOption> {
    OBSOLETE_OPTIONS.iter().find(|opt| opt.name == name)
}

/// Minimal pure-Rust interface thread context (`intf_thread_t`) passed to `open()`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntfThread {
    pub name: String,
    pub vars: HashMap<String, VlcValue>,
    pub info_logs: Vec<String>,
}

impl IntfThread {
    /// Creates a new interface thread context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: HashMap::new(),
            info_logs: Vec::new(),
        }
    }

    /// Sets a configuration or object variable on the interface thread.
    pub fn set_var(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vars.insert(key.into(), value);
    }

    /// Reads a variable from the interface thread.
    pub fn get_var(&self, key: &str) -> Option<&VlcValue> {
        self.vars.get(key)
    }

    /// Records an informational log message (`msg_Info`).
    pub fn msg_info(&mut self, message: impl Into<String>) {
        self.info_logs.push(message.into());
    }

    /// Returns all informational messages emitted on this interface thread.
    pub fn info_logs(&self) -> &[String] {
        &self.info_logs
    }
}

/// Active instance of the dummy interface plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DummyInterface {
    active: bool,
}

impl DummyInterface {
    /// Initializes the dummy interface (`Open` callback).
    pub fn open(intf: &mut IntfThread) -> VlcResult<Self> {
        open(intf)
    }

    /// Returns `true` when the dummy interface was opened successfully.
    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// Entry point mirroring `static int Open( vlc_object_t *p_this )`.
///
/// Logs `"using the dummy interface module..."` via `msg_Info` and returns
/// `Ok(DummyInterface)` (corresponding to `VLC_SUCCESS`).
pub fn open(intf: &mut IntfThread) -> VlcResult<DummyInterface> {
    intf.msg_info(OPEN_INFO_MESSAGE);
    Ok(DummyInterface { active: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream() {
        let desc = module_descriptor();
        assert_eq!(desc.name, "dummy");
        assert_eq!(desc.shortname, "Dummy");
        assert_eq!(desc.description, "Dummy interface");
        assert_eq!(desc.capability, "interface");
        assert_eq!(desc.score, 0);
        assert_eq!(desc.license, "GPL-2.0-or-later");
        assert_eq!(desc.obsolete_options.len(), 1);
        assert_eq!(desc.obsolete_options[0].name, "dummy-quiet");
        assert_eq!(desc.obsolete_options[0].since, "4.0.0");
        assert!(desc.obsolete_options[0].windows_only);
    }

    #[test]
    fn open_logs_info_message_and_succeeds() {
        let mut intf = IntfThread::new("dummy");
        let instance = open(&mut intf).expect("dummy interface Open must succeed");
        assert!(instance.is_active());
        assert_eq!(intf.info_logs(), &["using the dummy interface module..."]);
    }

    #[test]
    fn obsolete_option_lookup_and_open_with_var() {
        let obsolete = find_obsolete_option("dummy-quiet").expect("dummy-quiet must be listed");
        assert_eq!(obsolete.since, "4.0.0");
        assert!(obsolete.windows_only);
        assert!(find_obsolete_option("nonexistent-opt").is_none());

        let mut intf = IntfThread::new("dummy");
        intf.set_var(OBSOLETE_BOOL_DUMMY_QUIET, VlcValue::Bool(true));
        assert_eq!(
            intf.get_var(OBSOLETE_BOOL_DUMMY_QUIET),
            Some(&VlcValue::Bool(true))
        );

        let instance = DummyInterface::open(&mut intf).expect("Open with obsolete var succeeds");
        assert!(instance.is_active());
        assert_eq!(intf.info_logs().len(), 1);
    }
}
