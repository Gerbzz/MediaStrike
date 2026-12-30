//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCHelpWindowController.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/VLCHelpWindowController.h`
//! - Copyright (C) 2001-2013 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman <thedj@users.sourceforge.net>,
//!            Felix Paul Kühne <fkuehne -at- videolan.org>
//! - License: GPL-2.0-or-later (GNU General Public License v2 or any later version)
//!
//! Ported to 100% safe pure Rust without Cocoa/AppKit or WebKit FFI dependencies.

use crate::prelude::*;

/// Default window title for the macOS VLC Help window.
pub const HELP_WINDOW_TITLE: &str = "VLC media player Help";

/// Window frame autosave identifier used by `VLCHelpWindowController`.
pub const HELP_WINDOW_AUTOSAVE_NAME: &str = "help";

/// Default base URL passed to `WKWebView::loadHTMLString:baseURL:`.
pub const HELP_HOME_BASE_URL: &str = "https://videolan.org";

/// Inline stylesheet prepended to the localized long-help HTML body.
pub const HELP_HOME_STYLE: &str =
    "<style>body { font-family: -apple-system, Helvetica Neue; }</style>";

/// Default fallback long-help body when no localized string is injected.
pub const DEFAULT_LONG_HELP_HTML: &str =
    "<h1>VLC media player Help</h1><p>Welcome to VLC media player documentation.</p>";

/// Pure-Rust representation of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsButton {
    pub title: String,
    pub tool_tip: String,
    pub enabled: bool,
    pub selected: bool,
}

impl NsButton {
    /// Creates an enabled button with the specified title and tooltip.
    pub fn new(title: impl Into<String>, tool_tip: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            tool_tip: tool_tip.into(),
            enabled: true,
            selected: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSProgressIndicator` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsProgressIndicator {
    pub hidden: bool,
    pub animating: bool,
    pub indeterminate: bool,
}

impl Default for NsProgressIndicator {
    fn default() -> Self {
        Self {
            hidden: true,
            animating: false,
            indeterminate: true,
        }
    }
}

impl NsProgressIndicator {
    /// Mirrors `- (void)startAnimation:(id)sender;`.
    pub fn start_animation(&mut self) {
        self.animating = true;
    }

    /// Mirrors `- (void)stopAnimation:(id)sender;`.
    pub fn stop_animation(&mut self) {
        self.animating = false;
    }
}

/// Material style for `NSVisualEffectView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsVisualEffectMaterial {
    #[default]
    AppearanceBased,
    Light,
    Dark,
    Titlebar,
    HeaderView,
    Sidebar,
}

/// Blending mode for `NSVisualEffectView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsVisualEffectBlendingMode {
    #[default]
    BehindWindow,
    WithinWindow,
}

/// Active state for `NSVisualEffectView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsVisualEffectState {
    #[default]
    FollowsWindowActiveState,
    Active,
    Inactive,
}

/// Pure-Rust representation of an AppKit `NSVisualEffectView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsVisualEffectView {
    pub material: NsVisualEffectMaterial,
    pub blending_mode: NsVisualEffectBlendingMode,
    pub state: NsVisualEffectState,
    pub hidden: bool,
}

/// Metadata identifying a `WKNavigation` request lifecycle event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WkNavigation {
    pub id: u64,
    pub target_url: String,
    pub provisional: bool,
}

/// Single entry in the `WKWebView` back-forward navigation history list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WkHistoryEntry {
    pub url: String,
    pub html_content: Option<String>,
}

/// Pure-Rust representation of WebKit's `WKWebView` used by `VLCHelpWindowController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WkWebView {
    history: Vec<WkHistoryEntry>,
    current_index: Option<usize>,
    is_loading: bool,
    next_navigation_id: u64,
}

impl WkWebView {
    /// Creates an empty `WkWebView` with no navigation history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `webView.canGoBack`.
    pub fn can_go_back(&self) -> bool {
        matches!(self.current_index, Some(idx) if idx > 0)
    }

    /// Mirrors `webView.canGoForward`.
    pub fn can_go_forward(&self) -> bool {
        matches!(
            self.current_index,
            Some(idx) if idx + 1 < self.history.len()
        )
    }

    /// Returns whether a navigation request is currently in flight.
    pub fn is_loading(&self) -> bool {
        self.is_loading
    }

    /// Returns the active history entry, if any page has been loaded.
    pub fn current_entry(&self) -> Option<&WkHistoryEntry> {
        self.current_index.and_then(|idx| self.history.get(idx))
    }

    /// Returns the active URL string, if any page has been loaded.
    pub fn current_url(&self) -> Option<&str> {
        self.current_entry().map(|entry| entry.url.as_str())
    }

    /// Returns the inline HTML payload for the active page, if loaded via `load_html_string`.
    pub fn current_html(&self) -> Option<&str> {
        self.current_entry()
            .and_then(|entry| entry.html_content.as_deref())
    }

    /// Returns the total number of entries in the back-forward history stack.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Mirrors `- (WKNavigation *)loadHTMLString:(NSString *)string baseURL:(NSURL *)baseURL;`.
    pub fn load_html_string(
        &mut self,
        html: impl Into<String>,
        base_url: impl Into<String>,
    ) -> VlcResult<WkNavigation> {
        let base_url = base_url.into();
        if base_url.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "base_url must not be empty".to_string(),
            ));
        }
        Ok(self.push_entry(WkHistoryEntry {
            url: base_url.clone(),
            html_content: Some(html.into()),
        }, base_url))
    }

    /// Loads a remote or local URL onto the navigation stack, truncating forward history.
    pub fn load_url(&mut self, url: impl Into<String>) -> VlcResult<WkNavigation> {
        let url = url.into();
        if url.trim().is_empty() {
            return Err(VlcError::InvalidArg("url must not be empty".to_string()));
        }
        Ok(self.push_entry(
            WkHistoryEntry {
                url: url.clone(),
                html_content: None,
            },
            url,
        ))
    }

    /// Mirrors `- (WKNavigation *)goBack;`.
    pub fn go_back(&mut self) -> Option<WkNavigation> {
        let idx = self.current_index?;
        if idx == 0 {
            return None;
        }
        let target_idx = idx - 1;
        self.current_index = Some(target_idx);
        let url = self.history[target_idx].url.clone();
        Some(self.begin_navigation(url))
    }

    /// Mirrors `- (WKNavigation *)goForward;`.
    pub fn go_forward(&mut self) -> Option<WkNavigation> {
        let idx = self.current_index?;
        if idx + 1 >= self.history.len() {
            return None;
        }
        let target_idx = idx + 1;
        self.current_index = Some(target_idx);
        let url = self.history[target_idx].url.clone();
        Some(self.begin_navigation(url))
    }

    fn push_entry(&mut self, entry: WkHistoryEntry, target_url: String) -> WkNavigation {
        if let Some(idx) = self.current_index {
            self.history.truncate(idx + 1);
        }
        self.history.push(entry);
        self.current_index = Some(self.history.len() - 1);
        self.begin_navigation(target_url)
    }

    fn begin_navigation(&mut self, target_url: String) -> WkNavigation {
        self.next_navigation_id = self.next_navigation_id.saturating_add(1);
        self.is_loading = true;
        WkNavigation {
            id: self.next_navigation_id,
            target_url,
            provisional: true,
        }
    }

    fn mark_finished(&mut self) {
        self.is_loading = false;
    }
}

/// Rust counterpart of WebKit's `WKNavigationDelegate` protocol callbacks
/// implemented by `VLCHelpWindowController`.
pub trait WkNavigationDelegate {
    /// Mirrors `- (void)webView:(WKWebView *)webView didStartProvisionalNavigation:(WKNavigation *)navigation;`.
    fn web_view_did_start_provisional_navigation(&mut self, navigation: &WkNavigation);

    /// Mirrors `- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation;`.
    fn web_view_did_finish_navigation(&mut self, navigation: &WkNavigation);

    /// Handles failed navigation by stopping the indicator and syncing button state.
    fn web_view_did_fail_navigation(&mut self, navigation: &WkNavigation, error: &VlcError);
}

/// Pure-Rust port of `@interface VLCHelpWindowController : NSWindowController<WKNavigationDelegate>`.
///
/// Mirrors every `@property`, `IBOutlet`, `IBAction`, and public method declared in
/// `modules/gui/macosx/windows/VLCHelpWindowController.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHelpWindowController {
    /// `@property (readonly) WKWebView *helpWebView;`
    help_web_view: WkWebView,
    /// `@property (readwrite, weak) IBOutlet NSButton *backButton;`
    pub back_button: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *forwardButton;`
    pub forward_button: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *homeButton;`
    pub home_button: NsButton,
    /// `@property (readwrite, weak) IBOutlet NSProgressIndicator *progressIndicator;`
    pub progress_indicator: NsProgressIndicator,
    /// `@property (readwrite, weak) IBOutlet NSVisualEffectView *visualEffectView;`
    pub visual_effect_view: NsVisualEffectView,

    /// Current window visibility state.
    pub window_visible: bool,
    /// Localized window title (`"VLC media player Help"`).
    pub window_title: String,
    /// Window frame autosave name (`"help"`).
    pub window_frame_autosave_name: String,
    /// Backing HTML body loaded by `help_go_home` (`I_LONGHELP`).
    home_html_body: String,
    /// Last navigation error observed, if any.
    last_navigation_error: Option<VlcError>,
}

/// Objective-C exact-casing type alias for [`VlcHelpWindowController`].
pub type VLCHelpWindowController = VlcHelpWindowController;

impl Default for VlcHelpWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHelpWindowController {
    /// Initializes a new `VlcHelpWindowController` with default outlets and disabled
    /// back/forward buttons until navigation history is populated.
    pub fn new() -> Self {
        let mut back_button = NsButton::new("Back", "Previous");
        back_button.enabled = false;
        let mut forward_button = NsButton::new("Forward", "Next");
        forward_button.enabled = false;
        let home_button = NsButton::new("Home", "Index");

        Self {
            help_web_view: WkWebView::new(),
            back_button,
            forward_button,
            home_button,
            progress_indicator: NsProgressIndicator::default(),
            visual_effect_view: NsVisualEffectView::default(),
            window_visible: false,
            window_title: HELP_WINDOW_TITLE.to_string(),
            window_frame_autosave_name: HELP_WINDOW_AUTOSAVE_NAME.to_string(),
            home_html_body: DEFAULT_LONG_HELP_HTML.to_string(),
            last_navigation_error: None,
        }
    }

    /// Read-only accessor mirroring `@property (readonly) WKWebView *helpWebView;`.
    pub fn help_web_view(&self) -> &WkWebView {
        &self.help_web_view
    }

    /// Configures the localized HTML body (`I_LONGHELP`) rendered by [`Self::help_go_home`].
    pub fn set_home_html(&mut self, html: impl Into<String>) {
        self.home_html_body = html.into();
    }

    /// Returns the most recent navigation failure, if one occurred.
    pub fn last_navigation_error(&self) -> Option<&VlcError> {
        self.last_navigation_error.as_ref()
    }

    /// Port of `- (void)showHelp;`.
    ///
    /// Presents the Help window and loads the home index page.
    pub fn show_help(&mut self) {
        self.window_visible = true;
        self.help_go_home(None);
    }

    /// Hides/closes the Help window.
    pub fn close_window(&mut self) {
        self.window_visible = false;
    }

    /// Port of `- (IBAction)helpGoHome:(id)sender;`.
    ///
    /// Prepends [`HELP_HOME_STYLE`] to the configured long-help HTML and loads it
    /// into `help_web_view` with [`HELP_HOME_BASE_URL`].
    pub fn help_go_home(&mut self, sender: Option<&NsButton>) {
        if sender.is_some_and(|btn| !btn.enabled) {
            return;
        }
        let html_with_style = format!("{HELP_HOME_STYLE}{}", self.home_html_body);
        if let Ok(nav) = self
            .help_web_view
            .load_html_string(html_with_style, HELP_HOME_BASE_URL)
        {
            self.complete_navigation_cycle(&nav);
        }
    }

    /// Port of `- (IBAction)helpGoBack:(id)sender;`.
    pub fn help_go_back(&mut self, sender: Option<&NsButton>) {
        if sender.is_some_and(|btn| !btn.enabled) {
            return;
        }
        if let Some(nav) = self.help_web_view.go_back() {
            self.complete_navigation_cycle(&nav);
        }
    }

    /// Port of `- (IBAction)helpGoForward:(id)sender;`.
    pub fn help_go_forward(&mut self, sender: Option<&NsButton>) {
        if sender.is_some_and(|btn| !btn.enabled) {
            return;
        }
        if let Some(nav) = self.help_web_view.go_forward() {
            self.complete_navigation_cycle(&nav);
        }
    }

    /// Navigates the help web view to a URL and runs the `WKNavigationDelegate`
    /// start/finish lifecycle, updating back/forward buttons and progress indicator.
    pub fn navigate_to_url(&mut self, url: impl Into<String>) -> VlcResult<WkNavigation> {
        let nav = self.help_web_view.load_url(url)?;
        self.complete_navigation_cycle(&nav);
        Ok(nav)
    }

    /// Begins an asynchronous provisional navigation without completing it yet,
    /// leaving `progress_indicator` visible and animating until
    /// [`WkNavigationDelegate::web_view_did_finish_navigation`] or
    /// [`WkNavigationDelegate::web_view_did_fail_navigation`] is invoked.
    pub fn begin_navigation_to_url(&mut self, url: impl Into<String>) -> VlcResult<WkNavigation> {
        let nav = self.help_web_view.load_url(url)?;
        self.web_view_did_start_provisional_navigation(&nav);
        Ok(nav)
    }

    fn complete_navigation_cycle(&mut self, nav: &WkNavigation) {
        self.web_view_did_start_provisional_navigation(nav);
        self.web_view_did_finish_navigation(nav);
    }

    fn sync_navigation_buttons(&mut self) {
        self.forward_button.enabled = self.help_web_view.can_go_forward();
        self.back_button.enabled = self.help_web_view.can_go_back();
    }
}

impl WkNavigationDelegate for VlcHelpWindowController {
    fn web_view_did_start_provisional_navigation(&mut self, _navigation: &WkNavigation) {
        self.last_navigation_error = None;
        self.progress_indicator.hidden = false;
        self.progress_indicator.start_animation();
    }

    fn web_view_did_finish_navigation(&mut self, _navigation: &WkNavigation) {
        self.help_web_view.mark_finished();
        self.sync_navigation_buttons();
        self.progress_indicator.hidden = true;
        self.progress_indicator.stop_animation();
    }

    fn web_view_did_fail_navigation(&mut self, _navigation: &WkNavigation, error: &VlcError) {
        self.help_web_view.mark_finished();
        self.last_navigation_error = Some(error.clone());
        self.sync_navigation_buttons();
        self.progress_indicator.hidden = true;
        self.progress_indicator.stop_animation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_controller_initializes_outlets_and_tooltips() {
        let ctrl = VLCHelpWindowController::new();
        assert!(!ctrl.window_visible);
        assert_eq!(ctrl.window_title, HELP_WINDOW_TITLE);
        assert_eq!(ctrl.window_frame_autosave_name, HELP_WINDOW_AUTOSAVE_NAME);
        assert_eq!(ctrl.back_button.tool_tip, "Previous");
        assert_eq!(ctrl.forward_button.tool_tip, "Next");
        assert_eq!(ctrl.home_button.tool_tip, "Index");
        assert!(!ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);
        assert!(ctrl.home_button.enabled);
        assert!(ctrl.progress_indicator.hidden);
        assert!(!ctrl.progress_indicator.animating);
        assert!(ctrl.help_web_view().current_url().is_none());
    }

    #[test]
    fn show_help_presents_window_and_loads_styled_home_html() {
        let mut ctrl = VlcHelpWindowController::new();
        ctrl.set_home_html("<p>Custom VLC Help</p>");

        ctrl.show_help();

        assert!(ctrl.window_visible);
        assert_eq!(ctrl.help_web_view().current_url(), Some(HELP_HOME_BASE_URL));
        let html = ctrl.help_web_view().current_html().expect("home HTML loaded");
        assert!(html.starts_with(HELP_HOME_STYLE));
        assert!(html.ends_with("<p>Custom VLC Help</p>"));
        assert!(!ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);
        assert!(ctrl.progress_indicator.hidden);
        assert!(!ctrl.progress_indicator.animating);
    }

    #[test]
    fn back_and_forward_navigation_updates_history_and_button_states() {
        let mut ctrl = VlcHelpWindowController::new();
        ctrl.show_help();

        ctrl.navigate_to_url("https://videolan.org/doc/").unwrap();
        assert_eq!(
            ctrl.help_web_view().current_url(),
            Some("https://videolan.org/doc/")
        );
        assert!(ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);

        ctrl.help_go_back(None);
        assert_eq!(ctrl.help_web_view().current_url(), Some(HELP_HOME_BASE_URL));
        assert!(!ctrl.back_button.enabled);
        assert!(ctrl.forward_button.enabled);

        // Disabled sender is ignored.
        let disabled = NsButton {
            title: "Forward".to_string(),
            tool_tip: "Next".to_string(),
            enabled: false,
            selected: false,
        };
        ctrl.help_go_forward(Some(&disabled));
        assert_eq!(ctrl.help_web_view().current_url(), Some(HELP_HOME_BASE_URL));

        ctrl.help_go_forward(None);
        assert_eq!(
            ctrl.help_web_view().current_url(),
            Some("https://videolan.org/doc/")
        );
        assert!(ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);
    }

    #[test]
    fn navigation_delegate_controls_progress_indicator_and_failures() {
        let mut ctrl = VlcHelpWindowController::new();
        assert!(ctrl.begin_navigation_to_url("   ").is_err());

        let nav = ctrl
            .begin_navigation_to_url("https://videolan.org/support/")
            .unwrap();
        assert!(ctrl.help_web_view().is_loading());
        assert!(!ctrl.progress_indicator.hidden);
        assert!(ctrl.progress_indicator.animating);

        let err = VlcError::Timeout;
        ctrl.web_view_did_fail_navigation(&nav, &err);
        assert!(!ctrl.help_web_view().is_loading());
        assert!(ctrl.progress_indicator.hidden);
        assert!(!ctrl.progress_indicator.animating);
        assert_eq!(ctrl.last_navigation_error(), Some(&VlcError::Timeout));
    }
}
