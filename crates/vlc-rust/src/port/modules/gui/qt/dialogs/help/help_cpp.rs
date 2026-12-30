//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/help/help.cpp`
//! (Help, About, UpdateModel, and UpdateDialog).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/help/help.cpp` (~575 LOC)
//! - Copyright (C) 2007 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf, Rémi Duraffort
//! - License: GPL-2.0-or-later (and compatible LGPL-2.1-or-later core bindings)

use crate::prelude::{VlcError, VlcResult};

/// Default window title for `HelpDialog`.
pub const HELP_DIALOG_TITLE: &str = "Help";
/// Window role for `HelpDialog`.
pub const HELP_WINDOW_ROLE: &str = "vlc-help";
/// Minimum window dimensions `(width, height)` for `HelpDialog`.
pub const HELP_MIN_SIZE: (u32, u32) = (350, 300);
/// Default restored window dimensions `(width, height)` for `HelpDialog`.
pub const HELP_DEFAULT_SIZE: (u32, u32) = (500, 450);
/// Settings storage key for `HelpDialog`.
pub const HELP_SETTINGS_KEY: &str = "Help";

/// Default window title for `AboutDialog`.
pub const ABOUT_DIALOG_TITLE: &str = "About";
/// Window role for `AboutDialog`.
pub const ABOUT_WINDOW_ROLE: &str = "vlc-about";
/// April Fools' Day logo resource path (`04-01` when `qt-icon-change` is enabled).
pub const ABOUT_APRIL_FOOLS_ICON: &str = ":/logo/vlc128-aprilfools.png";

/// Default window title for `UpdateDialog`.
pub const UPDATE_DIALOG_TITLE: &str = "VLC media player updates";
/// Window role for `UpdateDialog`.
pub const UPDATE_WINDOW_ROLE: &str = "vlc-update";
/// Minimum window dimensions `(width, height)` for `UpdateDialog`.
pub const UPDATE_MIN_SIZE: (u32, u32) = (300, 300);
/// Maximum window dimensions `(width, height)` for `UpdateDialog`.
pub const UPDATE_MAX_SIZE: (u32, u32) = (500, 300);
/// Settings storage key for `UpdateDialog`.
pub const UPDATE_SETTINGS_KEY: &str = "Update";

/// Main descriptive HTML body shown in `AboutDialog`.
pub const ABOUT_MAIN_BODY_HTML: &str = concat!(
    "<html><head/><body>",
    "<p>VLC media player is a free and open source media player, encoder, and streamer ",
    "made by the volunteers of the <a href=\"https://www.videolan.org/\">",
    "<span style=\" text-decoration: underline; color:#0057ae;\">VideoLAN</span></a> ",
    "community.</p><p>VLC uses its internal codecs, works on essentially every popular ",
    "platform, and can read almost all files, CDs, DVDs, network streams, capture cards ",
    "and other media formats!</p><p><a href=\"https://www.videolan.org/contribute/\">",
    "<span style=\" text-decoration: underline; color:#0057ae;\">Help and join us!</span></a>",
    "</p></body> </html>"
);

/// UI event kinds handled by `AboutDialog` and `UpdateDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogEventKind {
    MouseButtonPress,
    Show,
    Hide,
    Close,
    Destroy,
    Other,
}

/// Active stacked page in `AboutDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AboutPage {
    #[default]
    Blabla,
    License,
    Authors,
    Credit,
}

/// Watched widget targets in `AboutDialog::event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AboutUiTarget {
    Version,
    LicenseButton,
    AuthorsButton,
    CreditsButton,
    Other,
}

/// Help dialog state model mirroring `HelpDialog` (`QVLCFrame`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpDialog {
    pub window_title: String,
    pub window_role: String,
    pub min_size: (u32, u32),
    pub size: (u32, u32),
    pub open_external_links: bool,
    pub html_content: String,
    pub close_button_text: String,
    pub visible: bool,
    pub settings_key: String,
}

impl HelpDialog {
    /// Creates a new `HelpDialog` populated with the provided `I_LONGHELP` HTML text.
    pub fn new(long_help_html: &str) -> Self {
        Self {
            window_title: HELP_DIALOG_TITLE.to_string(),
            window_role: HELP_WINDOW_ROLE.to_string(),
            min_size: HELP_MIN_SIZE,
            size: HELP_DEFAULT_SIZE,
            open_external_links: true,
            html_content: long_help_html.to_string(),
            close_button_text: "&Close".to_string(),
            visible: false,
            settings_key: HELP_SETTINGS_KEY.to_string(),
        }
    }

    /// Toggles visibility (mirrors `HelpDialog::close()` calling `toggleVisible()`).
    pub fn close(&mut self) {
        self.visible = !self.visible;
    }

    /// Restores the dialog size, enforcing `min_size` bounds.
    pub fn restore_widget_position(&mut self, saved_size: Option<(u32, u32)>) {
        let (w, h) = saved_size.unwrap_or(HELP_DEFAULT_SIZE);
        self.size = (w.max(self.min_size.0), h.max(self.min_size.1));
    }

    /// Returns the settings key and current size for persistence on destruction.
    pub fn save_widget_position(&self) -> (&str, (u32, u32)) {
        (&self.settings_key, self.size)
    }
}

/// Build/version metadata displayed by `AboutDialog` when toggling advanced mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutCompileInfo {
    pub version_message: String,
    pub compile_by: String,
    pub compile_host: String,
    pub compile_date: String,
    pub compile_time: String,
}

impl AboutCompileInfo {
    /// Formats the default version banner (`" " VERSION_MESSAGE`).
    pub fn format_standard_version(&self) -> String {
        format!(" {}", self.version_message)
    }

    /// Formats the advanced compiler banner (`by@host DATE TIME`).
    pub fn format_advanced_version(&self) -> String {
        format!(
            "{}@{} {} {}",
            self.compile_by, self.compile_host, self.compile_date, self.compile_time
        )
    }
}

/// Formats the large `AboutDialog` title header HTML.
pub fn format_about_title_html(app_name: &str) -> String {
    format!(
        "<html><head/><body><p><span style=\" font-size:26pt; color:#353535;\"> {app_name} </span></p></body></html>"
    )
}

/// Formats an underlined blue navigation link label used in `AboutDialog`.
pub fn format_about_link_html(label: &str) -> String {
    format!(
        "<html><head/><body><p><span style=\" text-decoration: underline; color:#0057ae;\">{label}</span></p></body></html>"
    )
}

/// Returns `true` when the April Fools' cone pixmap should be selected.
pub const fn should_use_april_fools_icon(month: u8, day: u8, qt_icon_change: bool) -> bool {
    month == 4 && day == 1 && qt_icon_change
}

/// About dialog state model mirroring `AboutDialog` (`QVLCDialog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutDialog {
    pub window_title: String,
    pub window_role: String,
    pub window_modal: bool,
    pub b_advanced: bool,
    pub current_page: AboutPage,
    pub version_text: String,
    pub title_html: String,
    pub main_blabla_html: String,
    pub license_text: String,
    pub credit_text: String,
    pub authors_text: String,
    pub license_button_html: String,
    pub authors_button_html: String,
    pub credits_button_html: String,
    pub cone_pixmap: Option<String>,
    pub update_visible: bool,
    pub compile_info: AboutCompileInfo,
}

impl AboutDialog {
    /// Constructs an `AboutDialog` initialized with license, credits, authors, and date info.
    pub fn new(
        compile_info: AboutCompileInfo,
        license: &str,
        thanks: &str,
        authors: &str,
        month: u8,
        day: u8,
        qt_icon_change: bool,
    ) -> Self {
        let version_text = compile_info.format_standard_version();
        let cone_pixmap = if should_use_april_fools_icon(month, day, qt_icon_change) {
            Some(ABOUT_APRIL_FOOLS_ICON.to_string())
        } else {
            None
        };

        Self {
            window_title: ABOUT_DIALOG_TITLE.to_string(),
            window_role: ABOUT_WINDOW_ROLE.to_string(),
            window_modal: true,
            b_advanced: false,
            current_page: AboutPage::Blabla,
            version_text,
            title_html: format_about_title_html("VLC media player"),
            main_blabla_html: ABOUT_MAIN_BODY_HTML.to_string(),
            license_text: license.to_string(),
            credit_text: thanks.to_string(),
            authors_text: authors.to_string(),
            license_button_html: format_about_link_html("License"),
            authors_button_html: format_about_link_html("Authors"),
            credits_button_html: format_about_link_html("Credits"),
            cone_pixmap,
            update_visible: false,
            compile_info,
        }
    }

    /// Switches the stacked widget to the GPL license page.
    pub fn show_license(&mut self) {
        self.current_page = AboutPage::License;
    }

    /// Switches the stacked widget to the authors page.
    pub fn show_authors(&mut self) {
        self.current_page = AboutPage::Authors;
    }

    /// Switches the stacked widget to the credits/thanks page.
    pub fn show_credit(&mut self) {
        self.current_page = AboutPage::Credit;
    }

    /// Handles `QShowEvent` by resetting the stacked page back to `Blabla`.
    pub fn show_event(&mut self) {
        self.current_page = AboutPage::Blabla;
    }

    /// Ports `AboutDialog::eventFilter(QObject*, QEvent*)`.
    ///
    /// Returns `true` when the event was consumed (clicking the version label to
    /// toggle `b_advanced`), and `false` otherwise.
    pub fn event_filter(&mut self, target: AboutUiTarget, event: DialogEventKind) -> bool {
        if event == DialogEventKind::MouseButtonPress {
            match target {
                AboutUiTarget::Version => {
                    if !self.b_advanced {
                        self.version_text = self.compile_info.format_advanced_version();
                        self.b_advanced = true;
                    } else {
                        self.version_text = self.compile_info.format_standard_version();
                        self.b_advanced = false;
                    }
                    return true;
                }
                AboutUiTarget::LicenseButton => self.show_license(),
                AboutUiTarget::AuthorsButton => self.show_authors(),
                AboutUiTarget::CreditsButton => self.show_credit(),
                AboutUiTarget::Other => {}
            }
            return false;
        }
        false
    }
}

/// Update status values mirroring `UpdateModel::Status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UpdateStatus {
    #[default]
    Unchecked,
    Checking,
    UpToDate,
    NeedUpdate,
    CheckFailed,
    Downloading,
}

/// Release descriptor mirroring `update_release_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateRelease {
    pub major: i32,
    pub minor: i32,
    pub revision: i32,
    pub extra: i32,
    pub url: String,
    pub desc: String,
}

impl UpdateRelease {
    /// Debug mock release (`UPDATE_MOCK`) from `help.cpp`.
    pub fn mock_release() -> Self {
        let paragraph = concat!(
            "Lorem ipsum dolor sit amet, security consectetur adipiscing elit. Sed vitae ante lobortis,",
            "condimentum sem et, auctor libero. Aliquam eget mi justo. <br /> <br /> Class aptent taciti sociosqu",
            "ad litora Security torquent per conubia nostra, per inceptos himenaeos. Nulla id pretium ante. Nam",
            "eu blandit lacus. Proin faucibus in risus quis condimentum. <br /> <br /> Pellentesque a tellus vitae",
            "massa tristique cursus. Phasellus fermentum euismod mauris, at ultricies ipsum volutpat eu.",
            "Praesent arcu lacus, laoreet at lacinia quis, rhoncus at lectus. "
        );
        Self {
            major: 9,
            minor: 0,
            revision: 99,
            extra: 999,
            url: String::new(),
            desc: format!("{paragraph}{paragraph}{paragraph}"),
        }
    }
}

/// Normalizes a destination directory path like `toNativeSepNoSlash(dest_dir) + DIR_SEP`.
pub fn normalize_download_dir(dest_dir: &str, dir_sep: char) -> VlcResult<String> {
    if dest_dir.is_empty() {
        return Err(VlcError::InvalidArg(
            "download destination directory cannot be empty".to_string(),
        ));
    }
    let alt_sep = if dir_sep == '\\' { '/' } else { '\\' };
    let converted: String = dest_dir
        .chars()
        .map(|c| if c == alt_sep { dir_sep } else { c })
        .collect();
    let trimmed = converted.trim_end_matches(dir_sep);
    if trimmed.is_empty() {
        // Preserve root separator when input was e.g. "/" or "\\".
        Ok(dir_sep.to_string())
    } else {
        Ok(format!("{trimmed}{dir_sep}"))
    }
}

/// Pure-Rust state machine for `UpdateModel` / `UpdateModelPrivate`.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateModel {
    pub status: UpdateStatus,
    pub update_status_on_acknowledgment: UpdateStatus,
    pub explicit_check: bool,
    pub release: Option<UpdateRelease>,
    pub mock_mode: bool,
    pub last_download_dir: Option<String>,
    pub update_status_changed_count: u64,
    pub explicit_check_changed_count: u64,
    pub acknowledgment_changed_count: u64,
}

impl Default for UpdateModel {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateModel {
    /// Creates an `UpdateModel` in the `Unchecked` state.
    pub fn new() -> Self {
        Self {
            status: UpdateStatus::Unchecked,
            update_status_on_acknowledgment: UpdateStatus::Unchecked,
            explicit_check: false,
            release: None,
            mock_mode: false,
            last_download_dir: None,
            update_status_changed_count: 0,
            explicit_check_changed_count: 0,
            acknowledgment_changed_count: 0,
        }
    }

    /// Starts an update check unless one is already in flight (`Checking`).
    ///
    /// Returns `true` if a new check was initiated.
    pub fn check_update(&mut self, explicit_check: bool) -> bool {
        if self.status == UpdateStatus::Checking {
            return false;
        }
        if self.explicit_check != explicit_check {
            self.explicit_check = explicit_check;
            self.explicit_check_changed_count += 1;
        }
        self.release = None;
        self.status = UpdateStatus::Checking;
        self.update_status_changed_count += 1;
        true
    }

    /// Applies the asynchronous `UpdateCallback(void*, bool b_ret)` result.
    pub fn apply_update_callback(
        &mut self,
        b_ret: bool,
        need_update: bool,
        release: Option<UpdateRelease>,
    ) {
        if !b_ret {
            self.status = UpdateStatus::CheckFailed;
            self.release = None;
        } else if !need_update {
            if self.mock_mode {
                self.release = Some(UpdateRelease::mock_release());
                self.status = UpdateStatus::NeedUpdate;
            } else {
                self.status = UpdateStatus::UpToDate;
                self.release = None;
            }
        } else {
            self.status = UpdateStatus::NeedUpdate;
            self.release = release;
        }
        self.update_status_changed_count += 1;
    }

    /// Initiates download to an explicit directory (`UpdateModel::download(QString)`).
    pub fn download_to(&mut self, dest_dir: &str) -> bool {
        if self.status != UpdateStatus::NeedUpdate || dest_dir.is_empty() {
            return false;
        }
        self.last_download_dir = Some(dest_dir.to_string());
        true
    }

    /// Initiates download to a temporary directory (`UpdateModel::download()`).
    pub fn download_with_temp_dir(&mut self, temp_dir: &str, dir_sep: char) -> bool {
        let Ok(normalized) = normalize_download_dir(temp_dir, dir_sep) else {
            return false;
        };
        self.download_to(&normalized)
    }

    /// Resets `status` back to `Unchecked` if it is not already `Unchecked`.
    pub fn reset_status(&mut self) {
        if self.status == UpdateStatus::Unchecked {
            return;
        }
        self.status = UpdateStatus::Unchecked;
        self.update_status_changed_count += 1;
    }

    pub const fn update_status(&self) -> UpdateStatus {
        self.status
    }

    pub fn get_major(&self) -> i32 {
        self.release.as_ref().map_or(0, |r| r.major)
    }

    pub fn get_minor(&self) -> i32 {
        self.release.as_ref().map_or(0, |r| r.minor)
    }

    pub fn get_revision(&self) -> i32 {
        self.release.as_ref().map_or(0, |r| r.revision)
    }

    pub fn get_extra(&self) -> i32 {
        self.release.as_ref().map_or(0, |r| r.extra)
    }

    pub fn get_description(&self) -> &str {
        self.release.as_ref().map_or("", |r| r.desc.as_str())
    }

    /// Returns the release description/URL string.
    ///
    /// Note: Upstream `UpdateModel::getUrl()` in `help.cpp` returns `m_release->psz_desc`;
    /// this method preserves that exact behavior, while `release_url()` exposes `url`.
    pub fn get_url(&self) -> &str {
        self.release.as_ref().map_or("", |r| r.desc.as_str())
    }

    /// Returns the dedicated `url` field of the current release, if any.
    pub fn release_url(&self) -> &str {
        self.release.as_ref().map_or("", |r| r.url.as_str())
    }

    /// Stub matching upstream `UpdateModel::getProgress()`.
    pub const fn get_progress(&self) -> f64 {
        0.0
    }

    pub const fn explicit_check(&self) -> bool {
        self.explicit_check
    }

    pub fn reset_explicit_check(&mut self) {
        if !self.explicit_check {
            return;
        }
        self.explicit_check = false;
        self.explicit_check_changed_count += 1;
    }

    pub const fn update_status_on_acknowledgment(&self) -> UpdateStatus {
        self.update_status_on_acknowledgment
    }

    pub fn set_update_status_on_acknowledgment(&mut self, status: UpdateStatus) {
        if self.update_status_on_acknowledgment == status {
            return;
        }
        self.update_status_on_acknowledgment = status;
        self.acknowledgment_changed_count += 1;
    }
}

/// Stacked pages inside `UpdateDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UpdateDialogPage {
    #[default]
    UpdateRequestPage,
    UpdateNotifyPage,
    UpdateDialogPage,
}

/// Formats the version availability message displayed in `UpdateDialog::updateUI`.
pub fn format_update_available_message(
    major: i32,
    minor: i32,
    revision: i32,
    extra: i32,
) -> String {
    if extra == 0 {
        format!("A new version of VLC ({major}.{minor}.{revision}) is available.")
    } else {
        format!("A new version of VLC ({major}.{minor}.{revision}.{extra}) is available.")
    }
}

/// Converts newlines to `<br/>` and highlights the first case-insensitive `"security"`
/// occurrence in red `<font style="color:red">...</font>`, matching `UpdateDialog::updateUI`.
pub fn format_release_notes_html(description: &str) -> String {
    let mut message = description.replace('\n', "<br/>");
    if let Some(idx) = find_ascii_case_insensitive(&message, "security") {
        // Insert closing tag first so `idx` remains valid for the opening tag.
        message.insert_str(idx + "security".len(), "</font>");
        message.insert_str(idx, "<font style=\"color:red\">");
    }
    message
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return Some(0);
    }
    if n.len() > h.len() {
        return None;
    }
    for i in 0..=(h.len() - n.len()) {
        if h[i..i + n.len()].eq_ignore_ascii_case(n) {
            return Some(i);
        }
    }
    None
}

/// Update dialog state model mirroring `UpdateDialog` (`QVLCFrame`).
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateDialog {
    pub window_title: String,
    pub window_role: String,
    pub min_size: (u32, u32),
    pub max_size: (u32, u32),
    pub size: (u32, u32),
    pub settings_key: String,
    pub current_page: UpdateDialogPage,
    pub update_dialog_label: String,
    pub update_notify_label: String,
    pub update_notify_html: String,
    pub visible: bool,
    pub alert_count: u32,
    pub model: UpdateModel,
}

impl UpdateDialog {
    /// Constructs a new `UpdateDialog` bound to the given `UpdateModel` and runs initial `update_ui`.
    pub fn new(model: UpdateModel) -> Self {
        let mut dialog = Self {
            window_title: UPDATE_DIALOG_TITLE.to_string(),
            window_role: UPDATE_WINDOW_ROLE.to_string(),
            min_size: UPDATE_MIN_SIZE,
            max_size: UPDATE_MAX_SIZE,
            size: UPDATE_MAX_SIZE,
            settings_key: UPDATE_SETTINGS_KEY.to_string(),
            current_page: UpdateDialogPage::UpdateRequestPage,
            update_dialog_label: String::new(),
            update_notify_label: String::new(),
            update_notify_html: String::new(),
            visible: false,
            alert_count: 0,
            model,
        };
        dialog.update_ui();
        dialog
    }

    /// Toggles visibility (mirrors `UpdateDialog::close()` calling `toggleVisible()`).
    pub fn close(&mut self) {
        self.visible = !self.visible;
    }

    /// Handles `UpdateDialog::event(QEvent*)` acknowledging check status on lifecycle events.
    pub fn handle_event(&mut self, event: DialogEventKind) {
        match event {
            DialogEventKind::Hide
            | DialogEventKind::Show
            | DialogEventKind::Close
            | DialogEventKind::Destroy => {
                self.model.reset_explicit_check();
                let status = self.model.update_status();
                self.model.set_update_status_on_acknowledgment(status);
            }
            DialogEventKind::MouseButtonPress | DialogEventKind::Other => {}
        }
    }

    /// Ports `UpdateDialog::checkOrDownload()`.
    pub fn check_or_download(&mut self, temp_dir: &str, dir_sep: char) {
        match self.model.update_status() {
            UpdateStatus::Unchecked | UpdateStatus::UpToDate | UpdateStatus::CheckFailed => {
                self.current_page = UpdateDialogPage::UpdateRequestPage;
                self.model.check_update(true);
            }
            UpdateStatus::NeedUpdate => {
                if self.model.download_with_temp_dir(temp_dir, dir_sep) {
                    self.close();
                }
            }
            UpdateStatus::Checking | UpdateStatus::Downloading => {}
        }
    }

    /// Ports `UpdateDialog::updateUI()`.
    pub fn update_ui(&mut self) {
        match self.model.update_status() {
            UpdateStatus::NeedUpdate => {
                self.current_page = UpdateDialogPage::UpdateNotifyPage;
                self.update_notify_label = format_update_available_message(
                    self.model.get_major(),
                    self.model.get_minor(),
                    self.model.get_revision(),
                    self.model.get_extra(),
                );
                self.update_notify_html = format_release_notes_html(self.model.get_description());
            }
            UpdateStatus::UpToDate => {
                self.current_page = UpdateDialogPage::UpdateDialogPage;
                self.update_dialog_label =
                    "You have the latest version of VLC media player.".to_string();
            }
            UpdateStatus::CheckFailed => {
                self.current_page = UpdateDialogPage::UpdateDialogPage;
                self.update_dialog_label =
                    "An error occurred while checking for updates...".to_string();
            }
            UpdateStatus::Checking => {
                self.current_page = UpdateDialogPage::UpdateDialogPage;
                self.update_dialog_label = "Checking for updates...".to_string();
            }
            UpdateStatus::Unchecked | UpdateStatus::Downloading => {}
        }

        if self.visible {
            let status = self.model.update_status();
            self.model.set_update_status_on_acknowledgment(status);
            self.alert_count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_dialog_event_filter_and_april_fools() {
        let info = AboutCompileInfo {
            version_message: "4.0.0-dev Otto Chriek".to_string(),
            compile_by: "builder".to_string(),
            compile_host: "vlc-ci".to_string(),
            compile_date: "Dec 30 2026".to_string(),
            compile_time: "02:56:00".to_string(),
        };
        let mut about = AboutDialog::new(info, "GPLv2", "Contributors", "Authors", 4, 1, true);
        assert_eq!(
            about.cone_pixmap.as_deref(),
            Some(ABOUT_APRIL_FOOLS_ICON)
        );
        assert_eq!(about.version_text, " 4.0.0-dev Otto Chriek");
        assert!(!about.b_advanced);

        // Clicking version label toggles advanced build string and consumes the event.
        assert!(about.event_filter(AboutUiTarget::Version, DialogEventKind::MouseButtonPress));
        assert!(about.b_advanced);
        assert_eq!(about.version_text, "builder@vlc-ci Dec 30 2026 02:56:00");

        assert!(about.event_filter(AboutUiTarget::Version, DialogEventKind::MouseButtonPress));
        assert!(!about.b_advanced);
        assert_eq!(about.version_text, " 4.0.0-dev Otto Chriek");

        // Clicking navigation links switches stacked page without consuming event.
        assert!(!about.event_filter(
            AboutUiTarget::LicenseButton,
            DialogEventKind::MouseButtonPress
        ));
        assert_eq!(about.current_page, AboutPage::License);
        about.show_event();
        assert_eq!(about.current_page, AboutPage::Blabla);
    }

    #[test]
    fn update_model_check_callback_and_download_flow() {
        let mut model = UpdateModel::new();
        assert_eq!(model.update_status(), UpdateStatus::Unchecked);
        assert!(model.check_update(true));
        assert_eq!(model.update_status(), UpdateStatus::Checking);
        assert!(model.explicit_check());
        // Duplicate check while Checking is ignored.
        assert!(!model.check_update(false));

        let rel = UpdateRelease {
            major: 3,
            minor: 0,
            revision: 21,
            extra: 0,
            url: "https://get.videolan.org/vlc/3.0.21".to_string(),
            desc: "Bug fixes\nImportant Security fix".to_string(),
        };
        model.apply_update_callback(true, true, Some(rel));
        assert_eq!(model.update_status(), UpdateStatus::NeedUpdate);
        assert_eq!(model.get_major(), 3);
        assert_eq!(model.get_minor(), 0);
        assert_eq!(model.get_revision(), 21);
        assert_eq!(model.get_extra(), 0);

        assert!(model.download_with_temp_dir("/tmp/vlc/", '/'));
        assert_eq!(model.last_download_dir.as_deref(), Some("/tmp/vlc/"));
    }

    #[test]
    fn update_dialog_formats_release_notes_and_acknowledges_when_visible() {
        let mut dialog = UpdateDialog::new(UpdateModel::new());
        dialog.visible = true;
        dialog.check_or_download("C:\\Temp", '\\');
        assert_eq!(dialog.current_page, UpdateDialogPage::UpdateRequestPage);
        assert_eq!(dialog.model.update_status(), UpdateStatus::Checking);

        let rel = UpdateRelease {
            major: 4,
            minor: 1,
            revision: 2,
            extra: 3,
            url: String::new(),
            desc: "Line 1\nSecurity advisory\nLine 3".to_string(),
        };
        dialog.model.apply_update_callback(true, true, Some(rel));
        dialog.update_ui();

        assert_eq!(dialog.current_page, UpdateDialogPage::UpdateNotifyPage);
        assert_eq!(
            dialog.update_notify_label,
            "A new version of VLC (4.1.2.3) is available."
        );
        assert_eq!(
            dialog.update_notify_html,
            "Line 1<br/><font style=\"color:red\">Security</font> advisory<br/>Line 3"
        );
        assert_eq!(
            dialog.model.update_status_on_acknowledgment(),
            UpdateStatus::NeedUpdate
        );
        assert_eq!(dialog.alert_count, 1);

        // Downloading toggles visibility off.
        dialog.check_or_download("C:\\Temp\\", '\\');
        assert!(!dialog.visible);
        assert_eq!(
            dialog.model.last_download_dir.as_deref(),
            Some("C:\\Temp\\")
        );
    }

    #[test]
    fn help_dialog_position_and_close_toggle() {
        let mut help = HelpDialog::new("<p>Help</p>");
        assert_eq!(help.min_size, (350, 300));
        assert_eq!(help.size, (500, 450));
        assert!(!help.visible);
        help.close();
        assert!(help.visible);
        help.restore_widget_position(Some((200, 250)));
        assert_eq!(help.save_widget_position(), ("Help", (350, 300)));
    }
}
