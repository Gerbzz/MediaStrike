//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCHelpWindowController.m`
//! (and its interface declaration in `VLCHelpWindowController.h`, plus `I_LONGHELP` from
//! `include/vlc_intf_strings.h`).
//!
//! Upstream provenance:
//! - `modules/gui/macosx/windows/VLCHelpWindowController.m`: Copyright (C) 2001-2014 VLC authors
//!   and VideoLAN, licensed under GPL-2.0-or-later.
//! - `include/vlc_intf_strings.h`: Copyright (C) 2003 VLC authors and VideoLAN, licensed under
//!   LGPL-2.1-or-later.

#![allow(dead_code)]

use crate::prelude::*;
use std::fmt;

/// Nib name passed to `initWithWindowNibName:@"Help"`.
pub const HELP_WINDOW_NIB_NAME: &str = "Help";

/// Autosave frame name (`self.windowFrameAutosaveName = @"help"`).
pub const HELP_WINDOW_FRAME_AUTOSAVE_NAME: &str = "help";

/// Localized window title key (`_NS("VLC media player Help")`).
pub const HELP_WINDOW_TITLE: &str = "VLC media player Help";

/// Localized tooltip key for the forward button (`_NS("Next")`).
pub const HELP_FORWARD_TOOLTIP: &str = "Next";

/// Localized tooltip key for the back button (`_NS("Previous")`).
pub const HELP_BACK_TOOLTIP: &str = "Previous";

/// Localized tooltip key for the home button (`_NS("Index")`).
pub const HELP_HOME_TOOLTIP: &str = "Index";

/// Inline stylesheet prepended to `I_LONGHELP` in `helpGoHome:`.
pub const HELP_HTML_STYLE: &str =
    "<style>body { font-family: -apple-system, Helvetica Neue; }</style>";

/// Base URL passed to `WKWebView::loadHTMLString:baseURL:` in `helpGoHome:`.
pub const HELP_BASE_URL: &str = "https://videolan.org";

/// Upstream `I_LONGHELP` HTML body from `include/vlc_intf_strings.h`.
pub const I_LONGHELP: &str = concat!(
    "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" /></head><body>",
    "<h2>Welcome to VLC media player Help</h2>",
    "<h3>Documentation</h3>",
    "<p>You can find VLC documentation on VideoLAN's <a href=\"http://wiki.videolan.org\">wiki</a> website.</p>",
    "<p>If you are a newcomer to VLC media player, please read the<br><a href=\"http://wiki.videolan.org/Documentation:VLC_for_dummies\"><em>Introduction to VLC media player</em></a>.</p>",
    "<p>You will find some information on how to use the player in the <br>\"<a href=\"http://wiki.videolan.org/Documentation:Play_HowTo\"><em>How to play files with VLC media player</em></a>\" document.</p>",
    "<p>For all the saving, converting, transcoding, encoding, muxing and streaming tasks, you should find useful information in the <a href=\"http://wiki.videolan.org/Documentation:Streaming_HowTo\">Streaming Documentation</a>.</p>",
    "<p>If you are unsure about terminology, please consult the <a href=\"http://wiki.videolan.org/Knowledge_Base\">knowledge base</a>.</p>",
    "<p>To understand the main keyboard shortcuts, read the <a href=\"http://wiki.videolan.org/Hotkeys\">shortcuts</a> page.</p>",
    "<h3>Help</h3>",
    "<p>Before asking any question, please refer yourself to the <a href=\"http://www.videolan.org/support/faq.html\">FAQ</a>.</p>",
    "<p>You might then get (and give) help on the <a href=\"http://forum.videolan.org\">Forums</a>, the <a href=\"http://www.videolan.org/vlc/lists.html\">mailing-lists</a> or our IRC channel (<em>#videolan</em> on irc.libera.chat).</p>",
    "<h3>Contribute to the project</h3>",
    "<p>You can help the VideoLAN project giving some of your time to help the community, to design skins, to translate the documentation, to test and to code. You can also give funds and material to help us. And of course, you can <b>promote</b> VLC media player.</p>",
    "</body></html>"
);

/// Mirrors `NSWindowTabbingMode` used in `windowDidLoad`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowTabbingMode {
    #[default]
    Automatic,
    Preferred,
    Disallowed,
}

/// Relative z-ordering of a subview in a window's content view (`NSWindowOrderingMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SubviewPosition {
    BelowVisualEffectView,
    AboveVisualEffectView,
}

/// Auto-layout constraint descriptor matching the four anchor constraints in `windowDidLoad`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LayoutConstraint {
    pub view_edge: &'static str,
    pub target_view: &'static str,
    pub target_edge: &'static str,
    pub active: bool,
}

/// State of an `NSButton` outlet (`backButton`, `forwardButton`, `homeButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonState {
    pub enabled: bool,
    pub tool_tip: String,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self {
            enabled: false,
            tool_tip: String::new(),
        }
    }
}

/// State of `NSProgressIndicator` (`progressIndicator`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProgressIndicatorState {
    pub hidden: bool,
    pub animating: bool,
}

impl Default for ProgressIndicatorState {
    fn default() -> Self {
        Self {
            hidden: true,
            animating: false,
        }
    }
}

impl ProgressIndicatorState {
    /// Mirrors `hidden = NO; [progressIndicator startAnimation:nil];`.
    pub fn start_animation(&mut self) {
        self.hidden = false;
        self.animating = true;
    }

    /// Mirrors `hidden = YES; [progressIndicator stopAnimation:nil];`.
    pub fn stop_animation(&mut self) {
        self.hidden = true;
        self.animating = false;
    }
}

/// A single navigation history entry inside `WKWebView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WebNavigationEntry {
    pub url: String,
    pub base_url: Option<String>,
    pub html: Option<String>,
}

/// Pure-Rust model of `WKWebView` navigation state and layout setup.
#[derive(Debug, Clone, PartialEq)]
pub struct HelpWebView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub subview_position: Option<SubviewPosition>,
    pub constraints: Vec<LayoutConstraint>,
    pub history: Vec<WebNavigationEntry>,
    pub current_index: Option<usize>,
    pub is_loading: bool,
    pub delegate_attached: bool,
}

impl Default for HelpWebView {
    fn default() -> Self {
        Self::new()
    }
}

impl HelpWebView {
    /// Creates an uninitialized web view state prior to `windowDidLoad`.
    pub fn new() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            subview_position: None,
            constraints: Vec::new(),
            history: Vec::new(),
            current_index: None,
            is_loading: false,
            delegate_attached: false,
        }
    }

    /// Mirrors `WKWebView::canGoBack`.
    pub fn can_go_back(&self) -> bool {
        matches!(self.current_index, Some(idx) if idx > 0)
    }

    /// Mirrors `WKWebView::canGoForward`.
    pub fn can_go_forward(&self) -> bool {
        matches!(
            self.current_index,
            Some(idx) if idx + 1 < self.history.len()
        )
    }

    /// Returns the currently active navigation entry, if any.
    pub fn current_entry(&self) -> Option<&WebNavigationEntry> {
        self.current_index.and_then(|idx| self.history.get(idx))
    }

    /// Records a loaded HTML string with a base URL (`loadHTMLString:baseURL:`),
    /// truncating any forward history beyond the current index.
    pub fn load_html_string(
        &mut self,
        html: impl Into<String>,
        base_url: impl Into<String>,
    ) -> VlcResult<()> {
        let base = base_url.into();
        if base.is_empty() {
            return Err(VlcError::InvalidArg("base URL cannot be empty".to_owned()));
        }
        let entry = WebNavigationEntry {
            url: base.clone(),
            base_url: Some(base),
            html: Some(html.into()),
        };
        self.push_entry(entry);
        Ok(())
    }

    /// Navigates to a URL, truncating any forward history beyond the current index.
    pub fn load_url(&mut self, url: impl Into<String>) -> VlcResult<()> {
        let url_str = url.into();
        if url_str.is_empty() {
            return Err(VlcError::InvalidArg("URL cannot be empty".to_owned()));
        }
        let entry = WebNavigationEntry {
            url: url_str,
            base_url: None,
            html: None,
        };
        self.push_entry(entry);
        Ok(())
    }

    fn push_entry(&mut self, entry: WebNavigationEntry) {
        if let Some(idx) = self.current_index {
            self.history.truncate(idx + 1);
        } else {
            self.history.clear();
        }
        self.history.push(entry);
        self.current_index = Some(self.history.len() - 1);
    }

    /// Mirrors `[WKWebView goBack]`; returns `true` if navigation occurred.
    pub fn go_back(&mut self) -> bool {
        if self.can_go_back() {
            if let Some(idx) = self.current_index {
                self.current_index = Some(idx - 1);
                return true;
            }
        }
        false
    }

    /// Mirrors `[WKWebView goForward]`; returns `true` if navigation occurred.
    pub fn go_forward(&mut self) -> bool {
        if self.can_go_forward() {
            if let Some(idx) = self.current_index {
                self.current_index = Some(idx + 1);
                return true;
            }
        }
        false
    }
}

/// Pure-Rust representation of `VLCHelpWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcHelpWindowController {
    pub window_nib_name: String,
    pub window_frame_autosave_name: String,
    pub window_title: String,
    pub tabbing_mode: WindowTabbingMode,
    pub window_loaded: bool,
    pub window_visible: bool,
    pub help_web_view: Option<HelpWebView>,
    pub back_button: ButtonState,
    pub forward_button: ButtonState,
    pub home_button: ButtonState,
    pub progress_indicator: ProgressIndicatorState,
    long_help_template: String,
    last_navigation_tick: VlcTick,
}

impl Default for VlcHelpWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcHelpWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCHelpWindowController(nib={}, autosave={}, loaded={}, visible={})",
            self.window_nib_name,
            self.window_frame_autosave_name,
            self.window_loaded,
            self.window_visible
        )
    }
}

impl VlcHelpWindowController {
    /// Mirrors `-[VLCHelpWindowController init]`:
    /// initializes with nib `"Help"` and autosave name `"help"`.
    pub fn new() -> Self {
        Self {
            window_nib_name: HELP_WINDOW_NIB_NAME.to_owned(),
            window_frame_autosave_name: HELP_WINDOW_FRAME_AUTOSAVE_NAME.to_owned(),
            window_title: String::new(),
            tabbing_mode: WindowTabbingMode::Automatic,
            window_loaded: false,
            window_visible: false,
            help_web_view: None,
            back_button: ButtonState::default(),
            forward_button: ButtonState::default(),
            home_button: ButtonState::default(),
            progress_indicator: ProgressIndicatorState::default(),
            long_help_template: I_LONGHELP.to_owned(),
            last_navigation_tick: VLC_TICK_INVALID,
        }
    }

    /// Overrides the help HTML string (useful for localized `_NS(I_LONGHELP)` testing).
    pub fn set_long_help_html(&mut self, html: impl Into<String>) {
        self.long_help_template = html.into();
    }

    /// Returns the styled HTML document constructed by `helpGoHome:`.
    pub fn styled_help_html(&self) -> String {
        let mut html = String::with_capacity(HELP_HTML_STYLE.len() + self.long_help_template.len());
        html.push_str(HELP_HTML_STYLE);
        html.push_str(&self.long_help_template);
        html
    }

    /// Mirrors `-[VLCHelpWindowController windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.window_title = HELP_WINDOW_TITLE.to_owned();
        self.tabbing_mode = WindowTabbingMode::Disallowed;

        let mut web_view = HelpWebView::new();
        web_view.delegate_attached = true;
        web_view.translates_autoresizing_mask_into_constraints = false;
        web_view.subview_position = Some(SubviewPosition::BelowVisualEffectView);
        web_view.constraints = vec![
            LayoutConstraint {
                view_edge: "topAnchor",
                target_view: "window.contentView",
                target_edge: "topAnchor",
                active: true,
            },
            LayoutConstraint {
                view_edge: "bottomAnchor",
                target_view: "visualEffectView",
                target_edge: "topAnchor",
                active: true,
            },
            LayoutConstraint {
                view_edge: "leadingAnchor",
                target_view: "window.contentView",
                target_edge: "leadingAnchor",
                active: true,
            },
            LayoutConstraint {
                view_edge: "trailingAnchor",
                target_view: "window.contentView",
                target_edge: "trailingAnchor",
                active: true,
            },
        ];

        self.help_web_view = Some(web_view);
        self.forward_button.tool_tip = HELP_FORWARD_TOOLTIP.to_owned();
        self.back_button.tool_tip = HELP_BACK_TOOLTIP.to_owned();
        self.home_button.tool_tip = HELP_HOME_TOOLTIP.to_owned();
        self.home_button.enabled = true;
        self.window_loaded = true;
    }

    /// Mirrors `[self showWindow:nil]`, loading the window nib if needed.
    pub fn show_window(&mut self) {
        if !self.window_loaded {
            self.window_did_load();
        }
        self.window_visible = true;
    }

    /// Closes the help window.
    pub fn close_window(&mut self) {
        self.window_visible = false;
    }

    /// Mirrors `-[VLCHelpWindowController showHelp]`:
    /// shows the window and navigates to the home help page.
    pub fn show_help(&mut self) -> VlcResult<()> {
        self.show_window();
        self.help_go_home()
    }

    /// Mirrors `-[VLCHelpWindowController helpGoHome:]`.
    pub fn help_go_home(&mut self) -> VlcResult<()> {
        if !self.window_loaded {
            self.window_did_load();
        }
        let html_with_style = self.styled_help_html();
        self.did_start_provisional_navigation();
        let web_view = self
            .help_web_view
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        web_view.load_html_string(html_with_style, HELP_BASE_URL)?;
        self.did_finish_navigation();
        Ok(())
    }

    /// Navigates the help web view to a link/URL (e.g. a wiki link clicked from `I_LONGHELP`).
    pub fn navigate_to(&mut self, url: impl Into<String>) -> VlcResult<()> {
        if !self.window_loaded {
            self.window_did_load();
        }
        self.did_start_provisional_navigation();
        let web_view = self
            .help_web_view
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        web_view.load_url(url)?;
        self.did_finish_navigation();
        Ok(())
    }

    /// Mirrors `-[VLCHelpWindowController helpGoBack:]`.
    pub fn help_go_back(&mut self) -> bool {
        let can_navigate = self
            .help_web_view
            .as_ref()
            .is_some_and(HelpWebView::can_go_back);
        if !can_navigate {
            return false;
        }
        self.did_start_provisional_navigation();
        let moved = self
            .help_web_view
            .as_mut()
            .is_some_and(HelpWebView::go_back);
        if moved {
            self.did_finish_navigation();
        }
        moved
    }

    /// Mirrors `-[VLCHelpWindowController helpGoForward:]`.
    pub fn help_go_forward(&mut self) -> bool {
        let can_navigate = self
            .help_web_view
            .as_ref()
            .is_some_and(HelpWebView::can_go_forward);
        if !can_navigate {
            return false;
        }
        self.did_start_provisional_navigation();
        let moved = self
            .help_web_view
            .as_mut()
            .is_some_and(HelpWebView::go_forward);
        if moved {
            self.did_finish_navigation();
        }
        moved
    }

    /// Mirrors `-[VLCHelpWindowController webView:didStartProvisionalNavigation:]`.
    pub fn did_start_provisional_navigation(&mut self) {
        if let Some(web_view) = self.help_web_view.as_mut() {
            web_view.is_loading = true;
        }
        self.progress_indicator.start_animation();
    }

    /// Mirrors `-[VLCHelpWindowController webView:didFinishNavigation:]`.
    pub fn did_finish_navigation(&mut self) {
        let (can_go_forward, can_go_back) = match self.help_web_view.as_mut() {
            Some(web_view) => {
                web_view.is_loading = false;
                (web_view.can_go_forward(), web_view.can_go_back())
            }
            None => (false, false),
        };
        self.forward_button.enabled = can_go_forward;
        self.back_button.enabled = can_go_back;
        self.progress_indicator.stop_animation();
        self.last_navigation_tick = VLC_TICK_0;
    }

    /// Returns the tick recorded when the last navigation finished.
    pub fn last_navigation_tick(&self) -> VlcTick {
        self.last_navigation_tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_window_did_load_setup_matches_upstream() {
        let mut ctrl = VlcHelpWindowController::new();
        assert_eq!(ctrl.window_nib_name, "Help");
        assert_eq!(ctrl.window_frame_autosave_name, "help");
        assert!(!ctrl.window_loaded);
        assert!(ctrl.help_web_view.is_none());

        ctrl.window_did_load();

        assert!(ctrl.window_loaded);
        assert_eq!(ctrl.window_title, "VLC media player Help");
        assert_eq!(ctrl.tabbing_mode, WindowTabbingMode::Disallowed);
        assert_eq!(ctrl.forward_button.tool_tip, "Next");
        assert_eq!(ctrl.back_button.tool_tip, "Previous");
        assert_eq!(ctrl.home_button.tool_tip, "Index");

        let web_view = ctrl.help_web_view.as_ref().expect("web view initialized");
        assert!(web_view.delegate_attached);
        assert!(!web_view.translates_autoresizing_mask_into_constraints);
        assert_eq!(
            web_view.subview_position,
            Some(SubviewPosition::BelowVisualEffectView)
        );
        assert_eq!(web_view.constraints.len(), 4);
        assert!(web_view.constraints.iter().all(|c| c.active));
        assert_eq!(web_view.constraints[1].target_view, "visualEffectView");
        assert_eq!(web_view.constraints[1].target_edge, "topAnchor");
    }

    #[test]
    fn show_help_loads_styled_longhelp_with_videolan_base_url() {
        let mut ctrl = VlcHelpWindowController::new();
        ctrl.show_help().expect("show_help succeeds");

        assert!(ctrl.window_visible);
        assert!(ctrl.window_loaded);
        assert!(!ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);
        assert!(ctrl.progress_indicator.hidden);
        assert!(!ctrl.progress_indicator.animating);
        assert_eq!(ctrl.last_navigation_tick(), VLC_TICK_0);

        let web_view = ctrl.help_web_view.as_ref().unwrap();
        let entry = web_view.current_entry().expect("home entry present");
        assert_eq!(entry.base_url.as_deref(), Some("https://videolan.org"));
        let html = entry.html.as_deref().unwrap();
        assert!(html.starts_with(HELP_HTML_STYLE));
        assert!(html.contains("Welcome to VLC media player Help"));
    }

    #[test]
    fn navigation_history_updates_back_and_forward_button_states() {
        let mut ctrl = VlcHelpWindowController::new();
        ctrl.show_help().unwrap();
        assert!(!ctrl.help_go_back());

        ctrl.navigate_to("https://wiki.videolan.org").unwrap();
        assert!(ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);

        ctrl.navigate_to("https://wiki.videolan.org/Hotkeys").unwrap();
        assert!(ctrl.back_button.enabled);
        assert!(!ctrl.forward_button.enabled);

        assert!(ctrl.help_go_back());
        assert!(ctrl.back_button.enabled);
        assert!(ctrl.forward_button.enabled);
        assert_eq!(
            ctrl.help_web_view.as_ref().unwrap().current_entry().unwrap().url,
            "https://wiki.videolan.org"
        );

        assert!(ctrl.help_go_back());
        assert!(!ctrl.back_button.enabled);
        assert!(ctrl.forward_button.enabled);
        assert_eq!(
            ctrl.help_web_view.as_ref().unwrap().current_entry().unwrap().url,
            HELP_BASE_URL
        );

        assert!(ctrl.help_go_forward());
        assert!(ctrl.back_button.enabled);
        assert!(ctrl.forward_button.enabled);
    }

    #[test]
    fn delegate_provisional_and_finish_navigation_toggle_progress_indicator() {
        let mut ctrl = VlcHelpWindowController::new();
        ctrl.window_did_load();

        ctrl.did_start_provisional_navigation();
        assert!(!ctrl.progress_indicator.hidden);
        assert!(ctrl.progress_indicator.animating);
        assert!(ctrl.help_web_view.as_ref().unwrap().is_loading);

        ctrl.did_finish_navigation();
        assert!(ctrl.progress_indicator.hidden);
        assert!(!ctrl.progress_indicator.animating);
        assert!(!ctrl.help_web_view.as_ref().unwrap().is_loading);
    }

    #[test]
    fn empty_url_returns_invalid_arg_error() {
        let mut ctrl = VlcHelpWindowController::new();
        let err = ctrl.navigate_to("").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
