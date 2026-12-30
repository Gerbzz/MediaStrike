//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_change_skin.cpp`
//! (and its matching declaration `modules/gui/skins2/commands/cmd_change_skin.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (project-wide VLC license context: LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;

/// Command type identifier returned by `CmdChangeSkin::get_type()`,
/// matching `CmdChangeSkin::getType()` in `cmd_change_skin.hpp`.
pub const CMD_CHANGE_SKIN_TYPE: &str = "change skin";

/// Log severity levels mirroring `msg_Info`, `msg_Warn`, and `msg_Err` in `cmd_change_skin.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinLogLevel {
    Info,
    Warn,
    Err,
}

/// Outcome of executing `CmdChangeSkin::execute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChangeSkinOutcome {
    /// New theme loaded successfully; previous theme discarded and vout config restored with `true`.
    LoadedNewTheme,
    /// Loading the new theme failed; previous theme and its window visibility were restored.
    RestoredPreviousTheme,
    /// Loading the new theme failed and no previous theme existed; quit command executed.
    AbortedAndQuit,
}

/// Window manager abstraction required by `CmdChangeSkin::execute`
/// (`WindowManager::saveVisibility`, `hideAll`, `restoreVisibility`).
pub trait SkinWindowManager {
    fn save_visibility(&mut self);
    fn hide_all(&mut self);
    fn restore_visibility(&mut self);
}

/// Theme abstraction holding a `SkinWindowManager`.
pub trait SkinTheme {
    fn window_manager_mut(&mut self) -> &mut dyn SkinWindowManager;
}

/// Host environment abstraction corresponding to `intf_thread_t` / `p_sys`,
/// `VoutManager`, `ThemeLoader`, `ThemeRepository`, `CmdQuit`, and `msg_*` logging.
pub trait ChangeSkinHost {
    type Theme: SkinTheme;

    /// Moves `getIntf()->p_sys->p_theme` out of the host state so it can be
    /// preserved across the theme-load attempt.
    fn take_active_theme(&mut self) -> Option<Self::Theme>;

    /// Moves a theme back into `getIntf()->p_sys->p_theme`.
    fn set_active_theme(&mut self, theme: Self::Theme);

    /// Returns a mutable reference to `getIntf()->p_sys->p_theme` if present.
    fn active_theme_mut(&mut self) -> Option<&mut Self::Theme>;

    /// `VoutManager::instance(getIntf())->saveVoutConfig()`.
    fn save_vout_config(&mut self);

    /// `VoutManager::instance(getIntf())->restoreVoutConfig(bSave)`.
    fn restore_vout_config(&mut self, save: bool);

    /// `ThemeLoader(getIntf()).load(m_file)`.
    /// On success, the loader installs the newly loaded theme into `p_theme` and returns `true`.
    fn load_theme(&mut self, file: &str) -> bool;

    /// `CmdQuit(getIntf()).execute()`.
    fn quit(&mut self);

    /// `ThemeRepository::instance(getIntf())->updateRepository()`.
    fn update_repository(&mut self);

    /// Emits a diagnostic message (`msg_Info`, `msg_Warn`, `msg_Err`).
    fn log(&mut self, level: SkinLogLevel, message: &str);
}

/// `"Change Skin"` command (`CmdChangeSkin` in `cmd_change_skin.hpp` / `cmd_change_skin.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CmdChangeSkin {
    file: String,
}

impl CmdChangeSkin {
    /// Creates a new `CmdChangeSkin` targeting `file`.
    pub fn new(file: impl Into<String>) -> Self {
        Self { file: file.into() }
    }

    /// Returns the skin file path to load (`m_file`).
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Returns `"change skin"`, matching `CmdChangeSkin::getType()`.
    pub fn get_type(&self) -> &'static str {
        CMD_CHANGE_SKIN_TYPE
    }

    /// Mirrors `CmdGeneric::checkRemove(CmdGeneric *) const`.
    pub fn check_remove(&self) -> bool {
        true
    }

    /// Executes the skin change sequence from `CmdChangeSkin::execute()`:
    ///
    /// 1. Saves and removes the active theme (`pOldTheme = std::move(p_theme)`).
    /// 2. If an old theme existed, saves its window visibility and hides all windows.
    /// 3. Saves the video output configuration via `VoutManager`.
    /// 4. Attempts to load `m_file` via `ThemeLoader`:
    ///    - On success: logs info, drops the old theme, and restores vout config with `true`.
    ///    - On failure with an old theme: logs a warning, restores `pOldTheme` into `p_theme`,
    ///      restores vout config with `false`, and restores window visibility.
    ///    - On failure with no old theme: logs an error and executes `CmdQuit`.
    /// 5. Updates `ThemeRepository` unconditionally.
    pub fn execute<H: ChangeSkinHost>(&self, host: &mut H) -> ChangeSkinOutcome {
        let mut old_theme = host.take_active_theme();

        if let Some(theme) = old_theme.as_mut() {
            let wm = theme.window_manager_mut();
            wm.save_visibility();
            wm.hide_all();
        }

        host.save_vout_config();

        let outcome = if host.load_theme(&self.file) {
            let msg = format!("new theme successfully loaded ({})", self.file);
            host.log(SkinLogLevel::Info, &msg);
            drop(old_theme);
            host.restore_vout_config(true);
            ChangeSkinOutcome::LoadedNewTheme
        } else if let Some(restored_theme) = old_theme {
            host.log(
                SkinLogLevel::Warn,
                "a problem occurred when loading the new theme, restoring the previous one",
            );
            host.set_active_theme(restored_theme);
            host.restore_vout_config(false);
            if let Some(theme) = host.active_theme_mut() {
                theme.window_manager_mut().restore_visibility();
            }
            ChangeSkinOutcome::RestoredPreviousTheme
        } else {
            host.log(SkinLogLevel::Err, "cannot load the theme, aborting");
            host.quit();
            ChangeSkinOutcome::AbortedAndQuit
        };

        host.update_repository();
        outcome
    }

    /// Executes `execute()` and maps an abort/quit outcome to `VlcError::Generic`.
    pub fn execute_result<H: ChangeSkinHost>(&self, host: &mut H) -> VlcResult<ChangeSkinOutcome> {
        match self.execute(host) {
            ChangeSkinOutcome::AbortedAndQuit => Err(VlcError::Generic(format!(
                "cannot load the theme '{}', aborting",
                self.file
            ))),
            outcome => Ok(outcome),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockWindowManager {
        events: Vec<&'static str>,
    }

    impl SkinWindowManager for MockWindowManager {
        fn save_visibility(&mut self) {
            self.events.push("wm:save_visibility");
        }

        fn hide_all(&mut self) {
            self.events.push("wm:hide_all");
        }

        fn restore_visibility(&mut self) {
            self.events.push("wm:restore_visibility");
        }
    }

    #[derive(Debug)]
    struct MockTheme {
        name: String,
        wm: MockWindowManager,
    }

    impl MockTheme {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                wm: MockWindowManager::default(),
            }
        }
    }

    impl SkinTheme for MockTheme {
        fn window_manager_mut(&mut self) -> &mut dyn SkinWindowManager {
            &mut self.wm
        }
    }

    #[derive(Debug, Default)]
    struct MockHost {
        active_theme: Option<MockTheme>,
        load_should_succeed: bool,
        trace: Vec<String>,
        logs: Vec<(SkinLogLevel, String)>,
    }

    impl ChangeSkinHost for MockHost {
        type Theme = MockTheme;

        fn take_active_theme(&mut self) -> Option<Self::Theme> {
            self.trace.push("take_active_theme".to_string());
            self.active_theme.take()
        }

        fn set_active_theme(&mut self, theme: Self::Theme) {
            self.trace.push(format!("set_active_theme:{}", theme.name));
            self.active_theme = Some(theme);
        }

        fn active_theme_mut(&mut self) -> Option<&mut Self::Theme> {
            self.active_theme.as_mut()
        }

        fn save_vout_config(&mut self) {
            self.trace.push("save_vout_config".to_string());
        }

        fn restore_vout_config(&mut self, save: bool) {
            self.trace.push(format!("restore_vout_config:{save}"));
        }

        fn load_theme(&mut self, file: &str) -> bool {
            self.trace.push(format!("load_theme:{file}"));
            if self.load_should_succeed {
                self.active_theme = Some(MockTheme::new(file));
                true
            } else {
                false
            }
        }

        fn quit(&mut self) {
            self.trace.push("quit".to_string());
        }

        fn update_repository(&mut self) {
            self.trace.push("update_repository".to_string());
        }

        fn log(&mut self, level: SkinLogLevel, message: &str) {
            self.logs.push((level, message.to_string()));
        }
    }

    #[test]
    fn command_metadata_matches_upstream() {
        let cmd = CmdChangeSkin::new("default.vlt");
        assert_eq!(cmd.file(), "default.vlt");
        assert_eq!(cmd.get_type(), "change skin");
        assert!(cmd.check_remove());
    }

    #[test]
    fn execute_loads_new_theme_and_updates_repository() {
        let mut host = MockHost {
            active_theme: Some(MockTheme::new("old.vlt")),
            load_should_succeed: true,
            ..Default::default()
        };

        let cmd = CmdChangeSkin::new("new.vlt");
        let outcome = cmd.execute(&mut host);

        assert_eq!(outcome, ChangeSkinOutcome::LoadedNewTheme);
        assert_eq!(
            host.active_theme.as_ref().map(|t| t.name.as_str()),
            Some("new.vlt")
        );
        assert_eq!(
            host.trace,
            vec![
                "take_active_theme",
                "save_vout_config",
                "load_theme:new.vlt",
                "restore_vout_config:true",
                "update_repository",
            ]
        );
        assert_eq!(
            host.logs,
            vec![(
                SkinLogLevel::Info,
                "new theme successfully loaded (new.vlt)".to_string()
            )]
        );
    }

    #[test]
    fn execute_restores_previous_theme_on_load_failure() {
        let mut host = MockHost {
            active_theme: Some(MockTheme::new("old.vlt")),
            load_should_succeed: false,
            ..Default::default()
        };

        let cmd = CmdChangeSkin::new("broken.vlt");
        let outcome = cmd.execute_result(&mut host).unwrap();

        assert_eq!(outcome, ChangeSkinOutcome::RestoredPreviousTheme);
        let restored = host.active_theme.as_ref().expect("old theme restored");
        assert_eq!(restored.name, "old.vlt");
        assert_eq!(
            restored.wm.events,
            vec![
                "wm:save_visibility",
                "wm:hide_all",
                "wm:restore_visibility",
            ]
        );
        assert_eq!(
            host.trace,
            vec![
                "take_active_theme",
                "save_vout_config",
                "load_theme:broken.vlt",
                "set_active_theme:old.vlt",
                "restore_vout_config:false",
                "update_repository",
            ]
        );
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.logs[0].0, SkinLogLevel::Warn);
    }

    #[test]
    fn execute_aborts_and_quits_when_no_previous_theme_exists() {
        let mut host = MockHost {
            active_theme: None,
            load_should_succeed: false,
            ..Default::default()
        };

        let cmd = CmdChangeSkin::new("missing.vlt");
        let res = cmd.execute_result(&mut host);

        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(host.active_theme.is_none());
        assert_eq!(
            host.trace,
            vec![
                "take_active_theme",
                "save_vout_config",
                "load_theme:missing.vlt",
                "quit",
                "update_repository",
            ]
        );
        assert_eq!(
            host.logs,
            vec![(
                SkinLogLevel::Err,
                "cannot load the theme, aborting".to_string()
            )]
        );
    }
}
