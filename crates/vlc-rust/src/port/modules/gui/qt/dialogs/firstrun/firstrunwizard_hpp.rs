//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/firstrun/firstrunwizard.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/firstrun/firstrunwizard.hpp` (Copyright (C) 2021 VLC authors and VideoLAN)
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later dual/module provenance)
//!
//! Models the Qt first-run onboarding wizard (`FirstRunWizard`), including its
//! page IDs (`WELCOME_PAGE`, `FOLDER_PAGE`, `COLOR_SCHEME_PAGE`, `LAYOUT_PAGE`),
//! layout modes (`MODERN`, `CLASSIC`), color scheme selection, media-library
//! folder entry points (`MlFoldersModel` / `MlFoldersEditor`), page transitions
//! (`next_id`, `initialize_page`), default folder injection (`add_defaults`),
//! and finish/reject configuration commit logic.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Wizard page constants matching the anonymous C++ `enum` in `FirstRunWizard`.
pub const WELCOME_PAGE: i32 = 0;
pub const FOLDER_PAGE: i32 = 1;
pub const COLOR_SCHEME_PAGE: i32 = 2;
pub const LAYOUT_PAGE: i32 = 3;

/// Layout mode constants matching the anonymous C++ `enum` in `FirstRunWizard`.
pub const MODERN: i32 = 0;
pub const CLASSIC: i32 = 1;

/// VLC privacy and network access policy notice shown on the welcome page.
pub const PRIVACY_POLICY_SUMMARY: &str = "VLC media player does not collect personal data or transmit them, \
    not even in anonymized form, to anyone. Express consent is requested before automatically retrieving \
    media metadata from third-party Internet-based services.";

/// Strongly-typed wizard page identifier (`WELCOME_PAGE..=LAYOUT_PAGE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum WizardPage {
    #[default]
    Welcome = WELCOME_PAGE,
    Folder = FOLDER_PAGE,
    ColorScheme = COLOR_SCHEME_PAGE,
    Layout = LAYOUT_PAGE,
}

impl WizardPage {
    /// Converts a raw Qt wizard page ID into a `WizardPage`.
    pub fn from_id(id: i32) -> VlcResult<Self> {
        match id {
            WELCOME_PAGE => Ok(Self::Welcome),
            FOLDER_PAGE => Ok(Self::Folder),
            COLOR_SCHEME_PAGE => Ok(Self::ColorScheme),
            LAYOUT_PAGE => Ok(Self::Layout),
            _ => Err(VlcError::InvalidArg(format!("unknown FirstRunWizard page id: {id}"))),
        }
    }

    /// Returns the numeric Qt page ID.
    pub const fn as_id(self) -> i32 {
        self as i32
    }
}

/// UI layout mode offered on `LAYOUT_PAGE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum WizardLayout {
    #[default]
    Modern = MODERN,
    Classic = CLASSIC,
}

impl WizardLayout {
    /// Converts a raw button group ID into a `WizardLayout`.
    pub fn from_id(id: i32) -> VlcResult<Self> {
        match id {
            MODERN => Ok(Self::Modern),
            CLASSIC => Ok(Self::Classic),
            _ => Err(VlcError::InvalidArg(format!("unknown FirstRunWizard layout id: {id}"))),
        }
    }

    /// Returns the numeric layout ID (`MODERN` or `CLASSIC`).
    pub const fn as_id(self) -> i32 {
        self as i32
    }

    /// Returns the explanatory text displayed when this layout is selected.
    pub const fn explainer_text(self) -> &'static str {
        match self {
            Self::Modern => {
                "VLC will use a modern layout with no menubar or pinned controls but with client-side decoration"
            }
            Self::Classic => {
                "VLC will use a classic layout with a menubar and pinned controls but with no client-side decoration"
            }
        }
    }

    /// Returns the tooltip bullets describing this layout option.
    pub const fn tooltip_items(self) -> [&'static str; 3] {
        match self {
            Self::Modern => [
                "Client-side decoration",
                "No toolbar menu",
                "Video controls unpinned",
            ],
            Self::Classic => [
                "No client-side decoration",
                "Toolbar menu",
                "Pinned video controls",
            ],
        }
    }
}

/// Color scheme choice offered on `COLOR_SCHEME_PAGE` (`ColorSchemeModel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ColorSchemeChoice {
    #[default]
    System = 0,
    Day = 1,
    Night = 2,
}

impl ColorSchemeChoice {
    /// Converts a raw color scheme index into `ColorSchemeChoice`.
    pub fn from_id(id: i32) -> VlcResult<Self> {
        match id {
            0 => Ok(Self::System),
            1 => Ok(Self::Day),
            2 => Ok(Self::Night),
            _ => Err(VlcError::InvalidArg(format!("unknown color scheme id: {id}"))),
        }
    }

    /// Returns the numeric color scheme index.
    pub const fn as_id(self) -> i32 {
        self as i32
    }

    /// Returns the display label for the color scheme radio button.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Day => "Light",
            Self::Night => "Dark",
        }
    }

    /// Returns the explanatory text shown on `COLOR_SCHEME_PAGE`.
    pub const fn explainer_text(self) -> &'static str {
        match self {
            Self::System => "VLC will automatically switch to dark mode accordingly with system settings",
            Self::Day => "VLC will automatically use light mode",
            Self::Night => "VLC will automatically use dark mode",
        }
    }
}

/// Controlbar profile style derived from the chosen wizard layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlbarProfileStyle {
    #[default]
    DefaultStyle,
    ClassicStyle,
}

/// Pure-Rust representation of `MLFoldersModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFoldersModel {
    pending_uris: Vec<String>,
    committed_uris: Vec<String>,
}

impl MlFoldersModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending(&self) -> &[String] {
        &self.pending_uris
    }

    pub fn committed(&self) -> &[String] {
        &self.committed_uris
    }
}

/// Pure-Rust representation of `MLFoldersEditor`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFoldersEditor {
    model: MlFoldersModel,
}

impl MlFoldersEditor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of currently staged folder entry points.
    pub fn row_count(&self) -> usize {
        self.model.pending_uris.len()
    }

    /// Returns `true` if `uri` is already present in the editor.
    pub fn contains(&self, uri: &str) -> bool {
        self.model.pending_uris.iter().any(|existing| existing == uri)
    }

    /// Adds a non-empty folder URI if it is not already present.
    pub fn add(&mut self, uri: impl Into<String>) -> bool {
        let uri = uri.into();
        if uri.is_empty() || self.contains(&uri) {
            return false;
        }
        self.model.pending_uris.push(uri);
        true
    }

    /// Commits staged folder entry points to the media library model.
    pub fn commit(&mut self) {
        self.model.committed_uris = self.model.pending_uris.clone();
    }

    /// Exposes the underlying `MlFoldersModel`.
    pub fn model(&self) -> &MlFoldersModel {
        &self.model
    }
}

/// Configuration snapshot emitted when `FirstRunWizard::finish` or `reject` runs.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstRunOutcome {
    pub accepted: bool,
    pub metadata_network_access: bool,
    pub qt_privacy_ask: bool,
    pub color_scheme: ColorSchemeChoice,
    pub layout: WizardLayout,
    pub qt_menubar: bool,
    pub qt_titlebar: bool,
    pub qt_pin_controls: bool,
    pub controlbar_style: ControlbarProfileStyle,
    pub committed_folders: Vec<String>,
    pub reload_media_library: bool,
    pub reload_prefs: bool,
    pub save_config: bool,
}

impl FirstRunOutcome {
    /// Exports VLC integer/bool configuration keys as `VlcValue` entries.
    pub fn to_vlc_config_map(&self) -> BTreeMap<&'static str, VlcValue> {
        let mut map = BTreeMap::new();
        map.insert(
            "metadata-network-access",
            VlcValue::Int(i64::from(self.metadata_network_access)),
        );
        map.insert("qt-privacy-ask", VlcValue::Int(i64::from(self.qt_privacy_ask)));
        map.insert("qt-menubar", VlcValue::Int(i64::from(self.qt_menubar)));
        map.insert("qt-titlebar", VlcValue::Int(i64::from(self.qt_titlebar)));
        map.insert("qt-pin-controls", VlcValue::Int(i64::from(self.qt_pin_controls)));
        map
    }
}

/// State machine and dialog controller mirroring C++ `FirstRunWizard : public QWizard`.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstRunWizard {
    window_title: String,
    current_page: WizardPage,
    has_media_library: bool,
    enable_ml: bool,
    privacy_checked: bool,
    ml_folders_editor: Option<MlFoldersEditor>,
    ml_defaults: bool,
    default_folder_uris: Vec<String>,
    color_scheme: ColorSchemeChoice,
    color_scheme_explainer: String,
    layout: WizardLayout,
    layout_explainer: String,
    no_cancel_button: bool,
    accepted: Option<bool>,
    last_outcome: Option<FirstRunOutcome>,
}

impl FirstRunWizard {
    /// Constructs a new `FirstRunWizard` (`FirstRunWizard(qt_intf_t*, QWidget*)`).
    pub fn new(has_media_library: bool) -> Self {
        let ml_folders_editor = if has_media_library {
            Some(MlFoldersEditor::new())
        } else {
            None
        };

        Self {
            window_title: "Welcome".to_string(),
            current_page: WizardPage::Welcome,
            has_media_library,
            enable_ml: has_media_library,
            privacy_checked: true,
            ml_folders_editor,
            ml_defaults: false,
            default_folder_uris: vec![
                "file:///Videos".to_string(),
                "file:///Music".to_string(),
            ],
            color_scheme: ColorSchemeChoice::System,
            color_scheme_explainer: ColorSchemeChoice::System.explainer_text().to_string(),
            layout: WizardLayout::Modern,
            layout_explainer: WizardLayout::Modern.explainer_text().to_string(),
            no_cancel_button: true,
            accepted: None,
            last_outcome: None,
        }
    }

    /// Overrides the default user media directory URIs used by `add_defaults`.
    pub fn set_default_folder_uris(&mut self, uris: Vec<String>) {
        self.default_folder_uris = uris;
    }

    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    pub const fn current_page(&self) -> WizardPage {
        self.current_page
    }

    pub const fn is_ml_enabled(&self) -> bool {
        self.enable_ml
    }

    pub fn set_ml_enabled(&mut self, enabled: bool) {
        self.enable_ml = enabled && self.has_media_library;
    }

    pub const fn privacy_checked(&self) -> bool {
        self.privacy_checked
    }

    pub fn set_privacy_checked(&mut self, checked: bool) {
        self.privacy_checked = checked;
    }

    pub const fn no_cancel_button(&self) -> bool {
        self.no_cancel_button
    }

    pub const fn color_scheme(&self) -> ColorSchemeChoice {
        self.color_scheme
    }

    pub fn color_scheme_explainer(&self) -> &str {
        &self.color_scheme_explainer
    }

    pub const fn layout(&self) -> WizardLayout {
        self.layout
    }

    pub fn layout_explainer(&self) -> &str {
        &self.layout_explainer
    }

    pub fn folders_editor(&self) -> Option<&MlFoldersEditor> {
        self.ml_folders_editor.as_ref()
    }

    pub fn folders_model(&self) -> Option<&MlFoldersModel> {
        self.ml_folders_editor.as_ref().map(MlFoldersEditor::model)
    }

    pub const fn has_ml_defaults(&self) -> bool {
        self.ml_defaults
    }

    pub const fn accepted(&self) -> Option<bool> {
        self.accepted
    }

    pub fn last_outcome(&self) -> Option<&FirstRunOutcome> {
        self.last_outcome.as_ref()
    }

    /// Adds default media library folders (`VLC_VIDEOS_DIR`, `VLC_MUSIC_DIR`) once.
    ///
    /// Mirrors `FirstRunWizard::addDefaults()`: returns early if defaults were
    /// already added, the folders editor is absent, or folders already exist.
    pub fn add_defaults(&mut self) {
        let Some(editor) = self.ml_folders_editor.as_mut() else {
            return;
        };
        if self.ml_defaults || editor.row_count() > 0 {
            return;
        }

        for uri in &self.default_folder_uris {
            if !uri.is_empty() && !editor.contains(uri) {
                editor.add(uri.clone());
            }
        }
        self.ml_defaults = true;
    }

    /// Computes the next wizard page ID (`FirstRunWizard::nextId() const`).
    ///
    /// Returns `-1` when the wizard is on `LAYOUT_PAGE` (no next page).
    pub const fn next_id(&self) -> i32 {
        match self.current_page {
            WizardPage::Welcome => {
                if self.enable_ml {
                    FOLDER_PAGE
                } else {
                    COLOR_SCHEME_PAGE
                }
            }
            WizardPage::Folder => COLOR_SCHEME_PAGE,
            WizardPage::ColorScheme => LAYOUT_PAGE,
            WizardPage::Layout => -1,
        }
    }

    /// Strongly-typed helper around `next_id()`.
    pub fn next_page(&self) -> Option<WizardPage> {
        let id = self.next_id();
        if id < 0 {
            None
        } else {
            WizardPage::from_id(id).ok()
        }
    }

    /// Advances to the next page and runs `initialize_page` if another page exists.
    pub fn advance(&mut self) -> Option<WizardPage> {
        let next = self.next_page()?;
        self.current_page = next;
        self.initialize_page(next);
        Some(next)
    }

    /// Initializes controls for `page` (`FirstRunWizard::initializePage(int id)`).
    pub fn initialize_page(&mut self, page: WizardPage) {
        self.current_page = page;
        match page {
            WizardPage::ColorScheme => {
                self.update_color_label(self.color_scheme);
            }
            WizardPage::Folder => {
                self.add_defaults();
            }
            WizardPage::Welcome | WizardPage::Layout => {}
        }
    }

    /// Integer-ID wrapper around `initialize_page` matching the C++ signature.
    pub fn initialize_page_id(&mut self, id: i32) -> VlcResult<()> {
        let page = WizardPage::from_id(id)?;
        self.initialize_page(page);
        Ok(())
    }

    /// Commits user-chosen settings (`FirstRunWizard::finish()`).
    pub fn finish(&mut self) -> FirstRunOutcome {
        let is_classic = self.layout == WizardLayout::Classic;
        let controlbar_style = if is_classic {
            ControlbarProfileStyle::ClassicStyle
        } else {
            ControlbarProfileStyle::DefaultStyle
        };

        let committed_folders = if self.has_media_library {
            if let Some(editor) = self.ml_folders_editor.as_mut() {
                editor.commit();
                editor.model().committed().to_vec()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let outcome = FirstRunOutcome {
            accepted: true,
            metadata_network_access: self.privacy_checked,
            qt_privacy_ask: false,
            color_scheme: self.color_scheme,
            layout: self.layout,
            qt_menubar: is_classic,
            qt_titlebar: is_classic,
            qt_pin_controls: is_classic,
            controlbar_style,
            committed_folders,
            reload_media_library: self.has_media_library,
            reload_prefs: true,
            save_config: true,
        };
        self.accepted = Some(true);
        self.last_outcome = Some(outcome.clone());
        outcome
    }

    /// Applies defaults on cancellation/rejection (`FirstRunWizard::reject()`).
    pub fn reject(&mut self) -> FirstRunOutcome {
        let outcome = FirstRunOutcome {
            accepted: false,
            metadata_network_access: true,
            qt_privacy_ask: false,
            color_scheme: ColorSchemeChoice::System,
            layout: WizardLayout::Modern,
            qt_menubar: false,
            qt_titlebar: false,
            qt_pin_controls: false,
            controlbar_style: ControlbarProfileStyle::DefaultStyle,
            committed_folders: Vec::new(),
            reload_media_library: self.has_media_library,
            reload_prefs: true,
            save_config: true,
        };
        self.accepted = Some(false);
        self.last_outcome = Some(outcome.clone());
        outcome
    }

    /// Adds a new media library folder URI (`FirstRunWizard::MLaddNewFolder()`).
    pub fn ml_add_new_folder(&mut self, folder_uri: &str) -> bool {
        let Some(editor) = self.ml_folders_editor.as_mut() else {
            return false;
        };
        if folder_uri.is_empty() || editor.contains(folder_uri) {
            return false;
        }
        editor.add(folder_uri)
    }

    /// Updates the color scheme explainer text (`FirstRunWizard::updateColorLabel`).
    pub fn update_color_label(&mut self, scheme: ColorSchemeChoice) {
        self.color_scheme = scheme;
        self.color_scheme_explainer = scheme.explainer_text().to_string();
    }

    /// Updates the layout explainer text (`FirstRunWizard::updateLayoutLabel`).
    pub fn update_layout_label(&mut self, layout: WizardLayout) {
        self.layout = layout;
        self.layout_explainer = layout.explainer_text().to_string();
    }

    /// Handles clicking a color scheme preview image (`FirstRunWizard::imageColorSchemeClick`).
    pub fn image_color_scheme_click(&mut self, scheme: ColorSchemeChoice) {
        self.update_color_label(scheme);
    }

    /// Handles clicking a layout preview image (`FirstRunWizard::imageLayoutClick`).
    pub fn image_layout_click(&mut self, layout: WizardLayout) {
        self.update_layout_label(layout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_navigation_with_and_without_media_library() {
        let mut wizard_ml = FirstRunWizard::new(true);
        assert_eq!(wizard_ml.current_page().as_id(), WELCOME_PAGE);
        assert_eq!(wizard_ml.next_id(), FOLDER_PAGE);
        assert_eq!(wizard_ml.advance(), Some(WizardPage::Folder));
        assert!(wizard_ml.has_ml_defaults());
        assert_eq!(wizard_ml.folders_editor().unwrap().row_count(), 2);
        assert_eq!(wizard_ml.advance(), Some(WizardPage::ColorScheme));
        assert_eq!(wizard_ml.advance(), Some(WizardPage::Layout));
        assert_eq!(wizard_ml.next_id(), -1);
        assert_eq!(wizard_ml.advance(), None);

        let mut wizard_no_ml = FirstRunWizard::new(false);
        assert_eq!(wizard_no_ml.next_id(), COLOR_SCHEME_PAGE);
        assert_eq!(wizard_no_ml.advance(), Some(WizardPage::ColorScheme));
        assert_eq!(wizard_no_ml.advance(), Some(WizardPage::Layout));
        assert_eq!(wizard_no_ml.next_id(), -1);
    }

    #[test]
    fn add_defaults_runs_once_and_deduplicates_folders() {
        let mut wizard = FirstRunWizard::new(true);
        assert!(wizard.ml_add_new_folder("file:///Media/Custom"));
        assert!(!wizard.ml_add_new_folder("file:///Media/Custom"));
        assert!(!wizard.ml_add_new_folder(""));

        // Because a folder was already manually added, add_defaults is a no-op.
        wizard.add_defaults();
        assert!(!wizard.has_ml_defaults());
        assert_eq!(wizard.folders_editor().unwrap().row_count(), 1);

        let mut fresh = FirstRunWizard::new(true);
        fresh.set_default_folder_uris(vec![
            "file:///Videos".to_string(),
            "file:///Videos".to_string(),
            "file:///Music".to_string(),
        ]);
        fresh.add_defaults();
        assert!(fresh.has_ml_defaults());
        assert_eq!(fresh.folders_editor().unwrap().row_count(), 2);
    }

    #[test]
    fn image_clicks_and_finish_commit_configuration() {
        let mut wizard = FirstRunWizard::new(true);
        wizard.set_privacy_checked(false);
        wizard.image_color_scheme_click(ColorSchemeChoice::Night);
        wizard.image_layout_click(WizardLayout::Classic);

        assert_eq!(wizard.color_scheme(), ColorSchemeChoice::Night);
        assert!(wizard.color_scheme_explainer().contains("dark mode"));
        assert_eq!(wizard.layout(), WizardLayout::Classic);
        assert!(wizard.layout_explainer().contains("classic layout"));

        wizard.ml_add_new_folder("file:///Archive");
        let outcome = wizard.finish();
        assert!(outcome.accepted);
        assert!(!outcome.metadata_network_access);
        assert!(!outcome.qt_privacy_ask);
        assert!(outcome.qt_menubar);
        assert!(outcome.qt_titlebar);
        assert!(outcome.qt_pin_controls);
        assert_eq!(outcome.controlbar_style, ControlbarProfileStyle::ClassicStyle);
        assert_eq!(outcome.committed_folders, vec!["file:///Archive".to_string()]);

        let cfg = outcome.to_vlc_config_map();
        assert_eq!(cfg.get("metadata-network-access"), Some(&VlcValue::Int(0)));
        assert_eq!(cfg.get("qt-menubar"), Some(&VlcValue::Int(1)));
    }

    #[test]
    fn reject_applies_vlc_defaults_and_id_validation() {
        let mut wizard = FirstRunWizard::new(false);
        wizard.set_privacy_checked(false);
        wizard.image_color_scheme_click(ColorSchemeChoice::Day);
        wizard.image_layout_click(WizardLayout::Classic);

        let rejected = wizard.reject();
        assert!(!rejected.accepted);
        assert!(rejected.metadata_network_access);
        assert!(!rejected.qt_privacy_ask);
        assert_eq!(rejected.color_scheme, ColorSchemeChoice::System);
        assert_eq!(rejected.layout, WizardLayout::Modern);
        assert!(!rejected.qt_menubar);
        assert!(!rejected.qt_titlebar);
        assert!(!rejected.qt_pin_controls);

        assert!(WizardPage::from_id(99).is_err());
        assert!(WizardLayout::from_id(CLASSIC).is_ok());
        assert!(ColorSchemeChoice::from_id(4).is_err());
    }
}
