//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extensions/extensions.hpp`
//! (and its paired dialog-management state machine in `extensions.cpp`).
//!
//! # Upstream Provenance
//! - File: `modules/gui/qt/dialogs/extensions/extensions.hpp`
//! - Copyright (C) 2009-2010 VideoLAN and authors
//! - Author: Jean-Philippe André
//! - License: GPL-2.0-or-later (with `include/vlc_extensions.h` under LGPL-2.1-or-later)
//!
//! This module provides self-contained safe Rust equivalents of `ExtensionsDialogProvider`
//! and `ExtensionDialog`, managing extension dialog lifecycles, grid widget placement,
//! widget-to-descriptor mappings, UI input/selection synchronization, and lock/condvar
//! coordination without external Qt or C FFI dependencies.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Opaque identifier for a UI widget instance created by [`ExtensionDialog`].
pub type WidgetId = u64;

/// Opaque identifier for an [`ExtensionDialog`] instance registered in [`ExtensionsDialogProvider`].
pub type DialogId = u64;

/// Window flags matching Qt window hints applied to `ExtensionDialog`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowFlags {
    pub min_max_buttons_hint: bool,
    pub close_button_hint: bool,
}

impl WindowFlags {
    /// Standard extension dialog window flags (`Qt::WindowMinMaxButtonsHint | Qt::WindowCloseButtonHint`).
    pub const EXTENSION_DEFAULT: Self = Self {
        min_max_buttons_hint: true,
        close_button_hint: true,
    };
}

/// Echo mode for text-input widgets (`QLineEdit::EchoMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EchoMode {
    #[default]
    Normal,
    Password,
}

/// Selection mode for list widgets (`QAbstractItemView::SelectionMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionMode {
    #[default]
    ExtendedSelection,
}

/// Key press events relevant to `ExtensionDialog::keyPressEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QtKey {
    Escape,
    Return,
    Other(u32),
}

/// Extension descriptor metadata (`extension_t` from `include/vlc_extensions.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionDescriptor {
    pub name: String,
    pub title: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub description: String,
    pub short_description: String,
    pub icon_data: Vec<u8>,
}

/// User interface event types (`extension_dialog_event_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionDialogEvent {
    Click,
    Close,
}

/// Command dispatched from the dialog UI to the extension owner (`extension_dialog_command_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionDialogCommand {
    pub dialog_title: String,
    pub event: ExtensionDialogEvent,
    pub widget_index: Option<usize>,
}

/// Widget kind (`extension_widget_type_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionWidgetType {
    Label,
    Button,
    Image,
    Html,
    TextField,
    Password,
    Dropdown,
    List,
    CheckBox,
    SpinIcon,
}

/// Item entry inside a dropdown or list widget (`extension_widget_t::extension_widget_value_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionWidgetValue {
    pub id: i32,
    pub text: String,
    pub b_selected: bool,
}

impl ExtensionWidgetValue {
    pub fn new(id: i32, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
            b_selected: false,
        }
    }
}

/// Widget descriptor owned by an extension dialog (`extension_widget_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionWidget {
    pub widget_type: ExtensionWidgetType,
    pub text: Option<String>,
    pub values: Vec<ExtensionWidgetValue>,
    pub b_checked: bool,

    pub row: i32,
    pub column: i32,
    pub horiz_span: i32,
    pub vert_span: i32,
    pub width: i32,
    pub height: i32,
    pub b_hide: bool,

    pub spin_loops: i32,

    pub b_kill: bool,
    pub b_update: bool,

    /// UI private handle (`p_sys_intf`): `None` means the UI has not created or has destroyed the widget.
    pub sys_intf_id: Option<WidgetId>,
}

impl ExtensionWidget {
    /// Creates a new widget descriptor of the given type.
    pub fn new(widget_type: ExtensionWidgetType, text: Option<String>) -> Self {
        Self {
            widget_type,
            text,
            values: Vec::new(),
            b_checked: false,
            row: 0,
            column: 0,
            horiz_span: 1,
            vert_span: 1,
            width: 0,
            height: 0,
            b_hide: false,
            spin_loops: 0,
            b_kill: false,
            b_update: false,
            sys_intf_id: None,
        }
    }
}

/// Synchronization state replacing `vlc_mutex_t` and `vlc_cond_t` on `extension_dialog_t`.
#[derive(Debug, Default)]
pub struct DialogSync {
    locked: AtomicBool,
    cond_signals: AtomicU64,
    mutex: Mutex<()>,
    cond: Condvar,
}

impl DialogSync {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn lock_flag(&self) {
        self.locked.store(true, Ordering::SeqCst);
    }

    pub fn unlock_flag(&self) {
        self.locked.store(false, Ordering::SeqCst);
    }

    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    /// Signals waiting extension threads (`vlc_cond_signal(&p_dialog->cond)`).
    pub fn signal(&self) {
        self.cond_signals.fetch_add(1, Ordering::SeqCst);
        if let Ok(_guard) = self.mutex.try_lock() {
            self.cond.notify_all();
        } else {
            self.cond.notify_all();
        }
    }

    /// Number of condition signals emitted on this dialog so far.
    pub fn signal_count(&self) -> u64 {
        self.cond_signals.load(Ordering::SeqCst)
    }
}

/// Dialog descriptor shared between the extension thread and Qt GUI (`extension_dialog_t`).
#[derive(Debug, Clone)]
pub struct ExtensionDialogDescriptor {
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub widgets: Vec<Option<ExtensionWidget>>,
    pub b_hide: bool,
    pub b_kill: bool,

    /// GUI private handle (`p_sys_intf`): identifies the live [`ExtensionDialog`].
    pub sys_intf_id: Option<DialogId>,
    /// Dispatched commands (`dialog-event` variable callback log).
    pub dispatched_commands: Vec<ExtensionDialogCommand>,
    /// Synchronization state (`lock` + `cond`).
    pub sync: Arc<DialogSync>,
}

impl ExtensionDialogDescriptor {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 0,
            height: 0,
            widgets: Vec::new(),
            b_hide: false,
            b_kill: false,
            sys_intf_id: None,
            dispatched_commands: Vec::new(),
            sync: DialogSync::new(),
        }
    }

    /// Sends a command to the extension dialog owner (`extension_DialogCommand`).
    pub fn send_command(
        &mut self,
        event: ExtensionDialogEvent,
        widget_index: Option<usize>,
    ) -> VlcResult<()> {
        self.dispatched_commands.push(ExtensionDialogCommand {
            dialog_title: self.title.clone(),
            event,
            widget_index,
        });
        Ok(())
    }

    /// Signals dialog closure (`extension_DialogClosed`).
    pub fn dialog_closed(&mut self) -> VlcResult<()> {
        self.send_command(ExtensionDialogEvent::Close, None)
    }

    /// Signals a widget click (`extension_WidgetClicked`).
    pub fn widget_clicked(&mut self, widget_index: usize) -> VlcResult<()> {
        self.send_command(ExtensionDialogEvent::Click, Some(widget_index))
    }
}

/// Abstract Qt interface context (`qt_intf_t`) holding the registered extension dialog callback state.
#[derive(Debug, Clone, Default)]
pub struct QtIntf {
    pub debug_logs: Vec<String>,
    pub warning_logs: Vec<String>,
    pub error_logs: Vec<String>,
    pub ext_callback_registered: bool,
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ext_callback(&mut self, registered: bool) {
        self.ext_callback_registered = registered;
    }

    pub fn clear_ext_callback(&mut self) {
        self.ext_callback_registered = false;
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warning_logs.push(msg.into());
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.error_logs.push(msg.into());
    }
}

/// Placement cell inside [`GridLayout`], corresponding to `QGridLayout::addWidget`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridPlacement {
    pub widget_id: WidgetId,
    pub row: i32,
    pub column: i32,
    pub row_span: i32,
    pub column_span: i32,
}

/// Pure-Rust model of `QGridLayout` tracking widget coordinates and grid dimensions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GridLayout {
    placements: HashMap<WidgetId, GridPlacement>,
}

impl GridLayout {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn row_count(&self) -> i32 {
        self.placements
            .values()
            .map(|p| p.row.saturating_add(p.row_span.max(1)))
            .max()
            .unwrap_or(0)
    }

    pub fn column_count(&self) -> i32 {
        self.placements
            .values()
            .map(|p| p.column.saturating_add(p.column_span.max(1)))
            .max()
            .unwrap_or(0)
    }

    pub fn add_widget(
        &mut self,
        widget_id: WidgetId,
        row: i32,
        column: i32,
        row_span: i32,
        column_span: i32,
    ) {
        self.placements.insert(
            widget_id,
            GridPlacement {
                widget_id,
                row,
                column,
                row_span: row_span.max(1),
                column_span: column_span.max(1),
            },
        );
    }

    pub fn remove_widget(&mut self, widget_id: WidgetId) -> Option<GridPlacement> {
        self.placements.remove(&widget_id)
    }

    pub fn placement(&self, widget_id: WidgetId) -> Option<&GridPlacement> {
        self.placements.get(&widget_id)
    }

    pub fn len(&self) -> usize {
        self.placements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.placements.is_empty()
    }
}

/// Item stored inside a UI `Dropdown` or `List` widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiListItem {
    pub text: String,
    pub id: i32,
}

/// Kind-specific state of a created Qt widget inside [`ExtensionDialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiWidgetKind {
    Label {
        text: String,
        rich_text: bool,
        open_external_links: bool,
    },
    Button {
        text: String,
    },
    Image {
        pixmap_path: String,
        max_width: Option<i32>,
        max_height: Option<i32>,
        scaled_contents: bool,
    },
    Html {
        html: String,
        open_external_links: bool,
    },
    TextInput {
        text: String,
        read_only: bool,
        echo_mode: EchoMode,
    },
    CheckBox {
        text: String,
        checked: bool,
    },
    Dropdown {
        editable: bool,
        items: Vec<UiListItem>,
        current_index: Option<usize>,
    },
    List {
        selection_mode: SelectionMode,
        items: Vec<UiListItem>,
        selected_indices: Vec<usize>,
    },
    SpinIcon {
        playing: bool,
        loops: i32,
    },
}

/// In-memory representation of a Qt `QWidget` managed by [`ExtensionDialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiWidget {
    pub id: WidgetId,
    pub visible: bool,
    pub width: i32,
    pub height: i32,
    pub kind: UiWidgetKind,
}

impl UiWidget {
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }
}

/// Pure-Rust port of `ExtensionDialog` (`QDialog` subclass in `extensions.hpp`).
///
/// Manages Qt-side widget state, layout coordinates, widget-to-descriptor mappings,
/// lock ownership (`has_lock`), and input/selection/click synchronization with
/// [`ExtensionDialogDescriptor`].
#[derive(Debug)]
pub struct ExtensionDialog {
    pub id: DialogId,
    pub extension: Option<ExtensionDescriptor>,
    /// Indicates whether the Qt UI thread currently owns the dialog lock (`has_lock`).
    pub has_lock: bool,
    pub window_title: String,
    pub window_flags: WindowFlags,
    pub visible: bool,
    pub layout: GridLayout,
    pub ui_widgets: HashMap<WidgetId, UiWidget>,
    /// Maps UI widget IDs (`QObject*`) to widget indices in `ExtensionDialogDescriptor::widgets`.
    widget_mapping: HashMap<WidgetId, usize>,
    next_widget_id: WidgetId,
    dialog_sync: Arc<DialogSync>,
    closed_by_event: bool,
}

impl ExtensionDialog {
    /// Creates a new `ExtensionDialog` bound to `dialog` and `intf`.
    pub fn new(
        id: DialogId,
        intf: &mut QtIntf,
        dialog: &mut ExtensionDialogDescriptor,
    ) -> Self {
        intf.msg_dbg(format!("Creating a new dialog: '{}'", dialog.title));
        dialog.sys_intf_id = Some(id);

        Self {
            id,
            extension: None,
            has_lock: true,
            window_title: dialog.title.clone(),
            window_flags: WindowFlags::EXTENSION_DEFAULT,
            visible: false,
            layout: GridLayout::new(),
            ui_widgets: HashMap::new(),
            widget_mapping: HashMap::new(),
            next_widget_id: 1,
            dialog_sync: Arc::clone(&dialog.sync),
            closed_by_event: false,
        }
    }

    /// Associates an [`ExtensionDescriptor`] with this dialog.
    pub fn set_extension(&mut self, extension: ExtensionDescriptor) {
        self.extension = Some(extension);
    }

    /// Sets or clears the visibility of the dialog (`setVisible(!p_dialog->b_hide)`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns whether the dialog was closed via `closeEvent` / `Escape`.
    pub fn is_closed(&self) -> bool {
        self.closed_by_event
    }

    /// Maps a UI widget (`QObject*`) to a widget descriptor index, or removes the mapping if `None`.
    pub fn set_widget_mapping(&mut self, widget_id: WidgetId, ext_widget_index: Option<usize>) {
        match ext_widget_index {
            Some(idx) => {
                self.widget_mapping.insert(widget_id, idx);
            }
            None => {
                self.widget_mapping.remove(&widget_id);
            }
        }
    }

    /// Looks up the extension widget descriptor index associated with `widget_id`.
    pub fn get_widget_mapping(&self, widget_id: WidgetId) -> Option<usize> {
        self.widget_mapping.get(&widget_id).copied()
    }

    /// Creates a UI widget for `ext_widget` at `ext_widget_index` (`CreateWidget`).
    fn create_widget(
        &mut self,
        intf: &mut QtIntf,
        ext_widget_index: usize,
        ext_widget: &mut ExtensionWidget,
    ) -> Option<WidgetId> {
        let text = ext_widget.text.clone().unwrap_or_default();
        let widget_id = self.next_widget_id;
        self.next_widget_id += 1;

        let kind = match ext_widget.widget_type {
            ExtensionWidgetType::Label => UiWidgetKind::Label {
                text,
                rich_text: true,
                open_external_links: true,
            },
            ExtensionWidgetType::Button => {
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::Button { text }
            }
            ExtensionWidgetType::Image => UiWidgetKind::Image {
                pixmap_path: text,
                max_width: (ext_widget.width > 0).then_some(ext_widget.width),
                max_height: (ext_widget.height > 0).then_some(ext_widget.height),
                scaled_contents: true,
            },
            ExtensionWidgetType::Html => UiWidgetKind::Html {
                html: text,
                open_external_links: true,
            },
            ExtensionWidgetType::TextField => {
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::TextInput {
                    text,
                    read_only: false,
                    echo_mode: EchoMode::Normal,
                }
            }
            ExtensionWidgetType::Password => {
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::TextInput {
                    text,
                    read_only: false,
                    echo_mode: EchoMode::Password,
                }
            }
            ExtensionWidgetType::CheckBox => {
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::CheckBox {
                    text,
                    checked: ext_widget.b_checked,
                }
            }
            ExtensionWidgetType::Dropdown => {
                let items: Vec<UiListItem> = ext_widget
                    .values
                    .iter()
                    .map(|v| UiListItem {
                        text: v.text.clone(),
                        id: v.id,
                    })
                    .collect();
                let current_index = if let Some(target) = ext_widget.text.as_deref() {
                    items.iter().position(|item| item.text == target).or_else(|| {
                        if items.is_empty() { None } else { Some(0) }
                    })
                } else if items.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::Dropdown {
                    editable: false,
                    items,
                    current_index,
                }
            }
            ExtensionWidgetType::List => {
                let items: Vec<UiListItem> = ext_widget
                    .values
                    .iter()
                    .map(|v| UiListItem {
                        text: v.text.clone(),
                        id: v.id,
                    })
                    .collect();
                self.set_widget_mapping(widget_id, Some(ext_widget_index));
                UiWidgetKind::List {
                    selection_mode: SelectionMode::ExtendedSelection,
                    items,
                    selected_indices: Vec::new(),
                }
            }
            ExtensionWidgetType::SpinIcon => {
                let playing = ext_widget.spin_loops != 0;
                UiWidgetKind::SpinIcon {
                    playing,
                    loops: ext_widget.spin_loops,
                }
            }
        };

        let ui_widget = UiWidget {
            id: widget_id,
            visible: true,
            width: ext_widget.width,
            height: ext_widget.height,
            kind,
        };
        ext_widget.sys_intf_id = Some(widget_id);
        self.ui_widgets.insert(widget_id, ui_widget);
        let _ = intf;
        Some(widget_id)
    }

    /// Updates an existing UI widget from `ext_widget` (`UpdateWidget`).
    fn update_widget(
        &mut self,
        intf: &mut QtIntf,
        ext_widget_index: usize,
        ext_widget: &mut ExtensionWidget,
    ) -> Option<WidgetId> {
        let widget_id = ext_widget.sys_intf_id?;
        let text = ext_widget.text.clone().unwrap_or_default();

        let mut rebind_button = false;
        {
            let ui_widget = self.ui_widgets.get_mut(&widget_id)?;
            match (&mut ui_widget.kind, ext_widget.widget_type) {
                (UiWidgetKind::Label { text: dst, .. }, ExtensionWidgetType::Label) => {
                    *dst = text;
                }
                (UiWidgetKind::Button { text: dst }, ExtensionWidgetType::Button) => {
                    *dst = text;
                    rebind_button = true;
                }
                (
                    UiWidgetKind::Image { pixmap_path, .. },
                    ExtensionWidgetType::Image,
                ) => {
                    *pixmap_path = text;
                }
                (UiWidgetKind::Html { html, .. }, ExtensionWidgetType::Html) => {
                    *html = text;
                }
                (
                    UiWidgetKind::TextInput { text: dst, .. },
                    ExtensionWidgetType::TextField | ExtensionWidgetType::Password,
                ) => {
                    *dst = text;
                }
                (
                    UiWidgetKind::CheckBox { text: dst, checked },
                    ExtensionWidgetType::CheckBox,
                ) => {
                    *dst = text;
                    *checked = ext_widget.b_checked;
                }
                (
                    UiWidgetKind::Dropdown {
                        items,
                        current_index,
                        ..
                    },
                    ExtensionWidgetType::Dropdown,
                ) => {
                    if ext_widget.values.is_empty() {
                        items.clear();
                        *current_index = None;
                    } else {
                        for val in &ext_widget.values {
                            if !items.iter().any(|existing| existing.text == val.text) {
                                items.push(UiListItem {
                                    text: val.text.clone(),
                                    id: val.id,
                                });
                            }
                        }
                        if current_index.is_none() && !items.is_empty() {
                            *current_index = Some(0);
                        }
                    }
                }
                (
                    UiWidgetKind::List {
                        items,
                        selected_indices,
                        ..
                    },
                    ExtensionWidgetType::List,
                ) => {
                    items.clear();
                    selected_indices.clear();
                    for val in &ext_widget.values {
                        items.push(UiListItem {
                            text: val.text.clone(),
                            id: val.id,
                        });
                    }
                }
                (
                    UiWidgetKind::SpinIcon { playing, loops },
                    ExtensionWidgetType::SpinIcon,
                ) => {
                    if !*playing && ext_widget.spin_loops != 0 {
                        *playing = true;
                        *loops = ext_widget.spin_loops;
                    } else if *playing && ext_widget.spin_loops == 0 {
                        *playing = false;
                        *loops = 0;
                    }
                    ext_widget.width = 16;
                    ext_widget.height = 16;
                }
                _ => {
                    intf.msg_err(format!(
                        "Widget type {:?} mismatch or unknown",
                        ext_widget.widget_type
                    ));
                    return None;
                }
            }
        }

        if rebind_button {
            self.set_widget_mapping(widget_id, Some(ext_widget_index));
        }

        Some(widget_id)
    }

    /// Destroys a widget UI instance and optionally signals `cond` (`DestroyWidget`).
    fn destroy_widget(&mut self, ext_widget: &mut ExtensionWidget, signal_cond: bool) {
        if let Some(widget_id) = ext_widget.sys_intf_id.take() {
            self.layout.remove_widget(widget_id);
            self.widget_mapping.remove(&widget_id);
            self.ui_widgets.remove(&widget_id);
        }
        if signal_cond {
            self.dialog_sync.signal();
        }
    }

    /// Synchronizes all widgets in `dialog` with Qt UI state (`UpdateWidgets`).
    pub fn update_widgets(&mut self, intf: &mut QtIntf, dialog: &mut ExtensionDialogDescriptor) {
        if self.window_title != dialog.title {
            self.window_title = dialog.title.clone();
        }

        for idx in 0..dialog.widgets.len() {
            let Some(ext_widget) = dialog.widgets[idx].as_mut() else {
                continue;
            };

            let mut row = ext_widget.row - 1;
            let mut col = ext_widget.column - 1;
            if row < 0 {
                row = self.layout.row_count();
                col = 0;
            } else if col < 0 {
                col = self.layout.column_count();
            }
            let hsp = ext_widget.horiz_span.max(1);
            let vsp = ext_widget.vert_span.max(1);

            if ext_widget.sys_intf_id.is_none() && !ext_widget.b_kill {
                if let Some(widget_id) = self.create_widget(intf, idx, ext_widget) {
                    if let Some(ui) = self.ui_widgets.get_mut(&widget_id) {
                        ui.set_visible(!ext_widget.b_hide);
                        if ext_widget.width > 0 && ext_widget.height > 0 {
                            ui.resize(ext_widget.width, ext_widget.height);
                        }
                    }
                    self.layout.add_widget(widget_id, row, col, vsp, hsp);
                    ext_widget.sys_intf_id = Some(widget_id);
                    ext_widget.b_update = false;
                } else {
                    intf.msg_warn(format!(
                        "Could not create a widget for dialog {}",
                        dialog.title
                    ));
                }
            } else if ext_widget.sys_intf_id.is_some() && !ext_widget.b_kill && ext_widget.b_update
            {
                if let Some(widget_id) = self.update_widget(intf, idx, ext_widget) {
                    if let Some(ui) = self.ui_widgets.get_mut(&widget_id) {
                        ui.set_visible(!ext_widget.b_hide);
                        if ext_widget.width > 0 && ext_widget.height > 0 {
                            ui.resize(ext_widget.width, ext_widget.height);
                        }
                    }
                    self.layout.add_widget(widget_id, row, col, vsp, hsp);
                    ext_widget.sys_intf_id = Some(widget_id);
                    ext_widget.b_update = false;
                } else {
                    intf.msg_warn(format!(
                        "Could not update a widget for dialog {}",
                        dialog.title
                    ));
                    return;
                }
            } else if ext_widget.sys_intf_id.is_some() && ext_widget.b_kill {
                self.destroy_widget(ext_widget, true);
            }
        }
    }

    /// Forwards a click event from `ui_widget_id` to the extension (`TriggerClick`).
    pub fn trigger_click(
        &mut self,
        intf: &mut QtIntf,
        dialog: &mut ExtensionDialogDescriptor,
        ui_widget_id: WidgetId,
    ) -> VlcResult<()> {
        let Some(widget_idx) = self.get_widget_mapping(ui_widget_id) else {
            return Err(VlcError::NotFound(format!(
                "no extension widget mapped for UI widget {ui_widget_id}"
            )));
        };

        let mut locked_here = false;
        if !self.has_lock {
            dialog.sync.lock_flag();
            self.has_lock = true;
            locked_here = true;
        }

        let res = match dialog.widgets.get_mut(widget_idx).and_then(|w| w.as_mut()) {
            Some(ext_widget) => match ext_widget.widget_type {
                ExtensionWidgetType::Button => dialog.widget_clicked(widget_idx),
                ExtensionWidgetType::CheckBox => {
                    let checked = match self.ui_widgets.get(&ui_widget_id) {
                        Some(UiWidget {
                            kind: UiWidgetKind::CheckBox { checked, .. },
                            ..
                        }) => *checked,
                        _ => false,
                    };
                    ext_widget.b_checked = checked;
                    Ok(())
                }
                _ => {
                    intf.msg_dbg("A click event was triggered by a wrong widget");
                    Err(VlcError::Generic(
                        "click event triggered by non-clickable widget".to_string(),
                    ))
                }
            },
            None => Err(VlcError::NoObj),
        };

        if locked_here {
            dialog.sync.unlock_flag();
            self.has_lock = false;
        }

        res
    }

    /// Updates UI check-box state and triggers `TriggerClick`.
    pub fn set_checkbox_and_trigger(
        &mut self,
        intf: &mut QtIntf,
        dialog: &mut ExtensionDialogDescriptor,
        ui_widget_id: WidgetId,
        checked: bool,
    ) -> VlcResult<()> {
        if let Some(UiWidget {
            kind: UiWidgetKind::CheckBox { checked: state, .. },
            ..
        }) = self.ui_widgets.get_mut(&ui_widget_id)
        {
            *state = checked;
        }
        self.trigger_click(intf, dialog, ui_widget_id)
    }

    /// Synchronizes `ExtensionWidget::text` with the UI line-edit text (`SyncInput`).
    pub fn sync_input(
        &mut self,
        dialog: &mut ExtensionDialogDescriptor,
        ui_widget_id: WidgetId,
        new_text: impl Into<String>,
    ) -> VlcResult<()> {
        let new_text = new_text.into();
        if let Some(UiWidget {
            kind: UiWidgetKind::TextInput { text, .. },
            ..
        }) = self.ui_widgets.get_mut(&ui_widget_id)
        {
            *text = new_text;
        }

        let Some(widget_idx) = self.get_widget_mapping(ui_widget_id) else {
            return Err(VlcError::NotFound(format!(
                "no extension widget mapped for UI widget {ui_widget_id}"
            )));
        };

        let mut locked_here = false;
        if !self.has_lock {
            dialog.sync.lock_flag();
            self.has_lock = true;
            locked_here = true;
        }

        let res = match dialog.widgets.get_mut(widget_idx).and_then(|w| w.as_mut()) {
            Some(ext_widget)
                if matches!(
                    ext_widget.widget_type,
                    ExtensionWidgetType::TextField | ExtensionWidgetType::Password
                ) =>
            {
                let current_text = match self.ui_widgets.get(&ui_widget_id) {
                    Some(UiWidget {
                        kind: UiWidgetKind::TextInput { text, .. },
                        ..
                    }) => Some(text.clone()),
                    _ => None,
                };
                ext_widget.text = current_text;
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoObj),
        };

        if locked_here {
            dialog.sync.unlock_flag();
            self.has_lock = false;
        }

        res
    }

    /// Synchronizes `b_selected` in `ExtensionWidget::values` for `Dropdown` and `List` (`SyncSelection`).
    pub fn sync_selection(
        &mut self,
        dialog: &mut ExtensionDialogDescriptor,
        ui_widget_id: WidgetId,
        selected_indices: &[usize],
    ) -> VlcResult<()> {
        let Some(widget_idx) = self.get_widget_mapping(ui_widget_id) else {
            return Err(VlcError::NotFound(format!(
                "no extension widget mapped for UI widget {ui_widget_id}"
            )));
        };

        let mut locked_here = false;
        if !self.has_lock {
            dialog.sync.lock_flag();
            self.has_lock = true;
            locked_here = true;
        }

        let res = match (
            self.ui_widgets.get_mut(&ui_widget_id),
            dialog.widgets.get_mut(widget_idx).and_then(|w| w.as_mut()),
        ) {
            (
                Some(UiWidget {
                    kind:
                        UiWidgetKind::Dropdown {
                            items,
                            current_index,
                            ..
                        },
                    ..
                }),
                Some(ext_widget),
            ) if ext_widget.widget_type == ExtensionWidgetType::Dropdown => {
                *current_index = selected_indices.first().copied().filter(|&i| i < items.len());
                let selected_id = current_index.and_then(|i| items.get(i)).map(|it| it.id);
                let selected_text = current_index
                    .and_then(|i| items.get(i))
                    .map(|it| it.text.clone());

                for val in &mut ext_widget.values {
                    val.b_selected = Some(val.id) == selected_id;
                }
                ext_widget.text = selected_text;
                Ok(())
            }
            (
                Some(UiWidget {
                    kind:
                        UiWidgetKind::List {
                            items,
                            selected_indices: stored_indices,
                            ..
                        },
                    ..
                }),
                Some(ext_widget),
            ) if ext_widget.widget_type == ExtensionWidgetType::List => {
                *stored_indices = selected_indices
                    .iter()
                    .copied()
                    .filter(|&i| i < items.len())
                    .collect();
                let selected_ids: HashSet<i32> = stored_indices
                    .iter()
                    .filter_map(|&i| items.get(i).map(|it| it.id))
                    .collect();

                for val in &mut ext_widget.values {
                    val.b_selected = selected_ids.contains(&val.id);
                }
                Ok(())
            }
            (_, Some(_)) => Err(VlcError::BadVar),
            _ => Err(VlcError::NoObj),
        };

        if locked_here {
            dialog.sync.unlock_flag();
            self.has_lock = false;
        }

        res
    }

    /// Intercepts dialog close events and forwards `EXTENSION_EVENT_CLOSE` (`closeEvent`).
    pub fn close_event(
        &mut self,
        intf: &mut QtIntf,
        dialog: &mut ExtensionDialogDescriptor,
    ) -> VlcResult<()> {
        intf.msg_dbg(format!("Dialog '{}' received a closeEvent", dialog.title));
        self.closed_by_event = true;
        self.visible = false;
        dialog.dialog_closed()
    }

    /// Handles keyboard input such as `Escape` (`keyPressEvent`).
    ///
    /// Returns `true` if the key event was handled by closing the dialog.
    pub fn key_press_event(
        &mut self,
        intf: &mut QtIntf,
        dialog: &mut ExtensionDialogDescriptor,
        key: QtKey,
    ) -> VlcResult<bool> {
        match key {
            QtKey::Escape => {
                self.close_event(intf, dialog)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

impl Drop for ExtensionDialog {
    fn drop(&mut self) {
        self.widget_mapping.clear();
        self.dialog_sync.signal();
    }
}

/// Pure-Rust port of `ExtensionsDialogProvider` (`QObject` subclass in `extensions.hpp`).
///
/// Tracks all active [`ExtensionDialog`] instances and handles create/update/destroy
/// lifecycle transitions driven by extension threads.
#[derive(Debug)]
pub struct ExtensionsDialogProvider {
    dialogs: HashMap<DialogId, ExtensionDialog>,
    pub intf: QtIntf,
    next_dialog_id: DialogId,
}

impl ExtensionsDialogProvider {
    /// Creates a new dialog provider and registers the extension callback on `intf`.
    pub fn new(mut intf: QtIntf) -> Self {
        intf.set_ext_callback(true);
        Self {
            dialogs: HashMap::new(),
            intf,
            next_dialog_id: 1,
        }
    }

    /// Returns the number of currently managed [`ExtensionDialog`] instances.
    pub fn dialog_count(&self) -> usize {
        self.dialogs.len()
    }

    /// Returns an immutable reference to a managed dialog by its [`DialogId`].
    pub fn dialog(&self, id: DialogId) -> Option<&ExtensionDialog> {
        self.dialogs.get(&id)
    }

    /// Returns a mutable reference to a managed dialog by its [`DialogId`].
    pub fn dialog_mut(&mut self, id: DialogId) -> Option<&mut ExtensionDialog> {
        self.dialogs.get_mut(&id)
    }

    /// Creates an [`ExtensionDialog`] for `dialog` and inserts it into `m_dialogs` (`CreateExtDialog`).
    fn create_ext_dialog(&mut self, dialog: &mut ExtensionDialogDescriptor) -> DialogId {
        let id = self.next_dialog_id;
        self.next_dialog_id += 1;
        let ext_dialog = ExtensionDialog::new(id, &mut self.intf, dialog);
        self.dialogs.insert(id, ext_dialog);
        id
    }

    /// Destroys the [`ExtensionDialog`] associated with `dialog` (`DestroyExtDialog`).
    fn destroy_ext_dialog(&mut self, dialog: &mut ExtensionDialogDescriptor) -> VlcResult<()> {
        let Some(id) = dialog.sys_intf_id.take() else {
            return Err(VlcError::Generic("dialog has no UI instance".to_string()));
        };
        if self.dialogs.remove(&id).is_none() {
            return Err(VlcError::Generic(format!(
                "dialog id {id} not tracked by ExtensionsDialogProvider"
            )));
        }
        self.intf
            .msg_dbg(format!("Deleting extension dialog '{}'", dialog.title));
        dialog.sync.signal();
        Ok(())
    }

    /// Creates, updates, or destroys `dialog` based on `b_kill`, `b_hide`, and its widget list (`UpdateExtDialog`).
    pub fn update_ext_dialog(&mut self, dialog: &mut ExtensionDialogDescriptor) -> VlcResult<()> {
        if dialog.b_kill && dialog.sys_intf_id.is_none() {
            // Extension could not be activated properly but tried to create a dialog: ignore.
            return Ok(());
        }

        dialog.sync.lock_flag();
        let result = if !dialog.b_kill {
            let dialog_id = match dialog.sys_intf_id {
                Some(id) if self.dialogs.contains_key(&id) => id,
                _ => self.create_ext_dialog(dialog),
            };

            if let Some(ext_dialog) = self.dialogs.get_mut(&dialog_id) {
                ext_dialog.has_lock = true;
                ext_dialog.update_widgets(&mut self.intf, dialog);
                ext_dialog.has_lock = false;
                ext_dialog.set_visible(!dialog.b_hide);
            }
            Ok(())
        } else {
            self.destroy_ext_dialog(dialog)
        };

        dialog.sync.signal();
        dialog.sync.unlock_flag();
        result
    }
}

impl Default for ExtensionsDialogProvider {
    fn default() -> Self {
        Self::new(QtIntf::new())
    }
}

impl Drop for ExtensionsDialogProvider {
    fn drop(&mut self) {
        self.intf.msg_dbg("ExtensionsDialogProvider is quitting...");
        self.dialogs.clear();
        self.intf.clear_ext_callback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_creates_updates_and_destroys_dialog() {
        let mut provider = ExtensionsDialogProvider::new(QtIntf::new());
        assert!(provider.intf.ext_callback_registered);

        // b_kill before creation is ignored cleanly.
        let mut dead_desc = ExtensionDialogDescriptor::new("Unactivated");
        dead_desc.b_kill = true;
        assert!(provider.update_ext_dialog(&mut dead_desc).is_ok());
        assert_eq!(provider.dialog_count(), 0);

        // Normal creation + visibility toggle.
        let mut desc = ExtensionDialogDescriptor::new("Search Subtitles");
        desc.widgets.push(Some(ExtensionWidget::new(
            ExtensionWidgetType::Label,
            Some("Query:".to_string()),
        )));
        let mut btn = ExtensionWidget::new(ExtensionWidgetType::Button, Some("Go".to_string()));
        btn.row = 1;
        btn.column = 2;
        btn.horiz_span = 2;
        desc.widgets.push(Some(btn));

        provider.update_ext_dialog(&mut desc).unwrap();
        assert_eq!(provider.dialog_count(), 1);
        let dlg_id = desc.sys_intf_id.expect("dialog id assigned");
        let dlg = provider.dialog(dlg_id).unwrap();
        assert!(dlg.visible);
        assert!(!dlg.has_lock);
        assert_eq!(dlg.window_title, "Search Subtitles");
        assert_eq!(dlg.layout.len(), 2);
        assert_eq!(dlg.layout.row_count(), 1);
        assert_eq!(dlg.layout.column_count(), 3);

        // Kill dialog -> removed and condition signaled.
        let prev_signals = desc.sync.signal_count();
        desc.b_kill = true;
        provider.update_ext_dialog(&mut desc).unwrap();
        assert_eq!(provider.dialog_count(), 0);
        assert!(desc.sys_intf_id.is_none());
        assert!(desc.sync.signal_count() > prev_signals);
    }

    #[test]
    fn widget_click_input_and_selection_sync() {
        let mut provider = ExtensionsDialogProvider::new(QtIntf::new());
        let mut desc = ExtensionDialogDescriptor::new("Controls");

        let input = ExtensionWidget::new(ExtensionWidgetType::TextField, Some("init".to_string()));
        let mut dropdown = ExtensionWidget::new(ExtensionWidgetType::Dropdown, Some("Opt B".to_string()));
        dropdown.values = vec![
            ExtensionWidgetValue::new(10, "Opt A"),
            ExtensionWidgetValue::new(20, "Opt B"),
        ];
        let checkbox = ExtensionWidget::new(ExtensionWidgetType::CheckBox, Some("Enable".to_string()));
        let button = ExtensionWidget::new(ExtensionWidgetType::Button, Some("Apply".to_string()));

        desc.widgets = vec![
            Some(input),
            Some(dropdown),
            Some(checkbox),
            Some(button),
        ];
        provider.update_ext_dialog(&mut desc).unwrap();

        let dlg_id = desc.sys_intf_id.unwrap();
        let input_ui_id = desc.widgets[0].as_ref().unwrap().sys_intf_id.unwrap();
        let drop_ui_id = desc.widgets[1].as_ref().unwrap().sys_intf_id.unwrap();
        let chk_ui_id = desc.widgets[2].as_ref().unwrap().sys_intf_id.unwrap();
        let btn_ui_id = desc.widgets[3].as_ref().unwrap().sys_intf_id.unwrap();

        let ExtensionsDialogProvider { dialogs, intf, .. } = &mut provider;
        let dlg = dialogs.get_mut(&dlg_id).unwrap();

        dlg.sync_input(&mut desc, input_ui_id, "updated").unwrap();
        assert_eq!(desc.widgets[0].as_ref().unwrap().text.as_deref(), Some("updated"));

        dlg.sync_selection(&mut desc, drop_ui_id, &[0]).unwrap();
        let drop_desc = desc.widgets[1].as_ref().unwrap();
        assert_eq!(drop_desc.text.as_deref(), Some("Opt A"));
        assert!(drop_desc.values[0].b_selected);
        assert!(!drop_desc.values[1].b_selected);

        dlg.set_checkbox_and_trigger(intf, &mut desc, chk_ui_id, true)
            .unwrap();
        assert!(desc.widgets[2].as_ref().unwrap().b_checked);

        dlg.trigger_click(intf, &mut desc, btn_ui_id).unwrap();
        assert_eq!(
            desc.dispatched_commands.last(),
            Some(&ExtensionDialogCommand {
                dialog_title: "Controls".to_string(),
                event: ExtensionDialogEvent::Click,
                widget_index: Some(3),
            })
        );
    }

    #[test]
    fn widget_update_and_kill_and_escape_close() {
        let mut provider = ExtensionsDialogProvider::new(QtIntf::new());
        let mut desc = ExtensionDialogDescriptor::new("Dynamic");

        let mut spin = ExtensionWidget::new(ExtensionWidgetType::SpinIcon, None);
        spin.spin_loops = -1;
        let mut list = ExtensionWidget::new(ExtensionWidgetType::List, None);
        list.values = vec![
            ExtensionWidgetValue::new(1, "One"),
            ExtensionWidgetValue::new(2, "Two"),
        ];
        desc.widgets = vec![Some(spin), Some(list)];
        provider.update_ext_dialog(&mut desc).unwrap();

        let dlg_id = desc.sys_intf_id.unwrap();
        let list_ui_id = desc.widgets[1].as_ref().unwrap().sys_intf_id.unwrap();

        // Update spin icon to stop and resize to 16x16, and kill the list widget.
        desc.widgets[0].as_mut().unwrap().spin_loops = 0;
        desc.widgets[0].as_mut().unwrap().b_update = true;
        desc.widgets[1].as_mut().unwrap().b_kill = true;
        provider.update_ext_dialog(&mut desc).unwrap();

        assert_eq!(desc.widgets[0].as_ref().unwrap().width, 16);
        assert_eq!(desc.widgets[0].as_ref().unwrap().height, 16);
        assert!(!desc.widgets[0].as_ref().unwrap().b_update);
        assert!(desc.widgets[1].as_ref().unwrap().sys_intf_id.is_none());

        let ExtensionsDialogProvider { dialogs, intf, .. } = &mut provider;
        let dlg = dialogs.get_mut(&dlg_id).unwrap();
        assert!(dlg.get_widget_mapping(list_ui_id).is_none());

        // Non-escape key does not close; Escape closes and sends EXTENSION_EVENT_CLOSE.
        assert!(!dlg.key_press_event(intf, &mut desc, QtKey::Return).unwrap());
        assert!(dlg.key_press_event(intf, &mut desc, QtKey::Escape).unwrap());
        assert!(dlg.is_closed());
        assert!(!dlg.visible);
        assert_eq!(
            desc.dispatched_commands.last(),
            Some(&ExtensionDialogCommand {
                dialog_title: "Dynamic".to_string(),
                event: ExtensionDialogEvent::Close,
                widget_index: None,
            })
        );
    }
}
