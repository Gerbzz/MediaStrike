//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_change_skin.hpp`
//! (with execution semantics from `modules/gui/skins2/commands/cmd_change_skin.cpp`
//! and base interface from `modules/gui/skins2/commands/cmd_generic.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream authors:
//! - Cyril Deguet <asmax@via.ecp.fr>
//! - Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later (preserving upstream VideoLAN licensing;
//! compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::{VlcError, VlcResult};

/// Command type identifier returned by `CmdChangeSkin::getType()` (`"change skin"`).
pub const CMD_CHANGE_SKIN_TYPE: &str = "change skin";

/// Opaque skins2 interface thread identifier (`intf_thread_t *`).
///
/// Value `0` represents a null/unbound interface handle.
pub type IntfId = usize;

/// Outcome of executing `CmdChangeSkin` without aborting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinChangeOutcome {
    /// New skin loaded and activated; previous theme discarded.
    Loaded,
    /// Loading failed; previous theme and window visibility were restored.
    RestoredPrevious,
}

/// Base command interface mirroring `CmdGeneric` (`cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Execute the command against the skins2 context (`CmdGeneric::execute`).
    fn execute(&mut self, ctx: &mut dyn SkinChangeContext) -> VlcResult<()>;

    /// Return the command type identifier (`CmdGeneric::getType`).
    fn get_type(&self) -> &'static str {
        ""
    }

    /// Queue-reduction check (`CmdGeneric::checkRemove`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Pure-Rust representation of a skins2 `WindowManager` visibility state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowManagerState {
    windows: BTreeMap<String, bool>,
    saved_visibility: Option<BTreeMap<String, bool>>,
}

impl WindowManagerState {
    /// Create an empty window manager state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register or update a window's current visibility.
    pub fn set_window_visible(&mut self, id: impl Into<String>, visible: bool) {
        self.windows.insert(id.into(), visible);
    }

    /// Return whether a window is currently visible.
    pub fn is_window_visible(&self, id: &str) -> bool {
        self.windows.get(id).copied().unwrap_or(false)
    }

    /// Save current window visibility (`WindowManager::saveVisibility`).
    pub fn save_visibility(&mut self) {
        self.saved_visibility = Some(self.windows.clone());
    }

    /// Hide all managed windows (`WindowManager::hideAll`).
    pub fn hide_all(&mut self) {
        for visible in self.windows.values_mut() {
            *visible = false;
        }
    }

    /// Restore previously saved visibility (`WindowManager::restoreVisibility`).
    pub fn restore_visibility(&mut self) {
        if let Some(saved) = self.saved_visibility.take() {
            self.windows = saved;
        }
    }
}

/// Pure-Rust representation of an active skins2 `Theme` (`p_theme`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinTheme {
    file: String,
    window_manager: WindowManagerState,
}

impl SkinTheme {
    /// Create a theme associated with `file`.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            window_manager: WindowManagerState::new(),
        }
    }

    /// Path/identifier of the theme file.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Borrow the theme's window manager (`Theme::getWindowManager`).
    pub fn window_manager(&self) -> &WindowManagerState {
        &self.window_manager
    }

    /// Mutably borrow the theme's window manager (`Theme::getWindowManager`).
    pub fn window_manager_mut(&mut self) -> &mut WindowManagerState {
        &mut self.window_manager
    }
}

/// Runtime context required by `CmdChangeSkin::execute()`.
///
/// Mirrors the interactions with `intf_thread_t`, `Theme`, `WindowManager`,
/// `VoutManager`, `ThemeLoader`, `ThemeRepository`, and `CmdQuit`.
pub trait SkinChangeContext {
    /// Move the active theme out of `intf->p_sys->p_theme`.
    fn take_active_theme(&mut self) -> Option<SkinTheme>;

    /// Restore a previously taken theme into `intf->p_sys->p_theme`.
    fn restore_active_theme(&mut self, theme: SkinTheme);

    /// Restore window visibility on the currently active theme.
    fn restore_active_theme_visibility(&mut self);

    /// Save active video output configuration (`VoutManager::saveVoutConfig`).
    fn save_vout_config(&mut self);

    /// Restore video output configuration (`VoutManager::restoreVoutConfig(b_keep)`).
    fn restore_vout_config(&mut self, keep_vouts: bool);

    /// Load and install a new theme from `file` (`ThemeLoader::load`).
    fn load_theme(&mut self, file: &str) -> VlcResult<()>;

    /// Abort and quit the skins2 interface (`CmdQuit::execute`).
    fn quit(&mut self) -> VlcResult<()>;

    /// Refresh the available themes repository (`ThemeRepository::updateRepository`).
    fn update_repository(&mut self);

    /// Informational message hook (`msg_Info`).
    fn log_info(&mut self, _msg: &str) {}

    /// Warning message hook (`msg_Warn`).
    fn log_warn(&mut self, _msg: &str) {}

    /// Error message hook (`msg_Err`).
    fn log_err(&mut self, _msg: &str) {}
}

/// Pure-Rust in-memory skins2 environment implementing `SkinChangeContext`.
#[derive(Debug, Default, Clone)]
pub struct Skins2Environment {
    active_theme: Option<SkinTheme>,
    available_skins: BTreeSet<String>,
    vout_saved: bool,
    vout_restored_with_keep: Option<bool>,
    quit_requested: bool,
    repository_updates: usize,
    logs: Vec<String>,
}

impl Skins2Environment {
    /// Create a fresh `Skins2Environment` with no active theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a valid skin file path that `load_theme` can successfully load.
    pub fn register_skin(&mut self, file: impl Into<String>) {
        self.available_skins.insert(file.into());
    }

    /// Install an initial active theme.
    pub fn set_active_theme(&mut self, theme: SkinTheme) {
        self.active_theme = Some(theme);
    }

    /// Borrow the currently active theme, if any.
    pub fn active_theme(&self) -> Option<&SkinTheme> {
        self.active_theme.as_ref()
    }

    /// Whether `VoutManager::saveVoutConfig` has been called.
    pub fn is_vout_saved(&self) -> bool {
        self.vout_saved
    }

    /// Last `keep_vouts` flag passed to `restore_vout_config`, if called.
    pub fn last_vout_restore_keep(&self) -> Option<bool> {
        self.vout_restored_with_keep
    }

    /// Whether `CmdQuit` was triggered due to unrecoverable theme load failure.
    pub fn is_quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// Number of times `ThemeRepository::updateRepository` was invoked.
    pub fn repository_updates(&self) -> usize {
        self.repository_updates
    }

    /// Recorded diagnostic log messages.
    pub fn logs(&self) -> &[String] {
        &self.logs
    }
}

impl SkinChangeContext for Skins2Environment {
    fn take_active_theme(&mut self) -> Option<SkinTheme> {
        self.active_theme.take()
    }

    fn restore_active_theme(&mut self, theme: SkinTheme) {
        self.active_theme = Some(theme);
    }

    fn restore_active_theme_visibility(&mut self) {
        if let Some(theme) = self.active_theme.as_mut() {
            theme.window_manager_mut().restore_visibility();
        }
    }

    fn save_vout_config(&mut self) {
        self.vout_saved = true;
    }

    fn restore_vout_config(&mut self, keep_vouts: bool) {
        self.vout_restored_with_keep = Some(keep_vouts);
    }

    fn load_theme(&mut self, file: &str) -> VlcResult<()> {
        if file.is_empty() {
            return Err(VlcError::InvalidArg("skin file path cannot be empty".into()));
        }
        if !self.available_skins.contains(file) {
            return Err(VlcError::NotFound(format!("skin file not found: {file}")));
        }
        let mut theme = SkinTheme::new(file);
        theme.window_manager_mut().set_window_visible("main", true);
        self.active_theme = Some(theme);
        Ok(())
    }

    fn quit(&mut self) -> VlcResult<()> {
        self.quit_requested = true;
        Ok(())
    }

    fn update_repository(&mut self) {
        self.repository_updates += 1;
    }

    fn log_info(&mut self, msg: &str) {
        self.logs.push(format!("INFO: {msg}"));
    }

    fn log_warn(&mut self, msg: &str) {
        self.logs.push(format!("WARN: {msg}"));
    }

    fn log_err(&mut self, msg: &str) {
        self.logs.push(format!("ERR: {msg}"));
    }
}

/// "Change Skin" command (`CmdChangeSkin` in `cmd_change_skin.hpp`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CmdChangeSkin {
    intf_id: IntfId,
    /// Skin file to load (`m_file`).
    m_file: String,
}

impl CmdChangeSkin {
    /// Construct a `CmdChangeSkin` without an explicit interface handle.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            intf_id: 0,
            m_file: file.into(),
        }
    }

    /// Construct a `CmdChangeSkin` bound to `pIntf` (`CmdChangeSkin(intf_thread_t *pIntf, const std::string &rFile)`).
    pub fn with_intf(intf_id: IntfId, file: impl Into<String>) -> Self {
        Self {
            intf_id,
            m_file: file.into(),
        }
    }

    /// Return the associated interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> IntfId {
        self.intf_id
    }

    /// Return the target skin file path (`m_file`).
    pub fn file(&self) -> &str {
        &self.m_file
    }

    /// Return `"change skin"` (`CmdChangeSkin::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_CHANGE_SKIN_TYPE
    }

    /// Execute `CmdChangeSkin::execute()` and report the resulting `SkinChangeOutcome`.
    pub fn execute_with_outcome(
        &self,
        ctx: &mut dyn SkinChangeContext,
    ) -> VlcResult<SkinChangeOutcome> {
        // Save the old theme to restore it in case of problem.
        let mut old_theme = ctx.take_active_theme();
        if let Some(theme) = old_theme.as_mut() {
            theme.window_manager_mut().save_visibility();
            theme.window_manager_mut().hide_all();
        }

        ctx.save_vout_config();

        let outcome = match ctx.load_theme(&self.m_file) {
            Ok(()) => {
                ctx.log_info(&format!("new theme successfully loaded ({})", self.m_file));
                drop(old_theme);
                ctx.restore_vout_config(true);
                Ok(SkinChangeOutcome::Loaded)
            }
            Err(err) => {
                if let Some(prev_theme) = old_theme {
                    ctx.log_warn(&format!(
                        "a problem occurred when loading the new theme ({err}), restoring the previous one"
                    ));
                    ctx.restore_active_theme(prev_theme);
                    ctx.restore_vout_config(false);
                    ctx.restore_active_theme_visibility();
                    Ok(SkinChangeOutcome::RestoredPrevious)
                } else {
                    ctx.log_err("cannot load the theme, aborting");
                    ctx.quit()?;
                    Err(err)
                }
            }
        };

        // Update the repository regardless of load outcome, matching upstream.
        ctx.update_repository();

        outcome
    }

    /// Execute `CmdChangeSkin::execute()` against `ctx`.
    pub fn execute(&self, ctx: &mut dyn SkinChangeContext) -> VlcResult<()> {
        self.execute_with_outcome(ctx).map(|_| ())
    }
}

impl CmdGeneric for CmdChangeSkin {
    fn execute(&mut self, ctx: &mut dyn SkinChangeContext) -> VlcResult<()> {
        CmdChangeSkin::execute(self, ctx)
    }

    fn get_type(&self) -> &'static str {
        CmdChangeSkin::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_and_constructors_match_upstream() {
        let cmd = CmdChangeSkin::with_intf(7, "skins/default.vlt");
        assert_eq!(cmd.intf_id(), 7);
        assert_eq!(cmd.file(), "skins/default.vlt");
        assert_eq!(cmd.get_type(), "change skin");

        let mut trait_obj: Box<dyn CmdGeneric> = Box::new(CmdChangeSkin::new("alt.vlt"));
        assert_eq!(trait_obj.get_type(), CMD_CHANGE_SKIN_TYPE);
        assert!(trait_obj.check_remove(&cmd));
        let mut env = Skins2Environment::new();
        env.register_skin("alt.vlt");
        trait_obj.execute(&mut env).unwrap();
        assert_eq!(env.active_theme().map(SkinTheme::file), Some("alt.vlt"));
    }

    #[test]
    fn execute_loads_new_skin_and_updates_repository() {
        let mut env = Skins2Environment::new();
        let mut old = SkinTheme::new("old.vlt");
        old.window_manager_mut().set_window_visible("main", true);
        env.set_active_theme(old);
        env.register_skin("new.vlt");

        let cmd = CmdChangeSkin::new("new.vlt");
        let outcome = cmd.execute_with_outcome(&mut env).unwrap();

        assert_eq!(outcome, SkinChangeOutcome::Loaded);
        assert!(env.is_vout_saved());
        assert_eq!(env.last_vout_restore_keep(), Some(true));
        assert_eq!(env.repository_updates(), 1);
        assert!(!env.is_quit_requested());
        assert_eq!(env.active_theme().map(SkinTheme::file), Some("new.vlt"));
        assert!(env.active_theme().unwrap().window_manager().is_window_visible("main"));
    }

    #[test]
    fn execute_restores_previous_theme_and_visibility_on_load_failure() {
        let mut env = Skins2Environment::new();
        let mut old = SkinTheme::new("old.vlt");
        old.window_manager_mut().set_window_visible("main", true);
        old.window_manager_mut().set_window_visible("playlist", false);
        env.set_active_theme(old);

        let cmd = CmdChangeSkin::new("missing.vlt");
        let outcome = cmd.execute_with_outcome(&mut env).unwrap();

        assert_eq!(outcome, SkinChangeOutcome::RestoredPrevious);
        assert_eq!(env.last_vout_restore_keep(), Some(false));
        assert_eq!(env.repository_updates(), 1);
        assert!(!env.is_quit_requested());
        let active = env.active_theme().unwrap();
        assert_eq!(active.file(), "old.vlt");
        assert!(active.window_manager().is_window_visible("main"));
        assert!(!active.window_manager().is_window_visible("playlist"));
    }

    #[test]
    fn execute_quits_when_load_fails_without_previous_theme() {
        let mut env = Skins2Environment::new();
        let cmd = CmdChangeSkin::new("");

        let err = cmd.execute_with_outcome(&mut env).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(env.is_quit_requested());
        assert_eq!(env.repository_updates(), 1);
        assert!(env.active_theme().is_none());
    }
}
