//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/model_recovery_agent.hpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Suffix appended to `model_identifier` to form the settings key (`m_key`).
pub const RECOVERY_SETTINGS_KEY_SUFFIX: &str = "/RecoveryFilePath";

/// Suffix appended to the recovery file path for the advisory lock file.
pub const RECOVERY_LOCK_SUFFIX: &str = ".lock";

/// Suffix appended to the recovery file path for atomic `.part` serialization.
pub const RECOVERY_PART_SUFFIX: &str = ".part";

/// Single-shot debounce interval in milliseconds before persisting model state (`10000` ms).
pub const RECOVERY_TIMER_INTERVAL_MS: u64 = 10_000;

/// Single-shot debounce interval expressed as a [`VlcTick`] (`10_000` ms).
pub const RECOVERY_TIMER_INTERVAL: VlcTick = vlc_tick_from_ms(10_000);

/// Default window title for the recovery confirmation prompt.
pub const RECOVERY_PROMPT_TITLE: &str = "The application closed abruptly.";

static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Settings store abstraction matching the `QSettings` surface used by `ModelRecoveryAgent`.
pub trait RecoverySettings {
    /// Synchronizes pending settings changes with backing storage (`QSettings::sync`).
    fn sync(&mut self) -> VlcResult<()>;

    /// Returns `true` if `key` exists in the settings store (`QSettings::contains`).
    fn contains(&self, key: &str) -> bool;

    /// Reads the string value for `key`, or `Ok(None)` if absent.
    ///
    /// Returns `Err(VlcError::BadVar)` if the stored entry is not a string.
    fn get_string(&self, key: &str) -> VlcResult<Option<String>>;

    /// Stores a string value for `key` (`QSettings::setValue`).
    fn set_string(&mut self, key: &str, value: String);

    /// Removes `key` from the settings store (`QSettings::remove`).
    fn remove(&mut self, key: &str);
}

impl<T: RecoverySettings> RecoverySettings for Rc<RefCell<T>> {
    fn sync(&mut self) -> VlcResult<()> {
        self.borrow_mut().sync()
    }

    fn contains(&self, key: &str) -> bool {
        self.borrow().contains(key)
    }

    fn get_string(&self, key: &str) -> VlcResult<Option<String>> {
        self.borrow().get_string(key)
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.borrow_mut().set_string(key, value);
    }

    fn remove(&mut self, key: &str) {
        self.borrow_mut().remove(key);
    }
}

impl<T: RecoverySettings> RecoverySettings for Arc<Mutex<T>> {
    fn sync(&mut self) -> VlcResult<()> {
        self.lock()
            .map_err(|_| VlcError::Generic("settings mutex poisoned".to_string()))?
            .sync()
    }

    fn contains(&self, key: &str) -> bool {
        self.lock().map(|guard| guard.contains(key)).unwrap_or(false)
    }

    fn get_string(&self, key: &str) -> VlcResult<Option<String>> {
        self.lock()
            .map_err(|_| VlcError::Generic("settings mutex poisoned".to_string()))?
            .get_string(key)
    }

    fn set_string(&mut self, key: &str, value: String) {
        if let Ok(mut guard) = self.lock() {
            guard.set_string(key, value);
        }
    }

    fn remove(&mut self, key: &str) {
        if let Ok(mut guard) = self.lock() {
            guard.remove(key);
        }
    }
}

/// Typed in-memory `QSettings`-compatible store for `ModelRecoveryAgent`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InMemorySettings {
    entries: HashMap<String, VlcValue>,
    sync_count: usize,
}

impl InMemorySettings {
    /// Creates an empty in-memory settings store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts an arbitrary typed [`VlcValue`] (useful for testing non-string entries).
    pub fn insert_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.entries.insert(key.into(), value);
    }

    /// Returns how many times [`RecoverySettings::sync`] has been called.
    pub fn sync_count(&self) -> usize {
        self.sync_count
    }
}

impl RecoverySettings for InMemorySettings {
    fn sync(&mut self) -> VlcResult<()> {
        self.sync_count += 1;
        Ok(())
    }

    fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    fn get_string(&self, key: &str) -> VlcResult<Option<String>> {
        match self.entries.get(key) {
            None => Ok(None),
            Some(VlcValue::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(VlcError::BadVar),
        }
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.entries.insert(key.to_string(), VlcValue::String(value));
    }

    fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }
}

/// Model contract required by [`ModelRecoveryAgent`].
pub trait RecoveryModel {
    /// Returns `true` if the model currently contains no items (`model->isEmpty()`).
    fn is_empty(&self) -> bool;

    /// Appends serialized recovery state from `path` into the model (`model->append(...)`).
    fn append_from_file(&mut self, path: &Path) -> VlcResult<()>;

    /// Serializes the current model state to `path` (`model->serialize(...) == VLC_SUCCESS`).
    fn serialize_to_file(&self, path: &Path) -> VlcResult<()>;
}

/// Model change signals connected to the recovery debounce timer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModelChangeEvent {
    ItemsReset,
    ItemsAdded,
    ItemsMoved,
    ItemsRemoved,
    ItemsUpdated,
}

/// Prompt icon matching `QMessageBox::Icon`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PromptIcon {
    Question,
}

/// User choice on the recovery confirmation dialog (`QMessageBox::Yes | QMessageBox::No`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PromptResponse {
    Yes,
    No,
}

/// Pending recovery confirmation dialog metadata (`m_question`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecoveryPrompt {
    pub text: String,
    pub window_title: String,
    pub icon: PromptIcon,
    pub default_yes: bool,
    pub application_modal: bool,
    pub visible: bool,
}

impl RecoveryPrompt {
    fn new(model_identifier: &str, last_modified: &str) -> Self {
        Self {
            text: format!(
                "Do you want to restore the {} model from {}?",
                model_identifier.to_lowercase(),
                last_modified
            ),
            window_title: RECOVERY_PROMPT_TITLE.to_string(),
            icon: PromptIcon::Question,
            default_yes: true,
            application_modal: true,
            visible: false,
        }
    }
}

/// Advisory `.lock` file guard matching `QLockFile` with `staleLockTime = 0`.
#[derive(Debug)]
pub struct RecoveryLock {
    lock_path: PathBuf,
    stale_lock_time_ms: u64,
    locked: bool,
}

impl RecoveryLock {
    /// Creates a new lock handle for `recovery_path + ".lock"` with `stale_lock_time_ms = 0`.
    pub fn for_recovery_path(recovery_path: &Path) -> Self {
        let mut lock_os = recovery_path.as_os_str().to_os_string();
        lock_os.push(RECOVERY_LOCK_SUFFIX);
        Self {
            lock_path: PathBuf::from(lock_os),
            stale_lock_time_ms: 0,
            locked: false,
        }
    }

    /// Configures the stale lock timeout in milliseconds (`QLockFile::setStaleLockTime`).
    pub fn set_stale_lock_time(&mut self, stale_lock_time_ms: u64) {
        self.stale_lock_time_ms = stale_lock_time_ms;
    }

    /// Returns the configured stale lock timeout in milliseconds.
    pub fn stale_lock_time(&self) -> u64 {
        self.stale_lock_time_ms
    }

    /// Returns `true` if this handle currently holds the lock (`QLockFile::isLocked`).
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Returns the path of the underlying `.lock` file.
    pub fn lock_path(&self) -> &Path {
        &self.lock_path
    }

    /// Attempts to atomically acquire the lock file (`QLockFile::tryLock`).
    pub fn try_lock(&mut self) -> VlcResult<bool> {
        if self.locked {
            return Ok(true);
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.lock_path)
        {
            Ok(_file) => {
                self.locked = true;
                Ok(true)
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(err) => Err(VlcError::Io(format!(
                "failed to create lock file {}: {err}",
                self.lock_path.display()
            ))),
        }
    }

    /// Explicitly releases the lock file if currently held.
    pub fn unlock(&mut self) {
        if self.locked {
            let _ = fs::remove_file(&self.lock_path);
            self.locked = false;
        }
    }
}

impl Drop for RecoveryLock {
    fn drop(&mut self) {
        self.unlock();
    }
}

/// Single-shot debounce timer state mirroring `QTimer` in `ModelRecoveryAgent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecoveryTimer {
    interval: VlcTick,
    single_shot: bool,
    active: bool,
    deadline: Option<VlcTick>,
}

impl Default for RecoveryTimer {
    fn default() -> Self {
        Self {
            interval: RECOVERY_TIMER_INTERVAL,
            single_shot: true,
            active: false,
            deadline: None,
        }
    }
}

impl RecoveryTimer {
    /// Sets the timer interval in ticks (`QTimer::setInterval`).
    pub fn set_interval(&mut self, interval: VlcTick) {
        self.interval = interval.max(0);
    }

    /// Returns the configured timer interval in ticks.
    pub fn interval(&self) -> VlcTick {
        self.interval
    }

    /// Sets whether the timer is single-shot (`QTimer::setSingleShot`).
    pub fn set_single_shot(&mut self, single_shot: bool) {
        self.single_shot = single_shot;
    }

    /// Returns `true` if the timer is configured as single-shot.
    pub fn is_single_shot(&self) -> bool {
        self.single_shot
    }

    /// Starts or restarts the timer relative to `now` (`QTimer::start`).
    pub fn start(&mut self, now: VlcTick) {
        self.active = true;
        self.deadline = Some(now.saturating_add(self.interval));
    }

    /// Stops the timer (`QTimer::stop`).
    pub fn stop(&mut self) {
        self.active = false;
        self.deadline = None;
    }

    /// Returns `true` if the timer is currently armed.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the scheduled expiration tick, if armed.
    pub fn deadline(&self) -> Option<VlcTick> {
        self.deadline
    }

    /// Checks whether the timer has expired at `now`, disarming it if single-shot.
    pub fn take_expired(&mut self, now: VlcTick) -> bool {
        if !self.active {
            return false;
        }
        let Some(deadline) = self.deadline else {
            return false;
        };
        if now < deadline {
            return false;
        }
        if self.single_shot {
            self.active = false;
            self.deadline = None;
        } else {
            self.deadline = Some(now.saturating_add(self.interval));
        }
        true
    }
}

/// Crash-recovery persistence agent for Qt item models (`ModelRecoveryAgent`).
///
/// Tracks model changes via a 10-second single-shot debounce timer, writes snapshots
/// atomically through a `.part` staging file, guards against concurrent recovery
/// with a `.lock` file, and prompts the user when a non-empty prior recovery file
/// is found on startup.
pub struct ModelRecoveryAgent<S: RecoverySettings> {
    settings: S,
    key: String,
    recovery_file_path: PathBuf,
    timer: RecoveryTimer,
    monitoring_connected: bool,
    condition_dismiss_initial_dirtiness: bool,
    lock_file: Option<RecoveryLock>,
    question: Option<RecoveryPrompt>,
    cleaned_up: bool,
}

impl<S: RecoverySettings> ModelRecoveryAgent<S> {
    /// Initializes a new [`ModelRecoveryAgent`] using the system temporary directory
    /// when creating a fresh recovery file.
    pub fn new(mut settings: S, model_identifier: &str) -> VlcResult<Self> {
        let temp_dir = std::env::temp_dir();
        Self::with_recovery_dir_impl(&mut settings, model_identifier, &temp_dir).map(|parts| Self {
            settings,
            key: parts.key,
            recovery_file_path: parts.recovery_file_path,
            timer: parts.timer,
            monitoring_connected: parts.monitoring_connected,
            condition_dismiss_initial_dirtiness: false,
            lock_file: Some(parts.lock_file),
            question: parts.question,
            cleaned_up: false,
        })
    }

    /// Initializes a new [`ModelRecoveryAgent`] storing new recovery files in `recovery_dir`.
    pub fn with_recovery_dir(
        mut settings: S,
        model_identifier: &str,
        recovery_dir: &Path,
    ) -> VlcResult<Self> {
        Self::with_recovery_dir_impl(&mut settings, model_identifier, recovery_dir).map(|parts| Self {
            settings,
            key: parts.key,
            recovery_file_path: parts.recovery_file_path,
            timer: parts.timer,
            monitoring_connected: parts.monitoring_connected,
            condition_dismiss_initial_dirtiness: false,
            lock_file: Some(parts.lock_file),
            question: parts.question,
            cleaned_up: false,
        })
    }

    fn with_recovery_dir_impl(
        settings: &mut S,
        model_identifier: &str,
        recovery_dir: &Path,
    ) -> VlcResult<InitParts> {
        if model_identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "model_identifier must not be empty".to_string(),
            ));
        }

        let key = format!("{model_identifier}{RECOVERY_SETTINGS_KEY_SUFFIX}");
        settings.sync()?;

        let mut recovery_file_path = PathBuf::new();
        let mut lock_file: Option<RecoveryLock> = None;
        let mut question: Option<RecoveryPrompt> = None;

        if settings.contains(&key) {
            if let Some(existing_path) = settings.get_string(&key)? {
                if !existing_path.is_empty() {
                    let candidate = PathBuf::from(&existing_path);
                    let mut lock = RecoveryLock::for_recovery_path(&candidate);
                    lock.set_stale_lock_time(0);
                    if !lock.try_lock()? {
                        return Err(VlcError::Generic(format!(
                            "recovery lock is already held for {}",
                            candidate.display()
                        )));
                    }

                    if let Ok(meta) = fs::metadata(&candidate) {
                        if meta.len() > 0 {
                            let modified_str = meta
                                .modified()
                                .map(format_system_time)
                                .unwrap_or_else(|_| "unknown time".to_string());
                            question = Some(RecoveryPrompt::new(model_identifier, &modified_str));
                        }
                    }

                    recovery_file_path = candidate;
                    lock_file = Some(lock);
                }
            }
        }

        if recovery_file_path.as_os_str().is_empty() {
            let temp_path = create_persistent_temp_file(recovery_dir)?;
            let mut lock = RecoveryLock::for_recovery_path(&temp_path);
            lock.set_stale_lock_time(0);
            if lock.is_locked() || !lock.try_lock()? {
                let _ = fs::remove_file(&temp_path);
                return Err(VlcError::Generic(format!(
                    "failed to acquire lock for newly created recovery file {}",
                    temp_path.display()
                )));
            }

            let temp_str = path_to_utf8_string(&temp_path)?;
            settings.set_string(&key, temp_str);
            settings.sync()?;

            recovery_file_path = temp_path;
            lock_file = Some(lock);
        }

        let mut timer = RecoveryTimer::default();
        timer.set_interval(RECOVERY_TIMER_INTERVAL);
        timer.set_single_shot(true);

        let monitoring_connected = question.is_none();

        Ok(InitParts {
            key,
            recovery_file_path,
            timer,
            monitoring_connected,
            lock_file: lock_file.ok_or_else(|| {
                VlcError::Generic("missing lock file after initialization".to_string())
            })?,
            question,
        })
    }

    /// Shows the recovery confirmation prompt if one is pending (`ModelRecoveryAgent::prompt`).
    pub fn prompt(&mut self) -> Option<&RecoveryPrompt> {
        if let Some(ref mut q) = self.question {
            q.visible = true;
            Some(q)
        } else {
            None
        }
    }

    /// Returns `true` if a recovery confirmation prompt is pending user decision.
    pub fn has_pending_prompt(&self) -> bool {
        self.question.is_some()
    }

    /// Returns the pending recovery prompt metadata, if any.
    pub fn pending_prompt(&self) -> Option<&RecoveryPrompt> {
        self.question.as_ref()
    }

    /// Handles the user's decision on the recovery prompt (`QDialog::finished` callback).
    ///
    /// When `PromptResponse::Yes` is chosen, restores the model from the recovery file
    /// and sets `condition_dismiss_initial_dirtiness` so the restoration itself does not
    /// immediately trigger a redundant rewrite. Always clears the prompt and starts
    /// monitoring afterward.
    pub fn respond_to_prompt<M: RecoveryModel>(
        &mut self,
        response: PromptResponse,
        model: &mut M,
    ) -> VlcResult<()> {
        if self.question.is_none() {
            return Ok(());
        }

        let restore_result = if response == PromptResponse::Yes {
            let res = model.append_from_file(&self.recovery_file_path);
            if res.is_ok() {
                self.condition_dismiss_initial_dirtiness = true;
            }
            res
        } else {
            Ok(())
        };

        self.question = None;
        self.start_monitoring();
        restore_result
    }

    /// Returns the settings key (`<modelIdentifier>/RecoveryFilePath`).
    pub fn settings_key(&self) -> &str {
        &self.key
    }

    /// Returns the active recovery file path.
    pub fn recovery_file_path(&self) -> &Path {
        &self.recovery_file_path
    }

    /// Returns `true` if model change signals are currently connected to the timer.
    pub fn is_monitoring(&self) -> bool {
        self.monitoring_connected
    }

    /// Returns a reference to the single-shot debounce timer.
    pub fn timer(&self) -> &RecoveryTimer {
        &self.timer
    }

    /// Returns the active lock handle, if held.
    pub fn lock_file(&self) -> Option<&RecoveryLock> {
        self.lock_file.as_ref()
    }

    /// Notifies the agent that the observed model emitted a change signal
    /// (`itemsReset`, `itemsAdded`, `itemsMoved`, `itemsRemoved`, or `itemsUpdated`).
    pub fn notify_model_changed(&mut self, _event: ModelChangeEvent, now: VlcTick) {
        if self.monitoring_connected {
            self.timer.start(now);
        }
    }

    /// Polls the debounce timer at `now` and executes persistence if it has expired.
    ///
    /// Returns `Ok(true)` if a snapshot was written and renamed into place, `Ok(false)`
    /// if the timer had not expired, was dismissed, the model was empty, or serialization
    /// failed.
    pub fn poll<M: RecoveryModel>(&mut self, now: VlcTick, model: &M) -> VlcResult<bool> {
        if !self.monitoring_connected || !self.timer.take_expired(now) {
            return Ok(false);
        }
        self.on_timer_timeout(model)
    }

    /// Executes the timer timeout handler directly (`QTimer::timeout` slot).
    pub fn on_timer_timeout<M: RecoveryModel>(&mut self, model: &M) -> VlcResult<bool> {
        if self.condition_dismiss_initial_dirtiness {
            self.condition_dismiss_initial_dirtiness = false;
            return Ok(false);
        }

        if self.recovery_file_path.as_os_str().is_empty() {
            return Err(VlcError::Generic(
                "recovery file path must not be empty during timeout".to_string(),
            ));
        }

        if model.is_empty() {
            remove_if_exists(&self.recovery_file_path)?;
            return Ok(false);
        }

        let part_path = append_suffix_to_path(&self.recovery_file_path, RECOVERY_PART_SUFFIX);
        if model.serialize_to_file(&part_path).is_err() {
            return Ok(false);
        }

        remove_if_exists(&self.recovery_file_path)?;
        if fs::rename(&part_path, &self.recovery_file_path).is_ok() {
            let recovery_str = path_to_utf8_string(&self.recovery_file_path)?;
            self.settings.sync()?;
            if !self.settings.contains(&self.key) {
                self.settings.set_string(&self.key, recovery_str);
                self.settings.sync()?;
            } else if self.settings.get_string(&self.key)?.as_deref() != Some(recovery_str.as_str())
            {
                self.monitoring_connected = false;
                self.timer.stop();
            }
            return Ok(true);
        }

        Ok(false)
    }

    fn start_monitoring(&mut self) {
        self.timer.set_interval(RECOVERY_TIMER_INTERVAL);
        self.timer.set_single_shot(true);
        self.monitoring_connected = true;
    }

    fn cleanup(&mut self) {
        if self.cleaned_up {
            return;
        }
        self.cleaned_up = true;

        if self.question.is_some() {
            return;
        }

        if !self.recovery_file_path.as_os_str().is_empty() {
            let _ = remove_if_exists(&self.recovery_file_path);
        }

        if self.settings.sync().is_ok() {
            if let Some(recovery_str) = self.recovery_file_path.to_str() {
                if let Ok(Some(stored)) = self.settings.get_string(&self.key) {
                    if stored == recovery_str {
                        self.settings.remove(&self.key);
                        let _ = self.settings.sync();
                    }
                }
            }
        }
    }
}

impl<S: RecoverySettings> Drop for ModelRecoveryAgent<S> {
    fn drop(&mut self) {
        self.cleanup();
    }
}

struct InitParts {
    key: String,
    recovery_file_path: PathBuf,
    timer: RecoveryTimer,
    monitoring_connected: bool,
    lock_file: RecoveryLock,
    question: Option<RecoveryPrompt>,
}

fn append_suffix_to_path(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn path_to_utf8_string(path: &Path) -> VlcResult<String> {
    path.to_str()
        .map(|s| s.to_string())
        .ok_or_else(|| VlcError::InvalidArg("recovery path is not valid UTF-8".to_string()))
}

fn remove_if_exists(path: &Path) -> VlcResult<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(VlcError::Io(format!(
            "failed to remove {}: {err}",
            path.display()
        ))),
    }
}

fn create_persistent_temp_file(dir: &Path) -> VlcResult<PathBuf> {
    fs::create_dir_all(dir).map_err(|err| {
        VlcError::Io(format!(
            "failed to ensure recovery directory {}: {err}",
            dir.display()
        ))
    })?;

    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!("vlc_recovery_{pid}_{seq}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_file) => return Ok(candidate),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(VlcError::Io(format!(
                    "failed to create recovery file {}: {err}",
                    candidate.display()
                )));
            }
        }
    }

    Err(VlcError::Io(
        "exhausted attempts creating unique recovery file".to_string(),
    ))
}

fn format_system_time(time: SystemTime) -> String {
    let secs = match time.duration_since(UNIX_EPOCH) {
        Ok(dur) => dur.as_secs() as i64,
        Err(err) => -(err.duration().as_secs() as i64),
    };
    let days = secs.div_euclid(86_400);
    let secs_of_day = secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// Converts days since 1970-01-01 to proleptic Gregorian `(year, month, day)`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockModel {
        items: Vec<String>,
        appended_paths: Vec<PathBuf>,
        fail_serialize: bool,
    }

    impl RecoveryModel for MockModel {
        fn is_empty(&self) -> bool {
            self.items.is_empty()
        }

        fn append_from_file(&mut self, path: &Path) -> VlcResult<()> {
            self.appended_paths.push(path.to_path_buf());
            let content = fs::read_to_string(path)
                .map_err(|e| VlcError::Io(format!("read failed: {e}")))?;
            for line in content.lines() {
                if !line.is_empty() {
                    self.items.push(line.to_string());
                }
            }
            Ok(())
        }

        fn serialize_to_file(&self, path: &Path) -> VlcResult<()> {
            if self.fail_serialize {
                return Err(VlcError::Generic("serialize error".to_string()));
            }
            let data = self.items.join("\n");
            fs::write(path, data).map_err(|e| VlcError::Io(format!("write failed: {e}")))
        }
    }

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(name: &str) -> Self {
            let seq = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "mediastrike_mra_{name}_{}_{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create test dir");
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn fresh_agent_creates_file_lock_and_cleans_up_on_drop() {
        let dir = TestDir::new("fresh");
        let settings = Rc::new(RefCell::new(InMemorySettings::new()));

        let recovery_path;
        let lock_path;
        {
            let agent =
                ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Playlist", &dir.path)
                    .expect("agent init");
            assert_eq!(agent.settings_key(), "Playlist/RecoveryFilePath");
            assert!(!agent.has_pending_prompt());
            assert!(agent.is_monitoring());
            assert_eq!(agent.timer().interval(), RECOVERY_TIMER_INTERVAL);
            assert!(agent.timer().is_single_shot());

            recovery_path = agent.recovery_file_path().to_path_buf();
            lock_path = agent
                .lock_file()
                .expect("lock present")
                .lock_path()
                .to_path_buf();
            assert!(recovery_path.exists());
            assert!(lock_path.exists());
            assert_eq!(
                settings
                    .borrow()
                    .get_string("Playlist/RecoveryFilePath")
                    .unwrap()
                    .as_deref(),
                Some(recovery_path.to_str().unwrap())
            );
        }

        assert!(!recovery_path.exists());
        assert!(!lock_path.exists());
        assert!(!settings.borrow().contains("Playlist/RecoveryFilePath"));
    }

    #[test]
    fn non_empty_recovery_prompts_restores_and_dismisses_initial_dirtiness() {
        let dir = TestDir::new("restore");
        let prior_file = dir.path.join("crashed_playlist.tmp");
        fs::write(&prior_file, "track_1.flac\ntrack_2.mp3\n").expect("seed recovery file");

        let settings = Rc::new(RefCell::new(InMemorySettings::new()));
        settings
            .borrow_mut()
            .set_string("Playlist/RecoveryFilePath", prior_file.to_str().unwrap().to_string());

        let mut model = MockModel::default();
        let mut agent =
            ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Playlist", &dir.path)
                .expect("agent init");

        assert!(agent.has_pending_prompt());
        assert!(!agent.is_monitoring());

        let prompt = agent.prompt().expect("prompt shown");
        assert!(prompt.visible);
        assert_eq!(prompt.window_title, RECOVERY_PROMPT_TITLE);
        assert!(prompt.text.contains("playlist model from"));

        agent
            .respond_to_prompt(PromptResponse::Yes, &mut model)
            .expect("restore succeeds");
        assert!(!agent.has_pending_prompt());
        assert!(agent.is_monitoring());
        assert_eq!(model.items, vec!["track_1.flac", "track_2.mp3"]);
        assert_eq!(model.appended_paths, vec![prior_file.clone()]);

        // Initial append fires model signals; first timer firing is dismissed without overwriting.
        agent.notify_model_changed(ModelChangeEvent::ItemsAdded, VLC_TICK_0);
        model.items.push("unsaved_after_restore.ogg".to_string());
        assert!(!agent
            .poll(VLC_TICK_0 + RECOVERY_TIMER_INTERVAL, &model)
            .expect("poll"));
        let disk = fs::read_to_string(&prior_file).expect("read disk");
        assert!(!disk.contains("unsaved_after_restore.ogg"));

        // Subsequent change after dismissal persists normally.
        let t2 = VLC_TICK_0 + RECOVERY_TIMER_INTERVAL + 100;
        agent.notify_model_changed(ModelChangeEvent::ItemsUpdated, t2);
        assert!(agent
            .poll(t2 + RECOVERY_TIMER_INTERVAL, &model)
            .expect("poll writes"));
        let disk_after = fs::read_to_string(&prior_file).expect("read updated disk");
        assert!(disk_after.contains("unsaved_after_restore.ogg"));
    }

    #[test]
    fn unanswered_prompt_preserves_recovery_file_and_settings_on_drop() {
        let dir = TestDir::new("unanswered");
        let prior_file = dir.path.join("pending.tmp");
        fs::write(&prior_file, "item_a\n").expect("seed");

        let settings = Rc::new(RefCell::new(InMemorySettings::new()));
        settings
            .borrow_mut()
            .set_string("Queue/RecoveryFilePath", prior_file.to_str().unwrap().to_string());

        let lock_path;
        {
            let agent =
                ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Queue", &dir.path)
                    .expect("init");
            assert!(agent.has_pending_prompt());
            lock_path = agent.lock_file().unwrap().lock_path().to_path_buf();
            assert!(lock_path.exists());
        }

        // Recovery data and settings key must remain intact, while the lock is released.
        assert!(prior_file.exists());
        assert!(settings.borrow().contains("Queue/RecoveryFilePath"));
        assert!(!lock_path.exists());
    }

    #[test]
    fn active_lock_blocks_second_agent_takeover() {
        let dir = TestDir::new("lock_conflict");
        let settings = Rc::new(RefCell::new(InMemorySettings::new()));

        let _first =
            ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Playlist", &dir.path)
                .expect("first agent acquires lock");

        let second =
            ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Playlist", &dir.path);
        assert!(matches!(second, Err(VlcError::Generic(_))));
    }

    #[test]
    fn empty_model_deletes_file_and_foreign_key_disconnects_monitoring() {
        let dir = TestDir::new("disconnect");
        let settings = Rc::new(RefCell::new(InMemorySettings::new()));
        let mut agent =
            ModelRecoveryAgent::with_recovery_dir(Rc::clone(&settings), "Playlist", &dir.path)
                .expect("init");
        let rec_path = agent.recovery_file_path().to_path_buf();

        let mut model = MockModel {
            items: vec!["alpha".to_string()],
            ..Default::default()
        };

        agent.notify_model_changed(ModelChangeEvent::ItemsAdded, VLC_TICK_0);
        assert!(!agent
            .poll(VLC_TICK_0 + RECOVERY_TIMER_INTERVAL - 1, &model)
            .expect("not expired yet"));
        assert!(agent
            .poll(VLC_TICK_0 + RECOVERY_TIMER_INTERVAL, &model)
            .expect("persisted"));
        assert_eq!(fs::read_to_string(&rec_path).unwrap(), "alpha");

        // Clearing the model causes the next timeout to delete the recovery file.
        model.items.clear();
        let t2 = VLC_TICK_0 + RECOVERY_TIMER_INTERVAL * 2;
        agent.notify_model_changed(ModelChangeEvent::ItemsRemoved, t2);
        assert!(!agent
            .poll(t2 + RECOVERY_TIMER_INTERVAL, &model)
            .expect("empty model removes file"));
        assert!(!rec_path.exists());

        // Another instance taking over the settings key disconnects monitoring on next write.
        model.items.push("beta".to_string());
        settings
            .borrow_mut()
            .set_string("Playlist/RecoveryFilePath", "/other/instance/file".to_string());
        let t3 = t2 + RECOVERY_TIMER_INTERVAL * 2;
        agent.notify_model_changed(ModelChangeEvent::ItemsReset, t3);
        assert!(agent
            .poll(t3 + RECOVERY_TIMER_INTERVAL, &model)
            .expect("write succeeds then disconnects"));
        assert!(!agent.is_monitoring());
        assert!(!agent.timer().is_active());
    }
}
