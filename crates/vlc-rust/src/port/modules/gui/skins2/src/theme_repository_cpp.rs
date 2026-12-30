//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme_repository.cpp`
//! (along with class definitions from `theme_repository.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2004 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - Licensed under GPL-2.0-or-later (compatible with VLC skins2 upstream).

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use crate::prelude::*;

/// Variable name holding the list of discovered skins and current selection.
pub const VAR_INTF_SKINS: &str = "intf-skins";
/// Variable name used as a command trigger to open the interactive skin dialog.
pub const VAR_INTF_SKINS_INTERACTIVE: &str = "intf-skins-interactive";
/// Configuration key storing the last active or requested skin path.
pub const CONFIG_SKINS2_LAST: &str = "skins2-last";

/// Display label for `VAR_INTF_SKINS`.
pub const TEXT_SELECT_SKIN: &str = "Select skin";
/// Display label for `VAR_INTF_SKINS_INTERACTIVE`.
pub const TEXT_OPEN_SKIN: &str = "Open skin...";
/// Canonical key name for the default skin entry.
pub const DEFAULT_SKIN_NAME: &str = "Default";

/// Supported skin archive extensions (exact 4-byte suffix match per upstream).
pub const SKIN_EXTENSIONS: [&str; 2] = [".vlt", ".wsz"];

/// Variable type flags mirroring `VLC_VAR_*` used by `ThemeRepository`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SkinVarType {
    Void,
    String,
}

/// Choice entry registered on a VLC list/menu variable.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinVarChoice {
    pub value: String,
    pub label: String,
}

/// Variable record stored inside [`SkinIntfState`].
#[derive(Debug, Clone, PartialEq)]
pub struct SkinVariable {
    pub var_type: SkinVarType,
    pub is_command: bool,
    pub text: Option<String>,
    pub value: VlcValue,
    pub choices: Vec<SkinVarChoice>,
    pub callbacks_registered: usize,
}

impl SkinVariable {
    fn new(var_type: SkinVarType, is_command: bool) -> Self {
        let value = match var_type {
            SkinVarType::Void => VlcValue::Void,
            SkinVarType::String => VlcValue::String(String::new()),
        };
        Self {
            var_type,
            is_command,
            text: None,
            value,
            choices: Vec::new(),
            callbacks_registered: 0,
        }
    }
}

/// Operations corresponding to `var_Change` actions in `theme_repository.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VarChangeAction {
    SetText(String),
    AddChoice { value: String, label: String },
    SetValue(String),
}

/// Commands dispatched by [`ThemeRepository::change_skin`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinCommand {
    /// Immediate dialog trigger (`CmdDlgChangeSkin::execute()`).
    DlgChangeSkin,
    /// Asynchronous skin change request (`CmdChangeSkin` pushed to `AsyncQueue`).
    ChangeSkin(String),
}

/// Abstract environment host providing OS paths, directory entries, config,
/// variable storage, and command queues for [`ThemeRepository`].
pub trait ThemeEnvironment {
    /// Equivalent to `OSFactory::getResourcePath()`.
    fn resource_paths(&self) -> Vec<String>;

    /// Equivalent to `OSFactory::getDirSeparator()`.
    fn dir_separator(&self) -> &str;

    /// Equivalent to `vlc_opendir` / `vlc_readdir` / `vlc_closedir`.
    fn read_dir_entries(&self, dir: &str) -> VlcResult<Vec<String>>;

    /// Equivalent to `!vlc_stat(path, &stat)`.
    fn path_exists(&self, path: &str) -> bool;

    /// Equivalent to `var_Create`.
    fn var_create(&mut self, name: &str, var_type: SkinVarType, is_command: bool);

    /// Equivalent to `var_Destroy`.
    fn var_destroy(&mut self, name: &str);

    /// Equivalent to `var_Change`.
    fn var_change(&mut self, name: &str, action: VarChangeAction) -> VlcResult<()>;

    /// Equivalent to `var_AddCallback` (tracks callback attachment on `name`).
    fn var_add_callback(&mut self, name: &str) -> VlcResult<()>;

    /// Equivalent to `var_DelCallback`.
    fn var_del_callback(&mut self, name: &str) -> VlcResult<()>;

    /// Equivalent to `var_InheritString`.
    fn var_inherit_string(&self, name: &str) -> Option<String>;

    /// Equivalent to `config_GetPsz`.
    fn config_get_psz(&self, name: &str) -> Option<String>;

    /// Equivalent to `config_PutPsz`.
    fn config_put_psz(&mut self, name: &str, value: &str);

    /// Equivalent to `CmdDlgChangeSkin::execute()`.
    fn execute_dialog_change_skin(&mut self);

    /// Equivalent to `AsyncQueue::push(CmdChangeSkin)`.
    fn push_async_command(&mut self, cmd: SkinCommand);

    /// Equivalent to `msg_Dbg`.
    fn log_debug(&mut self, msg: String);
}

/// Self-contained in-memory / optional-filesystem [`ThemeEnvironment`] implementation
/// corresponding to the VLC interface thread state (`intf_thread_t` / `OSFactory` / `AsyncQueue`).
#[derive(Debug, Clone)]
pub struct SkinIntfState {
    pub resource_paths: Vec<String>,
    pub dir_separator: String,
    pub virtual_dirs: BTreeMap<String, Vec<String>>,
    pub virtual_existing_paths: Vec<String>,
    pub use_host_fs: bool,
    pub variables: BTreeMap<String, SkinVariable>,
    pub config: BTreeMap<String, String>,
    pub executed_commands: Vec<SkinCommand>,
    pub async_queue: VecDeque<SkinCommand>,
    pub debug_logs: Vec<String>,
}

impl Default for SkinIntfState {
    fn default() -> Self {
        Self::new()
    }
}

impl SkinIntfState {
    /// Creates an isolated in-memory interface state (does not touch host filesystem).
    pub fn new() -> Self {
        let sep = if cfg!(windows) { "\\" } else { "/" }.to_string();
        Self {
            resource_paths: Vec::new(),
            dir_separator: sep,
            virtual_dirs: BTreeMap::new(),
            virtual_existing_paths: Vec::new(),
            use_host_fs: false,
            variables: BTreeMap::new(),
            config: BTreeMap::new(),
            executed_commands: Vec::new(),
            async_queue: VecDeque::new(),
            debug_logs: Vec::new(),
        }
    }

    /// Creates an interface state backed by the real host filesystem for `read_dir` and `stat`.
    pub fn with_host_fs() -> Self {
        let mut s = Self::new();
        s.use_host_fs = true;
        s
    }
}

impl ThemeEnvironment for SkinIntfState {
    fn resource_paths(&self) -> Vec<String> {
        self.resource_paths.clone()
    }

    fn dir_separator(&self) -> &str {
        &self.dir_separator
    }

    fn read_dir_entries(&self, dir: &str) -> VlcResult<Vec<String>> {
        if let Some(entries) = self.virtual_dirs.get(dir) {
            return Ok(entries.clone());
        }
        if !self.use_host_fs {
            return Err(VlcError::NotFound(format!("cannot open directory {dir}")));
        }
        let read_dir = std::fs::read_dir(dir)
            .map_err(|e| VlcError::Io(format!("cannot open directory {dir}: {e}")))?;
        let mut entries = Vec::new();
        for entry in read_dir.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                entries.push(name.to_owned());
            }
        }
        Ok(entries)
    }

    fn path_exists(&self, path: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        if self.virtual_existing_paths.iter().any(|p| p == path) {
            return true;
        }
        if self.use_host_fs {
            return Path::new(path).exists();
        }
        false
    }

    fn var_create(&mut self, name: &str, var_type: SkinVarType, is_command: bool) {
        self.variables
            .entry(name.to_owned())
            .or_insert_with(|| SkinVariable::new(var_type, is_command));
    }

    fn var_destroy(&mut self, name: &str) {
        self.variables.remove(name);
    }

    fn var_change(&mut self, name: &str, action: VarChangeAction) -> VlcResult<()> {
        let var = self.variables.get_mut(name).ok_or(VlcError::NoVar)?;
        match action {
            VarChangeAction::SetText(text) => {
                var.text = Some(text);
            }
            VarChangeAction::AddChoice { value, label } => {
                var.choices.push(SkinVarChoice { value, label });
            }
            VarChangeAction::SetValue(val) => {
                var.value = VlcValue::String(val);
            }
        }
        Ok(())
    }

    fn var_add_callback(&mut self, name: &str) -> VlcResult<()> {
        let var = self.variables.get_mut(name).ok_or(VlcError::NoVar)?;
        var.callbacks_registered += 1;
        Ok(())
    }

    fn var_del_callback(&mut self, name: &str) -> VlcResult<()> {
        let var = self.variables.get_mut(name).ok_or(VlcError::NoVar)?;
        var.callbacks_registered = var.callbacks_registered.saturating_sub(1);
        Ok(())
    }

    fn var_inherit_string(&self, name: &str) -> Option<String> {
        if let Some(var) = self.variables.get(name) {
            if let VlcValue::String(ref s) = var.value {
                return Some(s.clone());
            }
        }
        self.config.get(name).cloned()
    }

    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.config.get(name).cloned()
    }

    fn config_put_psz(&mut self, name: &str, value: &str) {
        self.config.insert(name.to_owned(), value.to_owned());
    }

    fn execute_dialog_change_skin(&mut self) {
        self.executed_commands.push(SkinCommand::DlgChangeSkin);
    }

    fn push_async_command(&mut self, cmd: SkinCommand) {
        self.async_queue.push_back(cmd);
    }

    fn log_debug(&mut self, msg: String) {
        self.debug_logs.push(msg);
    }
}

/// Formats a skin short name from a filename stem using VLC's exact ASCII
/// capitalization rule: first character uppercase, remaining characters lowercase.
pub fn format_skin_shortname(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len());
    for (idx, ch) in stem.chars().enumerate() {
        if idx == 0 {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

/// Checks whether a filename has a valid skin extension (`.vlt` or `.wsz`)
/// and a non-empty stem (`name.len() > 4`), returning the formatted short name.
pub fn extract_skin_shortname(filename: &str) -> Option<String> {
    if filename.len() <= 4 {
        return None;
    }
    let split_idx = filename.len() - 4;
    if !filename.is_char_boundary(split_idx) {
        return None;
    }
    let (stem, ext) = filename.split_at(split_idx);
    if SKIN_EXTENSIONS.contains(&ext) {
        Some(format_skin_shortname(stem))
    } else {
        None
    }
}

/// Singleton-managed repository of available skins2 themes.
///
/// Direct Rust translation of `class ThemeRepository` in
/// `modules/gui/skins2/src/theme_repository.hpp` / `.cpp`.
#[derive(Debug, Clone, Default)]
pub struct ThemeRepository {
    /// Ordered map of `display_name -> full_path` (`m_skinsMap`).
    skins_map: BTreeMap<String, String>,
    /// Tracks whether `shutdown` has already cleaned up variables/callbacks.
    destroyed: bool,
}

/// Holds the singleton instance slot on `intf_sys_t` (`p_repository`).
#[derive(Debug, Default)]
pub struct ThemeRepositorySlot {
    repository: Option<ThemeRepository>,
}

impl ThemeRepositorySlot {
    pub fn new() -> Self {
        Self { repository: None }
    }

    /// Equivalent to `ThemeRepository::instance(intf_thread_t *pIntf)`.
    pub fn instance<E: ThemeEnvironment>(&mut self, env: &mut E) -> &mut ThemeRepository {
        if self.repository.is_none() {
            self.repository = Some(ThemeRepository::new(env));
        }
        self.repository.as_mut().expect("repository initialized")
    }

    /// Equivalent to `ThemeRepository::destroy(intf_thread_t *pIntf)`.
    pub fn destroy<E: ThemeEnvironment>(&mut self, env: &mut E) {
        if let Some(mut repo) = self.repository.take() {
            repo.shutdown(env);
        }
    }

    /// Returns an immutable reference if instantiated.
    pub fn get(&self) -> Option<&ThemeRepository> {
        self.repository.as_ref()
    }
}

impl ThemeRepository {
    /// Constructs and initializes a `ThemeRepository` against `env`,
    /// mirroring `ThemeRepository::ThemeRepository(intf_thread_t *pIntf)`.
    pub fn new<E: ThemeEnvironment>(env: &mut E) -> Self {
        let mut repo = Self {
            skins_map: BTreeMap::new(),
            destroyed: false,
        };

        // Create a variable to add items in popup menu
        env.var_create(VAR_INTF_SKINS, SkinVarType::String, true);
        let _ = env.var_change(
            VAR_INTF_SKINS,
            VarChangeAction::SetText(TEXT_SELECT_SKIN.to_owned()),
        );

        // Scan vlt/wsz files in the resource path
        for dir in env.resource_paths() {
            repo.parse_directory(env, &dir);
        }

        // Retrieve skins from skins directories and locate default skin
        let mut default_path: Option<String> = None;
        for (name, path) in &repo.skins_map {
            let _ = env.var_change(
                VAR_INTF_SKINS,
                VarChangeAction::AddChoice {
                    value: path.clone(),
                    label: name.clone(),
                },
            );
            if name == DEFAULT_SKIN_NAME {
                default_path = Some(path.clone());
            }
        }

        // Retrieve last skin stored or skin requested by user
        let mut current = env
            .var_inherit_string(CONFIG_SKINS2_LAST)
            .unwrap_or_default();

        // Check if skin exists
        let exists = env.path_exists(&current);
        env.log_debug(format!(
            "requested skins {current} is {} accessible",
            if exists { "" } else { "NOT" }
        ));

        // Set the default skin if given skin is not accessible
        if !exists {
            if let Some(def) = default_path {
                current = def;
            }
        }

        // Save this valid skin for reuse
        env.config_put_psz(CONFIG_SKINS2_LAST, &current);

        // Update repository
        repo.update_repository(env);

        // Set the callback for skin selection
        let _ = env.var_add_callback(VAR_INTF_SKINS);

        // Variable for opening a dialog box to change skins
        env.var_create(VAR_INTF_SKINS_INTERACTIVE, SkinVarType::Void, true);
        let _ = env.var_change(
            VAR_INTF_SKINS_INTERACTIVE,
            VarChangeAction::SetText(TEXT_OPEN_SKIN.to_owned()),
        );

        // Set the callback for interactive dialog
        let _ = env.var_add_callback(VAR_INTF_SKINS_INTERACTIVE);

        repo
    }

    /// Mirrors `ThemeRepository::~ThemeRepository()`.
    pub fn shutdown<E: ThemeEnvironment>(&mut self, env: &mut E) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        self.skins_map.clear();

        let _ = env.var_del_callback(VAR_INTF_SKINS);
        let _ = env.var_del_callback(VAR_INTF_SKINS_INTERACTIVE);

        env.var_destroy(VAR_INTF_SKINS);
        env.var_destroy(VAR_INTF_SKINS_INTERACTIVE);
    }

    /// Returns read-only view of discovered skins (`shortname -> path`).
    pub fn skins_map(&self) -> &BTreeMap<String, String> {
        &self.skins_map
    }

    /// Looks for `.vlt` and `.wsz` themes in `dir` and populates `skins_map`,
    /// mirroring `ThemeRepository::parseDirectory`.
    pub fn parse_directory<E: ThemeEnvironment>(&mut self, env: &mut E, dir: &str) {
        let sep = env.dir_separator().to_owned();
        let entries = match env.read_dir_entries(dir) {
            Ok(list) => list,
            Err(_) => {
                env.log_debug(format!("cannot open directory {dir}"));
                return;
            }
        };

        for name in entries {
            if let Some(shortname) = extract_skin_shortname(&name) {
                let path = format!("{dir}{sep}{name}");
                env.log_debug(format!("found skin {path}"));
                self.skins_map.insert(shortname, path);
            }
        }
    }

    /// Callback for menu item selection, mirroring `ThemeRepository::changeSkin`.
    pub fn change_skin<E: ThemeEnvironment>(
        &self,
        env: &mut E,
        variable: &str,
        _oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        if variable == VAR_INTF_SKINS_INTERACTIVE {
            env.execute_dialog_change_skin();
        } else if variable == VAR_INTF_SKINS {
            let skin_path = match newval {
                VlcValue::String(s) => s.clone(),
                _ => return Err(VlcError::BadVar),
            };
            env.push_async_command(SkinCommand::ChangeSkin(skin_path));
        }
        Ok(())
    }

    /// Synchronizes the repository map and variable choices with `skins2-last`,
    /// mirroring `ThemeRepository::updateRepository`.
    pub fn update_repository<E: ThemeEnvironment>(&mut self, env: &mut E) {
        let Some(current) = env.config_get_psz(CONFIG_SKINS2_LAST) else {
            return;
        };

        let already_present = self.skins_map.values().any(|p| p == &current);
        if !already_present {
            let _ = env.var_change(
                VAR_INTF_SKINS,
                VarChangeAction::AddChoice {
                    value: current.clone(),
                    label: current.clone(),
                },
            );
            self.skins_map.insert(current.clone(), current.clone());
        }

        // Mark this current skin as selected/checked in list
        let _ = env.var_change(VAR_INTF_SKINS, VarChangeAction::SetValue(current));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortname_extraction_and_casing_rules() {
        assert_eq!(extract_skin_shortname("default.vlt"), Some("Default".to_owned()));
        assert_eq!(extract_skin_shortname("WINAMP_SKIN.wsz"), Some("Winamp_skin".to_owned()));
        assert_eq!(extract_skin_shortname(".vlt"), None);
        assert_eq!(extract_skin_shortname("readme.txt"), None);
        assert_eq!(extract_skin_shortname("ab"), None);
    }

    #[test]
    fn singleton_discovery_falls_back_to_default_when_last_missing() {
        let mut env = SkinIntfState::new();
        env.dir_separator = "/".to_owned();
        env.resource_paths = vec!["/usr/share/vlc/skins2".to_owned()];
        env.virtual_dirs.insert(
            "/usr/share/vlc/skins2".to_owned(),
            vec![
                "default.vlt".to_owned(),
                "MY_THEME.wsz".to_owned(),
                "ignore.png".to_owned(),
            ],
        );
        env.config_put_psz(CONFIG_SKINS2_LAST, "/nonexistent/custom.vlt");

        let mut slot = ThemeRepositorySlot::new();
        let default_path = "/usr/share/vlc/skins2/default.vlt";
        {
            let repo = slot.instance(&mut env);
            assert_eq!(repo.skins_map().get("Default").map(String::as_str), Some(default_path));
            assert_eq!(
                repo.skins_map().get("My_theme").map(String::as_str),
                Some("/usr/share/vlc/skins2/MY_THEME.wsz")
            );
            assert_eq!(repo.skins_map().len(), 2);
        }

        assert_eq!(env.config_get_psz(CONFIG_SKINS2_LAST).as_deref(), Some(default_path));
        let var = env.variables.get(VAR_INTF_SKINS).expect("intf-skins created");
        assert_eq!(var.value, VlcValue::String(default_path.to_owned()));
        assert_eq!(var.callbacks_registered, 1);

        slot.destroy(&mut env);
        assert!(slot.get().is_none());
        assert!(!env.variables.contains_key(VAR_INTF_SKINS));
        assert!(!env.variables.contains_key(VAR_INTF_SKINS_INTERACTIVE));
    }

    #[test]
    fn update_repository_registers_custom_skin_and_selects_it() {
        let mut env = SkinIntfState::new();
        env.dir_separator = "/".to_owned();
        env.resource_paths = vec!["/skins".to_owned()];
        env.virtual_dirs.insert("/skins".to_owned(), vec!["default.vlt".to_owned()]);

        let mut repo = ThemeRepository::new(&mut env);
        let custom = "/tmp/custom_skin.vlt";
        env.config_put_psz(CONFIG_SKINS2_LAST, custom);
        repo.update_repository(&mut env);

        assert_eq!(repo.skins_map().get(custom).map(String::as_str), Some(custom));
        let var = env.variables.get(VAR_INTF_SKINS).unwrap();
        assert_eq!(var.value, VlcValue::String(custom.to_owned()));
        assert!(var.choices.iter().any(|c| c.value == custom && c.label == custom));
    }

    #[test]
    fn change_skin_routes_interactive_and_async_commands() {
        let mut env = SkinIntfState::new();
        let repo = ThemeRepository::new(&mut env);

        repo.change_skin(
            &mut env,
            VAR_INTF_SKINS_INTERACTIVE,
            &VlcValue::Void,
            &VlcValue::Void,
        )
        .unwrap();
        assert_eq!(env.executed_commands, vec![SkinCommand::DlgChangeSkin]);

        repo.change_skin(
            &mut env,
            VAR_INTF_SKINS,
            &VlcValue::String(String::new()),
            &VlcValue::String("/skins/new.vlt".to_owned()),
        )
        .unwrap();
        assert_eq!(
            env.async_queue.pop_front(),
            Some(SkinCommand::ChangeSkin("/skins/new.vlt".to_owned()))
        );
    }
}
