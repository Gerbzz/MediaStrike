//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/messages/messages.cpp`.
//!
//! Copyright (C) 2006-2011 the VideoLAN team
//! Authors: Jean-Baptiste Kempf <jb (at) videolan.org>
//!
//! Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! This module ports the state machine, log callback verbosity filtering,
//! formatted message/error document model, case-insensitive live block
//! filtering, visible-line log export, VLC object tree builder, playlist debug
//! tree builder, tab/button action routing, and keyboard shortcut filter from
//! `MessagesDialog` in `modules/gui/qt/dialogs/messages/messages.cpp`.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use crate::prelude::*;

/// Upstream `enum vlc_log_type` values from `include/vlc_messages.h`.
pub const VLC_MSG_INFO: i32 = 0;
pub const VLC_MSG_ERR: i32 = 1;
pub const VLC_MSG_WARN: i32 = 2;
pub const VLC_MSG_DBG: i32 = 3;

/// Default restored dialog geometry (`restoreWidgetPosition( "Messages", QSize( 600, 450 ) )`).
pub const MESSAGES_DEFAULT_WIDTH: u32 = 600;
pub const MESSAGES_DEFAULT_HEIGHT: u32 = 450;

/// Settings key used to persist the message filter string.
pub const SETTINGS_KEY_MESSAGES_FILTER: &str = "Messages/messages-filter";

/// Window metadata matching `MessagesDialog` constructor.
pub const MESSAGES_WINDOW_TITLE: &str = "Messages";
pub const MESSAGES_WINDOW_ROLE: &str = "vlc-messages";

/// Icon resource paths used by the corner update/clear button.
pub const ICON_UPDATE: &str = ":/menu/update.svg";
pub const ICON_CLEAR: &str = ":/menu/clear.svg";

/// Playlist debug tree column headers (`#ifndef NDEBUG`).
pub const PL_DEBUG_HEADERS: [&str; 5] = ["Name", "PL id", "Item id", "PL flags", "Item flags"];

/// Message severity classification (`enum vlc_log_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MsgPriority {
    Info = VLC_MSG_INFO,
    Error = VLC_MSG_ERR,
    Warning = VLC_MSG_WARN,
    Debug = VLC_MSG_DBG,
}

impl MsgPriority {
    /// Maps a raw `vlc_log_type` integer into [`MsgPriority`], defaulting
    /// unknown values to [`MsgPriority::Debug`] (matching the upstream `switch`
    /// `default:` branch in `MessagesDialog::sinkMessage`).
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            VLC_MSG_INFO => Self::Info,
            VLC_MSG_ERR => Self::Error,
            VLC_MSG_WARN => Self::Warning,
            _ => Self::Debug,
        }
    }

    /// Returns the raw integer priority (`VLC_MSG_*`).
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the formatted inline tag inserted after the module name.
    pub const fn label_tag(self) -> &'static str {
        match self {
            Self::Info => " info: ",
            Self::Error => " error: ",
            Self::Warning => " warning: ",
            Self::Debug => " debug: ",
        }
    }

    /// Returns the semantic foreground color role used for the level tag.
    pub const fn color_role(self) -> TextColorRole {
        match self {
            Self::Info => TextColorRole::DarkBlue,
            Self::Error => TextColorRole::DarkRed,
            Self::Warning => TextColorRole::DarkGreen,
            Self::Debug => TextColorRole::DarkGray,
        }
    }
}

/// Semantic text color roles mirroring the `Qt::GlobalColor` / `QPalette` roles
/// applied in `MessagesDialog::sinkMessage` and `MessagesDialog::addError`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TextColorRole {
    DarkBlue,
    DarkRed,
    DarkGreen,
    DarkGray,
    WindowText,
}

/// Styled inline text segment inside a log or error block.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextSpan {
    pub text: String,
    pub italic: bool,
    pub color: TextColorRole,
}

/// A single log line block stored in the `messages` document.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MessageBlock {
    pub priority: MsgPriority,
    pub module: String,
    pub text: String,
    pub spans: Vec<TextSpan>,
    pub visible: bool,
}

impl MessageBlock {
    /// Returns the plain concatenated block text (`QTextBlock::text()`).
    pub fn full_text(&self) -> String {
        let mut out = String::with_capacity(
            self.module.len() + self.priority.label_tag().len() + self.text.len(),
        );
        out.push_str(&self.module);
        out.push_str(self.priority.label_tag());
        out.push_str(&self.text);
        out
    }
}

/// Event payload posted from `MessagesDialog::MsgCallback` to the UI thread
/// (`class MsgEvent : public QEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MsgEvent {
    pub priority: i32,
    pub object_id: usize,
    pub object_type: String,
    pub header: String,
    pub module: String,
    pub text: String,
}

impl MsgEvent {
    /// Constructs a new `MsgEvent` mirroring `MsgEvent::MsgEvent(type, msg, text)`.
    pub fn new(
        priority: i32,
        object_id: usize,
        object_type: impl Into<String>,
        header: impl Into<String>,
        module: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            priority,
            object_id,
            object_type: object_type.into(),
            header: header.into(),
            module: module.into(),
            text: text.into(),
        }
    }
}

/// An error entry sourced from `DialogErrorModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogErrorEntry {
    pub title: String,
    pub text: String,
}

/// A formatted block stored in the `errors` document.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ErrorBlock {
    pub title: String,
    pub text: String,
    pub spans: Vec<TextSpan>,
}

impl ErrorBlock {
    /// Returns `"<title>: <text>"`.
    pub fn full_text(&self) -> String {
        format!("{}: {}", self.title, self.text)
    }
}

/// Snapshot of a `vlc_object_t` hierarchy node passed to `buildTree`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObjectNode {
    pub id: usize,
    pub type_name: String,
    pub name: Option<String>,
    pub children: Vec<VlcObjectNode>,
}

/// Node in the rendered modules tree (`QTreeWidgetItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleTreeItem {
    pub label: String,
    pub expanded: bool,
    pub children: Vec<ModuleTreeItem>,
}

/// Snapshot of a playlist item used by `updatePLTree()` (`#ifndef NDEBUG`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistDebugItem {
    pub name: String,
    pub uri: String,
    pub media_ptr: usize,
    pub media_type: u32,
}

/// Row rendered into `pldebugTree` (columns 0..=3 plus tooltip on column 0).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistDebugRow {
    pub name: String,
    pub tooltip: String,
    pub playlist_id: String,
    pub item_id: String,
    pub item_type_hex: String,
}

/// Scrollbar state used to decide whether appending a block should autoscroll.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScrollBarState {
    pub value: i32,
    pub page_step: i32,
    pub maximum: i32,
}

impl ScrollBarState {
    /// Mirrors `value + pageStep >= maximum` in `sinkMessage` and `addError`.
    pub const fn should_autoscroll(self) -> bool {
        self.value.saturating_add(self.page_step) >= self.maximum
    }
}

/// Document buffer with selection/clipboard and autoscroll tracking.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LogDocument<B> {
    pub blocks: Vec<B>,
    pub has_selection: bool,
    pub cursor_at_end: bool,
    pub autoscroll_count: usize,
    pub copied_count: usize,
    pub dirty_ranges: Vec<(usize, usize)>,
}

impl<B> LogDocument<B> {
    pub fn new() -> Self {
        Self {
            blocks: Vec::new(),
            has_selection: false,
            cursor_at_end: true,
            autoscroll_count: 0,
            copied_count: 0,
            dirty_ranges: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.blocks.clear();
        self.has_selection = false;
        self.cursor_at_end = true;
        self.dirty_ranges.clear();
    }

    fn prepare_append(&mut self) {
        if self.has_selection {
            self.copied_count += 1;
        }
        if !self.cursor_at_end || self.has_selection {
            self.cursor_at_end = true;
            self.has_selection = false;
        }
    }
}

/// Tabs in `MessagesDialog::ui.mainTab`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum MessagesTab {
    Messages = 0,
    Errors = 1,
    Modules = 2,
    PlaylistDebug = 3,
}

impl MessagesTab {
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Messages),
            1 => Some(Self::Errors),
            2 => Some(Self::Modules),
            3 => Some(Self::PlaylistDebug),
            _ => None,
        }
    }
}

/// Corner button visual state updated by `MessagesDialog::tabChanged`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UpdateButtonState {
    pub icon: &'static str,
    pub tooltip: &'static str,
}

/// Target widgets inspected by `MessagesDialog::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WatchedTarget {
    MessagesView,
    Other,
}

/// Events inspected by `MessagesDialog::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterEvent {
    ShortcutOverrideCopy,
    Other,
}

/// State machine mirroring `MessagesDialog` in
/// `modules/gui/qt/dialogs/messages/messages.cpp`.
pub struct MessagesDialog {
    pub window_title: String,
    pub window_role: String,
    pub visible: bool,
    pub raised: bool,
    pub active_tab: usize,
    pub update_button: UpdateButtonState,
    /// Verbosity threshold (`std::atomic<int> verbosity`).
    pub verbosity: AtomicI32,
    /// Initial spinbox value clamped to `min(verbosity, 2)` as in the ctor.
    pub verbosity_box_value: i32,
    pub filter_text: String,
    pub settings: VlcMeta,
    pub messages_doc: Mutex<LogDocument<MessageBlock>>,
    pub errors_doc: LogDocument<ErrorBlock>,
    pub modules_tree: Vec<ModuleTreeItem>,
    pub playlist_debug_tree: Vec<PlaylistDebugRow>,
    pub pldebug_expanded: bool,
}

impl Default for MessagesDialog {
    fn default() -> Self {
        Self::new(0, "")
    }
}

impl MessagesDialog {
    /// Initializes a `MessagesDialog` with an inherited `verbose` integer and
    /// persisted `Messages/messages-filter` value.
    pub fn new(initial_verbosity: i32, initial_filter: impl Into<String>) -> Self {
        let filter = initial_filter.into();
        let mut settings = VlcMeta::new();
        if !filter.is_empty() {
            settings.set(SETTINGS_KEY_MESSAGES_FILTER, filter.clone());
        }

        let mut dialog = Self {
            window_title: MESSAGES_WINDOW_TITLE.to_string(),
            window_role: MESSAGES_WINDOW_ROLE.to_string(),
            visible: false,
            raised: false,
            active_tab: 0,
            update_button: Self::button_state_for_tab(0),
            verbosity: AtomicI32::new(initial_verbosity),
            verbosity_box_value: initial_verbosity.min(2),
            filter_text: filter,
            settings,
            messages_doc: Mutex::new(LogDocument::new()),
            errors_doc: LogDocument::new(),
            modules_tree: Vec::new(),
            playlist_debug_tree: Vec::new(),
            pldebug_expanded: false,
        };
        dialog.tab_changed(0);
        dialog
    }

    /// Computes corner button icon and tooltip for tab index `i`.
    pub const fn button_state_for_tab(tab_index: i32) -> UpdateButtonState {
        let icon = if tab_index > 1 {
            ICON_UPDATE
        } else {
            ICON_CLEAR
        };
        let tooltip = if tab_index > 1 {
            "Update the tree"
        } else if tab_index == 0 {
            "Clear the messages"
        } else {
            "Clear the errors"
        };
        UpdateButtonState { icon, tooltip }
    }

    /// Mirrors `MessagesDialog::tabChanged(int i)`.
    pub fn tab_changed(&mut self, tab_index: i32) {
        if tab_index >= 0 {
            self.active_tab = tab_index as usize;
        }
        self.update_button = Self::button_state_for_tab(tab_index);
    }

    /// Mirrors `MessagesDialog::showTab(int i)`.
    pub fn show_tab(&mut self, tab_index: i32) {
        self.tab_changed(tab_index);
        self.visible = true;
        self.raised = true;
    }

    /// Mirrors `MessagesDialog::hide()`.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Mirrors `MessagesDialog::changeVerbosity(int i_verbosity)`.
    pub fn change_verbosity(&self, verbosity: i32) {
        self.verbosity.store(verbosity, Ordering::SeqCst);
    }

    /// Returns the current atomic verbosity threshold.
    pub fn verbosity(&self) -> i32 {
        self.verbosity.load(Ordering::SeqCst)
    }

    /// Mirrors `MessagesDialog::updateConfig()`.
    pub fn update_config(&mut self) {
        self.settings
            .set(SETTINGS_KEY_MESSAGES_FILTER, self.filter_text.clone());
    }

    /// Sets the filter string and immediately re-filters existing messages
    /// (`QLineEdit::textChanged` -> `filterMessages`).
    pub fn set_filter(&mut self, filter: impl Into<String>) {
        self.filter_text = filter.into();
        self.filter_messages();
    }

    /// Mirrors `MessagesDialog::eventFilter(QObject *, QEvent *)`.
    ///
    /// Claims `ShortcutOverride` for `QKeySequence::Copy` when focused on the
    /// read-only `messages` widget so Ctrl+C copies the selection instead of
    /// triggering the global capture device dialog shortcut.
    pub fn event_filter(&self, watched: WatchedTarget, event: FilterEvent) -> bool {
        watched == WatchedTarget::MessagesView && event == FilterEvent::ShortcutOverrideCopy
    }

    /// Checks whether a log priority passes the current verbosity gate in
    /// `MessagesDialog::MsgCallback`:
    /// `verbosity < 0 || verbosity < (type - VLC_MSG_ERR)`.
    pub fn accepts_priority(&self, msg_type: i32) -> bool {
        let verbosity = self.verbosity.load(Ordering::SeqCst);
        verbosity >= 0 && verbosity >= (msg_type - VLC_MSG_ERR)
    }

    /// Mirrors `MessagesDialog::MsgCallback`: checks verbosity and returns a
    /// `MsgEvent` ready to be queued/delivered if accepted.
    pub fn msg_callback(
        &self,
        msg_type: i32,
        object_id: usize,
        object_type: &str,
        header: &str,
        module: &str,
        formatted_text: &str,
    ) -> Option<MsgEvent> {
        if !self.accepts_priority(msg_type) {
            return None;
        }
        Some(MsgEvent::new(
            msg_type,
            object_id,
            object_type,
            header,
            module,
            formatted_text,
        ))
    }

    /// Mirrors `MessagesDialog::matchFilter(const QString& text)`.
    pub fn match_filter(&self, text: &str) -> bool {
        if self.filter_text.is_empty() {
            return true;
        }
        contains_case_insensitive(text, &self.filter_text)
    }

    /// Mirrors `MessagesDialog::sinkMessage(const MsgEvent *msg)`.
    pub fn sink_message(&self, msg: &MsgEvent, scrollbar: ScrollBarState) -> VlcResult<()> {
        let mut doc = self
            .messages_doc
            .lock()
            .map_err(|_| VlcError::Generic("messageLocker mutex poisoned".to_string()))?;

        let b_autoscroll = scrollbar.should_autoscroll();
        doc.prepare_append();

        let priority = MsgPriority::from_raw(msg.priority);
        let spans = vec![
            TextSpan {
                text: msg.module.clone(),
                italic: true,
                color: TextColorRole::DarkBlue,
            },
            TextSpan {
                text: priority.label_tag().to_string(),
                italic: true,
                color: priority.color_role(),
            },
            TextSpan {
                text: msg.text.clone(),
                italic: false,
                color: TextColorRole::WindowText,
            },
        ];

        let mut block = MessageBlock {
            priority,
            module: msg.module.clone(),
            text: msg.text.clone(),
            spans,
            visible: true,
        };
        let full = block.full_text();
        let visible = self.match_filter(&full);
        if block.visible != visible {
            block.visible = visible;
            let block_idx = doc.blocks.len();
            doc.dirty_ranges.push((block_idx, full.len()));
        }
        doc.blocks.push(block);

        if b_autoscroll {
            doc.autoscroll_count += 1;
        }
        Ok(())
    }

    /// Mirrors `MessagesDialog::customEvent(QEvent *event)`.
    pub fn custom_event(&self, event: &MsgEvent, scrollbar: ScrollBarState) -> VlcResult<()> {
        self.sink_message(event, scrollbar)
    }

    /// Mirrors `MessagesDialog::filterMessages()`.
    pub fn filter_messages(&self) {
        let mut doc = match self.messages_doc.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut total_chars = 0usize;
        for block in &mut doc.blocks {
            let full = block.full_text();
            total_chars += full.len();
            block.visible = self.match_filter(&full);
        }
        doc.dirty_ranges.push((0, total_chars));
    }

    /// Mirrors `MessagesDialog::addError(int row)`.
    pub fn add_error(
        &mut self,
        errors: &[DialogErrorEntry],
        row: usize,
        scrollbar: ScrollBarState,
    ) -> VlcResult<()> {
        let entry = errors
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("error row {row} out of bounds")))?;

        let b_autoscroll = scrollbar.should_autoscroll();
        self.errors_doc.prepare_append();

        let spans = vec![
            TextSpan {
                text: format!("{}: ", entry.title),
                italic: true,
                color: TextColorRole::DarkRed,
            },
            TextSpan {
                text: entry.text.clone(),
                italic: false,
                color: TextColorRole::WindowText,
            },
        ];

        self.errors_doc.blocks.push(ErrorBlock {
            title: entry.title.clone(),
            text: entry.text.clone(),
            spans,
        });

        if b_autoscroll {
            self.errors_doc.autoscroll_count += 1;
        }
        Ok(())
    }

    /// Mirrors `MessagesDialog::errorsCountChanged()`.
    pub fn errors_count_changed(
        &mut self,
        errors: &[DialogErrorEntry],
        scrollbar: ScrollBarState,
    ) -> VlcResult<()> {
        if let Some(last_idx) = errors.len().checked_sub(1) {
            self.add_error(errors, last_idx, scrollbar)?;
        }
        Ok(())
    }

    /// Writes every visible message block followed by `\n` to `writer` and
    /// returns the number of lines written (mirrors `MessagesDialog::save()`).
    pub fn save_to_writer<W: Write>(&self, writer: &mut W) -> VlcResult<usize> {
        let doc = self
            .messages_doc
            .lock()
            .map_err(|_| VlcError::Generic("messageLocker mutex poisoned".to_string()))?;

        let mut written = 0usize;
        for block in &doc.blocks {
            if block.visible {
                writeln!(writer, "{}", block.full_text()).map_err(map_io_err)?;
                written += 1;
            }
        }
        Ok(written)
    }

    /// Writes visible message blocks to `path` (mirrors `MessagesDialog::save()`).
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> VlcResult<usize> {
        let mut file = File::create(path.as_ref()).map_err(map_io_err)?;
        self.save_to_writer(&mut file)
    }

    /// Recursively builds the modules tree from a `vlc_object_t` snapshot,
    /// mirroring `MessagesDialog::buildTree`.
    pub fn build_tree(node: &VlcObjectNode) -> ModuleTreeItem {
        let name_part = match &node.name {
            Some(name) if !name.is_empty() => format!(" \"{name}\""),
            Some(_) => " \"\"".to_string(),
            None => String::new(),
        };
        let label = format!("{}{} (0x{:x})", node.type_name, name_part, node.id);
        let children = node.children.iter().map(Self::build_tree).collect();
        ModuleTreeItem {
            label,
            expanded: true,
            children,
        }
    }

    /// Replaces `self.modules_tree` with a tree built from `root`.
    pub fn rebuild_modules_tree(&mut self, root: &VlcObjectNode) {
        self.modules_tree.clear();
        self.modules_tree.push(Self::build_tree(root));
    }

    /// Mirrors `MessagesDialog::updatePLTree()` (`#ifndef NDEBUG`).
    pub fn update_pl_tree(&mut self, items: &[PlaylistDebugItem]) {
        self.playlist_debug_tree.clear();
        for (i, item) in items.iter().enumerate() {
            self.playlist_debug_tree.push(PlaylistDebugRow {
                name: item.name.clone(),
                tooltip: item.uri.clone(),
                playlist_id: i.to_string(),
                item_id: item.media_ptr.to_string(),
                item_type_hex: format!("0x{:x}", item.media_type),
            });
        }
        self.pldebug_expanded = true;
    }

    /// Mirrors `MessagesDialog::updateOrClear()` for the current `active_tab`.
    pub fn update_or_clear(
        &mut self,
        root_object: Option<&VlcObjectNode>,
        playlist_items: &[PlaylistDebugItem],
    ) {
        match self.active_tab {
            2 => {
                self.modules_tree.clear();
                if let Some(root) = root_object {
                    self.rebuild_modules_tree(root);
                }
            }
            0 => {
                let mut doc = match self.messages_doc.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                doc.clear();
            }
            1 => {
                self.errors_doc.clear();
            }
            _ => {
                self.update_pl_tree(playlist_items);
            }
        }
    }
}

fn contains_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        return h
            .windows(n.len())
            .any(|w| w.eq_ignore_ascii_case(n));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn map_io_err(err: io::Error) -> VlcError {
    VlcError::Io(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbosity_gating_matches_upstream_formula() {
        let dialog = MessagesDialog::new(0, "");
        assert!(dialog.accepts_priority(VLC_MSG_INFO));
        assert!(dialog.accepts_priority(VLC_MSG_ERR));
        assert!(!dialog.accepts_priority(VLC_MSG_WARN));
        assert!(!dialog.accepts_priority(VLC_MSG_DBG));

        dialog.change_verbosity(1);
        assert!(dialog.accepts_priority(VLC_MSG_WARN));
        assert!(!dialog.accepts_priority(VLC_MSG_DBG));

        dialog.change_verbosity(2);
        assert!(dialog.accepts_priority(VLC_MSG_DBG));

        dialog.change_verbosity(-1);
        assert!(!dialog.accepts_priority(VLC_MSG_INFO));
        assert!(!dialog.accepts_priority(VLC_MSG_ERR));
    }

    #[test]
    fn sink_filter_and_save_visible_only() {
        let mut dialog = MessagesDialog::new(3, "AUDIO");
        assert_eq!(dialog.verbosity_box_value, 2);

        let sb = ScrollBarState {
            value: 90,
            page_step: 10,
            maximum: 100,
        };
        let e1 = dialog
            .msg_callback(VLC_MSG_INFO, 1, "audio output", "", "wasapi", "Audio device ready")
            .unwrap();
        let e2 = dialog
            .msg_callback(VLC_MSG_WARN, 2, "decoder", "", "avcodec", "frame drop")
            .unwrap();

        dialog.custom_event(&e1, sb).unwrap();
        dialog.custom_event(&e2, sb).unwrap();

        let mut buf = Vec::new();
        let count = dialog.save_to_writer(&mut buf).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "wasapi info: Audio device ready\n"
        );

        dialog.set_filter("");
        let mut buf_all = Vec::new();
        let count_all = dialog.save_to_writer(&mut buf_all).unwrap();
        assert_eq!(count_all, 2);
        assert_eq!(
            String::from_utf8(buf_all).unwrap(),
            "wasapi info: Audio device ready\navcodec warning: frame drop\n"
        );
    }

    #[test]
    fn build_tree_and_playlist_debug_rows_match_formatting() {
        let root = VlcObjectNode {
            id: 0x1a2b,
            type_name: "libvlc".to_string(),
            name: Some("main".to_string()),
            children: vec![VlcObjectNode {
                id: 0x42,
                type_name: "interface".to_string(),
                name: None,
                children: Vec::new(),
            }],
        };

        let mut dialog = MessagesDialog::new(0, "");
        dialog.tab_changed(2);
        assert_eq!(dialog.update_button.icon, ICON_UPDATE);
        assert_eq!(dialog.update_button.tooltip, "Update the tree");

        dialog.update_or_clear(Some(&root), &[]);
        assert_eq!(dialog.modules_tree.len(), 1);
        assert_eq!(dialog.modules_tree[0].label, "libvlc \"main\" (0x1a2b)");
        assert!(dialog.modules_tree[0].expanded);
        assert_eq!(dialog.modules_tree[0].children[0].label, "interface (0x42)");

        dialog.tab_changed(3);
        dialog.update_or_clear(
            None,
            &[PlaylistDebugItem {
                name: "Track 1".to_string(),
                uri: "file:///music/track1.flac".to_string(),
                media_ptr: 98765,
                media_type: 0x1f,
            }],
        );
        assert_eq!(dialog.playlist_debug_tree.len(), 1);
        assert_eq!(dialog.playlist_debug_tree[0].playlist_id, "0");
        assert_eq!(dialog.playlist_debug_tree[0].item_id, "98765");
        assert_eq!(dialog.playlist_debug_tree[0].item_type_hex, "0x1f");
    }

    #[test]
    fn errors_event_filter_and_tabs_work() {
        let mut dialog = MessagesDialog::new(0, "");
        assert!(dialog.event_filter(WatchedTarget::MessagesView, FilterEvent::ShortcutOverrideCopy));
        assert!(!dialog.event_filter(WatchedTarget::Other, FilterEvent::ShortcutOverrideCopy));

        let errors = vec![DialogErrorEntry {
            title: "File error".to_string(),
            text: "cannot open stream".to_string(),
        }];
        let sb = ScrollBarState {
            value: 0,
            page_step: 10,
            maximum: 50,
        };
        dialog.errors_count_changed(&errors, sb).unwrap();
        assert_eq!(dialog.errors_doc.blocks.len(), 1);
        assert_eq!(
            dialog.errors_doc.blocks[0].full_text(),
            "File error: cannot open stream"
        );
        assert_eq!(dialog.errors_doc.autoscroll_count, 0);

        dialog.tab_changed(1);
        assert_eq!(dialog.update_button.icon, ICON_CLEAR);
        assert_eq!(dialog.update_button.tooltip, "Clear the errors");
        dialog.update_or_clear(None, &[]);
        assert!(dialog.errors_doc.blocks.is_empty());
    }
}
