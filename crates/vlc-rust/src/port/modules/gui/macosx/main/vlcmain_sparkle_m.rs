//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain+Sparkle.m`
//! (and its interface contract in `modules/gui/macosx/main/VLCMain+Sparkle.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Authors: Felix Paul Kühne, Claudio Cambra.
//! Licensed under GPL-2.0-or-later (as published by the Free Software Foundation;
//! either version 2 of the License, or any later version).

use std::fmt;

use crate::prelude::*;

/// Sparkle Appcast feed URL for Intel x86_64 macOS builds (`kIntel64UpdateURLString`).
pub const K_INTEL64_UPDATE_URL_STRING: &str =
    "https://update.videolan.org/vlc/sparkle/vlc-intel64.xml";

/// Sparkle Appcast feed URL for Apple Silicon arm64 macOS builds (`kARM64UpdateURLString`).
pub const K_ARM64_UPDATE_URL_STRING: &str =
    "https://update.videolan.org/vlc/sparkle/vlc-arm64.xml";

/// NSError domain reported when Sparkle update checks are blocked by VLC state.
pub const SPARKLE_ERROR_DOMAIN: &str = "org.videolan.vlc.Sparkle";

/// NSError code reported when active video playback prevents an update check.
pub const SPARKLE_ERROR_CODE_PLAYING_VIDEO: isize = 1;

/// Localized diagnostic message when active video playback prevents an update check.
pub const SPARKLE_PLAYING_VIDEO_DESCRIPTION: &str = "VLC is currently playing video.";

/// Sparkle update check kind (`SPUUpdateCheck`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpuUpdateCheck {
    /// Interactive or scheduled check for updates.
    Updates,
    /// Silent background check for updates.
    UpdatesInBackground,
    /// Check retrieving update metadata / release notes only.
    UpdateInformation,
}

/// Architecture classification matching upstream `#ifdef __x86_64__` / `__arm64__`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SparkleHostArch {
    /// `x86_64` host (may run translated under Rosetta 2 on Apple Silicon).
    X86_64,
    /// Native `arm64` / Apple Silicon host.
    Arm64,
    /// Unsupported compile/runtime architecture (`#error unsupported architecture`).
    Unsupported,
}

impl SparkleHostArch {
    /// Returns the compile-time target architecture mapped to upstream branches.
    pub const fn current() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Self::X86_64
        }
        #[cfg(target_arch = "aarch64")]
        {
            Self::Arm64
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Self::Unsupported
        }
    }
}

/// Structured representation of an `NSError` passed to or returned by `SPUUpdaterDelegate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SparkleError {
    pub domain: String,
    pub code: isize,
    pub localized_description: String,
}

impl SparkleError {
    /// Creates a new `SparkleError`.
    pub fn new(
        domain: impl Into<String>,
        code: isize,
        localized_description: impl Into<String>,
    ) -> Self {
        Self {
            domain: domain.into(),
            code,
            localized_description: localized_description.into(),
        }
    }

    /// Creates the error returned when video playback blocks a Sparkle update check.
    pub fn active_video_playback() -> Self {
        Self::new(
            SPARKLE_ERROR_DOMAIN,
            SPARKLE_ERROR_CODE_PLAYING_VIDEO,
            SPARKLE_PLAYING_VIDEO_DESCRIPTION,
        )
    }

    /// Converts this Sparkle error into a standard [`VlcError`].
    pub fn to_vlc_error(&self) -> VlcError {
        VlcError::Generic(format!(
            "{} (code {}): {}",
            self.domain, self.code, self.localized_description
        ))
    }
}

impl fmt::Display for SparkleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}): {}",
            self.domain, self.code, self.localized_description
        )
    }
}

impl std::error::Error for SparkleError {}

/// Metadata describing an appcast item (`SUAppcastItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SuAppcastItem {
    pub version_string: String,
    pub display_version_string: String,
    pub file_url: String,
}

impl SuAppcastItem {
    /// Creates an appcast item descriptor.
    pub fn new(
        version_string: impl Into<String>,
        display_version_string: impl Into<String>,
        file_url: impl Into<String>,
    ) -> Self {
        Self {
            version_string: version_string.into(),
            display_version_string: display_version_string.into(),
            file_url: file_url.into(),
        }
    }
}

/// State of the `SPUStandardUpdaterController` owned by `VLCMain`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuStandardUpdaterController {
    pub starting_updater: bool,
    pub updater_delegate_attached: bool,
    pub user_driver_delegate_attached: bool,
    pub last_installed_version: Option<String>,
}

impl SpuStandardUpdaterController {
    /// Mirrors `[[SPUStandardUpdaterController alloc] initWithStartingUpdater:YES updaterDelegate:self userDriverDelegate:nil]`.
    pub fn new(
        starting_updater: bool,
        updater_delegate_attached: bool,
        user_driver_delegate_attached: bool,
    ) -> Self {
        Self {
            starting_updater,
            updater_delegate_attached,
            user_driver_delegate_attached,
            last_installed_version: None,
        }
    }
}

/// Log severity corresponding to VLC's `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SparkleLogLevel {
    Debug,
    Warning,
    Error,
}

/// Recorded interface log message emitted via `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SparkleLogEntry {
    pub level: SparkleLogLevel,
    pub message: String,
}

/// Observable host state modeled from `VLCMain`, `NSApp`, and `VLCPlayQueueController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SparkleHostState {
    /// `[self.playQueueController.playerController activeVideoPlayback]`
    pub active_video_playback: bool,
    /// `[self processIsTranslated]` (> 0 means Rosetta translation is active).
    pub process_is_translated: i32,
    /// `OSX_BIGSUR_AND_HIGHER` runtime check (macOS 11+).
    pub osx_bigsur_and_higher: bool,
    /// Target/simulated host architecture.
    pub arch: SparkleHostArch,
    /// Tracks `[NSApp activateIgnoringOtherApps:YES]`.
    pub app_activated_ignoring_other_apps: bool,
    /// Tracks `[self.playQueueController stopPlayback]` invocations.
    pub playback_stop_count: u32,
}

impl Default for SparkleHostState {
    fn default() -> Self {
        Self {
            active_video_playback: false,
            process_is_translated: 0,
            osx_bigsur_and_higher: true,
            arch: SparkleHostArch::current(),
            app_activated_ignoring_other_apps: false,
            playback_stop_count: 0,
        }
    }
}

/// Pure-Rust representation of `VLCMain (Sparkle)` implementing `<SPUUpdaterDelegate>`.
#[derive(Debug, Clone, Default)]
pub struct VlcMainSparkle {
    pub sparkle_updater_controller: Option<SpuStandardUpdaterController>,
    pub host: SparkleHostState,
    pub logs: Vec<SparkleLogEntry>,
}

impl VlcMainSparkle {
    /// Creates a new `VlcMainSparkle` instance with default host state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `VlcMainSparkle` instance with explicit host state.
    pub fn with_host_state(host: SparkleHostState) -> Self {
        Self {
            sparkle_updater_controller: None,
            host,
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: SparkleLogLevel, message: impl Into<String>) {
        self.logs.push(SparkleLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Ports `-[VLCMain(Sparkle) setupSparkle]`.
    ///
    /// Initializes `sparkleUpdaterController` with `startingUpdater = true`,
    /// `updaterDelegate = self`, and `userDriverDelegate = nil`.
    pub fn setup_sparkle(&mut self) {
        self.sparkle_updater_controller = Some(SpuStandardUpdaterController::new(
            true,
            true,
            false,
        ));
    }

    /// Ports `-[VLCMain(Sparkle) updater:willInstallUpdate:]`.
    ///
    /// Activates the application ignoring other apps and stops active play queue playback
    /// immediately before Sparkle installs the downloaded update.
    pub fn updater_will_install_update(&mut self, update: &SuAppcastItem) {
        self.host.app_activated_ignoring_other_apps = true;
        self.host.playback_stop_count = self.host.playback_stop_count.saturating_add(1);
        self.host.active_video_playback = false;
        if let Some(controller) = self.sparkle_updater_controller.as_mut() {
            controller.last_installed_version = Some(update.version_string.clone());
        }
    }

    /// Ports `-[VLCMain(Sparkle) updater:mayPerformUpdateCheck:error:]`.
    ///
    /// Prevents Sparkle from running an update check while video playback is active,
    /// returning `SparkleError` matching domain `"org.videolan.vlc.Sparkle"` and code `1`.
    pub fn updater_may_perform_update_check(
        &self,
        _update_check: SpuUpdateCheck,
    ) -> Result<(), SparkleError> {
        if self.host.active_video_playback {
            return Err(SparkleError::active_video_playback());
        }
        Ok(())
    }

    /// Ports `-[VLCMain(Sparkle) feedURLStringForUpdater:]`.
    ///
    /// Selects the Sparkle appcast XML URL for the host architecture, automatically
    /// upgrading translated x86_64 processes on macOS Big Sur and newer to the
    /// native ARM-64 binary feed.
    pub fn feed_url_string_for_updater(&mut self) -> VlcResult<&'static str> {
        match self.host.arch {
            SparkleHostArch::X86_64 => {
                if self.host.osx_bigsur_and_higher && self.host.process_is_translated > 0 {
                    self.log(
                        SparkleLogLevel::Debug,
                        "Process is translated. On update, VLC will install the native ARM-64 binary.",
                    );
                    return Ok(K_ARM64_UPDATE_URL_STRING);
                }
                Ok(K_INTEL64_UPDATE_URL_STRING)
            }
            SparkleHostArch::Arm64 => Ok(K_ARM64_UPDATE_URL_STRING),
            SparkleHostArch::Unsupported => {
                Err(VlcError::Unsupported("unsupported architecture".to_string()))
            }
        }
    }

    /// Ports `-[VLCMain(Sparkle) updaterDidNotFindUpdate:error:]`.
    pub fn updater_did_not_find_update(&mut self, _error: Option<&SparkleError>) {
        self.log(SparkleLogLevel::Debug, "No update found");
    }

    /// Ports `-[VLCMain(Sparkle) updater:failedToDownloadUpdate:error:]`.
    pub fn updater_failed_to_download_update(
        &mut self,
        _item: &SuAppcastItem,
        error: &SparkleError,
    ) {
        self.log(
            SparkleLogLevel::Warning,
            format!("Failed to download update with error {}", error.code),
        );
    }

    /// Ports `-[VLCMain(Sparkle) updater:didAbortWithError:]`.
    pub fn updater_did_abort_with_error(&mut self, error: &SparkleError) {
        self.log(
            SparkleLogLevel::Error,
            format!("Updater aborted with error {}", error.code),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_sparkle_initializes_controller_with_expected_flags() {
        let mut sparkle = VlcMainSparkle::new();
        assert!(sparkle.sparkle_updater_controller.is_none());

        sparkle.setup_sparkle();
        let ctrl = sparkle
            .sparkle_updater_controller
            .as_ref()
            .expect("controller should be initialized");
        assert!(ctrl.starting_updater);
        assert!(ctrl.updater_delegate_attached);
        assert!(!ctrl.user_driver_delegate_attached);
    }

    #[test]
    fn update_check_is_blocked_during_active_video_playback() {
        let mut sparkle = VlcMainSparkle::with_host_state(SparkleHostState {
            active_video_playback: true,
            ..SparkleHostState::default()
        });

        let err = sparkle
            .updater_may_perform_update_check(SpuUpdateCheck::UpdatesInBackground)
            .expect_err("video playback must block update check");
        assert_eq!(err.domain, SPARKLE_ERROR_DOMAIN);
        assert_eq!(err.code, 1);
        assert_eq!(err.localized_description, "VLC is currently playing video.");

        let item = SuAppcastItem::new(
            "4.0.0",
            "4.0.0",
            "https://update.videolan.org/vlc/sparkle/vlc.dmg",
        );
        sparkle.updater_will_install_update(&item);
        assert!(sparkle.host.app_activated_ignoring_other_apps);
        assert_eq!(sparkle.host.playback_stop_count, 1);
        assert!(
            sparkle
                .updater_may_perform_update_check(SpuUpdateCheck::Updates)
                .is_ok()
        );
    }

    #[test]
    fn feed_url_selects_arch_and_rosetta_translation() {
        let mut intel_native = VlcMainSparkle::with_host_state(SparkleHostState {
            arch: SparkleHostArch::X86_64,
            osx_bigsur_and_higher: true,
            process_is_translated: 0,
            ..SparkleHostState::default()
        });
        assert_eq!(
            intel_native.feed_url_string_for_updater().unwrap(),
            K_INTEL64_UPDATE_URL_STRING
        );
        assert!(intel_native.logs.is_empty());

        let mut intel_rosetta = VlcMainSparkle::with_host_state(SparkleHostState {
            arch: SparkleHostArch::X86_64,
            osx_bigsur_and_higher: true,
            process_is_translated: 1,
            ..SparkleHostState::default()
        });
        assert_eq!(
            intel_rosetta.feed_url_string_for_updater().unwrap(),
            K_ARM64_UPDATE_URL_STRING
        );
        assert_eq!(
            intel_rosetta.logs,
            vec![SparkleLogEntry {
                level: SparkleLogLevel::Debug,
                message: "Process is translated. On update, VLC will install the native ARM-64 binary.".to_string(),
            }]
        );

        let mut arm64 = VlcMainSparkle::with_host_state(SparkleHostState {
            arch: SparkleHostArch::Arm64,
            ..SparkleHostState::default()
        });
        assert_eq!(
            arm64.feed_url_string_for_updater().unwrap(),
            K_ARM64_UPDATE_URL_STRING
        );

        let mut unsupported = VlcMainSparkle::with_host_state(SparkleHostState {
            arch: SparkleHostArch::Unsupported,
            ..SparkleHostState::default()
        });
        assert!(matches!(
            unsupported.feed_url_string_for_updater(),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn delegate_error_callbacks_emit_expected_log_levels() {
        let mut sparkle = VlcMainSparkle::new();
        let item = SuAppcastItem::default();
        let dl_err = SparkleError::new("NSURLErrorDomain", -1009, "offline");
        let abort_err = SparkleError::new("SUSparkleErrorDomain", 42, "aborted");

        sparkle.updater_did_not_find_update(None);
        sparkle.updater_failed_to_download_update(&item, &dl_err);
        sparkle.updater_did_abort_with_error(&abort_err);

        assert_eq!(
            sparkle.logs,
            vec![
                SparkleLogEntry {
                    level: SparkleLogLevel::Debug,
                    message: "No update found".to_string(),
                },
                SparkleLogEntry {
                    level: SparkleLogLevel::Warning,
                    message: "Failed to download update with error -1009".to_string(),
                },
                SparkleLogEntry {
                    level: SparkleLogLevel::Error,
                    message: "Updater aborted with error 42".to_string(),
                },
            ]
        );
    }
}
