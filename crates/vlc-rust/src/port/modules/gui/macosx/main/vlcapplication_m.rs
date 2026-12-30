//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCApplication.m`
//! (and its companion interface `modules/gui/macosx/main/VLCApplication.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/main/VLCApplication.m`
//! - Copyright (C) 2002-2019 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne, Pierre d'Herbemont, David Fuhrmann
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::path::{Path, PathBuf};
use std::thread::{self, ThreadId};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Configuration key queried via `config_GetInt("macosx-icon-change")`.
pub const MACOSX_ICON_CHANGE_CONFIG_KEY: &str = "macosx-icon-change";

/// Notification name observed on `NSNotificationCenter.defaultCenter`.
pub const APP_DID_BECOME_ACTIVE_NOTIFICATION: &str = "NSApplicationDidBecomeActiveNotification";

/// First ordinal day of the Gregorian year (1-indexed) on which winter holidays
/// theming becomes active (`dayOfYear >= 354`, i.e. December 20 in non-leap years).
pub const WINTER_HOLIDAYS_START_DAY_OF_YEAR: u32 = 354;

/// Alert style matching Cocoa's `NSAlertStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AlertStyle {
    Warning,
    Informational,
    Critical,
}

/// User selection from the relocation modal alert (`NSAlertFirstButtonReturn`,
/// `NSAlertSecondButtonReturn`, `NSAlertThirdButtonReturn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RelocationChoice {
    /// First button (`NSAlertFirstButtonReturn`): `"Restart"`.
    Restart,
    /// Second button (`NSAlertSecondButtonReturn`): `"Quit"`.
    Quit,
    /// Third button (`NSAlertThirdButtonReturn`): `"Continue (Not Recommended)"`.
    Continue,
}

/// Descriptor for the modal alert displayed when the running application bundle
/// has been moved or renamed while active.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RelocationAlert {
    pub style: AlertStyle,
    pub message_text: String,
    pub informative_text: String,
    pub buttons: [String; 3],
}

impl RelocationAlert {
    /// Constructs the canonical relocation warning alert matching `VLCApplication.m`.
    pub fn moved_or_renamed() -> Self {
        Self {
            style: AlertStyle::Critical,
            message_text: String::from("VLC has been moved or renamed"),
            informative_text: String::from(
                "To prevent errors, VLC must be relaunched.\n\n\
                 If you cannot quit immediately, click Continue, then quit and relaunch as soon as possible to avoid problems.",
            ),
            buttons: [
                String::from("Restart"),
                String::from("Quit"),
                String::from("Continue (Not Recommended)"),
            ],
        }
    }
}

/// Application icon variant returned by `VLCApplication::vlc_app_icon_image`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcAppIcon {
    /// Standard VLC cone (`NSImage.VLCAppIconImage`).
    Default,
    /// Seasonal Father Xmas hat cone (`NSImage.VLCXmasAppIconImage`),
    /// active when `winter_holidays_theming` is enabled and available.
    WinterHolidays,
}

impl VlcAppIcon {
    /// Returns the upstream Cocoa image helper symbol name.
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::Default => "VLCAppIconImage",
            Self::WinterHolidays => "VLCXmasAppIconImage",
        }
    }
}

/// Lightweight handle representing `intf_thread_t*` passed via `setIntf:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct IntfThreadRef {
    pub id: u64,
}

impl IntfThreadRef {
    pub const fn new(id: u64) -> Self {
        Self { id }
    }
}

/// Outcome returned by [`VlcApplication::app_became_active`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AppActiveOutcome {
    /// Current bundle URL is still reachable; no action required.
    BundleReachable,
    /// User chose `"Continue (Not Recommended)"`.
    Continued,
    /// User chose `"Quit"`; `terminate` was invoked.
    Terminated,
    /// User chose `"Restart"`; relaunch of the saved file-reference URL was attempted
    /// and `terminate` was invoked.
    RestartedAndTerminated { relaunch_succeeded: bool },
}

/// Platform abstraction for Cocoa / libvlc interactions invoked by [`VlcApplication`].
pub trait VlcApplicationHost {
    /// Queries an integer VLC config option (`config_GetInt`).
    fn config_get_int(&self, key: &str) -> i64;

    /// Returns the current Gregorian ordinal day of year (`1..=366`).
    fn current_day_of_year(&self) -> u32;

    /// Returns the bundle URL/path (`[[NSBundle mainBundle] bundleURL]`).
    fn bundle_path(&self) -> PathBuf;

    /// Resolves a persistent file-reference path (`[bundleURL fileReferenceURL]`).
    fn resolve_file_reference(&self, bundle_path: &Path) -> PathBuf {
        bundle_path.to_path_buf()
    }

    /// Checks whether the bundle URL is currently reachable
    /// (`checkResourceIsReachableAndReturnError:`).
    fn is_bundle_reachable(&self, bundle_path: &Path) -> bool;

    /// Loads the seasonal winter-holidays icon (`NSImage.VLCXmasAppIconImage`), if available.
    fn load_xmas_app_icon(&self) -> Option<VlcAppIcon> {
        Some(VlcAppIcon::WinterHolidays)
    }

    /// Loads the standard VLC icon (`NSImage.VLCAppIconImage`).
    fn load_default_app_icon(&self) -> Option<VlcAppIcon> {
        Some(VlcAppIcon::Default)
    }

    /// Presents the modal relocation alert (`[alert runModal]`) and returns the user's choice.
    fn run_relocation_alert(&mut self, alert: &RelocationAlert) -> RelocationChoice;

    /// Launches a new application instance (`NSWorkspaceLaunchNewInstance`) at `app_url`.
    fn launch_new_instance(&mut self, app_url: &Path) -> bool;

    /// Activates the application ignoring other apps (`[self activateIgnoringOtherApps:YES]`).
    fn activate_ignoring_other_apps(&mut self, ignore_other_apps: bool);

    /// Triggers libvlc shutdown (`libvlc_Quit(vlc_object_instance(_intf))`).
    fn libvlc_quit(&mut self, intf: Option<IntfThreadRef>);
}

/// Default standard-library implementation of [`VlcApplicationHost`] for non-GUI / headless
/// checks and real Gregorian date computation.
#[derive(Debug, Clone)]
pub struct StdApplicationHost {
    bundle_path: PathBuf,
    icon_change_enabled: i64,
}

impl StdApplicationHost {
    pub fn new(bundle_path: impl Into<PathBuf>, icon_change_enabled: i64) -> Self {
        Self {
            bundle_path: bundle_path.into(),
            icon_change_enabled,
        }
    }
}

impl VlcApplicationHost for StdApplicationHost {
    fn config_get_int(&self, key: &str) -> i64 {
        if key == MACOSX_ICON_CHANGE_CONFIG_KEY {
            self.icon_change_enabled
        } else {
            0
        }
    }

    fn current_day_of_year(&self) -> u32 {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        gregorian_day_of_year_from_unix_secs(secs)
    }

    fn bundle_path(&self) -> PathBuf {
        self.bundle_path.clone()
    }

    fn resolve_file_reference(&self, bundle_path: &Path) -> PathBuf {
        std::fs::canonicalize(bundle_path).unwrap_or_else(|_| bundle_path.to_path_buf())
    }

    fn is_bundle_reachable(&self, bundle_path: &Path) -> bool {
        bundle_path.exists()
    }

    fn run_relocation_alert(&mut self, _alert: &RelocationAlert) -> RelocationChoice {
        RelocationChoice::Quit
    }

    fn launch_new_instance(&mut self, _app_url: &Path) -> bool {
        false
    }

    fn activate_ignoring_other_apps(&mut self, _ignore_other_apps: bool) {}

    fn libvlc_quit(&mut self, _intf: Option<IntfThreadRef>) {}
}

/// Returns `true` if `year` is a Gregorian leap year.
pub const fn is_gregorian_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Computes the 1-indexed ordinal day of the Gregorian year (`1..=366`) for `(year, month, day)`.
pub const fn gregorian_day_of_year(year: i64, month: u32, day: u32) -> u32 {
    const CUMULATIVE_DAYS: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let idx = if month >= 1 && month <= 12 {
        (month - 1) as usize
    } else {
        0
    };
    let leap_bonus = if month > 2 && is_gregorian_leap_year(year) {
        1
    } else {
        0
    };
    CUMULATIVE_DAYS[idx] + leap_bonus + day
}

/// Converts a UTC Unix timestamp (seconds since 1970-01-01T00:00:00Z) to the
/// 1-indexed Gregorian ordinal day of year (`1..=366`).
pub fn gregorian_day_of_year_from_unix_secs(unix_secs: i64) -> u32 {
    let days = unix_secs.div_euclid(86_400);
    // Civil-from-days algorithm (Howard Hinnant, epoch 1970-01-01).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    gregorian_day_of_year(year, m, d)
}

/// Evaluates whether winter holidays theming should be activated (`config_GetInt("macosx-icon-change")`
/// non-zero and `day_of_year >= 354`).
pub const fn should_enable_winter_holidays_theming(icon_change_value: i64, day_of_year: u32) -> bool {
    icon_change_value != 0 && day_of_year >= WINTER_HOLIDAYS_START_DAY_OF_YEAR
}

/// Pure-Rust representation of macOS `VLCApplication : NSApplication`.
#[derive(Debug)]
pub struct VlcApplication {
    app_location_url: PathBuf,
    vlc_app_icon_image: Option<VlcAppIcon>,
    intf: Option<IntfThreadRef>,
    winter_holidays_theming: bool,
    observer_registered: bool,
    terminated: bool,
    main_thread_id: ThreadId,
}

impl VlcApplication {
    /// Initializes `VlcApplication` (`- (instancetype)init`):
    /// - Registers for `NSApplicationDidBecomeActiveNotification`.
    /// - Captures a file reference to the application's initial bundle location.
    /// - Enables `winter_holidays_theming` when `"macosx-icon-change"` is non-zero
    ///   and the Gregorian day of year is `>= 354`.
    pub fn new(host: &dyn VlcApplicationHost) -> Self {
        let bundle_path = host.bundle_path();
        let app_location_url = host.resolve_file_reference(&bundle_path);

        let icon_change = host.config_get_int(MACOSX_ICON_CHANGE_CONFIG_KEY);
        let day_of_year = host.current_day_of_year();
        let winter_holidays_theming =
            should_enable_winter_holidays_theming(icon_change, day_of_year);

        Self {
            app_location_url,
            vlc_app_icon_image: None,
            intf: None,
            winter_holidays_theming,
            observer_registered: true,
            terminated: false,
            main_thread_id: thread::current().id(),
        }
    }

    /// Sets the associated interface thread (`- (void)setIntf:(intf_thread_t*)intf`).
    pub fn set_intf(&mut self, intf: Option<IntfThreadRef>) {
        self.intf = intf;
    }

    /// Returns the currently associated interface thread handle, if any.
    pub const fn intf(&self) -> Option<IntfThreadRef> {
        self.intf
    }

    /// Returns the saved persistent file-reference path to the application bundle.
    pub fn app_location_url(&self) -> &Path {
        &self.app_location_url
    }

    /// Returns whether winter holidays theming is active (`@property winterHolidaysTheming`).
    pub const fn winter_holidays_theming(&self) -> bool {
        self.winter_holidays_theming
    }

    /// Returns whether the `NSApplicationDidBecomeActiveNotification` observer is registered.
    pub const fn is_observer_registered(&self) -> bool {
        self.observer_registered
    }

    /// Returns whether `terminate:` has been invoked on this application instance.
    pub const fn is_terminated(&self) -> bool {
        self.terminated
    }

    /// Lazily resolves and caches the unscaled VLC application icon image
    /// (`- (NSImage *)vlcAppIconImage`).
    ///
    /// Mirrors upstream `NSAssert(NSThread.isMainThread, ...)` by returning an error
    /// if invoked from a thread other than the main thread that initialized `VlcApplication`.
    pub fn vlc_app_icon_image(&mut self, host: &dyn VlcApplicationHost) -> VlcResult<VlcAppIcon> {
        if thread::current().id() != self.main_thread_id {
            return Err(VlcError::Generic(String::from(
                "vlcAppIconImage must be called from the main thread only!",
            )));
        }

        if let Some(cached) = self.vlc_app_icon_image {
            return Ok(cached);
        }

        let mut resolved = None;
        if self.winter_holidays_theming {
            // After day 354 of the year, the usual VLC cone is replaced by another cone
            // wearing a Father Xmas hat.
            resolved = host.load_xmas_app_icon();
        }

        if resolved.is_none() {
            resolved = host.load_default_app_icon();
        }

        let icon = resolved.ok_or_else(|| {
            VlcError::NotFound(String::from("VLCAppIconImage could not be loaded"))
        })?;
        self.vlc_app_icon_image = Some(icon);
        Ok(icon)
    }

    /// Handles `NSApplicationDidBecomeActiveNotification` (`- (void)appBecameActive:`).
    ///
    /// If the current bundle URL is no longer reachable (moved or renamed while running),
    /// prompts the user to Restart, Quit, or Continue, relaunching from the saved
    /// file-reference URL when Restart is chosen before terminating.
    pub fn app_became_active(
        &mut self,
        host: &mut dyn VlcApplicationHost,
    ) -> VlcResult<AppActiveOutcome> {
        let current_bundle = host.bundle_path();
        if host.is_bundle_reachable(&current_bundle) {
            return Ok(AppActiveOutcome::BundleReachable);
        }

        let alert = RelocationAlert::moved_or_renamed();
        let choice = host.run_relocation_alert(&alert);

        match choice {
            RelocationChoice::Continue => Ok(AppActiveOutcome::Continued),
            RelocationChoice::Restart => {
                // Note: must launch using `_appLocationURL` directly rather than
                // `[VLCMain relaunchApplication]` because the bundle moved.
                let relaunch_succeeded = host.launch_new_instance(&self.app_location_url);
                self.terminate(host)?;
                Ok(AppActiveOutcome::RestartedAndTerminated { relaunch_succeeded })
            }
            RelocationChoice::Quit => {
                self.terminate(host)?;
                Ok(AppActiveOutcome::Terminated)
            }
        }
    }

    /// Overrides `NSApplication::terminate:` so dock Quit menu selections cleanly
    /// activate the app and invoke `libvlc_Quit(vlc_object_instance(_intf))`.
    pub fn terminate(&mut self, host: &mut dyn VlcApplicationHost) -> VlcResult<()> {
        host.activate_ignoring_other_apps(true);
        host.libvlc_quit(self.intf);
        self.terminated = true;
        Ok(())
    }
}

impl Drop for VlcApplication {
    /// Mirrors `- (void)dealloc` removing `self` from `NSNotificationCenter.defaultCenter`.
    fn drop(&mut self) {
        self.observer_registered = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHost {
        bundle_path: PathBuf,
        file_ref_path: PathBuf,
        reachable: bool,
        icon_change: i64,
        day_of_year: u32,
        xmas_icon_available: bool,
        alert_choice: RelocationChoice,
        relaunch_result: bool,
        launched_urls: Vec<PathBuf>,
        activated_flags: Vec<bool>,
        quit_calls: Vec<Option<IntfThreadRef>>,
        alerts_shown: Vec<RelocationAlert>,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                bundle_path: PathBuf::from("/Applications/VLC.app"),
                file_ref_path: PathBuf::from("/Applications/VLC-relocated.app"),
                reachable: true,
                icon_change: 1,
                day_of_year: 100,
                xmas_icon_available: true,
                alert_choice: RelocationChoice::Quit,
                relaunch_result: true,
                launched_urls: Vec::new(),
                activated_flags: Vec::new(),
                quit_calls: Vec::new(),
                alerts_shown: Vec::new(),
            }
        }
    }

    impl VlcApplicationHost for MockHost {
        fn config_get_int(&self, key: &str) -> i64 {
            if key == MACOSX_ICON_CHANGE_CONFIG_KEY {
                self.icon_change
            } else {
                0
            }
        }

        fn current_day_of_year(&self) -> u32 {
            self.day_of_year
        }

        fn bundle_path(&self) -> PathBuf {
            self.bundle_path.clone()
        }

        fn resolve_file_reference(&self, _bundle_path: &Path) -> PathBuf {
            self.file_ref_path.clone()
        }

        fn is_bundle_reachable(&self, _bundle_path: &Path) -> bool {
            self.reachable
        }

        fn load_xmas_app_icon(&self) -> Option<VlcAppIcon> {
            if self.xmas_icon_available {
                Some(VlcAppIcon::WinterHolidays)
            } else {
                None
            }
        }

        fn load_default_app_icon(&self) -> Option<VlcAppIcon> {
            Some(VlcAppIcon::Default)
        }

        fn run_relocation_alert(&mut self, alert: &RelocationAlert) -> RelocationChoice {
            self.alerts_shown.push(alert.clone());
            self.alert_choice
        }

        fn launch_new_instance(&mut self, app_url: &Path) -> bool {
            self.launched_urls.push(app_url.to_path_buf());
            self.relaunch_result
        }

        fn activate_ignoring_other_apps(&mut self, ignore_other_apps: bool) {
            self.activated_flags.push(ignore_other_apps);
        }

        fn libvlc_quit(&mut self, intf: Option<IntfThreadRef>) {
            self.quit_calls.push(intf);
        }
    }

    #[test]
    fn winter_holidays_theming_threshold_and_icon_fallback() {
        // Day 353 should not enable winter theming even when config is enabled.
        let mut host = MockHost::new();
        host.icon_change = 1;
        host.day_of_year = 353;
        let mut app = VlcApplication::new(&host);
        assert!(!app.winter_holidays_theming());
        assert_eq!(app.vlc_app_icon_image(&host).unwrap(), VlcAppIcon::Default);

        // Day 354 with config disabled stays off.
        host.icon_change = 0;
        host.day_of_year = 354;
        let app_disabled = VlcApplication::new(&host);
        assert!(!app_disabled.winter_holidays_theming());

        // Day 354 with config enabled activates winter theming; falls back to Default if xmas icon missing.
        host.icon_change = 1;
        host.xmas_icon_available = false;
        let mut app_fallback = VlcApplication::new(&host);
        assert!(app_fallback.winter_holidays_theming());
        assert_eq!(
            app_fallback.vlc_app_icon_image(&host).unwrap(),
            VlcAppIcon::Default
        );

        // When xmas icon is available, caches WinterHolidays icon even if host changes later.
        host.xmas_icon_available = true;
        let mut app_xmas = VlcApplication::new(&host);
        assert_eq!(
            app_xmas.vlc_app_icon_image(&host).unwrap(),
            VlcAppIcon::WinterHolidays
        );
        host.xmas_icon_available = false;
        assert_eq!(
            app_xmas.vlc_app_icon_image(&host).unwrap(),
            VlcAppIcon::WinterHolidays
        );
    }

    #[test]
    fn vlc_app_icon_image_enforces_main_thread() {
        let host = MockHost::new();
        let mut app = VlcApplication::new(&host);
        let err = thread::spawn(move || {
            let worker_host = MockHost::new();
            app.vlc_app_icon_image(&worker_host)
        })
        .join()
        .unwrap();
        assert!(matches!(err, Err(VlcError::Generic(_))));
    }

    #[test]
    fn app_became_active_handles_reachable_continue_quit_and_restart() {
        let mut host = MockHost::new();
        let mut app = VlcApplication::new(&host);
        let intf = IntfThreadRef::new(42);
        app.set_intf(Some(intf));
        assert!(app.is_observer_registered());

        // Reachable bundle: no alert, no quit.
        host.reachable = true;
        assert_eq!(
            app.app_became_active(&mut host).unwrap(),
            AppActiveOutcome::BundleReachable
        );
        assert!(host.alerts_shown.is_empty());
        assert!(!app.is_terminated());

        // Unreachable + Continue: alert shown, not terminated.
        host.reachable = false;
        host.alert_choice = RelocationChoice::Continue;
        assert_eq!(
            app.app_became_active(&mut host).unwrap(),
            AppActiveOutcome::Continued
        );
        assert_eq!(host.alerts_shown.len(), 1);
        assert_eq!(host.alerts_shown[0].style, AlertStyle::Critical);
        assert_eq!(
            host.alerts_shown[0].buttons,
            ["Restart", "Quit", "Continue (Not Recommended)"]
        );
        assert!(!app.is_terminated());

        // Unreachable + Quit: does not relaunch, terminates libvlc.
        host.alert_choice = RelocationChoice::Quit;
        assert_eq!(
            app.app_became_active(&mut host).unwrap(),
            AppActiveOutcome::Terminated
        );
        assert!(host.launched_urls.is_empty());
        assert_eq!(host.activated_flags, vec![true]);
        assert_eq!(host.quit_calls, vec![Some(intf)]);
        assert!(app.is_terminated());

        // Unreachable + Restart: launches saved file_ref_path and terminates libvlc.
        host.alert_choice = RelocationChoice::Restart;
        assert_eq!(
            app.app_became_active(&mut host).unwrap(),
            AppActiveOutcome::RestartedAndTerminated {
                relaunch_succeeded: true
            }
        );
        assert_eq!(
            host.launched_urls,
            vec![PathBuf::from("/Applications/VLC-relocated.app")]
        );
        assert_eq!(host.activated_flags, vec![true, true]);
        assert_eq!(host.quit_calls, vec![Some(intf), Some(intf)]);
        assert!(app.is_terminated());
    }

    #[test]
    fn gregorian_day_of_year_matches_calendar_dates() {
        // 2023-12-20 (non-leap year): day 354.
        assert_eq!(gregorian_day_of_year(2023, 12, 20), 354);
        // 2024-12-19 (leap year): day 354.
        assert_eq!(gregorian_day_of_year(2024, 12, 19), 354);
        // Unix timestamp for 2023-12-20T00:00:00Z = 1703030400.
        assert_eq!(gregorian_day_of_year_from_unix_secs(1_703_030_400), 354);
        assert_eq!(gregorian_day_of_year_from_unix_secs(0), 1);
    }
}
