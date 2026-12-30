//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/messages/messages.hpp`.
//!
//! Upstream header: `modules/gui/qt/dialogs/messages/messages.hpp`
//! (Copyright (C) 2006-2007 the VideoLAN team, Authors: Jean-Baptiste Kempf).
//! Licensed under GPL-2.0-or-later / LGPL-2.1-or-later in accordance with
//! upstream VideoLAN VLC licensing.
//!
//! Provides the `MessagesDialog` contract, `MsgEvent` log payload,
//! verbosity filtering (`std::atomic<int>` semantics), message/error log
//! buffers, module object tree, and playlist debug tree abstractions in
//! 100% self-contained safe Rust.

#![allow(dead_code)]

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use crate::prelude::*;

/// Header guard constant matching `#define QVLC_MESSAGES_DIALOG_H_ 1`.
pub const QVLC_MESSAGES_DIALOG_H: i32 = 1;

/// Log message priority types matching `enum vlc_log_type` in `vlc_messages.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum VlcLogType {
    /// Important information (`VLC_MSG_INFO = 0`).
    Info = 0,
    /// Error (`VLC_MSG_ERR = 1`).
    Err = 1,
    /// Warning (`VLC_MSG_WARN = 2`).
    Warn = 2,
    /// Debug (`VLC_MSG_DBG = 3`).
    Dbg = 3,
}

impl VlcLogType {
    /// Converts a raw integer `VLC_MSG_*` code into [`VlcLogType`].
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::Info,
            1 => Self::Err,
            2 => Self::Warn,
            _ => Self::Dbg,
        }
    }

    /// Returns the raw C integer constant (`VLC_MSG_*`).
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the display label appended after the module name in the Qt log view.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => " info: ",
            Self::Err => " error: ",
            Self::Warn => " warning: ",
            Self::Dbg => " debug: ",
        }
    }
}

/// Pure-Rust representation of `vlc_log_t` metadata passed to `MessagesDialog`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLogMeta {
    pub object_id: usize,
    pub object_type: String,
    pub module: String,
    pub header: String,
    pub file: Option<String>,
    pub line: i32,
    pub func: Option<String>,
    pub tid: u64,
}

/// Forward-declared `MsgEvent` payload posted to `MessagesDialog::customEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsgEvent {
    pub priority: VlcLogType,
    pub object_id: usize,
    pub object_type: String,
    pub header: String,
    pub module: String,
    pub text: String,
}

impl MsgEvent {
    /// Constructs a `MsgEvent` from a priority, `vlc_log_t` metadata, and formatted message text.
    pub fn new(priority: i32, msg: &VlcLogMeta, text: impl Into<String>) -> Self {
        Self {
            priority: VlcLogType::from_raw(priority),
            object_id: msg.object_id,
            object_type: msg.object_type.clone(),
            header: msg.header.clone(),
            module: msg.module.clone(),
            text: text.into(),
        }
    }

    /// Formats the rendered log block text (`<module> <level>: <text>`).
    pub fn format_line(&self) -> String {
        format!("{}{}{}", self.module, self.priority.label(), self.text)
    }
}

/// Dialog event types handled by `MessagesDialog::eventFilter` and `customEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogEvent {
    ShortcutOverrideCopy { on_messages_widget: bool },
    Msg(MsgEvent),
    Other,
}

/// Tab indices in `Ui::messagesPanelWidget::mainTab`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MessagesTab {
    #[default]
    Messages = 0,
    Errors = 1,
    ModulesTree = 2,
    PlaylistDebug = 3,
}

impl MessagesTab {
    pub const fn from_index(index: i32) -> Self {
        match index {
            0 => Self::Messages,
            1 => Self::Errors,
            2 => Self::ModulesTree,
            _ => Self::PlaylistDebug,
        }
    }

    pub const fn as_index(self) -> i32 {
        self as i32
    }
}

/// State of the corner `QToolButton *updateButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateButtonState {
    pub icon_resource: &'static str,
    pub tooltip: &'static str,
    pub auto_raise: bool,
}

impl Default for UpdateButtonState {
    fn default() -> Self {
        Self {
            icon_resource: ":/menu/clear.svg",
            tooltip: "Clear the messages",
            auto_raise: true,
        }
    }
}

/// A single line/block in `ui.messages` with filter visibility state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBlock {
    pub priority: VlcLogType,
    pub module: String,
    pub message: String,
    pub rendered: String,
    pub visible: bool,
}

/// An error entry corresponding to `DialogErrorModel` / `addError(int)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogErrorEntry {
    pub title: String,
    pub text: String,
}

/// Node in `ui.modulesTree` or `pldebugTree` (`QTreeWidgetItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeWidgetItem {
    pub columns: Vec<String>,
    pub tooltip: Option<String>,
    pub expanded: bool,
    pub children: Vec<TreeWidgetItem>,
}

/// Lightweight descriptor of a `vlc_object_t` hierarchy node for `buildTree`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObjectNode {
    pub ptr_id: usize,
    pub type_name: String,
    pub object_name: Option<String>,
    pub children: Vec<VlcObjectNode>,
}

/// Playlist item descriptor used by `updatePLTree()` in debug builds (`#ifndef NDEBUG`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDebugItem {
    pub name: String,
    pub uri: String,
    pub playlist_id: usize,
    pub media_ptr_id: usize,
    pub item_type: u32,
}

/// Internal lock-protected document state guarded by `messageLocker`.
#[derive(Debug, Default)]
struct MessagesDocumentState {
    blocks: Vec<MessageBlock>,
    errors: Vec<String>,
}

/// Pure-Rust representation of `Ui::messagesPanelWidget` + dialog runtime state.
#[derive(Debug)]
pub struct MessagesDialog {
    /// Atomic verbosity threshold (`std::atomic<int> verbosity`).
    verbosity: AtomicI32,
    /// Current case-insensitive filter string (`ui.filterEdit`).
    filter_text: Mutex<String>,
    /// Persisted setting value for `"Messages/messages-filter"`.
    saved_filter_config: Mutex<String>,
    /// Protected log & error documents (`QMutex messageLocker`).
    message_locker: Mutex<MessagesDocumentState>,
    /// Modules object tree (`ui.modulesTree`).
    modules_tree: Mutex<Vec<TreeWidgetItem>>,
    /// Playlist debug tree (`pldebugTree` under `#ifndef NDEBUG`).
    pldebug_tree: Mutex<Vec<TreeWidgetItem>>,
    /// Active tab index (`ui.mainTab`).
    current_tab: AtomicI32,
    /// Corner `QToolButton *updateButton` state.
    update_button: Mutex<UpdateButtonState>,
    /// Window visibility and raise state (`showTab(int)`).
    visible: Mutex<bool>,
    /// Spinbox capped display value (`qMin(i_verbosity, 2)`).
    verbosity_spinbox: AtomicI32,
}

impl Default for MessagesDialog {
    fn default() -> Self {
        Self::new(0, "")
    }
}

impl MessagesDialog {
    /// Constructs a `MessagesDialog` initialized with `initial_verbosity` and `initial_filter`.
    pub fn new(initial_verbosity: i32, initial_filter: impl Into<String>) -> Self {
        let filter = initial_filter.into();
        let dialog = Self {
            verbosity: AtomicI32::new(initial_verbosity),
            filter_text: Mutex::new(filter.clone()),
            saved_filter_config: Mutex::new(filter),
            message_locker: Mutex::new(MessagesDocumentState::default()),
            modules_tree: Mutex::new(Vec::new()),
            pldebug_tree: Mutex::new(Vec::new()),
            current_tab: AtomicI32::new(MessagesTab::Messages.as_index()),
            update_button: Mutex::new(UpdateButtonState::default()),
            visible: Mutex::new(false),
            verbosity_spinbox: AtomicI32::new(initial_verbosity.min(2)),
        };
        dialog.tab_changed(0);
        dialog
    }

    /// Returns the current atomic verbosity level.
    pub fn verbosity(&self) -> i32 {
        self.verbosity.load(Ordering::SeqCst)
    }

    /// Returns the capped spinbox verbosity value (`min(verbosity, 2)`).
    pub fn verbosity_spinbox_value(&self) -> i32 {
        self.verbosity_spinbox.load(Ordering::SeqCst)
    }

    /// Returns the current active tab index.
    pub fn current_tab(&self) -> i32 {
        self.current_tab.load(Ordering::SeqCst)
    }

    /// Returns whether the dialog window is currently shown.
    pub fn is_visible(&self) -> bool {
        *self.visible.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns a snapshot of the corner `updateButton` state.
    pub fn update_button_state(&self) -> UpdateButtonState {
        self.update_button
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Mirrors `bool MessagesDialog::eventFilter( QObject *watched, QEvent *event )`.
    ///
    /// Claims `QKeySequence::Copy` (`ShortcutOverride`) when targeting the read-only
    /// messages widget so Ctrl+C copies selection instead of triggering app shortcuts.
    pub fn event_filter(&self, event: &DialogEvent) -> bool {
        matches!(
            event,
            DialogEvent::ShortcutOverrideCopy {
                on_messages_widget: true
            }
        )
    }

    /// Mirrors `void MessagesDialog::customEvent( QEvent *event )`.
    pub fn custom_event(&self, event: &DialogEvent) {
        if let DialogEvent::Msg(msg) = event {
            self.sink_message(msg);
        }
    }

    /// Mirrors `static void MessagesDialog::MsgCallback(...)`.
    ///
    /// Filters incoming messages against `verbosity`:
    /// drops messages if `verbosity < 0` or `verbosity < (type - VLC_MSG_ERR)`.
    pub fn msg_callback(&self, msg_type: i32, item: &VlcLogMeta, formatted_text: &str) -> bool {
        let verbosity = self.verbosity.load(Ordering::SeqCst);
        if verbosity < 0 || verbosity < (msg_type - VlcLogType::Err.as_raw()) {
            return false;
        }
        let ev = MsgEvent::new(msg_type, item, formatted_text);
        self.sink_message(&ev);
        true
    }

    /// Mirrors `static void sinkMessage( void *, vlc_log_t *, unsigned )`.
    pub fn sink_raw_message(&self, item: &VlcLogMeta, msg_type: u32, text: &str) {
        let ev = MsgEvent::new(msg_type as i32, item, text);
        self.sink_message(&ev);
    }

    /// Mirrors `void MessagesDialog::sinkMessage( const MsgEvent *msg )`.
    pub fn sink_message(&self, msg: &MsgEvent) {
        let rendered = msg.format_line();
        let visible = self.match_filter(&rendered);
        let mut state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
        state.blocks.push(MessageBlock {
            priority: msg.priority,
            module: msg.module.clone(),
            message: msg.text.clone(),
            rendered,
            visible,
        });
    }

    /// Mirrors `bool MessagesDialog::matchFilter( const QString& text )`.
    pub fn match_filter(&self, text: &str) -> bool {
        let filter = self.filter_text.lock().unwrap_or_else(|e| e.into_inner());
        if filter.is_empty() {
            return true;
        }
        text.to_lowercase().contains(&filter.to_lowercase())
    }

    /// Updates the filter edit string and re-evaluates visibility (`filterMessages()`).
    pub fn set_filter(&self, filter: impl Into<String>) {
        {
            let mut guard = self.filter_text.lock().unwrap_or_else(|e| e.into_inner());
            *guard = filter.into();
        }
        self.filter_messages();
    }

    /// Mirrors `void MessagesDialog::filterMessages()`.
    pub fn filter_messages(&self) {
        let filter = self
            .filter_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .to_lowercase();
        let mut state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
        for block in &mut state.blocks {
            block.visible = filter.is_empty() || block.rendered.to_lowercase().contains(&filter);
        }
    }

    /// Mirrors `void MessagesDialog::updateConfig()`.
    pub fn update_config(&self) {
        let current = self
            .filter_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let mut saved = self
            .saved_filter_config
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *saved = current;
    }

    /// Returns the persisted `"Messages/messages-filter"` value.
    pub fn saved_filter_config(&self) -> String {
        self.saved_filter_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Mirrors `void MessagesDialog::changeVerbosity( int i_verbosity )`.
    pub fn change_verbosity(&self, i_verbosity: i32) {
        self.verbosity.store(i_verbosity, Ordering::SeqCst);
        self.verbosity_spinbox
            .store(i_verbosity.min(2), Ordering::SeqCst);
    }

    /// Mirrors `bool MessagesDialog::save()` writing visible log blocks to `writer`.
    pub fn save_to_writer<W: Write>(&self, writer: &mut W) -> VlcResult<()> {
        let lines: Vec<String> = {
            let state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
            state
                .blocks
                .iter()
                .filter(|b| b.visible)
                .map(|b| b.rendered.clone())
                .collect()
        };
        for line in lines {
            writeln!(writer, "{line}").map_err(|e| VlcError::Io(e.to_string()))?;
        }
        Ok(())
    }

    /// Mirrors `bool MessagesDialog::save()` writing visible log blocks to a filesystem path.
    pub fn save_to_path(&self, path: &Path) -> VlcResult<()> {
        let mut file = std::fs::File::create(path).map_err(|e| VlcError::Io(e.to_string()))?;
        self.save_to_writer(&mut file)
    }

    /// Mirrors `void MessagesDialog::addError( int row )`.
    pub fn add_error(&self, entry: &DialogErrorEntry) {
        let mut state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
        state.errors.push(format!("{}: {}", entry.title, entry.text));
    }

    /// Mirrors `void MessagesDialog::errorsCountChanged()`.
    pub fn errors_count_changed(&self, errors: &[DialogErrorEntry]) {
        if let Some(last) = errors.last() {
            self.add_error(last);
        }
    }

    /// Mirrors `void MessagesDialog::tabChanged( int i )`.
    pub fn tab_changed(&self, i: i32) {
        self.current_tab.store(i, Ordering::SeqCst);
        let mut btn = self.update_button.lock().unwrap_or_else(|e| e.into_inner());
        if i > 1 {
            btn.icon_resource = ":/menu/update.svg";
            btn.tooltip = "Update the tree";
        } else if i == 0 {
            btn.icon_resource = ":/menu/clear.svg";
            btn.tooltip = "Clear the messages";
        } else {
            btn.icon_resource = ":/menu/clear.svg";
            btn.tooltip = "Clear the errors";
        }
    }

    /// Mirrors `void MessagesDialog::showTab( int i )`.
    pub fn show_tab(&self, i: i32) {
        self.tab_changed(i);
        let mut vis = self.visible.lock().unwrap_or_else(|e| e.into_inner());
        *vis = true;
    }

    /// Mirrors `void MessagesDialog::updateOrClear()`, using optional live snapshots
    /// for tree tabs (`modulesTree` / `pldebugTree`).
    pub fn update_or_clear(
        &self,
        root_object: Option<&VlcObjectNode>,
        playlist_items: Option<&[PlaylistDebugItem]>,
    ) {
        let tab = self.current_tab.load(Ordering::SeqCst);
        if tab == MessagesTab::ModulesTree.as_index() {
            let mut tree = self.modules_tree.lock().unwrap_or_else(|e| e.into_inner());
            tree.clear();
            if let Some(root) = root_object {
                tree.push(Self::build_tree_item(root));
            }
        } else if tab == MessagesTab::Messages.as_index() {
            let mut state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
            state.blocks.clear();
        } else if tab == MessagesTab::Errors.as_index() {
            let mut state = self.message_locker.lock().unwrap_or_else(|e| e.into_inner());
            state.errors.clear();
        } else if let Some(items) = playlist_items {
            self.update_pl_tree(items);
        } else {
            self.pldebug_tree
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
    }

    /// Mirrors `void MessagesDialog::buildTree( QTreeWidgetItem *, vlc_object_t * )`.
    pub fn build_tree(&self, root: &VlcObjectNode) {
        let item = Self::build_tree_item(root);
        let mut tree = self.modules_tree.lock().unwrap_or_else(|e| e.into_inner());
        tree.push(item);
    }

    fn build_tree_item(node: &VlcObjectNode) -> TreeWidgetItem {
        let label = match &node.object_name {
            Some(name) if !name.is_empty() => {
                format!("{} \"{}\" (0x{:x})", node.type_name, name, node.ptr_id)
            }
            _ => format!("{} (0x{:x})", node.type_name, node.ptr_id),
        };
        let children = node.children.iter().map(Self::build_tree_item).collect();
        TreeWidgetItem {
            columns: vec![label],
            tooltip: None,
            expanded: true,
            children,
        }
    }

    /// Mirrors `void MessagesDialog::updatePLTree()` (`#ifndef NDEBUG`).
    pub fn update_pl_tree(&self, items: &[PlaylistDebugItem]) {
        let mut tree = self.pldebug_tree.lock().unwrap_or_else(|e| e.into_inner());
        tree.clear();
        for item in items {
            tree.push(TreeWidgetItem {
                columns: vec![
                    item.name.clone(),
                    format!("{}", item.playlist_id),
                    format!("{}", item.media_ptr_id),
                    format!("0x{:x}", item.item_type),
                ],
                tooltip: Some(item.uri.clone()),
                expanded: true,
                children: Vec::new(),
            });
        }
    }

    /// Returns a snapshot of all recorded message blocks.
    pub fn messages(&self) -> Vec<MessageBlock> {
        self.message_locker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .blocks
            .clone()
    }

    /// Returns a snapshot of recorded error strings.
    pub fn errors(&self) -> Vec<String> {
        self.message_locker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .errors
            .clone()
    }

    /// Returns a snapshot of the modules object tree.
    pub fn modules_tree(&self) -> Vec<TreeWidgetItem> {
        self.modules_tree
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns a snapshot of the playlist debug tree.
    pub fn pldebug_tree(&self) -> Vec<TreeWidgetItem> {
        self.pldebug_tree
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_meta(module: &str) -> VlcLogMeta {
        VlcLogMeta {
            object_id: 0x1234,
            object_type: "generic".to_string(),
            module: module.to_string(),
            header: String::new(),
            file: None,
            line: 0,
            func: None,
            tid: 1,
        }
    }

    #[test]
    fn verbosity_filtering_and_msg_callback() {
        let dialog = MessagesDialog::new(1, "");
        let meta = sample_meta("core");

        // verbosity == 1 allows Info(0), Err(1), Warn(2), rejects Dbg(3) since 1 < (3 - 1)
        assert!(dialog.msg_callback(VlcLogType::Info.as_raw(), &meta, "started"));
        assert!(dialog.msg_callback(VlcLogType::Err.as_raw(), &meta, "failed"));
        assert!(dialog.msg_callback(VlcLogType::Warn.as_raw(), &meta, "slow"));
        assert!(!dialog.msg_callback(VlcLogType::Dbg.as_raw(), &meta, "trace"));

        assert_eq!(dialog.messages().len(), 3);

        // Negative verbosity suppresses all messages
        dialog.change_verbosity(-1);
        assert!(!dialog.msg_callback(VlcLogType::Err.as_raw(), &meta, "ignored"));
        assert_eq!(dialog.verbosity_spinbox_value(), -1);
    }

    #[test]
    fn filter_and_save_visible_messages() {
        let dialog = MessagesDialog::new(2, "audio");
        let meta_audio = sample_meta("wasapi");
        let meta_video = sample_meta("d3d11");

        dialog.sink_raw_message(&meta_audio, VlcLogType::Info as u32, "Audio device opened");
        dialog.sink_raw_message(&meta_video, VlcLogType::Dbg as u32, "Swapchain created");

        let msgs = dialog.messages();
        assert_eq!(msgs.len(), 2);
        assert!(msgs[0].visible);
        assert!(!msgs[1].visible);

        let mut out = Vec::new();
        dialog.save_to_writer(&mut out).expect("save to buffer");
        let saved = String::from_utf8(out).expect("utf8");
        assert_eq!(saved, "wasapi info: Audio device opened\n");

        dialog.set_filter("");
        dialog.update_config();
        assert_eq!(dialog.saved_filter_config(), "");
        assert!(dialog.messages().iter().all(|b| b.visible));
    }

    #[test]
    fn tabs_trees_and_event_filter() {
        let dialog = MessagesDialog::new(0, "");
        assert!(!dialog.is_visible());
        assert_eq!(dialog.update_button_state().tooltip, "Clear the messages");

        dialog.show_tab(MessagesTab::ModulesTree.as_index());
        assert!(dialog.is_visible());
        assert_eq!(dialog.update_button_state().tooltip, "Update the tree");

        let root = VlcObjectNode {
            ptr_id: 0xdeadbeef,
            type_name: "libvlc".to_string(),
            object_name: Some("main".to_string()),
            children: vec![VlcObjectNode {
                ptr_id: 0xcafe,
                type_name: "playlist".to_string(),
                object_name: None,
                children: Vec::new(),
            }],
        };

        dialog.update_or_clear(Some(&root), None);
        let tree = dialog.modules_tree();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].columns[0], "libvlc \"main\" (0xdeadbeef)");
        assert_eq!(tree[0].children[0].columns[0], "playlist (0xcafe)");

        assert!(dialog.event_filter(&DialogEvent::ShortcutOverrideCopy {
            on_messages_widget: true,
        }));
        assert!(!dialog.event_filter(&DialogEvent::ShortcutOverrideCopy {
            on_messages_widget: false,
        }));
    }

    #[test]
    fn errors_and_playlist_debug_tree() {
        let dialog = MessagesDialog::new(0, "");
        let errors = vec![
            DialogErrorEntry {
                title: "Playback".to_string(),
                text: "Codec missing".to_string(),
            },
            DialogErrorEntry {
                title: "Network".to_string(),
                text: "Connection reset".to_string(),
            },
        ];
        dialog.add_error(&errors[0]);
        dialog.errors_count_changed(&errors);
        assert_eq!(
            dialog.errors(),
            vec![
                "Playback: Codec missing".to_string(),
                "Network: Connection reset".to_string(),
            ]
        );

        dialog.tab_changed(MessagesTab::PlaylistDebug.as_index());
        let items = vec![PlaylistDebugItem {
            name: "Track 1".to_string(),
            uri: "file:///track1.flac".to_string(),
            playlist_id: 0,
            media_ptr_id: 42,
            item_type: 1,
        }];
        dialog.update_or_clear(None, Some(&items));
        let pl = dialog.pldebug_tree();
        assert_eq!(pl.len(), 1);
        assert_eq!(pl[0].columns, vec!["Track 1", "0", "42", "0x1"]);
        assert_eq!(pl[0].tooltip.as_deref(), Some("file:///track1.flac"));
    }
}
