//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/prefs.h`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/macosx/preferences/prefs.h`
//! - Copyright (C) 2002-2015 VLC authors and VideoLAN
//! - Authors: Jon Lech Johansen, Felix Paul Kühne
//! - License: GPL-2.0-or-later (and compatible with LGPL-2.1-or-later VLC core conventions)
//!
//! This module provides a self-contained, safe pure-Rust representation of the
//! macOS `VLCPrefs` window controller interface (`NSWindowController<NSSplitViewDelegate>`),
//! its `@IBOutlet` UI bindings, `@IBAction` commands, and the forward-declared
//! `VLCTreeMainItem` tree model reference.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Forward-declared tree root/category item (`@class VLCTreeMainItem` in `prefs.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTreeMainItem {
    /// Display name of the preferences category or module node.
    pub name: String,
    /// Optional module or category identifier.
    pub identifier: String,
    /// Child tree items beneath this node.
    pub children: Vec<VlcTreeMainItem>,
}

impl VlcTreeMainItem {
    /// Creates a new preferences tree item with the given name and identifier.
    pub fn new(name: impl Into<String>, identifier: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            identifier: identifier.into(),
            children: Vec::new(),
        }
    }

    /// Appends a child item to this node.
    pub fn add_child(&mut self, child: VlcTreeMainItem) {
        self.children.push(child);
    }
}

/// Abstract outlet model for an `NSTextField` (`titleLabel`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldOutlet {
    /// Current text string displayed in the label.
    pub string_value: String,
    /// Whether the label is currently visible.
    pub visible: bool,
}

/// Abstract outlet model for an `NSOutlineView` (`tree`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutlineViewOutlet {
    /// Top-level items loaded into the outline view.
    pub items: Vec<VlcTreeMainItem>,
    /// Index of the currently selected top-level item, if any.
    pub selected_index: Option<usize>,
}

/// Abstract outlet model for an `NSScrollView` (`prefsView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollViewOutlet {
    /// Identifier of the currently hosted preferences document view.
    pub document_identifier: Option<String>,
    /// Current vertical scroll offset in points.
    pub scroll_y: f64,
}

/// Abstract outlet model for an `NSButton` (`saveButton`, `cancelButton`,
/// `resetButton`, `showBasicButton`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonOutlet {
    /// Button title displayed to the user.
    pub title: String,
    /// Whether the button is enabled for interaction.
    pub enabled: bool,
}

impl ButtonOutlet {
    /// Creates an enabled button outlet with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
        }
    }
}

/// Preferences presentation mode toggled between advanced (`VLCPrefs`) and
/// simple (`showSimplePrefs:`) views.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PrefsPresentationMode {
    /// Full tree-based advanced preferences (`VLCPrefs`).
    #[default]
    Advanced,
    /// Simplified preferences sheet/window requested via `showSimplePrefs:`.
    Simple,
}

/// Lifecycle/action events emitted by `VLCPrefs` (`IBAction` methods).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PrefsActionEvent {
    /// `setTitle:` updated the header/title label.
    TitleChanged(String),
    /// `showPrefsWithLevel:` displayed the window at the given level.
    ShownWithLevel(isize),
    /// `savePrefs:` committed staged preference changes.
    Saved { sender: Option<String>, count: usize },
    /// `closePrefs:` closed the preferences window and discarded uncommitted edits.
    Closed { sender: Option<String> },
    /// `showSimplePrefs:` switched to the simple preferences view.
    SwitchedToSimple { sender: Option<String> },
    /// `resetPrefs:` restored preferences to their defaults.
    Reset { sender: Option<String> },
}

/// Rust trait mirroring AppKit's `NSSplitViewDelegate` conformance declared on
/// `@interface VLCPrefs : NSWindowController<NSSplitViewDelegate>`.
pub trait SplitViewDelegate {
    /// Minimum allowed width (in points) for the split-view pane at `divider_index`.
    fn split_view_constrain_min_coordinate(
        &self,
        proposed_minimum: f64,
        divider_index: usize,
    ) -> f64;

    /// Maximum allowed width (in points) for the split-view pane at `divider_index`.
    fn split_view_constrain_max_coordinate(
        &self,
        proposed_maximum: f64,
        divider_index: usize,
    ) -> f64;

    /// Whether the subview at `subview_index` should resize proportionally when
    /// the split view resizes.
    fn split_view_should_adjust_size_of_subview(&self, subview_index: usize) -> bool;
}

/// Interface contract corresponding to all methods declared in `VLCPrefs` (`prefs.h`).
pub trait VlcPrefsInterface: SplitViewDelegate {
    /// `- (void)setTitle: (NSString *) o_title_name;`
    fn set_title(&mut self, title_name: &str);

    /// `- (void)showPrefsWithLevel:(NSInteger)i_window_level;`
    fn show_prefs_with_level(&mut self, window_level: isize);

    /// `- (IBAction)savePrefs: (id)sender;`
    fn save_prefs(&mut self, sender: Option<&str>) -> VlcResult<()>;

    /// `- (IBAction)closePrefs: (id)sender;`
    fn close_prefs(&mut self, sender: Option<&str>) -> VlcResult<()>;

    /// `- (IBAction)showSimplePrefs: (id)sender;`
    fn show_simple_prefs(&mut self, sender: Option<&str>) -> VlcResult<()>;

    /// `- (IBAction)resetPrefs: (id)sender;`
    fn reset_prefs(&mut self, sender: Option<&str>) -> VlcResult<()>;
}

/// Pure-Rust representation of `@interface VLCPrefs : NSWindowController<NSSplitViewDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPrefs {
    /// `@property (readwrite, weak) IBOutlet NSTextField *titleLabel;`
    pub title_label: TextFieldOutlet,
    /// `@property (readwrite, weak) IBOutlet NSOutlineView *tree;`
    pub tree: OutlineViewOutlet,
    /// `@property (readwrite, weak) IBOutlet NSScrollView *prefsView;`
    pub prefs_view: ScrollViewOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *saveButton;`
    pub save_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *cancelButton;`
    pub cancel_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *resetButton;`
    pub reset_button: ButtonOutlet,
    /// `@property (readwrite, weak) IBOutlet NSButton *showBasicButton;`
    pub show_basic_button: ButtonOutlet,

    /// Current window title (`NSWindowController` window title).
    pub window_title: String,
    /// Current window level set via `showPrefsWithLevel:`.
    pub window_level: isize,
    /// Whether the preferences window is currently visible.
    pub window_visible: bool,
    /// Active preferences presentation mode.
    pub mode: PrefsPresentationMode,
    /// Minimum sidebar width used by `NSSplitViewDelegate` constraints.
    pub min_tree_width: f64,
    /// Maximum sidebar width used by `NSSplitViewDelegate` constraints.
    pub max_tree_width: f64,
    /// Committed preference values.
    pub committed_values: BTreeMap<String, VlcValue>,
    /// Uncommitted edits staged in the UI before `savePrefs:`.
    pub staged_values: BTreeMap<String, VlcValue>,
    /// Default preference values restored by `resetPrefs:`.
    pub default_values: BTreeMap<String, VlcValue>,
    /// Chronological record of controller actions for deterministic inspection.
    pub action_log: Vec<PrefsActionEvent>,
}

impl Default for VlcPrefs {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPrefs {
    /// Default minimum width of the preferences category outline pane (points).
    pub const DEFAULT_MIN_TREE_WIDTH: f64 = 160.0;
    /// Default maximum width of the preferences category outline pane (points).
    pub const DEFAULT_MAX_TREE_WIDTH: f64 = 420.0;

    /// Constructs a new `VlcPrefs` window controller with default outlets and state.
    pub fn new() -> Self {
        Self {
            title_label: TextFieldOutlet {
                string_value: String::from("Preferences"),
                visible: true,
            },
            tree: OutlineViewOutlet::default(),
            prefs_view: ScrollViewOutlet::default(),
            save_button: ButtonOutlet::new("Save"),
            cancel_button: ButtonOutlet::new("Cancel"),
            reset_button: ButtonOutlet::new("Reset All"),
            show_basic_button: ButtonOutlet::new("Show Basic"),
            window_title: String::from("Preferences"),
            window_level: 0,
            window_visible: false,
            mode: PrefsPresentationMode::Advanced,
            min_tree_width: Self::DEFAULT_MIN_TREE_WIDTH,
            max_tree_width: Self::DEFAULT_MAX_TREE_WIDTH,
            committed_values: BTreeMap::new(),
            staged_values: BTreeMap::new(),
            default_values: BTreeMap::new(),
            action_log: Vec::new(),
        }
    }

    /// Stages a preference value edit in the UI prior to `save_prefs`.
    pub fn stage_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.staged_values.insert(key.into(), value);
    }

    /// Registers a default preference entry used when `reset_prefs` is invoked.
    pub fn set_default_value(&mut self, key: impl Into<String>, value: VlcValue) {
        let key = key.into();
        self.default_values.insert(key.clone(), value.clone());
        self.committed_values.entry(key).or_insert(value);
    }

    /// Returns `true` when staged edits differ from committed preferences.
    pub fn has_unsaved_changes(&self) -> bool {
        !self.staged_values.is_empty()
            && self
                .staged_values
                .iter()
                .any(|(k, v)| self.committed_values.get(k) != Some(v))
    }
}

impl SplitViewDelegate for VlcPrefs {
    fn split_view_constrain_min_coordinate(
        &self,
        proposed_minimum: f64,
        divider_index: usize,
    ) -> f64 {
        if divider_index == 0 {
            proposed_minimum.max(self.min_tree_width)
        } else {
            proposed_minimum
        }
    }

    fn split_view_constrain_max_coordinate(
        &self,
        proposed_maximum: f64,
        divider_index: usize,
    ) -> f64 {
        if divider_index == 0 {
            proposed_maximum.min(self.max_tree_width)
        } else {
            proposed_maximum
        }
    }

    fn split_view_should_adjust_size_of_subview(&self, subview_index: usize) -> bool {
        // Keep the outline tree pane fixed (index 0) and resize the detail scroll view (index 1+).
        subview_index != 0
    }
}

impl VlcPrefsInterface for VlcPrefs {
    fn set_title(&mut self, title_name: &str) {
        self.title_label.string_value = title_name.to_owned();
        self.window_title = title_name.to_owned();
        self.action_log
            .push(PrefsActionEvent::TitleChanged(title_name.to_owned()));
    }

    fn show_prefs_with_level(&mut self, window_level: isize) {
        self.window_level = window_level;
        self.window_visible = true;
        self.mode = PrefsPresentationMode::Advanced;
        self.action_log
            .push(PrefsActionEvent::ShownWithLevel(window_level));
    }

    fn save_prefs(&mut self, sender: Option<&str>) -> VlcResult<()> {
        if !self.save_button.enabled {
            return Err(VlcError::Unsupported(
                "save button is disabled".to_owned(),
            ));
        }
        let staged = std::mem::take(&mut self.staged_values);
        let count = staged.len();
        for (k, v) in staged {
            self.committed_values.insert(k, v);
        }
        self.window_visible = false;
        self.action_log.push(PrefsActionEvent::Saved {
            sender: sender.map(str::to_owned),
            count,
        });
        Ok(())
    }

    fn close_prefs(&mut self, sender: Option<&str>) -> VlcResult<()> {
        if !self.cancel_button.enabled {
            return Err(VlcError::Unsupported(
                "cancel button is disabled".to_owned(),
            ));
        }
        self.staged_values.clear();
        self.window_visible = false;
        self.action_log.push(PrefsActionEvent::Closed {
            sender: sender.map(str::to_owned),
        });
        Ok(())
    }

    fn show_simple_prefs(&mut self, sender: Option<&str>) -> VlcResult<()> {
        if !self.show_basic_button.enabled {
            return Err(VlcError::Unsupported(
                "showBasicButton is disabled".to_owned(),
            ));
        }
        self.window_visible = false;
        self.mode = PrefsPresentationMode::Simple;
        self.action_log.push(PrefsActionEvent::SwitchedToSimple {
            sender: sender.map(str::to_owned),
        });
        Ok(())
    }

    fn reset_prefs(&mut self, sender: Option<&str>) -> VlcResult<()> {
        if !self.reset_button.enabled {
            return Err(VlcError::Unsupported(
                "reset button is disabled".to_owned(),
            ));
        }
        self.staged_values.clear();
        self.committed_values = self.default_values.clone();
        self.action_log.push(PrefsActionEvent::Reset {
            sender: sender.map(str::to_owned),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_and_show_with_level_update_state() {
        let mut prefs = VlcPrefs::new();
        assert!(!prefs.window_visible);

        prefs.set_title("Audio / Output");
        assert_eq!(prefs.title_label.string_value, "Audio / Output");
        assert_eq!(prefs.window_title, "Audio / Output");

        prefs.show_prefs_with_level(3);
        assert!(prefs.window_visible);
        assert_eq!(prefs.window_level, 3);
        assert_eq!(prefs.mode, PrefsPresentationMode::Advanced);
    }

    #[test]
    fn save_close_and_reset_manage_staged_preferences() {
        let mut prefs = VlcPrefs::new();
        prefs.set_default_value("volume", VlcValue::Int(256));

        prefs.show_prefs_with_level(0);
        prefs.stage_value("volume", VlcValue::Int(128));
        assert!(prefs.has_unsaved_changes());

        // Close discards staged edits without mutating committed values.
        prefs.close_prefs(Some("cancelButton")).expect("close succeeds");
        assert!(!prefs.window_visible);
        assert!(!prefs.has_unsaved_changes());
        assert_eq!(prefs.committed_values.get("volume"), Some(&VlcValue::Int(256)));

        // Stage and save commits the change.
        prefs.show_prefs_with_level(1);
        prefs.stage_value("volume", VlcValue::Int(192));
        prefs.save_prefs(Some("saveButton")).expect("save succeeds");
        assert!(!prefs.window_visible);
        assert_eq!(prefs.committed_values.get("volume"), Some(&VlcValue::Int(192)));

        // Reset restores defaults.
        prefs.reset_prefs(Some("resetButton")).expect("reset succeeds");
        assert_eq!(prefs.committed_values.get("volume"), Some(&VlcValue::Int(256)));
    }

    #[test]
    fn show_simple_prefs_and_split_view_delegate_constraints() {
        let mut prefs = VlcPrefs::new();
        prefs.show_prefs_with_level(2);

        assert_eq!(prefs.split_view_constrain_min_coordinate(80.0, 0), 160.0);
        assert_eq!(prefs.split_view_constrain_max_coordinate(600.0, 0), 420.0);
        assert!(!prefs.split_view_should_adjust_size_of_subview(0));
        assert!(prefs.split_view_should_adjust_size_of_subview(1));

        prefs
            .show_simple_prefs(Some("showBasicButton"))
            .expect("switch to simple succeeds");
        assert_eq!(prefs.mode, PrefsPresentationMode::Simple);
        assert!(!prefs.window_visible);
    }
}
