//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain+OldPrefs.h`
//! (originally titled `intf-prefs.h`).
//!
//! Copyright (C) 2001-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (`GPL-2.0-or-later`).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Current macOS preferences schema version (`kCurrentPreferencesVersion`).
pub const CURRENT_PREFERENCES_VERSION: i32 = 4;

/// User-defaults key storing the persisted preferences schema version (`kVLCPreferencesVersion`).
pub const VLC_PREFERENCES_VERSION_KEY: &str = "VLCPreferencesVersion";

/// Legacy Sparkle feed URL key removed during preferences migration.
pub const LEGACY_SPARKLE_FEED_URL_KEY: &str = "SUFeedURL";

/// Legacy preferences directory name for the bundle identifier (`org.videolan.vlc`).
pub const LEGACY_PREFS_DIR_BUNDLE_ID: &str = "org.videolan.vlc";

/// Legacy preferences directory name (`VLC`).
pub const LEGACY_PREFS_DIR_VLC: &str = "VLC";

/// Decision chosen when prompting the user about pre-versioned legacy preference files.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LegacyCleanupPromptAction {
    /// Move legacy preference directories to Trash, reset defaults, and relaunch.
    #[default]
    MoveToTrashAndRelaunch,
    /// Keep legacy files on disk and stamp the current preferences version.
    Ignore,
}

/// Outcome returned by [`VlcMainOldPrefs::migrate_old_preferences`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OldPrefsMigrationOutcome {
    /// Stored version is already at or above [`CURRENT_PREFERENCES_VERSION`].
    AlreadyCurrent,
    /// Migrated from preferences version 1 (interface settings fixup + config save + relaunch).
    MigratedFromV1,
    /// Migrated from preferences version 2 (user defaults reset + relaunch).
    ResetFromV2,
    /// Migrated from preferences version 3 (RTL sync + filter config reset + relaunch).
    MigratedFromV3,
    /// Handled unversioned / unknown legacy preferences via user prompt.
    PromptedLegacyCleanup {
        /// Whether legacy preference locations were moved to Trash and a relaunch scheduled.
        trashed_legacy_files: bool,
    },
}

/// Rust trait mirroring the Objective-C `@interface VLCMain (OldPrefs)` category.
pub trait VlcMainOldPrefs {
    /// Clears persistent user defaults and re-registers [`CURRENT_PREFERENCES_VERSION`].
    ///
    /// Mirrors `-[VLCMain(OldPrefs) resetAndReinitializeUserDefaults]`.
    fn reset_and_reinitialize_user_defaults(&mut self) -> VlcResult<()>;

    /// Migrates older macOS preference schemas (versions 1..3 or legacy files) to the
    /// current schema version.
    ///
    /// Mirrors `-[VLCMain(OldPrefs) migrateOldPreferences]`.
    fn migrate_old_preferences(&mut self) -> VlcResult<OldPrefsMigrationOutcome>;

    /// Resets both libvlc configuration and macOS user defaults, then requests relaunch.
    ///
    /// Mirrors `-[VLCMain(OldPrefs) resetPreferences]`.
    fn reset_preferences(&mut self) -> VlcResult<()>;
}

/// Self-contained preferences state controller implementing [`VlcMainOldPrefs`].
#[derive(Debug, Clone, PartialEq)]
pub struct OldPrefsController {
    user_defaults: BTreeMap<String, VlcValue>,
    vlc_config: BTreeMap<String, VlcValue>,
    legacy_prompt_action: LegacyCleanupPromptAction,
    fix_intf_settings_succeeds: bool,
    preferences_dir: Option<String>,
    relaunch_requested_count: u32,
    config_save_count: u32,
    rtl_settings_updated_count: u32,
    recycled_paths: Vec<String>,
}

impl Default for OldPrefsController {
    fn default() -> Self {
        let mut user_defaults = BTreeMap::new();
        user_defaults.insert(
            VLC_PREFERENCES_VERSION_KEY.to_string(),
            VlcValue::Int(i64::from(CURRENT_PREFERENCES_VERSION)),
        );
        Self {
            user_defaults,
            vlc_config: BTreeMap::new(),
            legacy_prompt_action: LegacyCleanupPromptAction::MoveToTrashAndRelaunch,
            fix_intf_settings_succeeds: true,
            preferences_dir: Some("Preferences".to_string()),
            relaunch_requested_count: 0,
            config_save_count: 0,
            rtl_settings_updated_count: 0,
            recycled_paths: Vec::new(),
        }
    }
}

impl OldPrefsController {
    /// Creates a new controller initialized with [`CURRENT_PREFERENCES_VERSION`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the stored preferences version in user defaults.
    pub fn set_preferences_version(&mut self, version: i32) {
        self.user_defaults.insert(
            VLC_PREFERENCES_VERSION_KEY.to_string(),
            VlcValue::Int(i64::from(version)),
        );
    }

    /// Returns the stored preferences version from user defaults, or `0` if missing/non-integer.
    pub fn preferences_version(&self) -> i32 {
        match self.user_defaults.get(VLC_PREFERENCES_VERSION_KEY) {
            Some(VlcValue::Int(v)) => i32::try_from(*v).unwrap_or(0),
            _ => 0,
        }
    }

    /// Inserts or updates a user-defaults entry.
    pub fn set_user_default(&mut self, key: impl Into<String>, value: VlcValue) {
        self.user_defaults.insert(key.into(), value);
    }

    /// Reads a user-defaults entry by key.
    pub fn user_default(&self, key: &str) -> Option<&VlcValue> {
        self.user_defaults.get(key)
    }

    /// Inserts or updates a libvlc configuration entry.
    pub fn set_vlc_config(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vlc_config.insert(key.into(), value);
    }

    /// Reads a libvlc configuration entry by key.
    pub fn vlc_config(&self, key: &str) -> Option<&VlcValue> {
        self.vlc_config.get(key)
    }

    /// Configures how legacy unversioned preference prompts respond during migration.
    pub fn set_legacy_prompt_action(&mut self, action: LegacyCleanupPromptAction) {
        self.legacy_prompt_action = action;
    }

    /// Configures whether the v1 `fixIntfSettings` migration step succeeds.
    pub fn set_fix_intf_settings_succeeds(&mut self, succeeds: bool) {
        self.fix_intf_settings_succeeds = succeeds;
    }

    /// Sets or clears the simulated user `Preferences` directory path.
    pub fn set_preferences_dir(&mut self, dir: Option<String>) {
        self.preferences_dir = dir;
    }

    /// Number of times a relaunch was requested.
    pub fn relaunch_requested_count(&self) -> u32 {
        self.relaunch_requested_count
    }

    /// Number of times `config_SaveConfigFile` was invoked.
    pub fn config_save_count(&self) -> u32 {
        self.config_save_count
    }

    /// Number of times RTL language settings were synchronized.
    pub fn rtl_settings_updated_count(&self) -> u32 {
        self.rtl_settings_updated_count
    }

    /// Legacy preference paths scheduled to be recycled to Trash.
    pub fn recycled_paths(&self) -> &[String] {
        &self.recycled_paths
    }

    fn save_config_file(&mut self) {
        self.config_save_count = self.config_save_count.saturating_add(1);
    }

    fn request_relaunch(&mut self) {
        self.relaunch_requested_count = self.relaunch_requested_count.saturating_add(1);
    }
}

impl VlcMainOldPrefs for OldPrefsController {
    fn reset_and_reinitialize_user_defaults(&mut self) -> VlcResult<()> {
        self.user_defaults.clear();
        self.user_defaults.insert(
            VLC_PREFERENCES_VERSION_KEY.to_string(),
            VlcValue::Int(i64::from(CURRENT_PREFERENCES_VERSION)),
        );
        Ok(())
    }

    fn migrate_old_preferences(&mut self) -> VlcResult<OldPrefsMigrationOutcome> {
        let version = self.preferences_version();

        // Always strip legacy Sparkle feed override so Info.plist governs updates.
        self.user_defaults.remove(LEGACY_SPARKLE_FEED_URL_KEY);

        // Explicitly persist the observed version before migration checks.
        self.set_preferences_version(version);
        if version >= CURRENT_PREFERENCES_VERSION {
            return Ok(OldPrefsMigrationOutcome::AlreadyCurrent);
        }

        match version {
            1 => {
                self.set_preferences_version(CURRENT_PREFERENCES_VERSION);
                if !self.fix_intf_settings_succeeds {
                    return Err(VlcError::Generic(
                        "failed to fix legacy v1 interface settings".to_string(),
                    ));
                }
                self.save_config_file();
                self.request_relaunch();
                Ok(OldPrefsMigrationOutcome::MigratedFromV1)
            }
            2 => {
                self.reset_and_reinitialize_user_defaults()?;
                self.request_relaunch();
                Ok(OldPrefsMigrationOutcome::ResetFromV2)
            }
            3 => {
                self.set_preferences_version(CURRENT_PREFERENCES_VERSION);
                self.rtl_settings_updated_count =
                    self.rtl_settings_updated_count.saturating_add(1);
                self.vlc_config
                    .insert("audio-filter".to_string(), VlcValue::String(String::new()));
                self.vlc_config
                    .insert("video-filter".to_string(), VlcValue::String(String::new()));
                self.save_config_file();
                self.request_relaunch();
                Ok(OldPrefsMigrationOutcome::MigratedFromV3)
            }
            _ => {
                let Some(prefs_dir) = self.preferences_dir.clone() else {
                    return Err(VlcError::NotFound(
                        "macOS Preferences directory unavailable".to_string(),
                    ));
                };

                if self.legacy_prompt_action != LegacyCleanupPromptAction::MoveToTrashAndRelaunch {
                    self.set_preferences_version(CURRENT_PREFERENCES_VERSION);
                    return Ok(OldPrefsMigrationOutcome::PromptedLegacyCleanup {
                        trashed_legacy_files: false,
                    });
                }

                let sep = if prefs_dir.ends_with('/') || prefs_dir.ends_with('\\') {
                    ""
                } else {
                    "/"
                };
                self.recycled_paths
                    .push(format!("{prefs_dir}{sep}{LEGACY_PREFS_DIR_BUNDLE_ID}"));
                self.recycled_paths
                    .push(format!("{prefs_dir}{sep}{LEGACY_PREFS_DIR_VLC}"));

                self.reset_and_reinitialize_user_defaults()?;
                self.request_relaunch();
                Ok(OldPrefsMigrationOutcome::PromptedLegacyCleanup {
                    trashed_legacy_files: true,
                })
            }
        }
    }

    fn reset_preferences(&mut self) -> VlcResult<()> {
        self.vlc_config.clear();
        self.save_config_file();
        self.reset_and_reinitialize_user_defaults()?;
        self.request_relaunch();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_and_reinitialize_clears_custom_keys_and_sets_current_version() {
        let mut prefs = OldPrefsController::new();
        prefs.set_preferences_version(2);
        prefs.set_user_default("CustomKey", VlcValue::Bool(true));

        prefs.reset_and_reinitialize_user_defaults().unwrap();

        assert_eq!(prefs.preferences_version(), CURRENT_PREFERENCES_VERSION);
        assert_eq!(prefs.user_default("CustomKey"), None);
    }

    #[test]
    fn migrate_v3_clears_filters_updates_rtl_and_removes_sparkle_feed() {
        let mut prefs = OldPrefsController::new();
        prefs.set_preferences_version(3);
        prefs.set_user_default(
            LEGACY_SPARKLE_FEED_URL_KEY,
            VlcValue::String("https://example.invalid/appcast.xml".to_string()),
        );
        prefs.set_vlc_config("audio-filter", VlcValue::String("equalizer".to_string()));
        prefs.set_vlc_config("video-filter", VlcValue::String("adjust".to_string()));

        let outcome = prefs.migrate_old_preferences().unwrap();

        assert_eq!(outcome, OldPrefsMigrationOutcome::MigratedFromV3);
        assert_eq!(prefs.preferences_version(), CURRENT_PREFERENCES_VERSION);
        assert_eq!(prefs.user_default(LEGACY_SPARKLE_FEED_URL_KEY), None);
        assert_eq!(
            prefs.vlc_config("audio-filter"),
            Some(&VlcValue::String(String::new()))
        );
        assert_eq!(
            prefs.vlc_config("video-filter"),
            Some(&VlcValue::String(String::new()))
        );
        assert_eq!(prefs.rtl_settings_updated_count(), 1);
        assert_eq!(prefs.config_save_count(), 1);
        assert_eq!(prefs.relaunch_requested_count(), 1);
    }

    #[test]
    fn migrate_legacy_unversioned_respects_prompt_choice() {
        let mut trash_prefs = OldPrefsController::new();
        trash_prefs.set_preferences_version(0);
        trash_prefs.set_preferences_dir(Some("/Users/test/Library/Preferences".to_string()));
        trash_prefs.set_legacy_prompt_action(LegacyCleanupPromptAction::MoveToTrashAndRelaunch);

        let trash_outcome = trash_prefs.migrate_old_preferences().unwrap();
        assert_eq!(
            trash_outcome,
            OldPrefsMigrationOutcome::PromptedLegacyCleanup {
                trashed_legacy_files: true
            }
        );
        assert_eq!(
            trash_prefs.recycled_paths(),
            &[
                "/Users/test/Library/Preferences/org.videolan.vlc".to_string(),
                "/Users/test/Library/Preferences/VLC".to_string(),
            ]
        );
        assert_eq!(trash_prefs.preferences_version(), CURRENT_PREFERENCES_VERSION);
        assert_eq!(trash_prefs.relaunch_requested_count(), 1);

        let mut ignore_prefs = OldPrefsController::new();
        ignore_prefs.set_preferences_version(0);
        ignore_prefs.set_legacy_prompt_action(LegacyCleanupPromptAction::Ignore);

        let ignore_outcome = ignore_prefs.migrate_old_preferences().unwrap();
        assert_eq!(
            ignore_outcome,
            OldPrefsMigrationOutcome::PromptedLegacyCleanup {
                trashed_legacy_files: false
            }
        );
        assert!(ignore_prefs.recycled_paths().is_empty());
        assert_eq!(
            ignore_prefs.preferences_version(),
            CURRENT_PREFERENCES_VERSION
        );
        assert_eq!(ignore_prefs.relaunch_requested_count(), 0);
    }

    #[test]
    fn reset_preferences_clears_vlc_config_saves_and_relaunches() {
        let mut prefs = OldPrefsController::new();
        prefs.set_preferences_version(1);
        prefs.set_user_default("SomeUserPref", VlcValue::Int(42));
        prefs.set_vlc_config("volume", VlcValue::Int(256));

        prefs.reset_preferences().unwrap();

        assert_eq!(prefs.vlc_config("volume"), None);
        assert_eq!(prefs.user_default("SomeUserPref"), None);
        assert_eq!(prefs.preferences_version(), CURRENT_PREFERENCES_VERSION);
        assert_eq!(prefs.config_save_count(), 1);
        assert_eq!(prefs.relaunch_requested_count(), 1);
    }
}
