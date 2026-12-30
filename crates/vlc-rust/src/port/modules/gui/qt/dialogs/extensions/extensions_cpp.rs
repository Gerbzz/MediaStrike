//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extensions/extensions.cpp`.
//!
//! Extensions manager for Qt: dialogs manager (`ExtensionsDialogProvider` and
//! `ExtensionDialog`), managing the lifecycle, grid layout, widget creation/update/destruction,
//! and user-input synchronization of VLC extension dialogs.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/dialogs/extensions/extensions.cpp` (and companion headers
//!   `extensions.hpp` / `include/vlc_extensions.h`)
//! - Copyright (C) 2009-2010 VideoLAN and authors (Jean-Philippe André)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::{VlcError, VlcResult};

/// Default icon size (width and height in pixels) enforced when updating a spinning icon.
pub const SPIN_ICON_DEFAULT_SIZE: i32 = 16;

/// Qt window flag bit for minimize/maximize buttons (`Qt::WindowMinMaxButtonsHint`).
pub const WINDOW_MIN_MAX_BUTTONS_HINT: u32 = 0x0000_C000;
/// Qt window flag bit for close button (`Qt::WindowCloseButtonHint`).
pub const WINDOW_CLOSE_BUTTON_HINT: u32 = 0x0800_0000;

/// Extension dialog event kinds (`extension_dialog_event_e` in `vlc_extensions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEventKind {
    /// Click on a widget (`EXTENSION_EVENT_CLICK`).
    Click,
    /// Close the dialog (`EXTENSION_EVENT_CLOSE`).
    Close,
}

/// Command dispatched to an extension dialog owner (`extension_dialog_command_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionDialogCommand {
    /// Target dialog identifier.
    pub dialog_id: u64,
    /// Dispatched event kind.
    pub event: ExtensionDialogEventKind,
    /// Optional widget identifier associated with the event (e.g. clicked button).
    pub widget_id: Option<u64>,
}

/// Extension widget types (`extension_widget_type_e` in `vlc_extensions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionWidgetType {
    /// Text label (`EXTENSION_WIDGET_LABEL`).
    Label,
    /// Clickable button (`EXTENSION_WIDGET_BUTTON`).
    Button,
    /// Image label (`EXTENSION_WIDGET_IMAGE`).
    Image,
    /// HTML or rich text area, non-editable (`EXTENSION_WIDGET_HTML`).
    Html,
    /// Editable single-line text field (`EXTENSION_WIDGET_TEXT_FIELD`).
    TextField,
    /// Editable password input (`EXTENSION_WIDGET_PASSWORD`).
    Password,
    /// Drop-down combo box (`EXTENSION_WIDGET_DROPDOWN`).
    Dropdown,
    /// Vertical list box (`EXTENSION_WIDGET_LIST`).
    List,
    /// Checkable box with label (`EXTENSION_WIDGET_CHECK_BOX`).
    CheckBox,
    /// Animated spinning "loading..." icon (`EXTENSION_WIDGET_SPIN_ICON`).
    SpinIcon,
}

/// Entry value for dropdown and list widgets (`extension_widget_value_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidgetValue {
    /// Identifier assigned by the extension module (`i_id`).
    pub id: i32,
    /// Display string (`psz_text`).
    pub text: String,
    /// Whether this entry is currently selected (`b_selected`).
    pub selected: bool,
}

impl ExtensionWidgetValue {
    /// Creates a new unselected widget value item.
    pub fn new(id: i32, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
            selected: false,
        }
    }
}

/// Descriptor for a single extension widget (`extension_widget_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionWidget {
    /// Unique identifier for this widget descriptor.
    pub id: u64,
    /// Widget type (`type`).
    pub widget_type: ExtensionWidgetType,
    /// Optional widget text or image URI (`psz_text`).
    pub text: Option<String>,
    /// Values list for `Dropdown` and `List` widgets (`p_values`).
    pub values: Vec<ExtensionWidgetValue>,
    /// Checked state for `CheckBox` (`b_checked`).
    pub checked: bool,
    /// 1-based grid row (`i_row`; `<= 0` appends a new row).
    pub row: i32,
    /// 1-based grid column (`i_column`; `<= 0` appends at end of row).
    pub column: i32,
    /// Horizontal cell span (`i_horiz_span`, clamped to at least 1).
    pub horiz_span: i32,
    /// Vertical cell span (`i_vert_span`, clamped to at least 1).
    pub vert_span: i32,
    /// Width hint in pixels (`i_width`).
    pub width: i32,
    /// Height hint in pixels (`i_height`).
    pub height: i32,
    /// Hide flag (`b_hide`).
    pub hide: bool,
    /// Number of loops for `SpinIcon` (`i_spin_loops`: `-1` infinite, `0` stop).
    pub spin_loops: i32,
    /// Pending destruction order (`b_kill`).
    pub kill: bool,
    /// Pending update order (`b_update`).
    pub update: bool,
    /// UI-side handle assigned when created (`p_sys_intf` non-null marker).
    pub ui_handle: Option<u64>,
}

impl ExtensionWidget {
    /// Creates a new widget descriptor with default layout and state flags.
    pub fn new(id: u64, widget_type: ExtensionWidgetType) -> Self {
        Self {
            id,
            widget_type,
            text: None,
            values: Vec::new(),
            checked: false,
            row: 0,
            column: 0,
            horiz_span: 1,
            vert_span: 1,
            width: 0,
            height: 0,
            hide: false,
            spin_loops: 0,
            kill: false,
            update: false,
            ui_handle: None,
        }
    }
}

/// Core mutable state of an `extension_dialog_t`.
#[derive(Debug, Clone)]
pub struct ExtensionDialogData {
    /// Dialog identifier.
    pub id: u64,
    /// Title shown in the dialog title bar (`psz_title`).
    pub title: String,
    /// Width hint in pixels (`i_width`).
    pub width: i32,
    /// Height hint in pixels (`i_height`).
    pub height: i32,
    /// Owned widget descriptors (`widgets` array; `None` entries are skipped).
    pub widgets: Vec<Option<ExtensionWidget>>,
    /// Hide dialog flag (`b_hide`).
    pub hide: bool,
    /// Kill dialog flag (`b_kill`).
    pub kill: bool,
    /// Tracks whether the GUI side currently owns a live dialog instance (`p_sys_intf != nullptr`).
    pub sys_intf_attached: bool,
    /// Recorded `"dialog-event"` commands dispatched via `extension_DialogCommand`.
    pub dispatched_commands: Vec<ExtensionDialogCommand>,
}

impl ExtensionDialogData {
    /// Creates a new extension dialog descriptor.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            width: 0,
            height: 0,
            widgets: Vec::new(),
            hide: false,
            kill: false,
            sys_intf_attached: false,
            dispatched_commands: Vec::new(),
        }
    }

    /// Sends a command to the extension dialog owner (`extension_DialogCommand`).
    pub fn send_command(
        &mut self,
        event: ExtensionDialogEventKind,
        widget_id: Option<u64>,
    ) -> VlcResult<()> {
        self.dispatched_commands.push(ExtensionDialogCommand {
            dialog_id: self.id,
            event,
            widget_id,
        });
        Ok(())
    }

    /// Notifies the extension that the dialog was closed (`extension_DialogClosed`).
    pub fn dialog_closed(&mut self) -> VlcResult<()> {
        self.send_command(ExtensionDialogEventKind::Close, None)
    }

    /// Forwards a click event on a widget (`extension_WidgetClicked`).
    pub fn widget_clicked(&mut self, widget_id: u64) -> VlcResult<()> {
        self.send_command(ExtensionDialogEventKind::Click, Some(widget_id))
    }
}

/// Thread-safe handle representing `extension_dialog_t` (with `lock` and `cond`).
#[derive(Debug)]
pub struct ExtensionDialogHandle {
    /// Dialog mutex (`vlc_mutex_t lock`) guarding `ExtensionDialogData`.
    pub lock: Mutex<ExtensionDialogData>,
    /// Condition variable (`vlc_cond_t cond`) signaled when the UI finishes an operation.
    pub cond: Condvar,
    cond_signals: AtomicU64,
}

impl ExtensionDialogHandle {
    /// Creates a new shared handle wrapping `ExtensionDialogData`.
    pub fn new(data: ExtensionDialogData) -> Arc<Self> {
        Arc::new(Self {
            lock: Mutex::new(data),
            cond: Condvar::new(),
            cond_signals: AtomicU64::new(0),
        })
    }

    /// Signals `cond` (`vlc_cond_signal(&p_dialog->cond)`) and records the signal count.
    pub fn signal_cond(&self) {
        self.cond_signals.fetch_add(1, Ordering::SeqCst);
        self.cond.notify_all();
    }

    /// Returns the total number of times `cond` has been signaled.
    pub fn cond_signal_count(&self) -> u64 {
        self.cond_signals.load(Ordering::SeqCst)
    }
}

/// Log entry recorded by the Qt interface (`msg_Dbg` / `msg_Warn` / `msg_Err`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Diagnostic log record emitted by dialog and provider operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogMessage {
    pub level: LogLevel,
    pub message: String,
}

/// Callback type registered with `vlc_dialog_provider_set_ext_callback`.
pub type ExtDialogCallback = Arc<dyn Fn(&Arc<ExtensionDialogHandle>) + Send + Sync>;

/// Abstract Qt interface context (`qt_intf_t`) used by `ExtensionsDialogProvider` and `ExtensionDialog`.
#[derive(Default)]
pub struct QtIntf {
    ext_callback: Mutex<Option<ExtDialogCallback>>,
    logs: Mutex<Vec<LogMessage>>,
}

impl QtIntf {
    /// Creates a new Qt interface context.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Registers or clears the extension dialog callback (`vlc_dialog_provider_set_ext_callback`).
    pub fn set_ext_callback(&self, cb: Option<ExtDialogCallback>) {
        if let Ok(mut guard) = self.ext_callback.lock() {
            *guard = cb;
        }
    }

    /// Invokes the currently registered extension dialog callback, if any.
    pub fn invoke_ext_callback(&self, dialog: &Arc<ExtensionDialogHandle>) -> bool {
        let cb = self
            .ext_callback
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        if let Some(cb) = cb {
            cb(dialog);
            true
        } else {
            false
        }
    }

    /// Logs a debug message (`msg_Dbg`).
    pub fn msg_dbg(&self, msg: impl Into<String>) {
        self.push_log(LogLevel::Debug, msg.into());
    }

    /// Logs a warning message (`msg_Warn`).
    pub fn msg_warn(&self, msg: impl Into<String>) {
        self.push_log(LogLevel::Warn, msg.into());
    }

    /// Logs an error message (`msg_Err`).
    pub fn msg_err(&self, msg: impl Into<String>) {
        self.push_log(LogLevel::Error, msg.into());
    }

    fn push_log(&self, level: LogLevel, message: String) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(LogMessage { level, message });
        }
    }

    /// Returns a snapshot of captured log messages.
    pub fn logs(&self) -> Vec<LogMessage> {
        self.logs
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Text format mode for `QLabel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextFormat {
    PlainText,
    RichText,
}

/// Echo mode for `QLineEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EchoMode {
    Normal,
    Password,
}

/// Selection mode for `QListWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SelectionMode {
    SingleSelection,
    ExtendedSelection,
}

/// Key identifier for `ExtensionDialog::key_press_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtKey {
    Escape,
    Other(u32),
}

/// Item stored inside a `QComboBox` or `QListWidget`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtListItem {
    pub text: String,
    pub user_data_id: i32,
    pub selected: bool,
}

/// State of a concrete Qt widget managed by `ExtensionDialog`.
#[derive(Debug, Clone, PartialEq)]
pub enum QtWidgetKind {
    Label {
        text: String,
        text_format: TextFormat,
        open_external_links: bool,
    },
    PushButton {
        text: String,
        clicked_connected: bool,
    },
    ImageLabel {
        pixmap_uri: String,
        max_width: Option<i32>,
        max_height: Option<i32>,
        scaled_contents: bool,
    },
    TextBrowser {
        html: String,
        open_external_links: bool,
    },
    LineEdit {
        text: String,
        read_only: bool,
        echo_mode: EchoMode,
        text_changed_connected: bool,
    },
    CheckBox {
        text: String,
        checked: bool,
        state_changed_connected: bool,
    },
    ComboBox {
        editable: bool,
        items: Vec<QtListItem>,
        current_index: Option<usize>,
        index_changed_connected: bool,
    },
    ListWidget {
        selection_mode: SelectionMode,
        items: Vec<QtListItem>,
        selection_changed_connected: bool,
    },
    SpinningIcon {
        playing: bool,
        loops: i32,
    },
}

/// Pure-Rust representation of a `QWidget` owned by `ExtensionDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtWidget {
    pub handle: u64,
    pub visible: bool,
    pub size: (i32, i32),
    pub kind: QtWidgetKind,
}

impl QtWidget {
    fn new(handle: u64, kind: QtWidgetKind) -> Self {
        Self {
            handle,
            visible: true,
            size: (0, 0),
            kind,
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = (width.max(0), height.max(0));
    }
}

/// Placement entry in `QGridLayout`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GridPlacement {
    pub widget_handle: u64,
    pub row: i32,
    pub column: i32,
    pub row_span: i32,
    pub col_span: i32,
}

/// Pure-Rust model of `QGridLayout` tracking widget coordinates and spans.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GridLayout {
    placements: Vec<GridPlacement>,
}

impl GridLayout {
    /// Adds or updates a widget placement (`layout->addWidget(widget, row, col, vsp, hsp)`).
    pub fn add_widget(
        &mut self,
        widget_handle: u64,
        row: i32,
        column: i32,
        row_span: i32,
        col_span: i32,
    ) {
        let entry = GridPlacement {
            widget_handle,
            row,
            column,
            row_span: row_span.max(1),
            col_span: col_span.max(1),
        };
        if let Some(existing) = self
            .placements
            .iter_mut()
            .find(|p| p.widget_handle == widget_handle)
        {
            *existing = entry;
        } else {
            self.placements.push(entry);
        }
    }

    /// Removes a widget from the grid layout when destroyed.
    pub fn remove_widget(&mut self, widget_handle: u64) {
        self.placements.retain(|p| p.widget_handle != widget_handle);
    }

    /// Equivalent to `QGridLayout::rowCount()`.
    pub fn row_count(&self) -> i32 {
        self.placements
            .iter()
            .map(|p| p.row.saturating_add(p.row_span))
            .max()
            .unwrap_or(0)
    }

    /// Equivalent to `QGridLayout::columnCount()`.
    pub fn column_count(&self) -> i32 {
        self.placements
            .iter()
            .map(|p| p.column.saturating_add(p.col_span))
            .max()
            .unwrap_or(0)
    }

    /// Returns all active grid placements.
    pub fn placements(&self) -> &[GridPlacement] {
        &self.placements
    }

    /// Computes a deterministic layout size hint from placed cell counts.
    pub fn size_hint(&self) -> (i32, i32) {
        let cols = self.column_count();
        let rows = self.row_count();
        ((cols * 80).max(160), (rows * 32).max(64))
    }
}

/// Pure-Rust port of `ExtensionDialog` (`QDialog`).
pub struct ExtensionDialog {
    p_intf: Arc<QtIntf>,
    p_dialog: Arc<ExtensionDialogHandle>,
    has_lock: bool,
    window_flags: u32,
    window_title: String,
    visible: bool,
    size: (i32, i32),
    layout: GridLayout,
    widgets: HashMap<u64, QtWidget>,
    widget_mapping: HashMap<u64, usize>,
    next_widget_handle: u64,
    closed_by_escape: bool,
}

impl ExtensionDialog {
    /// Constructs a new `ExtensionDialog` and attaches it to `p_dialog`.
    ///
    /// Note: Caller must hold `p_dialog->lock` (mirroring `has_lock(true)` in C++).
    pub fn new(p_intf: Arc<QtIntf>, p_dialog: Arc<ExtensionDialogHandle>) -> Self {
        let title = {
            let mut guard = p_dialog
                .lock
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.sys_intf_attached = true;
            guard.title.clone()
        };

        p_intf.msg_dbg(format!("Creating a new dialog: '{title}'"));

        Self {
            p_intf,
            p_dialog,
            has_lock: true,
            window_flags: WINDOW_MIN_MAX_BUTTONS_HINT | WINDOW_CLOSE_BUTTON_HINT,
            window_title: title,
            visible: false,
            size: (0, 0),
            layout: GridLayout::default(),
            widgets: HashMap::new(),
            widget_mapping: HashMap::new(),
            next_widget_handle: 1,
            closed_by_escape: false,
        }
    }

    /// Returns the window flags configured on the dialog.
    pub fn window_flags(&self) -> u32 {
        self.window_flags
    }

    /// Returns the current dialog window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns whether the dialog is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets dialog visibility (`setVisible(!p_dialog->b_hide)`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns the current dialog dimensions `(width, height)`.
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// Returns the layout size hint (`sizeHint()`).
    pub fn size_hint(&self) -> (i32, i32) {
        self.layout.size_hint()
    }

    /// Resizes the dialog.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = (width, height);
    }

    /// Returns a reference to the grid layout.
    pub fn layout(&self) -> &GridLayout {
        &self.layout
    }

    /// Looks up a Qt widget by its handle.
    pub fn widget(&self, handle: u64) -> Option<&QtWidget> {
        self.widgets.get(&handle)
    }

    /// Looks up a mutable Qt widget by its handle.
    pub fn widget_mut(&mut self, handle: u64) -> Option<&mut QtWidget> {
        self.widgets.get_mut(&handle)
    }

    /// Registers or clears the mapping from UI widget handle to dialog widget index.
    pub fn set_widget_mapping(&mut self, widget_handle: u64, widget_index: Option<usize>) {
        match widget_index {
            Some(idx) => {
                self.widget_mapping.insert(widget_handle, idx);
            }
            None => {
                self.widget_mapping.remove(&widget_handle);
            }
        }
    }

    /// Retrieves the dialog widget index associated with `widget_handle`.
    pub fn get_widget_mapping(&self, widget_handle: u64) -> Option<usize> {
        self.widget_mapping.get(&widget_handle).copied()
    }

    /// Creates a new Qt widget for `p_widget` (`ExtensionDialog::CreateWidget`).
    fn create_widget(
        &mut self,
        widget_index: usize,
        p_widget: &mut ExtensionWidget,
    ) -> Option<u64> {
        debug_assert!(p_widget.ui_handle.is_none());

        let handle = self.next_widget_handle;
        self.next_widget_handle += 1;

        let text = p_widget.text.clone().unwrap_or_default();
        let kind = match p_widget.widget_type {
            ExtensionWidgetType::Label => QtWidgetKind::Label {
                text,
                text_format: TextFormat::RichText,
                open_external_links: true,
            },
            ExtensionWidgetType::Button => {
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::PushButton {
                    text,
                    clicked_connected: true,
                }
            }
            ExtensionWidgetType::Image => QtWidgetKind::ImageLabel {
                pixmap_uri: text,
                max_width: (p_widget.width > 0).then_some(p_widget.width),
                max_height: (p_widget.height > 0).then_some(p_widget.height),
                scaled_contents: true,
            },
            ExtensionWidgetType::Html => QtWidgetKind::TextBrowser {
                html: text,
                open_external_links: true,
            },
            ExtensionWidgetType::TextField => {
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::LineEdit {
                    text,
                    read_only: false,
                    echo_mode: EchoMode::Normal,
                    text_changed_connected: true,
                }
            }
            ExtensionWidgetType::Password => {
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::LineEdit {
                    text,
                    read_only: false,
                    echo_mode: EchoMode::Password,
                    text_changed_connected: true,
                }
            }
            ExtensionWidgetType::CheckBox => {
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::CheckBox {
                    text,
                    checked: p_widget.checked,
                    state_changed_connected: true,
                }
            }
            ExtensionWidgetType::Dropdown => {
                let items: Vec<QtListItem> = p_widget
                    .values
                    .iter()
                    .map(|v| QtListItem {
                        text: v.text.clone(),
                        user_data_id: v.id,
                        selected: false,
                    })
                    .collect();
                let current_index = p_widget
                    .text
                    .as_deref()
                    .and_then(|target| items.iter().position(|item| item.text == target));
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::ComboBox {
                    editable: false,
                    items,
                    current_index,
                    index_changed_connected: true,
                }
            }
            ExtensionWidgetType::List => {
                let items: Vec<QtListItem> = p_widget
                    .values
                    .iter()
                    .map(|v| QtListItem {
                        text: v.text.clone(),
                        user_data_id: v.id,
                        selected: false,
                    })
                    .collect();
                self.set_widget_mapping(handle, Some(widget_index));
                QtWidgetKind::ListWidget {
                    selection_mode: SelectionMode::ExtendedSelection,
                    items,
                    selection_changed_connected: true,
                }
            }
            ExtensionWidgetType::SpinIcon => QtWidgetKind::SpinningIcon {
                playing: p_widget.spin_loops != 0,
                loops: p_widget.spin_loops,
            },
        };

        self.widgets.insert(handle, QtWidget::new(handle, kind));
        p_widget.ui_handle = Some(handle);
        Some(handle)
    }

    /// Updates an existing Qt widget from `p_widget` (`ExtensionDialog::UpdateWidget`).
    fn update_widget(
        &mut self,
        widget_index: usize,
        p_widget: &mut ExtensionWidget,
    ) -> Option<u64> {
        let handle = p_widget.ui_handle?;
        let text = p_widget.text.clone().unwrap_or_default();

        let needs_button_mapping = matches!(p_widget.widget_type, ExtensionWidgetType::Button);
        if needs_button_mapping {
            self.set_widget_mapping(handle, Some(widget_index));
        }

        let qt_widget = self.widgets.get_mut(&handle)?;
        match (&mut qt_widget.kind, p_widget.widget_type) {
            (QtWidgetKind::Label { text: cur, .. }, ExtensionWidgetType::Label) => {
                *cur = text;
            }
            (
                QtWidgetKind::PushButton {
                    text: cur,
                    clicked_connected,
                },
                ExtensionWidgetType::Button,
            ) => {
                *cur = text;
                *clicked_connected = true;
            }
            (
                QtWidgetKind::ImageLabel { pixmap_uri, .. },
                ExtensionWidgetType::Image,
            ) => {
                *pixmap_uri = text;
            }
            (QtWidgetKind::TextBrowser { html, .. }, ExtensionWidgetType::Html) => {
                *html = text;
            }
            (
                QtWidgetKind::LineEdit {
                    text: cur,
                    echo_mode: EchoMode::Normal,
                    ..
                },
                ExtensionWidgetType::TextField,
            ) => {
                *cur = text;
            }
            (
                QtWidgetKind::LineEdit {
                    text: cur,
                    echo_mode: EchoMode::Password,
                    ..
                },
                ExtensionWidgetType::Password,
            ) => {
                *cur = text;
            }
            (
                QtWidgetKind::CheckBox {
                    text: cur,
                    checked,
                    ..
                },
                ExtensionWidgetType::CheckBox,
            ) => {
                *cur = text;
                *checked = p_widget.checked;
            }
            (QtWidgetKind::ComboBox { items, current_index, .. }, ExtensionWidgetType::Dropdown) => {
                if p_widget.values.is_empty() {
                    items.clear();
                    *current_index = None;
                    return Some(handle);
                }
                for p_value in &p_widget.values {
                    if !items.iter().any(|existing| existing.text == p_value.text) {
                        items.push(QtListItem {
                            text: p_value.text.clone(),
                            user_data_id: p_value.id,
                            selected: false,
                        });
                    }
                }
            }
            (QtWidgetKind::ListWidget { items, .. }, ExtensionWidgetType::List) => {
                items.clear();
                for p_value in &p_widget.values {
                    items.push(QtListItem {
                        text: p_value.text.clone(),
                        user_data_id: p_value.id,
                        selected: false,
                    });
                }
            }
            (
                QtWidgetKind::SpinningIcon { playing, loops },
                ExtensionWidgetType::SpinIcon,
            ) => {
                if !*playing && p_widget.spin_loops != 0 {
                    *playing = true;
                    *loops = p_widget.spin_loops;
                } else if *playing && p_widget.spin_loops == 0 {
                    *playing = false;
                    *loops = 0;
                }
                p_widget.width = SPIN_ICON_DEFAULT_SIZE;
                p_widget.height = SPIN_ICON_DEFAULT_SIZE;
            }
            _ => {
                self.p_intf
                    .msg_err(format!("Widget type {:?} unknown or mismatched", p_widget.widget_type));
                return None;
            }
        }

        Some(handle)
    }

    /// Destroys a widget and optionally signals the dialog condition variable
    /// (`ExtensionDialog::DestroyWidget`).
    fn destroy_widget(
        &mut self,
        p_widget: &mut ExtensionWidget,
        signal_cond: bool,
    ) {
        debug_assert!(p_widget.kill);
        if let Some(handle) = p_widget.ui_handle.take() {
            self.widgets.remove(&handle);
            self.layout.remove_widget(handle);
            self.widget_mapping.remove(&handle);
        }
        if signal_cond {
            self.p_dialog.signal_cond();
        }
    }

    /// Synchronizes all widgets in `p_dialog` while `p_dialog->lock` is held.
    ///
    /// Mirrors `ExtensionDialog::UpdateWidgets()`.
    pub fn update_widgets_locked(&mut self, data: &mut ExtensionDialogData) {
        if self.window_title != data.title {
            self.window_title = data.title.clone();
        }

        for idx in 0..data.widgets.len() {
            let Some(mut w) = data.widgets[idx].take() else {
                continue;
            };

            let mut row = w.row - 1;
            let mut col = w.column - 1;
            if row < 0 {
                row = self.layout.row_count();
                col = 0;
            } else if col < 0 {
                col = self.layout.column_count();
            }
            let hsp = w.horiz_span.max(1);
            let vsp = w.vert_span.max(1);

            if w.ui_handle.is_none() && !w.kill {
                let Some(handle) = self.create_widget(idx, &mut w) else {
                    self.p_intf.msg_warn(format!(
                        "Could not create a widget for dialog {}",
                        data.title
                    ));
                    data.widgets[idx] = Some(w);
                    continue;
                };
                if let Some(widget) = self.widgets.get_mut(&handle) {
                    widget.set_visible(!w.hide);
                    if w.width > 0 && w.height > 0 {
                        widget.resize(w.width, w.height);
                    }
                }
                self.layout.add_widget(handle, row, col, vsp, hsp);
                w.ui_handle = Some(handle);
                let hint = self.size_hint();
                self.resize(hint.0, hint.1);
                w.update = false;
            } else if w.ui_handle.is_some() && !w.kill && w.update {
                let Some(handle) = self.update_widget(idx, &mut w) else {
                    self.p_intf.msg_warn(format!(
                        "Could not update a widget for dialog {}",
                        data.title
                    ));
                    data.widgets[idx] = Some(w);
                    return;
                };
                if let Some(widget) = self.widgets.get_mut(&handle) {
                    widget.set_visible(!w.hide);
                    if w.width > 0 && w.height > 0 {
                        widget.resize(w.width, w.height);
                    }
                }
                self.layout.add_widget(handle, row, col, vsp, hsp);
                w.ui_handle = Some(handle);
                let hint = self.size_hint();
                self.resize(hint.0, hint.1);
                w.update = false;
            } else if w.ui_handle.is_some() && w.kill {
                self.destroy_widget(&mut w, true);
                let hint = self.size_hint();
                self.resize(hint.0, hint.1);
            }

            data.widgets[idx] = Some(w);
        }
    }

    /// Locks `p_dialog` (if not already held) and runs `f`, preserving `has_lock`.
    fn with_dialog_lock<R>(
        &mut self,
        f: impl FnOnce(&mut Self, &mut ExtensionDialogData) -> R,
    ) -> R {
        let p_dialog = Arc::clone(&self.p_dialog);
        let mut guard = p_dialog
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let locked_here = if !self.has_lock {
            self.has_lock = true;
            true
        } else {
            false
        };

        let res = f(self, &mut guard);

        if locked_here {
            self.has_lock = false;
        }
        res
    }

    /// Public wrapper for `UpdateWidgets` acquiring `p_dialog->lock` if needed.
    pub fn update_widgets(&mut self) {
        self.with_dialog_lock(|this, data| {
            this.update_widgets_locked(data);
        });
    }

    /// Forwards a click event from `sender_handle` to the extension (`ExtensionDialog::TriggerClick`).
    pub fn trigger_click(&mut self, sender_handle: u64) -> VlcResult<()> {
        let widget_idx = self.get_widget_mapping(sender_handle).ok_or_else(|| {
            VlcError::NotFound(format!("widget mapping missing for handle {sender_handle}"))
        })?;

        self.with_dialog_lock(|this, data| {
            let widget = data
                .widgets
                .get_mut(widget_idx)
                .and_then(|slot| slot.as_mut())
                .ok_or(VlcError::NoObj)?;

            match widget.widget_type {
                ExtensionWidgetType::Button => {
                    let widget_id = widget.id;
                    data.widget_clicked(widget_id)
                }
                ExtensionWidgetType::CheckBox => {
                    let checked = match this.widgets.get(&sender_handle).map(|w| &w.kind) {
                        Some(QtWidgetKind::CheckBox { checked, .. }) => *checked,
                        _ => {
                            return Err(VlcError::Generic(
                                "missing QCheckBox widget instance".into(),
                            ));
                        }
                    };
                    widget.checked = checked;
                    Ok(())
                }
                _ => {
                    this.p_intf
                        .msg_dbg("A click event was triggered by a wrong widget");
                    Err(VlcError::Generic(
                        "click event triggered by unsupported widget type".into(),
                    ))
                }
            }
        })
    }

    /// Synchronizes `psz_text` from a `LineEdit` widget (`ExtensionDialog::SyncInput`).
    pub fn sync_input(&mut self, sender_handle: u64) -> VlcResult<()> {
        let widget_idx = self.get_widget_mapping(sender_handle).ok_or_else(|| {
            VlcError::NotFound(format!("widget mapping missing for handle {sender_handle}"))
        })?;

        self.with_dialog_lock(|this, data| {
            let widget = data
                .widgets
                .get_mut(widget_idx)
                .and_then(|slot| slot.as_mut())
                .ok_or(VlcError::NoObj)?;

            if !matches!(
                widget.widget_type,
                ExtensionWidgetType::TextField | ExtensionWidgetType::Password
            ) {
                return Err(VlcError::InvalidArg(
                    "sync_input called on non-text widget".into(),
                ));
            }

            let new_text = match this.widgets.get(&sender_handle).map(|w| &w.kind) {
                Some(QtWidgetKind::LineEdit { text, .. }) => text.clone(),
                _ => {
                    return Err(VlcError::Generic(
                        "missing QLineEdit widget instance".into(),
                    ));
                }
            };

            widget.text = Some(new_text);
            Ok(())
        })
    }

    /// Synchronizes `b_selected` (and `psz_text` for dropdowns) from selection widgets
    /// (`ExtensionDialog::SyncSelection`).
    pub fn sync_selection(&mut self, sender_handle: u64) -> VlcResult<()> {
        let widget_idx = self.get_widget_mapping(sender_handle).ok_or_else(|| {
            VlcError::NotFound(format!("widget mapping missing for handle {sender_handle}"))
        })?;

        self.with_dialog_lock(|this, data| {
            let widget = data
                .widgets
                .get_mut(widget_idx)
                .and_then(|slot| slot.as_mut())
                .ok_or(VlcError::NoObj)?;

            match widget.widget_type {
                ExtensionWidgetType::Dropdown => {
                    let (selected_id, selected_text) =
                        match this.widgets.get(&sender_handle).map(|w| &w.kind) {
                            Some(QtWidgetKind::ComboBox {
                                items,
                                current_index: Some(idx),
                                ..
                            }) => items
                                .get(*idx)
                                .map(|item| (Some(item.user_data_id), item.text.clone()))
                                .unwrap_or((None, String::new())),
                            Some(QtWidgetKind::ComboBox { .. }) => (None, String::new()),
                            _ => {
                                return Err(VlcError::Generic(
                                    "missing QComboBox widget instance".into(),
                                ));
                            }
                        };

                    for value in &mut widget.values {
                        value.selected = selected_id == Some(value.id);
                    }
                    widget.text = Some(selected_text);
                    Ok(())
                }
                ExtensionWidgetType::List => {
                    let selected_ids: HashSet<i32> =
                        match this.widgets.get(&sender_handle).map(|w| &w.kind) {
                            Some(QtWidgetKind::ListWidget { items, .. }) => items
                                .iter()
                                .filter(|item| item.selected)
                                .map(|item| item.user_data_id)
                                .collect(),
                            _ => {
                                return Err(VlcError::Generic(
                                    "missing QListWidget widget instance".into(),
                                ));
                            }
                        };

                    for value in &mut widget.values {
                        value.selected = selected_ids.contains(&value.id);
                    }
                    Ok(())
                }
                _ => Err(VlcError::InvalidArg(
                    "sync_selection called on non-selection widget".into(),
                )),
            }
        })
    }

    /// Intercepts dialog close events (`ExtensionDialog::closeEvent`).
    pub fn close_event(&mut self) -> VlcResult<()> {
        let mut data = self
            .p_dialog
            .lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        self.p_intf.msg_dbg(format!(
            "Dialog '{}' received a closeEvent",
            data.title
        ));
        self.visible = false;
        data.dialog_closed()
    }

    /// Handles keyboard input (`ExtensionDialog::keyPressEvent`).
    ///
    /// Pressing `QtKey::Escape` triggers `close_event()`; other keys propagate to `QDialog`.
    pub fn key_press_event(&mut self, key: QtKey) -> VlcResult<bool> {
        match key {
            QtKey::Escape => {
                self.closed_by_escape = true;
                self.close_event()?;
                Ok(true)
            }
            QtKey::Other(_) => Ok(false),
        }
    }

    /// Returns whether `Escape` has closed this dialog.
    pub fn was_closed_by_escape(&self) -> bool {
        self.closed_by_escape
    }
}

impl Drop for ExtensionDialog {
    fn drop(&mut self) {
        self.p_intf
            .msg_dbg(format!("Deleting extension dialog '{}'", self.window_title));
        if let Ok(mut guard) = self.p_dialog.lock.try_lock() {
            guard.sys_intf_attached = false;
        }
        self.p_dialog.signal_cond();
        // Disconnect/clear widget mappings on teardown to prevent dangling callbacks.
        self.widget_mapping.clear();
    }
}

/// Pure-Rust port of `ExtensionsDialogProvider` (`extensions.cpp`).
///
/// Coordinates creation, update, and destruction of `ExtensionDialog` instances
/// on behalf of the Qt interface.
pub struct ExtensionsDialogProvider {
    p_intf: Arc<QtIntf>,
    dialogs: HashMap<u64, ExtensionDialog>,
}

impl ExtensionsDialogProvider {
    /// Constructs an `ExtensionsDialogProvider` and registers `dialog_callback` on `p_intf`.
    pub fn new(p_intf: Arc<QtIntf>) -> Arc<Mutex<Self>> {
        let provider = Arc::new(Mutex::new(Self {
            p_intf: Arc::clone(&p_intf),
            dialogs: HashMap::new(),
        }));

        let weak_provider = Arc::downgrade(&provider);
        let cb: ExtDialogCallback = Arc::new(move |dialog| {
            if let Some(provider_arc) = weak_provider.upgrade() {
                Self::dialog_callback(&provider_arc, dialog);
            }
        });
        p_intf.set_ext_callback(Some(cb));
        provider
    }

    /// Static callback registered with `vlc_dialog_provider_set_ext_callback` (`DialogCallback`).
    pub fn dialog_callback(
        provider: &Arc<Mutex<Self>>,
        p_ext_dialog: &Arc<ExtensionDialogHandle>,
    ) {
        if let Ok(mut guard) = provider.lock() {
            guard.update_ext_dialog(p_ext_dialog);
        }
    }

    /// Creates a new `ExtensionDialog` (`ExtensionsDialogProvider::CreateExtDialog`).
    ///
    /// Note: Caller must hold `p_dialog->lock` (or invoke inside `update_ext_dialog`).
    fn create_ext_dialog_locked(
        &mut self,
        p_dialog: &Arc<ExtensionDialogHandle>,
        data: &mut ExtensionDialogData,
    ) -> u64 {
        data.sys_intf_attached = true;
        let dialog_id = data.id;
        let dialog = ExtensionDialog {
            p_intf: Arc::clone(&self.p_intf),
            p_dialog: Arc::clone(p_dialog),
            has_lock: true,
            window_flags: WINDOW_MIN_MAX_BUTTONS_HINT | WINDOW_CLOSE_BUTTON_HINT,
            window_title: data.title.clone(),
            visible: false,
            size: (0, 0),
            layout: GridLayout::default(),
            widgets: HashMap::new(),
            widget_mapping: HashMap::new(),
            next_widget_handle: 1,
            closed_by_escape: false,
        };
        self.p_intf
            .msg_dbg(format!("Creating a new dialog: '{}'", data.title));
        self.dialogs.insert(dialog_id, dialog);
        dialog_id
    }

    /// Destroys an existing `ExtensionDialog` (`ExtensionsDialogProvider::DestroyExtDialog`).
    fn destroy_ext_dialog_locked(
        &mut self,
        p_dialog: &Arc<ExtensionDialogHandle>,
        data: &mut ExtensionDialogData,
    ) -> VlcResult<()> {
        if !data.sys_intf_attached {
            return Err(VlcError::Generic("dialog has no attached UI instance".into()));
        }
        let dialog_id = data.id;
        let removed = self.dialogs.remove(&dialog_id);
        if let Some(mut dlg) = removed {
            self.p_intf.msg_dbg(format!(
                "Deleting extension dialog '{}'",
                dlg.window_title
            ));
            dlg.widget_mapping.clear();
            // Avoid double-locking inside Drop by updating `data` directly before forgetting
            // is not needed: instead we can clear `sys_intf_attached` here and let Drop
            // skip relocking if already detached—actually `Drop` uses `try_lock` or we
            // just keep `update_ext_dialog` locking order clean.
            data.sys_intf_attached = false;
            std::mem::drop(dlg);
        } else {
            data.sys_intf_attached = false;
        }
        p_dialog.signal_cond();
        Ok(())
    }

    /// Updates, creates, or destroys an extension dialog (`ExtensionsDialogProvider::UpdateExtDialog`).
    pub fn update_ext_dialog(&mut self, p_dialog: &Arc<ExtensionDialogHandle>) {
        // Quick pre-check matching `if( p_dialog->b_kill && !dialog ) return;`
        let (pre_kill, pre_attached, dialog_id) = {
            let guard = p_dialog
                .lock
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            (guard.kill, guard.sys_intf_attached, guard.id)
        };

        if pre_kill && !pre_attached {
            // Extension could not be activated properly but tried to create a dialog.
            return;
        }

        // Remove dialog temporarily during locked update so `Drop` / `lock` never nest.
        let mut maybe_dialog = self.dialogs.remove(&dialog_id);

        {
            let mut data = p_dialog
                .lock
                .lock()
                .unwrap_or_else(|e| e.into_inner());

            if !data.kill {
                if maybe_dialog.is_none() || !data.sys_intf_attached {
                    self.create_ext_dialog_locked(p_dialog, &mut data);
                    maybe_dialog = self.dialogs.remove(&dialog_id);
                }

                if let Some(mut dialog) = maybe_dialog.take() {
                    dialog.has_lock = true;
                    dialog.update_widgets_locked(&mut data);
                    dialog.has_lock = false;
                    dialog.set_visible(!data.hide);
                    self.dialogs.insert(dialog_id, dialog);
                }
            } else {
                // Destroy the dialog cleanly without nested mutex locking in `Drop`.
                if let Some(mut dialog) = maybe_dialog.take() {
                    self.p_intf.msg_dbg(format!(
                        "Deleting extension dialog '{}'",
                        dialog.window_title
                    ));
                    dialog.widget_mapping.clear();
                    data.sys_intf_attached = false;
                    // Drop `dialog` after releasing `data` lock below by moving it out.
                    let _ = self.dialogs.remove(&dialog_id);
                    p_dialog.signal_cond();
                    drop(data);
                    drop(dialog);
                    p_dialog.signal_cond();
                    return;
                } else if data.sys_intf_attached {
                    let _ = self.destroy_ext_dialog_locked(p_dialog, &mut data);
                }
            }
        }

        p_dialog.signal_cond();
    }

    /// Returns the number of active dialogs tracked by this provider.
    pub fn dialog_count(&self) -> usize {
        self.dialogs.len()
    }

    /// Returns an immutable reference to a managed dialog by ID.
    pub fn dialog(&self, dialog_id: u64) -> Option<&ExtensionDialog> {
        self.dialogs.get(&dialog_id)
    }

    /// Returns a mutable reference to a managed dialog by ID.
    pub fn dialog_mut(&mut self, dialog_id: u64) -> Option<&mut ExtensionDialog> {
        self.dialogs.get_mut(&dialog_id)
    }
}

impl Drop for ExtensionsDialogProvider {
    fn drop(&mut self) {
        self.p_intf
            .msg_dbg("ExtensionsDialogProvider is quitting...");
        self.dialogs.clear();
        self.p_intf.set_ext_callback(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_lifecycle_create_update_and_destroy_dialog() {
        let intf = QtIntf::new();
        let provider = ExtensionsDialogProvider::new(Arc::clone(&intf));

        let mut data = ExtensionDialogData::new(1, "Lua Test Dialog");
        let mut label = ExtensionWidget::new(10, ExtensionWidgetType::Label);
        label.text = Some("<b>Hello</b>".into());
        label.row = 1;
        label.column = 1;
        data.widgets.push(Some(label));

        let handle = ExtensionDialogHandle::new(data);
        assert!(intf.invoke_ext_callback(&handle));

        {
            let prov = provider.lock().unwrap();
            assert_eq!(prov.dialog_count(), 1);
            let dlg = prov.dialog(1).unwrap();
            assert_eq!(dlg.window_title(), "Lua Test Dialog");
            assert!(dlg.is_visible());
            assert_eq!(dlg.layout().placements().len(), 1);
            assert_eq!(dlg.layout().placements()[0].row, 0);
            assert_eq!(dlg.layout().placements()[0].column, 0);
        }

        // Kill dialog and ensure it is removed and cond signaled.
        let prev_signals = handle.cond_signal_count();
        {
            let mut guard = handle.lock.lock().unwrap();
            guard.kill = true;
        }
        assert!(intf.invoke_ext_callback(&handle));
        assert!(handle.cond_signal_count() > prev_signals);
        assert_eq!(provider.lock().unwrap().dialog_count(), 0);
        assert!(!handle.lock.lock().unwrap().sys_intf_attached);
    }

    #[test]
    fn ignores_killed_dialog_never_created() {
        let intf = QtIntf::new();
        let provider = ExtensionsDialogProvider::new(Arc::clone(&intf));

        let mut data = ExtensionDialogData::new(99, "Aborted");
        data.kill = true;
        let handle = ExtensionDialogHandle::new(data);

        intf.invoke_ext_callback(&handle);
        assert_eq!(provider.lock().unwrap().dialog_count(), 0);
        assert_eq!(handle.cond_signal_count(), 0);
    }

    #[test]
    fn button_click_checkbox_and_text_sync() {
        let intf = QtIntf::new();
        let provider = ExtensionsDialogProvider::new(Arc::clone(&intf));

        let mut data = ExtensionDialogData::new(2, "Controls");
        let mut btn = ExtensionWidget::new(101, ExtensionWidgetType::Button);
        btn.text = Some("Apply".into());
        btn.row = 1;
        btn.column = 1;

        let mut chk = ExtensionWidget::new(102, ExtensionWidgetType::CheckBox);
        chk.text = Some("Enable".into());
        chk.checked = false;
        chk.row = 2;
        chk.column = 1;

        let mut pwd = ExtensionWidget::new(103, ExtensionWidgetType::Password);
        pwd.text = Some("init".into());
        pwd.row = 3;
        pwd.column = 1;

        data.widgets = vec![Some(btn), Some(chk), Some(pwd)];
        let handle = ExtensionDialogHandle::new(data);
        intf.invoke_ext_callback(&handle);

        let (btn_ui, chk_ui, pwd_ui) = {
            let guard = handle.lock.lock().unwrap();
            (
                guard.widgets[0].as_ref().unwrap().ui_handle.unwrap(),
                guard.widgets[1].as_ref().unwrap().ui_handle.unwrap(),
                guard.widgets[2].as_ref().unwrap().ui_handle.unwrap(),
            )
        };

        {
            let mut prov = provider.lock().unwrap();
            let dlg = prov.dialog_mut(2).unwrap();

            dlg.trigger_click(btn_ui).unwrap();

            if let Some(w) = dlg.widget_mut(chk_ui)
                && let QtWidgetKind::CheckBox { checked, .. } = &mut w.kind
            {
                *checked = true;
            }
            dlg.trigger_click(chk_ui).unwrap();

            if let Some(w) = dlg.widget_mut(pwd_ui)
                && let QtWidgetKind::LineEdit { text, .. } = &mut w.kind
            {
                *text = "s3cr3t".into();
            }
            dlg.sync_input(pwd_ui).unwrap();
        }

        let guard = handle.lock.lock().unwrap();
        assert_eq!(
            guard.dispatched_commands,
            vec![ExtensionDialogCommand {
                dialog_id: 2,
                event: ExtensionDialogEventKind::Click,
                widget_id: Some(101),
            }]
        );
        assert!(guard.widgets[1].as_ref().unwrap().checked);
        assert_eq!(
            guard.widgets[2].as_ref().unwrap().text.as_deref(),
            Some("s3cr3t")
        );
    }

    #[test]
    fn dropdown_list_spin_icon_update_and_escape_close() {
        let intf = QtIntf::new();
        let provider = ExtensionsDialogProvider::new(Arc::clone(&intf));

        let mut data = ExtensionDialogData::new(3, "Selectors");
        let mut dd = ExtensionWidget::new(201, ExtensionWidgetType::Dropdown);
        dd.values = vec![
            ExtensionWidgetValue::new(10, "Alpha"),
            ExtensionWidgetValue::new(20, "Beta"),
        ];
        dd.text = Some("Beta".into());

        let mut list = ExtensionWidget::new(202, ExtensionWidgetType::List);
        list.values = vec![
            ExtensionWidgetValue::new(1, "One"),
            ExtensionWidgetValue::new(2, "Two"),
        ];

        let mut spin = ExtensionWidget::new(203, ExtensionWidgetType::SpinIcon);
        spin.spin_loops = -1;

        data.widgets = vec![Some(dd), Some(list), Some(spin)];
        let handle = ExtensionDialogHandle::new(data);
        intf.invoke_ext_callback(&handle);

        let (dd_ui, list_ui) = {
            let guard = handle.lock.lock().unwrap();
            (
                guard.widgets[0].as_ref().unwrap().ui_handle.unwrap(),
                guard.widgets[1].as_ref().unwrap().ui_handle.unwrap(),
            )
        };

        {
            let mut prov = provider.lock().unwrap();
            let dlg = prov.dialog_mut(3).unwrap();

            // Select index 0 ("Alpha") in dropdown and item 1 ("Two") in list.
            if let Some(w) = dlg.widget_mut(dd_ui)
                && let QtWidgetKind::ComboBox { current_index, .. } = &mut w.kind
            {
                *current_index = Some(0);
            }
            dlg.sync_selection(dd_ui).unwrap();

            if let Some(w) = dlg.widget_mut(list_ui)
                && let QtWidgetKind::ListWidget { items, .. } = &mut w.kind
            {
                items[1].selected = true;
            }
            dlg.sync_selection(list_ui).unwrap();
        }

        // Update spin icon to stop and verify 16x16 enforcement.
        {
            let mut guard = handle.lock.lock().unwrap();
            assert!(guard.widgets[0].as_ref().unwrap().values[0].selected);
            assert!(!guard.widgets[0].as_ref().unwrap().values[1].selected);
            assert_eq!(
                guard.widgets[0].as_ref().unwrap().text.as_deref(),
                Some("Alpha")
            );
            assert!(!guard.widgets[1].as_ref().unwrap().values[0].selected);
            assert!(guard.widgets[1].as_ref().unwrap().values[1].selected);

            let spin_w = guard.widgets[2].as_mut().unwrap();
            spin_w.spin_loops = 0;
            spin_w.update = true;
        }
        intf.invoke_ext_callback(&handle);

        {
            let guard = handle.lock.lock().unwrap();
            let spin_w = guard.widgets[2].as_ref().unwrap();
            assert_eq!(spin_w.width, SPIN_ICON_DEFAULT_SIZE);
            assert_eq!(spin_w.height, SPIN_ICON_DEFAULT_SIZE);
        }

        // Press Escape and verify close event command.
        {
            let mut prov = provider.lock().unwrap();
            let dlg = prov.dialog_mut(3).unwrap();
            assert!(dlg.key_press_event(QtKey::Escape).unwrap());
            assert!(dlg.was_closed_by_escape());
        }

        let guard = handle.lock.lock().unwrap();
        assert_eq!(
            guard.dispatched_commands.last(),
            Some(&ExtensionDialogCommand {
                dialog_id: 3,
                event: ExtensionDialogEventKind::Close,
                widget_id: None,
            })
        );
    }
}
