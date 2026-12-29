//! Pure-Rust port of `videolan/vlc` `include/vlc_update.h` (VLC software update interface).
//!
//! Upstream provenance:
//! - Source: `include/vlc_update.h` (with behavior matching `src/misc/update.c`)
//! - Copyright (C) 2005-2008 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier, Rémi Duraffort, Rafaël Carré
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Production VLC update status URL (`UPDATE_VLC_STATUS_URL` in release builds).
pub const UPDATE_VLC_STATUS_URL: &str = "https://update.videolan.org/vlc/status";

/// Testing VLC update status URL (`UPDATE_VLC_STATUS_URL` in debug builds).
pub const UPDATE_VLC_STATUS_TEST_URL: &str = "https://update-test.videolan.org/vlc/status";

/// Maximum accepted status file payload size in bytes (`UINT16_MAX - 1`).
pub const UPDATE_STATUS_MAX_BYTES: usize = u16::MAX as usize - 1;

/// C compatibility alias for [`UpdateRelease`].
#[allow(non_camel_case_types)]
pub type update_release_t = UpdateRelease;

/// C compatibility alias for [`UpdateManager`].
#[allow(non_camel_case_types)]
pub type update_t = UpdateManager;

/// Describes an update VLC release number and metadata (`struct update_release_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UpdateRelease {
    /// Version major (`i_major`).
    pub major: i32,
    /// Version minor (`i_minor`).
    pub minor: i32,
    /// Version revision (`i_revision`).
    pub revision: i32,
    /// Version extra (`i_extra`, defaults to 0 when omitted in status file).
    pub extra: i32,
    /// Download URL (`psz_url`).
    pub url: Option<String>,
    /// Release description (`psz_desc`).
    pub desc: Option<String>,
}

impl UpdateRelease {
    /// Creates a new [`UpdateRelease`] with the provided version components and optional metadata.
    pub fn new(
        major: i32,
        minor: i32,
        revision: i32,
        extra: i32,
        url: Option<String>,
        desc: Option<String>,
    ) -> Self {
        Self {
            major,
            minor,
            revision,
            extra,
            url,
            desc,
        }
    }

    /// Resets the release struct to empty state (mirrors `EmptyRelease` in `src/misc/update.c`).
    pub fn clear(&mut self) {
        self.major = 0;
        self.minor = 0;
        self.revision = 0;
        self.extra = 0;
        self.url = None;
        self.desc = None;
    }

    /// Returns the numeric version components as `[major, minor, revision, extra]`.
    pub const fn version_array(&self) -> [i32; 4] {
        [self.major, self.minor, self.revision, self.extra]
    }

    /// Formats the version as `"X.Y.Z"` or `"X.Y.Z.E"` when `extra != 0`.
    pub fn version_string(&self) -> String {
        if self.extra != 0 {
            format!(
                "{}.{}.{}.{}",
                self.major, self.minor, self.revision, self.extra
            )
        } else {
            format!("{}.{}.{}", self.major, self.minor, self.revision)
        }
    }

    /// Parses a VLC update status file payload:
    /// - Line 1: `"X.Y.Z"` or `"X.Y.Z.E"`
    /// - Line 2: binary download URL
    /// - Remaining text: non-empty release description
    pub fn parse_status_text(input: &str) -> VlcResult<Self> {
        if input.len() > UPDATE_STATUS_MAX_BYTES {
            return Err(VlcError::InvalidArg("status file too large".to_string()));
        }

        let (version_line, rest_after_version) = split_first_line_skip_eol(input);
        let (major, minor, revision, extra) = parse_version_line(version_line)?;

        let (url_line, desc_text) = split_first_line_skip_eol(rest_after_version);
        if url_line.is_empty() {
            return Err(VlcError::InvalidArg(
                "update status file is corrupted: URL missing".to_string(),
            ));
        }

        if desc_text.is_empty() {
            return Err(VlcError::InvalidArg(
                "update status file is corrupted: description missing".to_string(),
            ));
        }

        Ok(Self {
            major,
            minor,
            revision,
            extra,
            url: Some(url_line.to_string()),
            desc: Some(desc_text.to_string()),
        })
    }
}

/// Represents the currently running VLC version for upgrade comparisons.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct UpdateVersion {
    pub major: i32,
    pub minor: i32,
    pub revision: i32,
    pub extra: i32,
    /// True for non-release builds such as `-git` or `-rc` (`*PACKAGE_VERSION_DEV`).
    pub is_dev: bool,
}

impl UpdateVersion {
    /// Creates a new [`UpdateVersion`].
    pub const fn new(major: i32, minor: i32, revision: i32, extra: i32, is_dev: bool) -> Self {
        Self {
            major,
            minor,
            revision,
            extra,
            is_dev,
        }
    }

    /// Returns the numeric version components as `[major, minor, revision, extra]`.
    pub const fn version_array(&self) -> [i32; 4] {
        [self.major, self.minor, self.revision, self.extra]
    }

    /// Evaluates whether `latest` is an upgrade over `self`, matching `update_NeedUpgrade`.
    pub fn needs_upgrade(&self, latest: &UpdateRelease) -> bool {
        let current = self.version_array();
        let candidate = latest.version_array();

        for i in 0..4 {
            if candidate[i] > current[i] {
                return true;
            }
            if candidate[i] < current[i] {
                return false;
            }
        }

        // Equal numeric versions: dev/rc builds still need upgrade to the release build.
        self.is_dev
    }
}

/// Lifecycle state of an [`UpdateManager`] check/download session.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Checked(bool),
    Downloading {
        destdir: Option<String>,
    },
    Downloaded {
        destdir: Option<String>,
    },
    Aborted,
    Failed(String),
}

/// Callback type invoked when an update check finishes (`void (*callback)(void *, bool)`).
pub type UpdateCheckCallback = Box<dyn FnOnce(bool) + Send>;

/// Provider closure used to retrieve raw update status text without network I/O coupling.
pub type StatusProvider = Box<dyn Fn() -> VlcResult<String> + Send + Sync>;

/// Download handler closure receiving `(release_url, destdir, abort_flag)`.
pub type DownloadHandler = Box<dyn Fn(&str, Option<&str>, &AtomicBool) -> VlcResult<()> + Send + Sync>;

/// Over-the-air VLC software update manager (`struct update_t`).
pub struct UpdateManager {
    current_version: UpdateVersion,
    release: UpdateRelease,
    state: UpdateState,
    download_aborted: Arc<AtomicBool>,
    download_destdir: Option<String>,
    status_provider: Option<StatusProvider>,
    download_handler: Option<DownloadHandler>,
}

impl fmt::Debug for UpdateManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateManager")
            .field("current_version", &self.current_version)
            .field("release", &self.release)
            .field("state", &self.state)
            .field(
                "download_aborted",
                &self.download_aborted.load(Ordering::SeqCst),
            )
            .field("download_destdir", &self.download_destdir)
            .field("has_status_provider", &self.status_provider.is_some())
            .field("has_download_handler", &self.download_handler.is_some())
            .finish()
    }
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    /// Creates a new [`UpdateManager`] with default version (`0.0.0.0`, non-dev).
    pub fn new() -> Self {
        Self::with_current_version(UpdateVersion::default())
    }

    /// Creates a new [`UpdateManager`] configured with the running application version.
    pub fn with_current_version(current_version: UpdateVersion) -> Self {
        Self {
            current_version,
            release: UpdateRelease::default(),
            state: UpdateState::Idle,
            download_aborted: Arc::new(AtomicBool::new(false)),
            download_destdir: None,
            status_provider: None,
            download_handler: None,
        }
    }

    /// Registers a status provider used by [`Self::check`].
    pub fn set_status_provider<F>(&mut self, provider: F)
    where
        F: Fn() -> VlcResult<String> + Send + Sync + 'static,
    {
        self.status_provider = Some(Box::new(provider));
    }

    /// Registers a download handler used by [`Self::download`].
    pub fn set_download_handler<F>(&mut self, handler: F)
    where
        F: Fn(&str, Option<&str>, &AtomicBool) -> VlcResult<()> + Send + Sync + 'static,
    {
        self.download_handler = Some(Box::new(handler));
    }

    /// Returns the running version configured on this manager.
    pub const fn current_version(&self) -> UpdateVersion {
        self.current_version
    }

    /// Returns the current lifecycle state.
    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    /// Returns the shared abort flag for active downloads.
    pub fn download_abort_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.download_aborted)
    }

    /// Signals any active download to abort.
    pub fn abort_download(&mut self) {
        self.download_aborted.store(true, Ordering::SeqCst);
        self.state = UpdateState::Aborted;
    }

    /// Checks for updates using the configured status provider and invokes `callback`.
    pub fn check<F>(&mut self, callback: F)
    where
        F: FnOnce(bool),
    {
        self.state = UpdateState::Checking;
        self.release.clear();

        let ok = match self.status_provider.as_ref() {
            Some(provider) => match provider() {
                Ok(text) => match UpdateRelease::parse_status_text(&text) {
                    Ok(release) => {
                        self.release = release;
                        true
                    }
                    Err(_) => false,
                },
                Err(_) => false,
            },
            None => false,
        };

        self.state = UpdateState::Checked(ok);
        callback(ok);
    }

    /// Checks for updates directly from an in-memory status file payload and invokes `callback`.
    pub fn check_with_status_text<F>(&mut self, status_text: &str, callback: F) -> bool
    where
        F: FnOnce(bool),
    {
        self.state = UpdateState::Checking;
        self.release.clear();

        let ok = match UpdateRelease::parse_status_text(status_text) {
            Ok(release) => {
                self.release = release;
                true
            }
            Err(_) => false,
        };

        self.state = UpdateState::Checked(ok);
        callback(ok);
        ok
    }

    /// Returns `true` if the fetched release is newer than `current_version`.
    pub fn need_upgrade(&self) -> bool {
        self.current_version.needs_upgrade(&self.release)
    }

    /// Initiates or executes downloading the update package into `destdir`.
    pub fn download(&mut self, destdir: Option<&str>) -> VlcResult<()> {
        let url = self
            .release
            .url
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("no release URL available to download".to_string()))?;

        // Abort any prior in-flight download before resetting the flag for the new transfer.
        self.download_aborted.store(false, Ordering::SeqCst);
        let dest = destdir.map(str::to_string);
        self.download_destdir = dest.clone();
        self.state = UpdateState::Downloading {
            destdir: dest.clone(),
        };

        if let Some(handler) = self.download_handler.as_ref() {
            match handler(&url, dest.as_deref(), &self.download_aborted) {
                Ok(()) => {
                    if self.download_aborted.load(Ordering::SeqCst) {
                        self.state = UpdateState::Aborted;
                    } else {
                        self.state = UpdateState::Downloaded { destdir: dest };
                    }
                    Ok(())
                }
                Err(err) => {
                    self.state = UpdateState::Failed(err.to_string());
                    Err(err)
                }
            }
        } else {
            Ok(())
        }
    }

    /// Returns a reference to the latest parsed [`UpdateRelease`] (`update_GetRelease`).
    pub fn get_release(&self) -> &UpdateRelease {
        &self.release
    }

    /// Returns a mutable reference to the underlying [`UpdateRelease`].
    pub fn get_release_mut(&mut self) -> &mut UpdateRelease {
        &mut self.release
    }
}

/// Allocates a new update manager (`update_New`).
pub fn update_new() -> Box<UpdateManager> {
    Box::new(UpdateManager::new())
}

/// Releases an update manager after signalling any active download to abort (`update_Delete`).
pub fn update_delete(mut update: Box<UpdateManager>) {
    update.abort_download();
}

/// Performs an update check and invokes `callback(ok)` (`update_Check`).
pub fn update_check<F>(update: &mut UpdateManager, callback: F)
where
    F: FnOnce(bool),
{
    update.check(callback);
}

/// Checks whether the fetched release requires an upgrade (`update_NeedUpgrade`).
pub fn update_need_upgrade(update: &UpdateManager) -> bool {
    update.need_upgrade()
}

/// Starts downloading the release binary into `destdir` (`update_Download`).
pub fn update_download(update: &mut UpdateManager, destdir: Option<&str>) -> VlcResult<()> {
    update.download(destdir)
}

/// Retrieves the release record stored on `update` (`update_GetRelease`).
pub fn update_get_release(update: &UpdateManager) -> &UpdateRelease {
    update.get_release()
}

fn split_first_line_skip_eol(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut line_end = 0;
    while line_end < bytes.len() && bytes[line_end] != b'\r' && bytes[line_end] != b'\n' {
        line_end += 1;
    }

    let mut rest_start = line_end;
    while rest_start < bytes.len() && (bytes[rest_start] == b'\r' || bytes[rest_start] == b'\n') {
        rest_start += 1;
    }

    (&s[..line_end], &s[rest_start..])
}

fn parse_version_line(line: &str) -> VlcResult<(i32, i32, i32, i32)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("update version line is empty".to_string()));
    }

    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 && parts.len() != 4 {
        return Err(VlcError::InvalidArg(format!(
            "update version false formatted: {trimmed}"
        )));
    }

    let parse_part = |raw: &str| -> VlcResult<i32> {
        raw.trim().parse::<i32>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid version number component: {raw}"))
        })
    };

    let major = parse_part(parts[0])?;
    let minor = parse_part(parts[1])?;
    let revision = parse_part(parts[2])?;
    let extra = if parts.len() == 4 {
        parse_part(parts[3])?
    } else {
        0
    };

    Ok((major, minor, revision, extra))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_status_three_and_four_part_versions() {
        let status_3 = "3.0.21\nhttps://get.videolan.org/vlc/3.0.21/win64/vlc-3.0.21-win64.exe\nSecurity and bugfix release.\n";
        let rel_3 = UpdateRelease::parse_status_text(status_3).expect("valid 3-part status");
        assert_eq!(rel_3.version_array(), [3, 0, 21, 0]);
        assert_eq!(rel_3.version_string(), "3.0.21");
        assert_eq!(
            rel_3.url.as_deref(),
            Some("https://get.videolan.org/vlc/3.0.21/win64/vlc-3.0.21-win64.exe")
        );
        assert_eq!(rel_3.desc.as_deref(), Some("Security and bugfix release.\n"));

        let status_4 = "4.0.1.2\r\nhttps://example.org/vlc.dmg\r\nLine 1\r\nLine 2";
        let rel_4 = UpdateRelease::parse_status_text(status_4).expect("valid 4-part status");
        assert_eq!(rel_4.version_array(), [4, 0, 1, 2]);
        assert_eq!(rel_4.version_string(), "4.0.1.2");
        assert_eq!(rel_4.url.as_deref(), Some("https://example.org/vlc.dmg"));
        assert_eq!(rel_4.desc.as_deref(), Some("Line 1\r\nLine 2"));
    }

    #[test]
    fn parse_status_rejects_corrupted_or_oversized_payloads() {
        assert!(UpdateRelease::parse_status_text("3.0\nhttps://x\ndesc").is_err());
        assert!(UpdateRelease::parse_status_text("3.0.1\n\ndesc").is_err());
        assert!(UpdateRelease::parse_status_text("3.0.1\nhttps://x\n").is_err());

        let oversized = "a".repeat(UPDATE_STATUS_MAX_BYTES + 1);
        assert!(UpdateRelease::parse_status_text(&oversized).is_err());
    }

    #[test]
    fn need_upgrade_matches_vlc_version_precedence_and_dev_flag() {
        let mut mgr = UpdateManager::with_current_version(UpdateVersion::new(3, 0, 20, 0, false));
        mgr.check_with_status_text("3.0.21\nhttps://example.org/vlc\nNew release", |ok| {
            assert!(ok);
        });
        assert!(update_need_upgrade(&mgr));

        // Older candidate must not trigger upgrade.
        mgr.check_with_status_text("3.0.19\nhttps://example.org/vlc\nOlder", |ok| {
            assert!(ok);
        });
        assert!(!update_need_upgrade(&mgr));

        // Equal version only triggers upgrade when current build is a -git/-rc dev build.
        mgr.check_with_status_text("3.0.20\nhttps://example.org/vlc\nSame", |ok| {
            assert!(ok);
        });
        assert!(!update_need_upgrade(&mgr));

        let mut dev_mgr =
            UpdateManager::with_current_version(UpdateVersion::new(3, 0, 20, 0, true));
        dev_mgr.check_with_status_text("3.0.20\nhttps://example.org/vlc\nRelease", |ok| {
            assert!(ok);
        });
        assert!(update_need_upgrade(&dev_mgr));
    }

    #[test]
    fn check_failure_clears_previous_release_and_invokes_callback_false() {
        let mut mgr = update_new();
        mgr.check_with_status_text("3.0.21\nhttps://example.org/vlc\nValid", |ok| {
            assert!(ok);
        });
        assert_eq!(update_get_release(&mgr).major, 3);

        let mut callback_result = None;
        update_check(&mut mgr, |ok| {
            callback_result = Some(ok);
        });
        assert_eq!(callback_result, Some(false));
        assert_eq!(update_get_release(&mgr), &UpdateRelease::default());
        assert_eq!(mgr.state(), &UpdateState::Checked(false));
        update_delete(mgr);
    }

    #[test]
    fn download_and_abort_transitions_work_without_panics() {
        let mut mgr = UpdateManager::new();
        assert!(update_download(&mut mgr, Some("/tmp")).is_err());

        mgr.set_status_provider(|| {
            Ok("3.0.21\nhttps://example.org/vlc.exe\nReady to download".to_string())
        });
        mgr.set_download_handler(|url, destdir, aborted| {
            assert_eq!(url, "https://example.org/vlc.exe");
            assert_eq!(destdir, Some("C:/Downloads"));
            assert!(!aborted.load(Ordering::SeqCst));
            Ok(())
        });

        update_check(&mut mgr, |ok| assert!(ok));
        update_download(&mut mgr, Some("C:/Downloads")).expect("download succeeds");
        assert_eq!(
            mgr.state(),
            &UpdateState::Downloaded {
                destdir: Some("C:/Downloads".to_string())
            }
        );

        mgr.abort_download();
        assert!(mgr.download_abort_flag().load(Ordering::SeqCst));
        assert_eq!(mgr.state(), &UpdateState::Aborted);
    }
}
