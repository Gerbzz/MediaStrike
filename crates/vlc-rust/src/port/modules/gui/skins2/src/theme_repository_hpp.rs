//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/theme_repository.hpp`.
//!
//! Original C++ header provenance:
//! - File: `modules/gui/skins2/src/theme_repository.hpp`
//! - Copyright (C) 2004 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Manages the repository of available VLC skins2 themes (`.vlt` / `.wsz`),
//! singleton lifecycle per interface instance, variable choice registration,
//! and skin-change dispatch callbacks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Interface variable name for selecting a loaded skin (`"intf-skins"`).
pub const INTF_SKINS_VAR: &str = "intf-skins";

/// Interface variable name for opening the interactive skin chooser (`"intf-skins-interactive"`).
pub const INTF_SKINS_INTERACTIVE_VAR: &str = "intf-skins-interactive";

/// Configuration variable storing the last used or requested skin path (`"skins2-last"`).
pub const SKINS2_LAST_VAR: &str = "skins2-last";

/// Canonical display name of the bundled fallback skin (`"Default"`).
pub const DEFAULT_SKIN_NAME: &str = "Default";

/// VLC skin archive extension (`.vlt`).
pub const SKIN_EXT_VLT: &str = ".vlt";

/// Winamp classic skin archive extension (`.wsz`).
pub const SKIN_EXT_WSZ: &str = ".wsz";

/// Command emitted when a skin variable callback fires (`changeSkin`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinAction {
    /// Corresponds to `CmdDlgChangeSkin` triggered by `"intf-skins-interactive"`.
    OpenDialog,
    /// Corresponds to `CmdChangeSkin` queued via `AsyncQueue` for `"intf-skins"`.
    ChangeSkin(String),
}

/// Pure-Rust port of `ThemeRepository` (`class ThemeRepository : public SkinObject`).
///
/// Tracks discovered skins in sorted order (`BTreeMap<String, String>`, matching
/// `std::map<std::string, std::string>`), maintains menu choice entries and
/// active selection state, and dispatches skin-change requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeRepository {
    /// Ordered map of normalized skin short names to full skin file paths (`m_skinsMap`).
    skins_map: BTreeMap<String, String>,
    /// Ordered list of `(display_name, path)` choices registered on `"intf-skins"`.
    choices: Vec<(String, String)>,
    /// Currently selected skin path (`"skins2-last"` / `"intf-skins"` value).
    current_skin: Option<String>,
    /// Whether variable callbacks (`"intf-skins"`, `"intf-skins-interactive"`) are active.
    callbacks_registered: bool,
    /// Queued skin actions produced by `change_skin`.
    pending_actions: Vec<SkinAction>,
}

impl ThemeRepository {
    /// Get or lazily initialize the singleton `ThemeRepository` for an interface slot.
    ///
    /// Mirrors `ThemeRepository::instance( intf_thread_t *pIntf )`.
    pub fn instance<'a>(
        slot: &'a mut Option<Self>,
        resource_paths: &[PathBuf],
        skins2_last: Option<&str>,
    ) -> VlcResult<&'a mut Self> {
        if slot.is_none() {
            *slot = Some(Self::create(resource_paths, skins2_last)?);
        }
        slot.as_mut()
            .ok_or_else(|| VlcError::Generic("failed to initialize ThemeRepository".into()))
    }

    /// Destroy the singleton `ThemeRepository` held in an interface slot.
    ///
    /// Mirrors `ThemeRepository::destroy( intf_thread_t *pIntf )`.
    pub fn destroy(slot: &mut Option<Self>) {
        *slot = None;
    }

    /// Construct a new `ThemeRepository` by scanning `resource_paths`, resolving
    /// `skins2_last` (falling back to `"Default"` when unavailable), and updating
    /// the repository choices.
    ///
    /// Mirrors `ThemeRepository::ThemeRepository( intf_thread_t *pIntf )`.
    pub fn create(resource_paths: &[PathBuf], skins2_last: Option<&str>) -> VlcResult<Self> {
        let mut repo = Self {
            skins_map: BTreeMap::new(),
            choices: Vec::new(),
            current_skin: None,
            callbacks_registered: false,
            pending_actions: Vec::new(),
        };

        for dir in resource_paths {
            let _ = repo.parse_directory(dir);
        }

        let mut default_path: Option<String> = None;
        for (name, path) in &repo.skins_map {
            repo.choices.push((name.clone(), path.clone()));
            if name == DEFAULT_SKIN_NAME {
                default_path = Some(path.clone());
            }
        }

        let requested = skins2_last.unwrap_or_default();
        let requested_exists = !requested.is_empty() && Path::new(requested).exists();
        let resolved = if !requested_exists {
            if let Some(def) = default_path {
                def
            } else {
                requested.to_string()
            }
        } else {
            requested.to_string()
        };

        if !resolved.is_empty() {
            repo.current_skin = Some(resolved.clone());
            repo.update_repository(Some(&resolved));
        } else {
            repo.update_repository(None);
        }

        repo.callbacks_registered = true;
        Ok(repo)
    }

    /// Update repository choices and current selection from `"skins2-last"`.
    ///
    /// Mirrors `ThemeRepository::updateRepository()`.
    pub fn update_repository(&mut self, skins2_last: Option<&str>) {
        let current = match skins2_last {
            Some(s) if !s.is_empty() => s.to_string(),
            Some(_) => return,
            None => match &self.current_skin {
                Some(s) if !s.is_empty() => s.clone(),
                _ => return,
            },
        };

        let already_present = self.skins_map.values().any(|path| path == &current);
        if !already_present {
            self.choices.push((current.clone(), current.clone()));
            self.skins_map.insert(current.clone(), current.clone());
        }

        self.current_skin = Some(current);
    }

    /// Scan `dir` for `.vlt` and `.wsz` skin files and insert them into `skins_map`.
    ///
    /// Mirrors `ThemeRepository::parseDirectory( const std::string &rDir )`.
    pub fn parse_directory(&mut self, dir: &Path) -> VlcResult<usize> {
        let entries = fs::read_dir(dir).map_err(|e| {
            VlcError::Io(format!("cannot open directory {}: {e}", dir.display()))
        })?;

        let mut added = 0usize;
        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();
            if let Some(shortname) = Self::skin_shortname_from_filename(&name) {
                let full_path = entry.path().to_string_lossy().into_owned();
                self.skins_map.insert(shortname, full_path);
                added += 1;
            }
        }
        Ok(added)
    }

    /// Handle `"intf-skins"` or `"intf-skins-interactive"` variable callback updates.
    ///
    /// Mirrors `ThemeRepository::changeSkin(...)`.
    pub fn change_skin(
        &mut self,
        variable: &str,
        _oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<SkinAction> {
        if variable == INTF_SKINS_INTERACTIVE_VAR {
            let action = SkinAction::OpenDialog;
            self.pending_actions.push(action.clone());
            Ok(action)
        } else if variable == INTF_SKINS_VAR {
            let path = match newval {
                VlcValue::String(s) => s.clone(),
                _ => return Err(VlcError::BadVar),
            };
            self.update_repository(Some(&path));
            let action = SkinAction::ChangeSkin(path);
            self.pending_actions.push(action.clone());
            Ok(action)
        } else {
            Err(VlcError::NoVar)
        }
    }

    /// Extract and normalize a skin short name from a file name ending in `.vlt` or `.wsz`.
    ///
    /// Upstream capitalizes the first character and lowercases the remainder.
    pub fn skin_shortname_from_filename(filename: &str) -> Option<String> {
        if filename.len() <= 4 {
            return None;
        }
        let split_idx = filename.len() - 4;
        if !filename.is_char_boundary(split_idx) {
            return None;
        }
        let (stem, ext) = filename.split_at(split_idx);
        if ext != SKIN_EXT_VLT && ext != SKIN_EXT_WSZ {
            return None;
        }
        Some(Self::format_skin_shortname(stem))
    }

    /// Normalize a skin stem (`"DEFAULT"` -> `"Default"`, `"mySkin"` -> `"Myskin"`).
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

    /// Read-only view of discovered skins (`shortname -> path`).
    pub fn skins(&self) -> &BTreeMap<String, String> {
        &self.skins_map
    }

    /// Read-only view of registered `(label, path)` menu choices.
    pub fn choices(&self) -> &[(String, String)] {
        &self.choices
    }

    /// Currently active skin path, if any.
    pub fn current_skin(&self) -> Option<&str> {
        self.current_skin.as_deref()
    }

    /// Path of the `"Default"` skin if discovered in `skins_map`.
    pub fn default_skin_path(&self) -> Option<&str> {
        self.skins_map.get(DEFAULT_SKIN_NAME).map(String::as_str)
    }

    /// Whether variable callbacks are registered.
    pub fn callbacks_registered(&self) -> bool {
        self.callbacks_registered
    }

    /// Queued actions emitted by `change_skin`.
    pub fn pending_actions(&self) -> &[SkinAction] {
        &self.pending_actions
    }

    /// Drain and return queued actions emitted by `change_skin`.
    pub fn take_pending_actions(&mut self) -> Vec<SkinAction> {
        std::mem::take(&mut self.pending_actions)
    }
}

impl Drop for ThemeRepository {
    fn drop(&mut self) {
        self.skins_map.clear();
        self.choices.clear();
        self.callbacks_registered = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_theme_repo_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn shortname_normalization_matches_upstream() {
        assert_eq!(
            ThemeRepository::skin_shortname_from_filename("default.vlt"),
            Some("Default".to_string())
        );
        assert_eq!(
            ThemeRepository::skin_shortname_from_filename("MY_SKIN.wsz"),
            Some("My_skin".to_string())
        );
        assert_eq!(ThemeRepository::skin_shortname_from_filename(".vlt"), None);
        assert_eq!(
            ThemeRepository::skin_shortname_from_filename("readme.txt"),
            None
        );
        assert_eq!(
            ThemeRepository::skin_shortname_from_filename("UPPER.VLT"),
            None
        );
    }

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let dir = make_temp_dir("lifecycle");
        let default_file = dir.join("default.vlt");
        let custom_file = dir.join("nightMode.wsz");
        fs::write(&default_file, b"vlt").expect("write default.vlt");
        fs::write(&custom_file, b"wsz").expect("write nightMode.wsz");
        fs::write(dir.join("ignored.zip"), b"zip").expect("write ignored.zip");

        let mut slot: Option<ThemeRepository> = None;
        let paths = vec![dir.clone()];

        {
            let repo = ThemeRepository::instance(&mut slot, &paths, Some("/nonexistent/skin.vlt"))
                .expect("instance creation");
            assert!(repo.callbacks_registered());
            assert_eq!(repo.skins().len(), 2);
            assert_eq!(
                repo.default_skin_path(),
                Some(default_file.to_string_lossy().as_ref())
            );
            assert_eq!(
                repo.current_skin(),
                Some(default_file.to_string_lossy().as_ref())
            );
            assert_eq!(repo.choices().len(), 2);
        }

        ThemeRepository::destroy(&mut slot);
        assert!(slot.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_repository_and_change_skin_dispatch() {
        let dir = make_temp_dir("dispatch");
        let default_file = dir.join("default.vlt");
        fs::write(&default_file, b"vlt").expect("write default.vlt");

        let mut repo = ThemeRepository::create(&[dir.clone()], None).expect("create repo");
        assert_eq!(
            repo.change_skin(INTF_SKINS_INTERACTIVE_VAR, &VlcValue::Void, &VlcValue::Void),
            Ok(SkinAction::OpenDialog)
        );

        let custom_path = "/custom/themes/obsidian.vlt".to_string();
        assert_eq!(
            repo.change_skin(
                INTF_SKINS_VAR,
                &VlcValue::Void,
                &VlcValue::String(custom_path.clone()),
            ),
            Ok(SkinAction::ChangeSkin(custom_path.clone()))
        );
        assert_eq!(repo.current_skin(), Some(custom_path.as_str()));
        assert_eq!(repo.skins().get(&custom_path), Some(&custom_path));

        assert_eq!(
            repo.change_skin(INTF_SKINS_VAR, &VlcValue::Void, &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            repo.change_skin("unknown-var", &VlcValue::Void, &VlcValue::Void),
            Err(VlcError::NoVar)
        );
        assert_eq!(repo.take_pending_actions().len(), 2);
        assert!(repo.pending_actions().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
