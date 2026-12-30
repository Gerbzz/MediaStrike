//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/firstrun/firstrunwizard.cpp`
//! (and its paired class declarations in `firstrunwizard.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/firstrun/firstrunwizard.cpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult};

/// Window title for the first-run wizard (`qtr("Welcome")`).
pub const WINDOW_TITLE: &str = "Welcome";

/// Dialog title when adding a folder to the Media Library.
pub const ADD_FOLDER_DIALOG_TITLE: &str = "Choose a folder to add to the Media Library";

/// Privacy and network access policy HTML shown on the welcome page.
pub const PRIVACY_POLICY_HTML: &str = "<p>In order to protect your privacy, <i>VLC media player</i> \
does <b>not</b> collect personal data or transmit them, \
not even in anonymized form, to anyone.\
</p>\n\
<p>Nevertheless, <i>VLC</i> is able to automatically retrieve \
information about the media in your play queue from third party \
Internet-based services. This includes cover art, track names, \
artist names and other meta-data.\
</p>\n\
<p>Consequently, this may entail identifying some of your media files to third party \
entities. Therefore the <i>VLC</i> developers require your express \
consent for the media player to access the Internet automatically.\
</p>\n";

/// Tooltip HTML for the classic layout option.
pub const CLASSIC_LAYOUT_TOOLTIP_HTML: &str = "<ul>\
<li>No client-side decoration</li>\
<li>Toolbar menu</li>\
<li>Pinned video controls</li>\
</ul>";

/// Tooltip HTML for the modern layout option.
pub const MODERN_LAYOUT_TOOLTIP_HTML: &str = "<ul>\
<li>Client-side decoration</li>\
<li>No toolbar menu</li>\
<li>Video controls unpinned</li>\
</ul>";

/// Explainer text for `ColorScheme::System`.
pub const COLOR_EXPLAINER_SYSTEM: &str =
    "<i>VLC will automatically switch to dark mode accordingly with system settings</i>";
/// Explainer text for `ColorScheme::Day`.
pub const COLOR_EXPLAINER_DAY: &str = "<i>VLC will automatically use light mode</i>";
/// Explainer text for `ColorScheme::Night`.
pub const COLOR_EXPLAINER_NIGHT: &str = "<i>VLC will automatically use dark mode</i>";

/// Explainer text for `WizardLayout::Modern`.
pub const LAYOUT_EXPLAINER_MODERN: &str =
    "<i>VLC will use a modern layout with no menubar or pinned controls but with client-side decoration</i>";
/// Explainer text for `WizardLayout::Classic`.
pub const LAYOUT_EXPLAINER_CLASSIC: &str =
    "<i>VLC will use a classic layout with a menubar and pinned controls but with no client-side decoration</i>";

/// VLC configuration key for automatic metadata network access.
pub const CFG_METADATA_NETWORK_ACCESS: &str = "metadata-network-access";
/// VLC configuration key for whether to show the Qt privacy prompt on startup.
pub const CFG_QT_PRIVACY_ASK: &str = "qt-privacy-ask";
/// VLC configuration key for displaying the Qt menubar.
pub const CFG_QT_MENUBAR: &str = "qt-menubar";
/// VLC configuration key for displaying the native titlebar (vs CSD).
pub const CFG_QT_TITLEBAR: &str = "qt-titlebar";
/// VLC configuration key for pinning video controls.
pub const CFG_QT_PIN_CONTROLS: &str = "qt-pin-controls";

/// Wizard page identifiers (`FirstRunWizard::{WELCOME_PAGE, FOLDER_PAGE, COLOR_SCHEME_PAGE, LAYOUT_PAGE}`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum WizardPage {
    WelcomePage = 0,
    FolderPage = 1,
    ColorSchemePage = 2,
    LayoutPage = 3,
}

impl WizardPage {
    /// Convert a raw integer page ID into a `WizardPage`.
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::WelcomePage),
            1 => Some(Self::FolderPage),
            2 => Some(Self::ColorSchemePage),
            3 => Some(Self::LayoutPage),
            _ => None,
        }
    }

    /// Return the integer page ID matching Qt's `QWizard` page IDs.
    pub const fn as_id(self) -> i32 {
        self as i32
    }
}

/// Wizard layout choices (`FirstRunWizard::{MODERN, CLASSIC}`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum WizardLayout {
    #[default]
    Modern = 0,
    Classic = 1,
}

impl WizardLayout {
    /// Convert an integer button group ID into `WizardLayout`.
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Modern),
            1 => Some(Self::Classic),
            _ => None,
        }
    }

    /// Return the integer ID stored in `ui.layoutGroup` and `layoutImages`.
    pub const fn as_id(self) -> i32 {
        self as i32
    }
}

/// Visual wizard style matching `QWizard::WizardStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WizardStyle {
    #[default]
    ModernStyle,
}

/// Dialog completion status matching `QDialog::DialogCode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogResult {
    Rejected = 0,
    Accepted = 1,
}

/// Color scheme choices mirroring `ColorSchemeModel::ColorScheme`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ColorScheme {
    #[default]
    System = 0,
    Day = 1,
    Night = 2,
}

impl ColorScheme {
    /// Convert an integer ID into `ColorScheme`.
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::System),
            1 => Some(Self::Day),
            2 => Some(Self::Night),
            _ => None,
        }
    }

    /// Return the integer ID of this color scheme.
    pub const fn as_id(self) -> i32 {
        self as i32
    }
}

/// Color scheme list entry mirroring `ColorSchemeModel::Item`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ColorSchemeItem {
    pub text: String,
    pub scheme: ColorScheme,
}

impl ColorSchemeItem {
    /// Construct a new color scheme item.
    pub fn new(text: impl Into<String>, scheme: ColorScheme) -> Self {
        Self {
            text: text.into(),
            scheme,
        }
    }
}

/// Controlbar profile styles mirroring `ControlbarProfileModel::Style`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ControlbarStyle {
    EmptyStyle = 0,
    DefaultStyle = 1,
    MinimalistStyle = 2,
    OneLinerStyle = 3,
    SimplestStyle = 4,
    ClassicStyle = 5,
}

/// Standard user directories queried by `config_GetUserDir`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UserDirectory {
    Videos,
    Music,
}

/// Abstract host interface bridging `FirstRunWizard` to VLC configuration,
/// color scheme model, controlbar profile model, and media library services.
pub trait FirstRunContext {
    /// Whether `vlc_ml_instance_get(p_intf)` returns a valid instance.
    fn has_media_library_instance(&self) -> bool;

    /// Whether `p_intf->p_mi->getMediaLibrary()` is non-null.
    fn has_media_library(&self) -> bool;

    /// Equivalent to `config_GetUserDir(target)`.
    fn user_dir(&self, target: UserDirectory) -> Option<String>;

    /// Equivalent to `p_intf->p_mi->getColorScheme()->getSchemes()`.
    fn color_schemes(&self) -> Vec<ColorSchemeItem>;

    /// Equivalent to `config_PutInt(name, val)`.
    fn config_put_int(&mut self, key: &str, value: i64);

    /// Equivalent to `p_intf->p_mi->getColorScheme()->setCurrentIndex(index)`.
    fn set_color_scheme_index(&mut self, index: usize);

    /// Equivalent to `p_intf->p_mi->setPinVideoControls(val)`.
    fn set_pin_video_controls(&mut self, value: i64);

    /// Generate a profile for `style`, select an existing matching profile if present,
    /// or insert and select the generated profile.
    fn apply_controlbar_style(&mut self, style: ControlbarStyle) -> VlcResult<()>;

    /// Equivalent to `mlFoldersEditor->commit()`.
    fn commit_ml_folders(&mut self, folders: &[String]) -> VlcResult<()>;

    /// Equivalent to `p_intf->p_mi->getMediaLibrary()->reload()`.
    fn reload_media_library(&mut self) -> VlcResult<()>;

    /// Equivalent to `p_intf->p_mi->reloadPrefs()`.
    fn reload_prefs(&mut self) -> VlcResult<()>;

    /// Equivalent to `p_intf->p_mi->controlbarProfileModel()->save()`.
    fn save_controlbar_profiles(&mut self) -> VlcResult<()>;

    /// Equivalent to `config_SaveConfigFile(p_intf)`.
    fn save_config_file(&mut self) -> VlcResult<()>;
}

/// In-memory `FirstRunContext` implementation suitable for headless execution and tests.
#[derive(Debug, Clone)]
pub struct InMemoryFirstRunContext {
    pub ml_instance_available: bool,
    pub media_library_available: bool,
    pub user_dirs: HashMap<UserDirectory, String>,
    pub schemes: Vec<ColorSchemeItem>,
    pub int_config: HashMap<String, i64>,
    pub color_scheme_index: usize,
    pub pin_video_controls: i64,
    pub existing_styles: Vec<ControlbarStyle>,
    pub selected_style_index: Option<usize>,
    pub committed_folders: Vec<String>,
    pub ml_reloaded_count: usize,
    pub prefs_reloaded_count: usize,
    pub profiles_saved_count: usize,
    pub config_saved_count: usize,
}

impl Default for InMemoryFirstRunContext {
    fn default() -> Self {
        Self {
            ml_instance_available: true,
            media_library_available: true,
            user_dirs: HashMap::new(),
            schemes: vec![
                ColorSchemeItem::new("System", ColorScheme::System),
                ColorSchemeItem::new("Day", ColorScheme::Day),
                ColorSchemeItem::new("Night", ColorScheme::Night),
            ],
            int_config: HashMap::new(),
            color_scheme_index: 0,
            pin_video_controls: 0,
            existing_styles: vec![ControlbarStyle::DefaultStyle],
            selected_style_index: Some(0),
            committed_folders: Vec::new(),
            ml_reloaded_count: 0,
            prefs_reloaded_count: 0,
            profiles_saved_count: 0,
            config_saved_count: 0,
        }
    }
}

impl FirstRunContext for InMemoryFirstRunContext {
    fn has_media_library_instance(&self) -> bool {
        self.ml_instance_available
    }

    fn has_media_library(&self) -> bool {
        self.media_library_available
    }

    fn user_dir(&self, target: UserDirectory) -> Option<String> {
        self.user_dirs.get(&target).cloned()
    }

    fn color_schemes(&self) -> Vec<ColorSchemeItem> {
        self.schemes.clone()
    }

    fn config_put_int(&mut self, key: &str, value: i64) {
        self.int_config.insert(key.to_owned(), value);
    }

    fn set_color_scheme_index(&mut self, index: usize) {
        self.color_scheme_index = index;
    }

    fn set_pin_video_controls(&mut self, value: i64) {
        self.pin_video_controls = value;
    }

    fn apply_controlbar_style(&mut self, style: ControlbarStyle) -> VlcResult<()> {
        if let Some(pos) = self.existing_styles.iter().position(|&s| s == style) {
            self.selected_style_index = Some(pos);
        } else {
            self.existing_styles.push(style);
            self.selected_style_index = Some(self.existing_styles.len() - 1);
        }
        Ok(())
    }

    fn commit_ml_folders(&mut self, folders: &[String]) -> VlcResult<()> {
        self.committed_folders = folders.to_vec();
        Ok(())
    }

    fn reload_media_library(&mut self) -> VlcResult<()> {
        self.ml_reloaded_count += 1;
        Ok(())
    }

    fn reload_prefs(&mut self) -> VlcResult<()> {
        self.prefs_reloaded_count += 1;
        Ok(())
    }

    fn save_controlbar_profiles(&mut self) -> VlcResult<()> {
        self.profiles_saved_count += 1;
        Ok(())
    }

    fn save_config_file(&mut self) -> VlcResult<()> {
        self.config_saved_count += 1;
        Ok(())
    }
}

/// Convert a local filesystem path to a `file://` URI, mirroring `vlc_path2uri(path, nullptr)`.
pub fn path_to_uri(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }

    let normalized = path.replace('\\', "/");
    let mut uri = String::from("file://");

    // Windows drive-letter paths (e.g. "C:/Users/...") start with a leading slash in file:// URIs.
    let bytes = normalized.as_bytes();
    let is_windows_drive =
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let is_unc = normalized.starts_with("//");

    if is_unc {
        // UNC path //server/share -> file://server/share
        let trimmed = normalized.trim_start_matches('/');
        for byte in trimmed.as_bytes() {
            append_uri_byte(&mut uri, *byte, false);
        }
        return Some(uri);
    }

    if is_windows_drive {
        uri.push('/');
        // Keep the drive letter and colon verbatim (e.g. C:)
        uri.push(bytes[0] as char);
        uri.push(':');
        for &byte in &bytes[2..] {
            append_uri_byte(&mut uri, byte, false);
        }
        return Some(uri);
    }

    if !normalized.starts_with('/') {
        uri.push('/');
    }
    for &byte in bytes {
        append_uri_byte(&mut uri, byte, false);
    }
    Some(uri)
}

fn append_uri_byte(out: &mut String, byte: u8, encode_slash: bool) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let is_unreserved = byte.is_ascii_alphanumeric()
        || matches!(byte, b'-' | b'.' | b'_' | b'~')
        || (!encode_slash && byte == b'/');
    if is_unreserved {
        out.push(byte as char);
    } else {
        out.push('%');
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0F) as usize] as char);
    }
}

/// Pure-Rust state machine and controller for `FirstRunWizard`.
#[derive(Debug, Clone)]
pub struct FirstRunWizard {
    pub window_title: &'static str,
    pub window_modal: bool,
    pub wizard_style: WizardStyle,
    pub no_cancel_button: bool,

    pub policy_html: &'static str,
    pub policy_read_only: bool,
    pub privacy_checked: bool,

    pub enable_ml_checked: bool,
    pub enable_ml_enabled: bool,
    pub ml_defaults: bool,
    pub ml_folders_active: bool,
    pub folders: Vec<String>,

    pub color_schemes: Vec<ColorSchemeItem>,
    pub selected_color_scheme_index: usize,
    pub selected_color_scheme: ColorScheme,
    pub explainer_label: &'static str,

    pub selected_layout: WizardLayout,
    pub layout_explainer: &'static str,
    pub classic_tooltip: &'static str,
    pub modern_tooltip: &'static str,

    pub current_page: Option<WizardPage>,
    pub dialog_result: Option<DialogResult>,
}

impl FirstRunWizard {
    /// Expected number of color scheme radio buttons and preview images (`System`, `Day`, `Night`).
    pub const COLOR_SCHEME_BUTTON_COUNT: usize = 3;

    /// Construct a new `FirstRunWizard` matching `FirstRunWizard::FirstRunWizard(...)`.
    pub fn new(ctx: &dyn FirstRunContext) -> Self {
        let ml_active = ctx.has_media_library_instance();

        Self {
            window_title: WINDOW_TITLE,
            window_modal: true,
            wizard_style: WizardStyle::ModernStyle,
            no_cancel_button: true,
            policy_html: PRIVACY_POLICY_HTML,
            policy_read_only: true,
            privacy_checked: true,
            enable_ml_checked: ml_active,
            enable_ml_enabled: false,
            ml_defaults: false,
            ml_folders_active: ml_active,
            folders: Vec::new(),
            color_schemes: Vec::new(),
            selected_color_scheme_index: 0,
            selected_color_scheme: ColorScheme::System,
            explainer_label: "",
            selected_layout: WizardLayout::Modern,
            layout_explainer: "",
            classic_tooltip: CLASSIC_LAYOUT_TOOLTIP_HTML,
            modern_tooltip: MODERN_LAYOUT_TOOLTIP_HTML,
            current_page: Some(WizardPage::WelcomePage),
            dialog_result: None,
        }
    }

    /// Return the next page ID in the wizard sequence, or `None` when finished.
    pub fn next_id(&self) -> Option<WizardPage> {
        match self.current_page {
            Some(WizardPage::WelcomePage) => {
                if self.enable_ml_checked {
                    Some(WizardPage::FolderPage)
                } else {
                    Some(WizardPage::ColorSchemePage)
                }
            }
            Some(WizardPage::FolderPage) => Some(WizardPage::ColorSchemePage),
            Some(WizardPage::ColorSchemePage) => Some(WizardPage::LayoutPage),
            Some(WizardPage::LayoutPage) | None => None,
        }
    }

    /// Return the next page ID as a raw integer (`-1` when done), matching `FirstRunWizard::nextId()`.
    pub fn next_id_raw(&self) -> i32 {
        self.next_id().map_or(-1, WizardPage::as_id)
    }

    /// Advance `current_page` using `next_id()`, initializing the target page if present.
    pub fn advance_page(&mut self, ctx: &dyn FirstRunContext) -> VlcResult<Option<WizardPage>> {
        let next = self.next_id();
        self.current_page = next;
        if let Some(page) = next {
            self.initialize_page(page, ctx)?;
        }
        Ok(next)
    }

    /// Initialize dynamic controls when entering a page (`FirstRunWizard::initializePage`).
    pub fn initialize_page(
        &mut self,
        page: WizardPage,
        ctx: &dyn FirstRunContext,
    ) -> VlcResult<()> {
        match page {
            WizardPage::ColorSchemePage => {
                let schemes = ctx.color_schemes();
                if schemes.len() != Self::COLOR_SCHEME_BUTTON_COUNT {
                    return Err(VlcError::InvalidArg(format!(
                        "expected {} color schemes, got {}",
                        Self::COLOR_SCHEME_BUTTON_COUNT,
                        schemes.len()
                    )));
                }
                self.color_schemes = schemes;
                if let Some(first) = self.color_schemes.first() {
                    let first_scheme = first.scheme;
                    self.selected_color_scheme_index = 0;
                    self.selected_color_scheme = first_scheme;
                    self.update_color_label(first_scheme);
                }
            }
            WizardPage::FolderPage => {
                self.add_defaults(ctx);
            }
            WizardPage::WelcomePage | WizardPage::LayoutPage => {}
        }
        Ok(())
    }

    /// Populate default Media Library folders (`VLC_VIDEOS_DIR`, `VLC_MUSIC_DIR`) once.
    pub fn add_defaults(&mut self, ctx: &dyn FirstRunContext) {
        if self.ml_defaults || !self.ml_folders_active || !self.folders.is_empty() {
            return;
        }

        for target in [UserDirectory::Videos, UserDirectory::Music] {
            let Some(folder) = ctx.user_dir(target) else {
                continue;
            };
            let Some(folder_mrl) = path_to_uri(&folder) else {
                continue;
            };
            if !self.folders.iter().any(|existing| existing == &folder_mrl) {
                self.folders.push(folder_mrl);
            }
        }

        self.ml_defaults = true;
    }

    /// Add a user-chosen folder MRL/URI to the Media Library list if non-empty and not present.
    pub fn ml_add_new_folder(&mut self, new_entry_point: &str) -> bool {
        if !self.ml_folders_active
            || new_entry_point.is_empty()
            || self.folders.iter().any(|existing| existing == new_entry_point)
        {
            return false;
        }
        self.folders.push(new_entry_point.to_owned());
        true
    }

    /// Update the explainer label for the given color scheme.
    pub fn update_color_label(&mut self, scheme: ColorScheme) {
        self.explainer_label = match scheme {
            ColorScheme::System => COLOR_EXPLAINER_SYSTEM,
            ColorScheme::Day => COLOR_EXPLAINER_DAY,
            ColorScheme::Night => COLOR_EXPLAINER_NIGHT,
        };
    }

    /// Update the explainer label for the given layout choice.
    pub fn update_layout_label(&mut self, layout: WizardLayout) {
        self.layout_explainer = match layout {
            WizardLayout::Modern => LAYOUT_EXPLAINER_MODERN,
            WizardLayout::Classic => LAYOUT_EXPLAINER_CLASSIC,
        };
    }

    /// Select the color scheme corresponding to a clicked preview image (`imageColorSchemeClick`).
    pub fn image_color_scheme_click(&mut self, index: usize) -> VlcResult<()> {
        if let Some(item) = self.color_schemes.get(index) {
            let scheme = item.scheme;
            self.selected_color_scheme_index = index;
            self.selected_color_scheme = scheme;
            self.update_color_label(scheme);
            return Ok(());
        }
        if self.color_schemes.is_empty() {
            if let Some(scheme) = ColorScheme::from_id(index as i32) {
                self.selected_color_scheme_index = index;
                self.selected_color_scheme = scheme;
                self.update_color_label(scheme);
                return Ok(());
            }
        }
        Err(VlcError::InvalidArg(format!(
            "color scheme index {index} out of range"
        )))
    }

    /// Select the layout corresponding to a clicked preview image (`imageLayoutClick`).
    pub fn image_layout_click(&mut self, layout: WizardLayout) {
        self.selected_layout = layout;
        self.update_layout_label(layout);
    }

    /// Commit all wizard selections and save configuration (`FirstRunWizard::finish`).
    pub fn finish(&mut self, ctx: &mut dyn FirstRunContext) -> VlcResult<()> {
        // Welcome Page settings
        ctx.config_put_int(
            CFG_METADATA_NETWORK_ACCESS,
            i64::from(self.privacy_checked),
        );
        ctx.config_put_int(CFG_QT_PRIVACY_ASK, 0);

        // Colour Page settings
        ctx.set_color_scheme_index(self.selected_color_scheme_index);

        // Layout Page settings
        let layout_id = i64::from(self.selected_layout.as_id());
        ctx.config_put_int(CFG_QT_MENUBAR, layout_id);
        ctx.config_put_int(CFG_QT_TITLEBAR, layout_id);
        ctx.config_put_int(CFG_QT_PIN_CONTROLS, layout_id);

        let style = match self.selected_layout {
            WizardLayout::Classic => ControlbarStyle::ClassicStyle,
            WizardLayout::Modern => ControlbarStyle::DefaultStyle,
        };
        ctx.apply_controlbar_style(style)?;

        // Commit changes to the scanned folders for the Media Library
        if ctx.has_media_library_instance() && self.ml_folders_active {
            ctx.commit_ml_folders(&self.folders)?;
        }

        // Reload the indexing service for the media library
        if ctx.has_media_library() {
            ctx.reload_media_library()?;
        }

        ctx.reload_prefs()?;
        ctx.save_controlbar_profiles()?;
        ctx.save_config_file()?;

        self.dialog_result = Some(DialogResult::Accepted);
        Ok(())
    }

    /// Apply default options when the wizard is cancelled/rejected (`FirstRunWizard::reject`).
    pub fn reject(&mut self, ctx: &mut dyn FirstRunContext) -> VlcResult<()> {
        // Welcome Page settings
        ctx.config_put_int(CFG_METADATA_NETWORK_ACCESS, 1);
        ctx.config_put_int(CFG_QT_PRIVACY_ASK, 0);

        // Colour Page settings
        ctx.set_color_scheme_index(0);

        // Layout Page settings
        ctx.config_put_int(CFG_QT_MENUBAR, 0);
        ctx.config_put_int(CFG_QT_TITLEBAR, 0);
        ctx.set_pin_video_controls(0);

        if ctx.has_media_library() {
            ctx.reload_media_library()?;
        }

        ctx.save_config_file()?;
        ctx.reload_prefs()?;
        ctx.save_controlbar_profiles()?;

        self.dialog_result = Some(DialogResult::Rejected);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_navigation_with_and_without_ml() {
        let mut ctx = InMemoryFirstRunContext::default();
        let mut wizard = FirstRunWizard::new(&ctx);

        assert_eq!(wizard.window_title, "Welcome");
        assert!(!wizard.enable_ml_enabled);
        assert!(wizard.enable_ml_checked);
        assert_eq!(wizard.current_page, Some(WizardPage::WelcomePage));

        assert_eq!(wizard.next_id(), Some(WizardPage::FolderPage));
        wizard.advance_page(&ctx).unwrap();
        assert_eq!(wizard.next_id(), Some(WizardPage::ColorSchemePage));
        wizard.advance_page(&ctx).unwrap();
        assert_eq!(wizard.next_id(), Some(WizardPage::LayoutPage));
        wizard.advance_page(&ctx).unwrap();
        assert_eq!(wizard.next_id(), None);
        assert_eq!(wizard.next_id_raw(), -1);

        // Without media library instance, FolderPage is skipped.
        ctx.ml_instance_available = false;
        let wizard_no_ml = FirstRunWizard::new(&ctx);
        assert!(!wizard_no_ml.enable_ml_checked);
        assert_eq!(wizard_no_ml.next_id(), Some(WizardPage::ColorSchemePage));
    }

    #[test]
    fn defaults_and_folder_dedup() {
        let mut ctx = InMemoryFirstRunContext::default();
        ctx.user_dirs
            .insert(UserDirectory::Videos, "/home/alice/My Videos".to_owned());
        ctx.user_dirs
            .insert(UserDirectory::Music, "C:\\Users\\Alice\\Music".to_owned());

        let mut wizard = FirstRunWizard::new(&ctx);
        wizard.initialize_page(WizardPage::FolderPage, &ctx).unwrap();

        assert!(wizard.ml_defaults);
        assert_eq!(
            wizard.folders,
            vec![
                "file:///home/alice/My%20Videos",
                "file:///C:/Users/Alice/Music"
            ]
        );

        // Duplicate addition is ignored, new entry is appended.
        assert!(!wizard.ml_add_new_folder("file:///home/alice/My%20Videos"));
        assert!(!wizard.ml_add_new_folder(""));
        assert!(wizard.ml_add_new_folder("file:///mnt/media"));
        assert_eq!(wizard.folders.len(), 3);

        // Subsequent add_defaults call is a no-op once ml_defaults is true.
        wizard.add_defaults(&ctx);
        assert_eq!(wizard.folders.len(), 3);
    }

    #[test]
    fn color_scheme_and_layout_finish_commits_settings() {
        let mut ctx = InMemoryFirstRunContext::default();
        ctx.user_dirs
            .insert(UserDirectory::Videos, "/videos".to_owned());

        let mut wizard = FirstRunWizard::new(&ctx);
        wizard.privacy_checked = false;
        wizard
            .initialize_page(WizardPage::FolderPage, &ctx)
            .unwrap();
        wizard
            .initialize_page(WizardPage::ColorSchemePage, &ctx)
            .unwrap();

        assert_eq!(wizard.explainer_label, COLOR_EXPLAINER_SYSTEM);
        wizard.image_color_scheme_click(2).unwrap();
        assert_eq!(wizard.selected_color_scheme, ColorScheme::Night);
        assert_eq!(wizard.explainer_label, COLOR_EXPLAINER_NIGHT);

        wizard.image_layout_click(WizardLayout::Classic);
        assert_eq!(wizard.layout_explainer, LAYOUT_EXPLAINER_CLASSIC);

        wizard.finish(&mut ctx).unwrap();

        assert_eq!(wizard.dialog_result, Some(DialogResult::Accepted));
        assert_eq!(ctx.int_config.get(CFG_METADATA_NETWORK_ACCESS), Some(&0));
        assert_eq!(ctx.int_config.get(CFG_QT_PRIVACY_ASK), Some(&0));
        assert_eq!(ctx.color_scheme_index, 2);
        assert_eq!(ctx.int_config.get(CFG_QT_MENUBAR), Some(&1));
        assert_eq!(ctx.int_config.get(CFG_QT_TITLEBAR), Some(&1));
        assert_eq!(ctx.int_config.get(CFG_QT_PIN_CONTROLS), Some(&1));
        assert_eq!(
            ctx.selected_style_index.map(|i| ctx.existing_styles[i]),
            Some(ControlbarStyle::ClassicStyle)
        );
        assert_eq!(ctx.committed_folders, vec!["file:///videos"]);
        assert_eq!(ctx.ml_reloaded_count, 1);
        assert_eq!(ctx.prefs_reloaded_count, 1);
        assert_eq!(ctx.profiles_saved_count, 1);
        assert_eq!(ctx.config_saved_count, 1);
    }

    #[test]
    fn reject_writes_default_options() {
        let mut ctx = InMemoryFirstRunContext::default();
        let mut wizard = FirstRunWizard::new(&ctx);
        wizard.privacy_checked = false;
        wizard.selected_color_scheme_index = 2;
        wizard.selected_layout = WizardLayout::Classic;

        wizard.reject(&mut ctx).unwrap();

        assert_eq!(wizard.dialog_result, Some(DialogResult::Rejected));
        assert_eq!(ctx.int_config.get(CFG_METADATA_NETWORK_ACCESS), Some(&1));
        assert_eq!(ctx.int_config.get(CFG_QT_PRIVACY_ASK), Some(&0));
        assert_eq!(ctx.color_scheme_index, 0);
        assert_eq!(ctx.int_config.get(CFG_QT_MENUBAR), Some(&0));
        assert_eq!(ctx.int_config.get(CFG_QT_TITLEBAR), Some(&0));
        assert_eq!(ctx.pin_video_controls, 0);
        assert_eq!(ctx.ml_reloaded_count, 1);
        assert_eq!(ctx.config_saved_count, 1);
        assert_eq!(ctx.prefs_reloaded_count, 1);
        assert_eq!(ctx.profiles_saved_count, 1);
    }
}
