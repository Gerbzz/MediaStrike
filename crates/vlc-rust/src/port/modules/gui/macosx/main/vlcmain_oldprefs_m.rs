//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain+OldPrefs.m`
//! (and its companion category declaration in `modules/gui/macosx/main/VLCMain+OldPrefs.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/main/VLCMain+OldPrefs.m`
//! - Copyright (C) 2001-2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! Handles macOS `NSUserDefaults` preference versioning, legacy migration (v1, v2, v3,
//! and pre-versioned legacy preference folders), and full preference reset + relaunch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Current macOS preferences schema version (`kCurrentPreferencesVersion` in upstream).
pub const CURRENT_PREFERENCES_VERSION: i64 = 4;

/// `NSUserDefaults` key storing the preferences schema version (`kVLCPreferencesVersion`).
pub const PREFERENCES_VERSION_KEY: &str = "VLCPreferencesVersion";

/// Legacy Sparkle feed override key set by VLC 2.0.x (`@"SUFeedURL"`).
pub const LEGACY_SU_FEED_URL_KEY: &str = "SUFeedURL";

/// Legacy preference directory names recycled when migrating unversioned preferences.
pub const LEGACY_PREFERENCE_DIR_NAMES: [&str; 2] = ["org.videolan.vlc", "VLC"];

/// VLC configuration key for audio filters cleared during v3 -> v4 migration.
pub const CONFIG_AUDIO_FILTER_KEY: &str = "audio-filter";

/// VLC configuration key for video filters cleared during v3 -> v4 migration.
pub const CONFIG_VIDEO_FILTER_KEY: &str = "video-filter";

/// Default bundle identifier fallback if none is explicitly configured.
pub const DEFAULT_BUNDLE_IDENTIFIER: &str = "org.videolan.vlc";

/// Dialog strings used when prompting to remove unversioned legacy preference files.
pub const REMOVE_OLD_PREFS_TITLE: &str = "Remove old preferences?";
pub const REMOVE_OLD_PREFS_INFORMATIVE_TEXT: &str =
    "We just found an older version of VLC's preferences files.";
pub const REMOVE_OLD_PREFS_MOVE_TO_TRASH_BUTTON: &str = "Move To Trash and Relaunch VLC";
pub const REMOVE_OLD_PREFS_IGNORE_BUTTON: &str = "Ignore";

/// Modal response for the "Remove old preferences?" prompt.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OldPrefsAlertResponse {
    /// User chose `"Move To Trash and Relaunch VLC"` (`NSAlertFirstButtonReturn`).
    MoveToTrashAndRelaunch,
    /// User chose `"Ignore"` (`NSAlertSecondButtonReturn`) or dismissed the alert.
    Ignore,
}

/// Descriptor passed to the host UI prompt for removing legacy preferences.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OldPrefsAlertRequest {
    pub title: &'static str,
    pub informative_text: &'static str,
    pub primary_button: &'static str,
    pub secondary_button: &'static str,
}

impl Default for OldPrefsAlertRequest {
    fn default() -> Self {
        Self {
            title: REMOVE_OLD_PREFS_TITLE,
            informative_text: REMOVE_OLD_PREFS_INFORMATIVE_TEXT,
            primary_button: REMOVE_OLD_PREFS_MOVE_TO_TRASH_BUTTON,
            secondary_button: REMOVE_OLD_PREFS_IGNORE_BUTTON,
        }
    }
}

/// Outcome returned by [`VlcMainOldPrefs::migrate_old_preferences`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MigrationOutcome {
    /// Preferences are already at [`CURRENT_PREFERENCES_VERSION`] or newer.
    AlreadyUpToDate,
    /// Migrated from v1 and saved interface settings, then relaunched.
    MigratedV1AndRelaunched,
    /// Migrated from v1, but `fix_intf_settings()` returned `false` so config save/relaunch was skipped.
    MigratedV1AbortedOnFixIntf,
    /// Migrated from v2 by resetting user defaults, then relaunched.
    MigratedV2ResetDefaultsAndRelaunched,
    /// Migrated from v3 by updating RTL settings and clearing filter configs, then relaunched.
    MigratedV3AndRelaunched,
    /// Unversioned/unknown old preferences: no user Library directory available.
    LegacyNoLibraryDirectory,
    /// Unversioned/unknown old preferences: user chose Ignore; version stamped to current.
    LegacyIgnoredByUser,
    /// Unversioned/unknown old preferences: legacy files recycled, defaults reset, and relaunched.
    LegacyRecycledAndRelaunched,
}

/// Abstraction over macOS `NSUserDefaults` + `CFPreferencesAppSynchronize`.
pub trait UserDefaultsStore {
    /// Registers default key-value pairs (`registerDefaults:`), without overwriting persistent values.
    fn register_defaults(&mut self, defaults: &[(String, VlcValue)]);

    /// Returns the integer value for `key`, or `0` if absent or non-integer (`integerForKey:`).
    fn integer_for_key(&self, key: &str) -> i64;

    /// Sets an integer value for `key` (`setInteger:forKey:`).
    fn set_integer_for_key(&mut self, value: i64, key: &str);

    /// Removes `key` from defaults (`removeObjectForKey:`).
    fn remove_object_for_key(&mut self, key: &str);

    /// Removes the persistent domain for `domain_name` (`removePersistentDomainForName:`).
    fn remove_persistent_domain(&mut self, domain_name: &str);

    /// Flushes defaults to persistent storage (`CFPreferencesAppSynchronize`).
    fn synchronize(&mut self) -> bool;
}

/// Abstraction over VLC core config (`vlc_configuration.h`) and macOS interface helpers.
pub trait OldPrefsHost {
    /// Bundle identifier (`[[NSBundle mainBundle] bundleIdentifier]`).
    fn bundle_identifier(&self) -> &str;

    /// User's `~/Library` directory (`NSSearchPathForDirectoriesInDomains(NSLibraryDirectory, NSUserDomainMask, YES)`).
    fn user_library_directory(&self) -> Option<PathBuf>;

    /// `fixIntfSettings()` helper used in v1 migration.
    fn fix_intf_settings(&mut self) -> bool;

    /// `[VLCSimplePrefsController updateRightToLeftSettings]` helper used in v3 -> v4 migration.
    fn update_right_to_left_settings(&mut self) -> bool;

    /// `config_PutPsz(name, value)`.
    fn config_put_psz(&mut self, name: &str, value: &str);

    /// `config_ResetAll()`.
    fn config_reset_all(&mut self);

    /// `config_SaveConfigFile(getIntf())`.
    fn config_save_config_file(&mut self) -> VlcResult<()>;

    /// Presents the modal prompt for deleting old preference folders.
    fn prompt_remove_old_preferences(&mut self, request: &OldPrefsAlertRequest) -> OldPrefsAlertResponse;

    /// Recycles the given preference directories to the Trash (`NSWorkspace.recycleURLs:completionHandler:`).
    fn recycle_urls(&mut self, paths: &[PathBuf]) -> VlcResult<()>;

    /// `[VLCMain relaunchApplication]`.
    fn relaunch_application(&mut self);
}

/// In-memory `NSUserDefaults`-compatible store for pure-Rust execution and testing.
#[derive(Debug, Clone, Default)]
pub struct MemoryUserDefaults {
    registered_defaults: BTreeMap<String, VlcValue>,
    persistent: BTreeMap<String, VlcValue>,
    bundle_domain: String,
    pub sync_count: usize,
}

impl MemoryUserDefaults {
    /// Creates an empty store bound to `bundle_domain`.
    pub fn new(bundle_domain: impl Into<String>) -> Self {
        Self {
            registered_defaults: BTreeMap::new(),
            persistent: BTreeMap::new(),
            bundle_domain: bundle_domain.into(),
            sync_count: 0,
        }
    }

    /// Reads any persisted or registered value for `key`.
    pub fn get_value(&self, key: &str) -> Option<&VlcValue> {
        self.persistent
            .get(key)
            .or_else(|| self.registered_defaults.get(key))
    }

    /// Directly inserts a persisted value (useful for setting up pre-migration state).
    pub fn set_persisted_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.persistent.insert(key.into(), value);
    }

    /// Returns whether a persistent key is currently stored.
    pub fn has_persisted_key(&self, key: &str) -> bool {
        self.persistent.contains_key(key)
    }
}

impl UserDefaultsStore for MemoryUserDefaults {
    fn register_defaults(&mut self, defaults: &[(String, VlcValue)]) {
        for (k, v) in defaults {
            self.registered_defaults.insert(k.clone(), v.clone());
        }
    }

    fn integer_for_key(&self, key: &str) -> i64 {
        match self.get_value(key) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            Some(VlcValue::Float(f)) => *f as i64,
            Some(VlcValue::String(s)) => s.trim().parse::<i64>().unwrap_or(0),
            _ => 0,
        }
    }

    fn set_integer_for_key(&mut self, value: i64, key: &str) {
        self.persistent.insert(key.to_owned(), VlcValue::Int(value));
    }

    fn remove_object_for_key(&mut self, key: &str) {
        self.persistent.remove(key);
    }

    fn remove_persistent_domain(&mut self, domain_name: &str) {
        if domain_name == self.bundle_domain || self.bundle_domain.is_empty() {
            self.persistent.clear();
        }
    }

    fn synchronize(&mut self) -> bool {
        self.sync_count += 1;
        true
    }
}

/// Pure-Rust in-memory host tracking VLC config writes, recycling, and relaunch state.
#[derive(Debug, Clone)]
pub struct MemoryOldPrefsHost {
    pub bundle_id: String,
    pub library_dir: Option<PathBuf>,
    pub fix_intf_result: bool,
    pub rtl_update_result: bool,
    pub alert_response: OldPrefsAlertResponse,
    pub config: BTreeMap<String, String>,
    pub config_reset_count: usize,
    pub config_save_count: usize,
    pub fix_intf_calls: usize,
    pub rtl_update_calls: usize,
    pub prompts_shown: Vec<OldPrefsAlertRequest>,
    pub recycled_paths: Vec<PathBuf>,
    pub relaunch_count: usize,
}

impl Default for MemoryOldPrefsHost {
    fn default() -> Self {
        Self {
            bundle_id: DEFAULT_BUNDLE_IDENTIFIER.to_owned(),
            library_dir: Some(PathBuf::from("/Users/vlc/Library")),
            fix_intf_result: true,
            rtl_update_result: true,
            alert_response: OldPrefsAlertResponse::Ignore,
            config: BTreeMap::new(),
            config_reset_count: 0,
            config_save_count: 0,
            fix_intf_calls: 0,
            rtl_update_calls: 0,
            prompts_shown: Vec::new(),
            recycled_paths: Vec::new(),
            relaunch_count: 0,
        }
    }
}

impl OldPrefsHost for MemoryOldPrefsHost {
    fn bundle_identifier(&self) -> &str {
        &self.bundle_id
    }

    fn user_library_directory(&self) -> Option<PathBuf> {
        self.library_dir.clone()
    }

    fn fix_intf_settings(&mut self) -> bool {
        self.fix_intf_calls += 1;
        self.fix_intf_result
    }

    fn update_right_to_left_settings(&mut self) -> bool {
        self.rtl_update_calls += 1;
        self.rtl_update_result
    }

    fn config_put_psz(&mut self, name: &str, value: &str) {
        self.config.insert(name.to_owned(), value.to_owned());
    }

    fn config_reset_all(&mut self) {
        self.config_reset_count += 1;
        self.config.clear();
    }

    fn config_save_config_file(&mut self) -> VlcResult<()> {
        self.config_save_count += 1;
        Ok(())
    }

    fn prompt_remove_old_preferences(
        &mut self,
        request: &OldPrefsAlertRequest,
    ) -> OldPrefsAlertResponse {
        self.prompts_shown.push(request.clone());
        self.alert_response
    }

    fn recycle_urls(&mut self, paths: &[PathBuf]) -> VlcResult<()> {
        self.recycled_paths.extend_from_slice(paths);
        Ok(())
    }

    fn relaunch_application(&mut self) {
        self.relaunch_count += 1;
    }
}

/// Pure-Rust port of the `VLCMain (OldPrefs)` Objective-C category.
#[derive(Debug, Default, Copy, Clone)]
pub struct VlcMainOldPrefs;

impl VlcMainOldPrefs {
    /// Mirrors `+[VLCMain(OldPrefs) initialize]`:
    /// registers `VLCPreferencesVersion = 4` in `NSUserDefaults` application defaults.
    pub fn initialize_defaults<D: UserDefaultsStore>(defaults: &mut D) {
        let app_defaults = [(
            PREFERENCES_VERSION_KEY.to_owned(),
            VlcValue::Int(CURRENT_PREFERENCES_VERSION),
        )];
        defaults.register_defaults(&app_defaults);
    }

    /// Mirrors `-[VLCMain(OldPrefs) resetAndReinitializeUserDefaults]`:
    /// clears the app's persistent domain, writes `VLCPreferencesVersion = 4`,
    /// and synchronizes preferences.
    pub fn reset_and_reinitialize_user_defaults<D: UserDefaultsStore, H: OldPrefsHost>(
        defaults: &mut D,
        host: &H,
    ) {
        let app_domain = host.bundle_identifier();
        defaults.remove_persistent_domain(app_domain);
        defaults.set_integer_for_key(CURRENT_PREFERENCES_VERSION, PREFERENCES_VERSION_KEY);
        let _ = defaults.synchronize();
    }

    /// Computes the legacy preference directory paths inside `<Library>/Preferences`.
    pub fn legacy_preference_paths(library_dir: &Path) -> [PathBuf; 2] {
        let preferences_dir = library_dir.join("Preferences");
        [
            preferences_dir.join(LEGACY_PREFERENCE_DIR_NAMES[0]),
            preferences_dir.join(LEGACY_PREFERENCE_DIR_NAMES[1]),
        ]
    }

    /// Mirrors `-[VLCMain(OldPrefs) migrateOldPreferences]`.
    pub fn migrate_old_preferences<D: UserDefaultsStore, H: OldPrefsHost>(
        defaults: &mut D,
        host: &mut H,
    ) -> VlcResult<MigrationOutcome> {
        let version = defaults.integer_for_key(PREFERENCES_VERSION_KEY);

        // Always delete legacy SUFeedURL set in VLC 2.0.x (preferences version 2),
        // which would otherwise override Info.plist if an older VLC was launched again.
        defaults.remove_object_for_key(LEGACY_SU_FEED_URL_KEY);

        // Store version explicitly in file for ease of debugging.
        defaults.set_integer_for_key(version, PREFERENCES_VERSION_KEY);
        if version >= CURRENT_PREFERENCES_VERSION {
            return Ok(MigrationOutcome::AlreadyUpToDate);
        }

        if version == 1 {
            defaults.set_integer_for_key(CURRENT_PREFERENCES_VERSION, PREFERENCES_VERSION_KEY);
            let _ = defaults.synchronize();

            if !host.fix_intf_settings() {
                return Ok(MigrationOutcome::MigratedV1AbortedOnFixIntf);
            }
            host.config_save_config_file()?;
            host.relaunch_application();
            return Ok(MigrationOutcome::MigratedV1AndRelaunched);
        }

        if version == 2 {
            // Version 2 (VLC 2.0.x and early 2.1) can lead to exceptions in 2.1+; reset macOS prefs.
            Self::reset_and_reinitialize_user_defaults(defaults, host);
            host.relaunch_application();
            return Ok(MigrationOutcome::MigratedV2ResetDefaultsAndRelaunched);
        }

        if version == 3 {
            // Version 4 (3.0.0) adds RTL settings and stops controlling audio/video filters via core config.
            defaults.set_integer_for_key(CURRENT_PREFERENCES_VERSION, PREFERENCES_VERSION_KEY);
            let _ = host.update_right_to_left_settings();
            let _ = defaults.synchronize();

            host.config_put_psz(CONFIG_AUDIO_FILTER_KEY, "");
            host.config_put_psz(CONFIG_VIDEO_FILTER_KEY, "");
            host.config_save_config_file()?;
            host.relaunch_application();
            return Ok(MigrationOutcome::MigratedV3AndRelaunched);
        }

        // Unversioned or unrecognized legacy preferences (< current version and not 1/2/3).
        let Some(library_dir) = host.user_library_directory() else {
            return Ok(MigrationOutcome::LegacyNoLibraryDirectory);
        };

        let request = OldPrefsAlertRequest::default();
        if host.prompt_remove_old_preferences(&request)
            != OldPrefsAlertResponse::MoveToTrashAndRelaunch
        {
            defaults.set_integer_for_key(CURRENT_PREFERENCES_VERSION, PREFERENCES_VERSION_KEY);
            return Ok(MigrationOutcome::LegacyIgnoredByUser);
        }

        let our_preferences = Self::legacy_preference_paths(&library_dir);
        host.recycle_urls(&our_preferences)?;
        Self::reset_and_reinitialize_user_defaults(defaults, host);
        host.relaunch_application();
        Ok(MigrationOutcome::LegacyRecycledAndRelaunched)
    }

    /// Mirrors `-[VLCMain(OldPrefs) resetPreferences]`:
    /// resets VLC core config, saves `vlcrc`, resets macOS `NSUserDefaults`, and relaunches.
    pub fn reset_preferences<D: UserDefaultsStore, H: OldPrefsHost>(
        defaults: &mut D,
        host: &mut H,
    ) -> VlcResult<()> {
        host.config_reset_all();
        host.config_save_config_file()?;
        Self::reset_and_reinitialize_user_defaults(defaults, host);
        host.relaunch_application();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_defaults_and_up_to_date_removes_su_feed_url() {
        let mut defaults = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        defaults.set_persisted_value(
            LEGACY_SU_FEED_URL_KEY,
            VlcValue::String("https://example.org/appcast.xml".to_owned()),
        );
        VlcMainOldPrefs::initialize_defaults(&mut defaults);

        let mut host = MemoryOldPrefsHost::default();
        let outcome = VlcMainOldPrefs::migrate_old_preferences(&mut defaults, &mut host).unwrap();

        assert_eq!(outcome, MigrationOutcome::AlreadyUpToDate);
        assert!(!defaults.has_persisted_key(LEGACY_SU_FEED_URL_KEY));
        assert_eq!(
            defaults.integer_for_key(PREFERENCES_VERSION_KEY),
            CURRENT_PREFERENCES_VERSION
        );
        assert_eq!(host.relaunch_count, 0);
    }

    #[test]
    fn migrate_v1_branches_on_fix_intf_settings() {
        let mut defaults = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        defaults.set_integer_for_key(1, PREFERENCES_VERSION_KEY);
        let mut host = MemoryOldPrefsHost {
            fix_intf_result: false,
            ..Default::default()
        };

        let abort_outcome =
            VlcMainOldPrefs::migrate_old_preferences(&mut defaults, &mut host).unwrap();
        assert_eq!(abort_outcome, MigrationOutcome::MigratedV1AbortedOnFixIntf);
        assert_eq!(host.fix_intf_calls, 1);
        assert_eq!(host.config_save_count, 0);
        assert_eq!(host.relaunch_count, 0);
        assert_eq!(
            defaults.integer_for_key(PREFERENCES_VERSION_KEY),
            CURRENT_PREFERENCES_VERSION
        );

        defaults.set_integer_for_key(1, PREFERENCES_VERSION_KEY);
        host.fix_intf_result = true;
        let ok_outcome =
            VlcMainOldPrefs::migrate_old_preferences(&mut defaults, &mut host).unwrap();
        assert_eq!(ok_outcome, MigrationOutcome::MigratedV1AndRelaunched);
        assert_eq!(host.config_save_count, 1);
        assert_eq!(host.relaunch_count, 1);
    }

    #[test]
    fn migrate_v2_and_v3_update_expected_state() {
        // Version 2 resets macOS defaults and relaunches.
        let mut defaults_v2 = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        defaults_v2.set_integer_for_key(2, PREFERENCES_VERSION_KEY);
        defaults_v2.set_persisted_value("staleKey", VlcValue::Bool(true));
        let mut host_v2 = MemoryOldPrefsHost::default();

        let outcome_v2 =
            VlcMainOldPrefs::migrate_old_preferences(&mut defaults_v2, &mut host_v2).unwrap();
        assert_eq!(
            outcome_v2,
            MigrationOutcome::MigratedV2ResetDefaultsAndRelaunched
        );
        assert!(!defaults_v2.has_persisted_key("staleKey"));
        assert_eq!(
            defaults_v2.integer_for_key(PREFERENCES_VERSION_KEY),
            CURRENT_PREFERENCES_VERSION
        );
        assert_eq!(host_v2.relaunch_count, 1);
        assert_eq!(defaults_v2.sync_count, 1);

        // Version 3 updates RTL settings, clears audio-filter & video-filter, saves, and relaunches.
        let mut defaults_v3 = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        defaults_v3.set_integer_for_key(3, PREFERENCES_VERSION_KEY);
        let mut host_v3 = MemoryOldPrefsHost::default();
        host_v3.config_put_psz(CONFIG_AUDIO_FILTER_KEY, "equalizer");
        host_v3.config_put_psz(CONFIG_VIDEO_FILTER_KEY, "adjust");

        let outcome_v3 =
            VlcMainOldPrefs::migrate_old_preferences(&mut defaults_v3, &mut host_v3).unwrap();
        assert_eq!(outcome_v3, MigrationOutcome::MigratedV3AndRelaunched);
        assert_eq!(host_v3.rtl_update_calls, 1);
        assert_eq!(host_v3.config.get(CONFIG_AUDIO_FILTER_KEY).map(String::as_str), Some(""));
        assert_eq!(host_v3.config.get(CONFIG_VIDEO_FILTER_KEY).map(String::as_str), Some(""));
        assert_eq!(host_v3.config_save_count, 1);
        assert_eq!(host_v3.relaunch_count, 1);
    }

    #[test]
    fn migrate_legacy_version_zero_prompts_and_handles_ignore_or_recycle() {
        let mut defaults = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        // Without initialize_defaults, version is 0 (legacy/unversioned).
        let mut host = MemoryOldPrefsHost {
            alert_response: OldPrefsAlertResponse::Ignore,
            ..Default::default()
        };

        let ignored = VlcMainOldPrefs::migrate_old_preferences(&mut defaults, &mut host).unwrap();
        assert_eq!(ignored, MigrationOutcome::LegacyIgnoredByUser);
        assert_eq!(host.prompts_shown.len(), 1);
        assert!(host.recycled_paths.is_empty());
        assert_eq!(host.relaunch_count, 0);
        assert_eq!(
            defaults.integer_for_key(PREFERENCES_VERSION_KEY),
            CURRENT_PREFERENCES_VERSION
        );

        defaults.set_integer_for_key(0, PREFERENCES_VERSION_KEY);
        defaults.set_persisted_value("customPref", VlcValue::Int(7));
        host.alert_response = OldPrefsAlertResponse::MoveToTrashAndRelaunch;

        let recycled = VlcMainOldPrefs::migrate_old_preferences(&mut defaults, &mut host).unwrap();
        assert_eq!(recycled, MigrationOutcome::LegacyRecycledAndRelaunched);
        assert_eq!(
            host.recycled_paths,
            vec![
                PathBuf::from("/Users/vlc/Library/Preferences/org.videolan.vlc"),
                PathBuf::from("/Users/vlc/Library/Preferences/VLC"),
            ]
        );
        assert!(!defaults.has_persisted_key("customPref"));
        assert_eq!(host.relaunch_count, 1);
    }

    #[test]
    fn reset_preferences_resets_config_defaults_and_relaunches() {
        let mut defaults = MemoryUserDefaults::new(DEFAULT_BUNDLE_IDENTIFIER);
        defaults.set_persisted_value("customPref", VlcValue::Bool(true));
        let mut host = MemoryOldPrefsHost::default();
        host.config_put_psz("some-option", "42");

        VlcMainOldPrefs::reset_preferences(&mut defaults, &mut host).unwrap();

        assert_eq!(host.config_reset_count, 1);
        assert_eq!(host.config_save_count, 1);
        assert!(host.config.is_empty());
        assert!(!defaults.has_persisted_key("customPref"));
        assert_eq!(
            defaults.integer_for_key(PREFERENCES_VERSION_KEY),
            CURRENT_PREFERENCES_VERSION
        );
        assert_eq!(host.relaunch_count, 1);
    }
}
