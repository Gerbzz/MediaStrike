//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/dialog.c`.
//!
//! Upstream source: `modules/lua/libs/dialog.c` (~1393 LOC)
//! Upstream copyright: Copyright (C) 2009-2010 VideoLAN and authors
//! Upstream author: Jean-Philippe André
//! License provenance: GPL-2.0-or-later (upstream `modules/lua/libs/dialog.c`) /
//! LGPL-2.1-or-later (upstream `include/vlc_extensions.h`, `include/vlc_dialog.h`,
//! and crate license).
//!
//! Provides the `vlc.dialog` Lua extension dialog and widget management API:
//! dialog lifecycle (`create`, `show`, `hide`, `set_title`, `update`, `delete`,
//! `lua_DialogFlush`), widget construction (`add_button`, `add_label`, `add_html`,
//! `add_text_input`, `add_password`, `add_check_box`, `add_dropdown`, `add_list`,
//! `add_image`, `add_spin_icon`, `del_widget`), and widget manipulation
//! (`set_text`, `get_text`, `set_checked`, `get_checked`, `add_value`,
//! `get_value`, `clear`, `get_selection`, `animate`, `stop`).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Registry sentinel key for the extension opaque pointer (`key_opaque = 'A'`).
pub const KEY_OPAQUE: char = 'A';

/// Registry sentinel key for the pending dialog update flag (`key_update = 'B'`).
pub const KEY_UPDATE: char = 'B';

/// Lua metatable name for dialog userdata (`"dialog"`).
pub const DIALOG_METATABLE: &str = "dialog";

/// Lua metatable name for widget userdata (`"widget"`).
pub const WIDGET_METATABLE: &str = "widget";

/// Field name under global `vlc` table storing the active dialog (`"__dialog"`).
pub const DIALOG_GLOBAL_FIELD: &str = "__dialog";

/// Default timeout when waiting for the UI thread to release `sys_intf`.
pub const DEFAULT_UI_TEARDOWN_TIMEOUT: Duration = Duration::from_millis(500);

/// Method table exported on `Dialog` userdata (`vlclua_dialog_reg`).
pub const VLCLUA_DIALOG_REG: &[&str] = &[
    "show",
    "hide",
    "delete",
    "set_title",
    "update",
    "add_button",
    "add_label",
    "add_html",
    "add_text_input",
    "add_password",
    "add_check_box",
    "add_dropdown",
    "add_list",
    "add_image",
    "add_spin_icon",
    "del_widget",
];

/// Method table exported on `Widget` userdata (`vlclua_widget_reg`).
pub const VLCLUA_WIDGET_REG: &[&str] = &[
    "set_text",
    "get_text",
    "set_checked",
    "get_checked",
    "add_value",
    "get_value",
    "clear",
    "get_selection",
    "animate",
    "stop",
];

/// Unique identifier for a widget within a dialog state.
pub type WidgetId = u64;

/// Unique identifier for a dialog instance.
pub type DialogId = u64;

/// Opaque handle representing `void *` pointers stored by extension/UI layers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OpaquePtr(pub u64);

/// Lua argument value abstraction used for varargs grid layout parsing and
/// registry/callback representation without embedding a C Lua VM.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaArg {
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Function(String),
}

impl LuaArg {
    pub fn is_number(&self) -> bool {
        matches!(self, Self::Integer(_) | Self::Number(_))
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Integer(v) => i32::try_from(*v).ok(),
            Self::Number(v) if v.is_finite() => Some(*v as i32),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Extension dialog UI event types (`extension_dialog_event_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEvent {
    /// Click on a widget (`EXTENSION_EVENT_CLICK`, data = widget).
    Click,
    /// Close the dialog (`EXTENSION_EVENT_CLOSE`, no data).
    Close,
}

/// Command sent from UI to the extension dialog owner (`extension_dialog_command_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionDialogCommand {
    pub dialog_id: DialogId,
    pub event: ExtensionDialogEvent,
    pub widget_id: Option<WidgetId>,
}

/// Widget type (`extension_widget_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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

impl ExtensionWidgetType {
    /// Returns `true` if `set_text` / `get_text` are valid for this widget type.
    ///
    /// Matches `vlclua_widget_set_text` and `vlclua_widget_get_text`:
    /// valid for `Label`, `Button`, `Html`, `TextField`, `Password`, `Dropdown`,
    /// and `CheckBox`; invalid for `List`, `Image`, and `SpinIcon`.
    pub const fn supports_text(self) -> bool {
        matches!(
            self,
            Self::Label
                | Self::Button
                | Self::Html
                | Self::TextField
                | Self::Password
                | Self::Dropdown
                | Self::CheckBox
        )
    }

    /// Returns `true` if `add_value` / `clear` are valid for this widget type.
    pub const fn supports_values(self) -> bool {
        matches!(self, Self::Dropdown | Self::List)
    }
}

/// An item in a drop-down or list widget (`struct extension_widget_value_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidgetValue {
    pub id: i64,
    pub text: String,
    pub selected: bool,
}

/// Optional grid positioning and size hints for widget creation.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct WidgetLayout {
    pub col: i32,
    pub row: i32,
    pub col_span: i32,
    pub row_span: i32,
    pub width: i32,
    pub height: i32,
}

impl WidgetLayout {
    /// Parses optional trailing Lua arguments `(col, row, col_span, row_span, width, height)`.
    ///
    /// Mirrors `vlclua_create_widget_inner`: stops at the first non-numeric argument
    /// (`goto end_of_args`) and leaves all subsequent fields at `0`.
    pub fn from_lua_args(args: &[LuaArg]) -> Self {
        let mut layout = Self::default();
        let Some(col) = args.first().and_then(LuaArg::as_i32) else {
            return layout;
        };
        layout.col = col;

        let Some(row) = args.get(1).and_then(LuaArg::as_i32) else {
            return layout;
        };
        layout.row = row;

        let Some(col_span) = args.get(2).and_then(LuaArg::as_i32) else {
            return layout;
        };
        layout.col_span = col_span;

        let Some(row_span) = args.get(3).and_then(LuaArg::as_i32) else {
            return layout;
        };
        layout.row_span = row_span;

        let Some(width) = args.get(4).and_then(LuaArg::as_i32) else {
            return layout;
        };
        layout.width = width;

        if let Some(height) = args.get(5).and_then(LuaArg::as_i32) {
            layout.height = height;
        }
        layout
    }
}

/// Widget descriptor (`struct extension_widget_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidget {
    pub id: WidgetId,
    pub widget_type: ExtensionWidgetType,
    pub text: Option<String>,
    pub values: Vec<ExtensionWidgetValue>,
    pub checked: bool,
    pub row: i32,
    pub column: i32,
    pub horiz_span: i32,
    pub vert_span: i32,
    pub width: i32,
    pub height: i32,
    pub hide: bool,
    pub spin_loops: i32,
    pub kill: bool,
    pub update: bool,
    pub sys: Option<OpaquePtr>,
    pub sys_intf: Option<OpaquePtr>,
}

impl ExtensionWidget {
    fn new(id: WidgetId, widget_type: ExtensionWidgetType, text: Option<String>) -> Self {
        Self {
            id,
            widget_type,
            text,
            values: Vec::new(),
            checked: false,
            row: 0,
            column: 0,
            horiz_span: 0,
            vert_span: 0,
            width: 0,
            height: 0,
            hide: false,
            spin_loops: 0,
            kill: false,
            update: false,
            sys: None,
            sys_intf: None,
        }
    }

    fn apply_layout(&mut self, layout: WidgetLayout) {
        self.column = layout.col;
        self.row = layout.row;
        self.horiz_span = layout.col_span;
        self.vert_span = layout.row_span;
        self.width = layout.width;
        self.height = layout.height;
    }
}

/// Inner mutable state protected by `ExtensionDialog::lock` and `ExtensionDialog::cond`.
#[derive(Debug)]
pub struct ExtensionDialogInner {
    pub id: DialogId,
    pub owner_name: String,
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub widgets: Vec<ExtensionWidget>,
    pub hide: bool,
    pub kill: bool,
    pub sys: Option<OpaquePtr>,
    pub sys_intf: Option<OpaquePtr>,
}

/// Thread-safe extension dialog descriptor (`struct extension_dialog_t`).
#[derive(Debug)]
pub struct ExtensionDialog {
    pub lock: Mutex<ExtensionDialogInner>,
    pub cond: Condvar,
}

impl ExtensionDialog {
    pub fn new(id: DialogId, owner_name: impl Into<String>, title: impl Into<String>, sys: Option<OpaquePtr>) -> Self {
        Self {
            lock: Mutex::new(ExtensionDialogInner {
                id,
                owner_name: owner_name.into(),
                title: title.into(),
                width: 0,
                height: 0,
                widgets: Vec::new(),
                hide: false,
                kill: false,
                sys,
                sys_intf: None,
            }),
            cond: Condvar::new(),
        }
    }

    /// Signals `cond` after UI clears `sys_intf` on the dialog or a widget.
    pub fn notify_ui_done(&self) {
        self.cond.notify_all();
    }
}

/// Opaque userdata reference held by Lua for a `Dialog` (`extension_dialog_t **`).
#[derive(Debug, Clone)]
pub struct DialogHandle {
    pub dialog: Option<Arc<ExtensionDialog>>,
}

impl DialogHandle {
    fn require_dialog(&self) -> VlcResult<&Arc<ExtensionDialog>> {
        self.dialog
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("Can't get pointer to dialog".to_string()))
    }
}

/// Opaque userdata reference held by Lua for a `Widget` (`extension_widget_t **`).
#[derive(Debug, Clone)]
pub struct WidgetHandle {
    inner: Option<(Arc<ExtensionDialog>, WidgetId)>,
}

impl WidgetHandle {
    fn require_widget(&self) -> VlcResult<(&Arc<ExtensionDialog>, WidgetId)> {
        self.inner
            .as_ref()
            .map(|(dlg, id)| (dlg, *id))
            .ok_or_else(|| VlcError::InvalidArg("Can't get pointer to widget".to_string()))
    }
}

/// Host bridge implementing `vlc_ext_dialog_update` and diagnostic logging (`msg_Dbg`).
pub trait DialogHost {
    /// Corresponds to `vlc_ext_dialog_update(p_mgr, p_dlg)`.
    fn ext_dialog_update(&mut self, dialog: &Arc<ExtensionDialog>) -> VlcResult<()>;

    /// Optional debug message hook (`msg_Dbg`).
    fn log_debug(&mut self, _message: &str) {}
}

/// Default no-op host that immediately clears `sys_intf` on killed dialogs/widgets.
#[derive(Debug, Default)]
pub struct NoopDialogHost {
    pub update_count: usize,
    pub logs: Vec<String>,
}

impl DialogHost for NoopDialogHost {
    fn ext_dialog_update(&mut self, dialog: &Arc<ExtensionDialog>) -> VlcResult<()> {
        self.update_count += 1;
        if let Ok(mut guard) = dialog.lock.lock() {
            if guard.kill {
                guard.sys_intf = None;
            }
            for w in &mut guard.widgets {
                if w.kill {
                    w.sys_intf = None;
                }
            }
            dialog.cond.notify_all();
        }
        Ok(())
    }

    fn log_debug(&mut self, message: &str) {
        self.logs.push(message.to_string());
    }
}

/// Per-`lua_State` state initialized by `luaopen_dialog`.
///
/// Tracks the Lua registry entries (`key_opaque`, `key_update`, button callbacks),
/// global `vlc.__dialog`, and ID allocation.
#[derive(Debug)]
pub struct LuaDialogState {
    owner_name: String,
    opaque: Option<OpaquePtr>,
    dialog_update: bool,
    active_dialog: Option<Arc<ExtensionDialog>>,
    button_callbacks: HashMap<WidgetId, String>,
    next_dialog_id: DialogId,
    next_widget_id: WidgetId,
    teardown_timeout: Duration,
}

impl LuaDialogState {
    /// Equivalent to `luaopen_dialog(L, opaque)`.
    pub fn luaopen_dialog(owner_name: impl Into<String>, opaque: Option<OpaquePtr>) -> Self {
        Self {
            owner_name: owner_name.into(),
            opaque,
            dialog_update: false,
            active_dialog: None,
            button_callbacks: HashMap::new(),
            next_dialog_id: 1,
            next_widget_id: 1,
            teardown_timeout: DEFAULT_UI_TEARDOWN_TIMEOUT,
        }
    }

    /// Overrides the timeout used when waiting for the UI thread to acknowledge
    /// `dialog:delete()` or `dialog:del_widget()`.
    pub fn set_teardown_timeout(&mut self, timeout: Duration) {
        self.teardown_timeout = timeout;
    }

    /// Returns the opaque pointer stored under `KEY_OPAQUE`.
    pub fn opaque(&self) -> Option<OpaquePtr> {
        self.opaque
    }

    /// Equivalent to `lua_SetDialogUpdate(L, flag)`.
    pub fn set_dialog_update(&mut self, flag: bool) {
        self.dialog_update = flag;
    }

    /// Equivalent to `lua_GetDialogUpdate(L)`.
    pub fn get_dialog_update(&self) -> bool {
        self.dialog_update
    }

    /// Returns the registered button callback name/key if present.
    pub fn button_callback(&self, widget_id: WidgetId) -> Option<&str> {
        self.button_callbacks.get(&widget_id).map(String::as_str)
    }

    /// Returns the active dialog (`vlc.__dialog`), if one exists.
    pub fn active_dialog(&self) -> Option<&Arc<ExtensionDialog>> {
        self.active_dialog.as_ref()
    }

    /// Equivalent to `vlclua_dialog_create(L)` (`vlc.dialog(title)`).
    pub fn dialog_create(&mut self, title: &str, host: &mut dyn DialogHost) -> VlcResult<DialogHandle> {
        if self.active_dialog.is_some() {
            return Err(VlcError::Generic(
                "Only one dialog allowed per extension!".to_string(),
            ));
        }

        let id = self.next_dialog_id;
        self.next_dialog_id += 1;

        let dlg = Arc::new(ExtensionDialog::new(
            id,
            self.owner_name.clone(),
            title,
            self.opaque,
        ));
        self.active_dialog = Some(Arc::clone(&dlg));
        host.log_debug(&format!("Creating dialog '{title}'"));
        self.set_dialog_update(false);

        Ok(DialogHandle { dialog: Some(dlg) })
    }

    /// Equivalent to `vlclua_dialog_delete(L)` (`Dialog:delete()`).
    pub fn dialog_delete(
        &mut self,
        handle: &mut DialogHandle,
        host: &mut dyn DialogHost,
    ) -> VlcResult<()> {
        let dlg = handle
            .dialog
            .take()
            .ok_or_else(|| VlcError::InvalidArg("Can't get pointer to dialog".to_string()))?;

        // Remove private __dialog field.
        self.active_dialog = None;

        {
            let mut guard = dlg
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
            if guard.kill {
                return Err(VlcError::Generic("Dialog already killed".to_string()));
            }
            host.log_debug(&format!("Deleting dialog '{}'", guard.title));
            guard.kill = true;
        }

        self.set_dialog_update(false);
        host.ext_dialog_update(&dlg)?;

        host.log_debug("Waiting for the dialog to be deleted...");
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;

        let deadline = Instant::now() + self.teardown_timeout;
        while guard.sys_intf.is_some() {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (new_guard, wait_res) = dlg
                .cond
                .wait_timeout(guard, deadline - now)
                .map_err(|_| VlcError::Generic("Dialog condvar poisoned".to_string()))?;
            guard = new_guard;
            if wait_res.timed_out() && guard.sys_intf.is_some() {
                return Err(VlcError::Timeout);
            }
        }

        // Destroy widgets and clear registry callbacks.
        for widget in guard.widgets.drain(..) {
            if widget.widget_type == ExtensionWidgetType::Button {
                self.button_callbacks.remove(&widget.id);
            }
        }
        guard.title.clear();

        Ok(())
    }

    /// Equivalent to `vlclua_dialog_show(L)` (`Dialog:show()`).
    pub fn dialog_show(&mut self, handle: &DialogHandle) -> VlcResult<()> {
        let dlg = handle.require_dialog()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        guard.hide = false;
        drop(guard);
        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_dialog_hide(L)` (`Dialog:hide()`).
    pub fn dialog_hide(&mut self, handle: &DialogHandle) -> VlcResult<()> {
        let dlg = handle.require_dialog()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        guard.hide = true;
        drop(guard);
        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_dialog_set_title(L)` (`Dialog:set_title(title)`).
    pub fn dialog_set_title(&mut self, handle: &DialogHandle, title: &str) -> VlcResult<()> {
        let dlg = handle.require_dialog()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        guard.title = title.to_string();
        drop(guard);
        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_dialog_update(L)` (`Dialog:update()`).
    pub fn dialog_update(
        &mut self,
        handle: &DialogHandle,
        host: &mut dyn DialogHost,
    ) -> VlcResult<()> {
        let dlg = handle.require_dialog()?;
        host.ext_dialog_update(dlg)?;
        self.set_dialog_update(false);
        Ok(())
    }

    /// Equivalent to `lua_DialogFlush(L)`.
    ///
    /// Returns `Ok(true)` if an update was flushed, `Ok(false)` if there was no
    /// active dialog or no pending update.
    pub fn dialog_flush(&mut self, host: &mut dyn DialogHost) -> VlcResult<bool> {
        let Some(dlg) = self.active_dialog.clone() else {
            return Ok(false);
        };
        if self.get_dialog_update() {
            host.ext_dialog_update(&dlg)?;
            self.set_dialog_update(false);
            return Ok(true);
        }
        Ok(false)
    }

    /// Equivalent to `vlclua_dialog_add_button(L)` (`Dialog:add_button(text, func, ...)`).
    pub fn dialog_add_button(
        &mut self,
        handle: &DialogHandle,
        text: &str,
        callback_name: &str,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        self.button_callbacks.insert(id, callback_name.to_string());

        let widget = ExtensionWidget::new(id, ExtensionWidgetType::Button, Some(text.to_string()));
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_label(L)` (`Dialog:add_label(text, ...)`).
    pub fn dialog_add_label(
        &mut self,
        handle: &DialogHandle,
        text: &str,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, ExtensionWidgetType::Label, Some(text.to_string()));
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_text_inner(L, i_type)`.
    fn dialog_add_text_inner(
        &mut self,
        handle: &DialogHandle,
        widget_type: ExtensionWidgetType,
        text: Option<&str>,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, widget_type, text.map(ToString::to_string));
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_text_input(L)` (`Dialog:add_text_input(text, ...)`).
    pub fn dialog_add_text_input(
        &mut self,
        handle: &DialogHandle,
        text: Option<&str>,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        self.dialog_add_text_inner(handle, ExtensionWidgetType::TextField, text, layout)
    }

    /// Equivalent to `vlclua_dialog_add_password(L)` (`Dialog:add_password(text, ...)`).
    pub fn dialog_add_password(
        &mut self,
        handle: &DialogHandle,
        text: Option<&str>,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        self.dialog_add_text_inner(handle, ExtensionWidgetType::Password, text, layout)
    }

    /// Equivalent to `vlclua_dialog_add_html(L)` (`Dialog:add_html(text, ...)`).
    pub fn dialog_add_html(
        &mut self,
        handle: &DialogHandle,
        text: Option<&str>,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        self.dialog_add_text_inner(handle, ExtensionWidgetType::Html, text, layout)
    }

    /// Equivalent to `vlclua_dialog_add_check_box(L)` (`Dialog:add_check_box(text, checked, ...)`).
    pub fn dialog_add_check_box(
        &mut self,
        handle: &DialogHandle,
        text: &str,
        checked: bool,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let mut widget =
            ExtensionWidget::new(id, ExtensionWidgetType::CheckBox, Some(text.to_string()));
        widget.checked = checked;
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_dropdown(L)` (`Dialog:add_dropdown(...)`).
    pub fn dialog_add_dropdown(
        &mut self,
        handle: &DialogHandle,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, ExtensionWidgetType::Dropdown, None);
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_list(L)` (`Dialog:add_list(...)`).
    pub fn dialog_add_list(
        &mut self,
        handle: &DialogHandle,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, ExtensionWidgetType::List, None);
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_image(L)` (`Dialog:add_image(path, ...)`).
    pub fn dialog_add_image(
        &mut self,
        handle: &DialogHandle,
        path: &str,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, ExtensionWidgetType::Image, Some(path.to_string()));
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_dialog_add_spin_icon(L)` (`Dialog:add_spin_icon(...)`).
    ///
    /// Note: Upstream C validates `lua_isstring(L, 2)` and stores neither the
    /// string nor parses `i_args = 1` (it passes `i_args = 0` to
    /// `vlclua_create_widget_inner`). Here we accept the `iterations` parameter
    /// per the Lua doc comment and apply the provided `WidgetLayout`.
    pub fn dialog_add_spin_icon(
        &mut self,
        handle: &DialogHandle,
        _iterations: &str,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let id = self.next_widget_id;
        self.next_widget_id += 1;
        let widget = ExtensionWidget::new(id, ExtensionWidgetType::SpinIcon, None);
        self.create_widget_inner(handle, widget, layout)
    }

    /// Equivalent to `vlclua_create_widget_inner(L, i_args, p_widget)`.
    fn create_widget_inner(
        &mut self,
        handle: &DialogHandle,
        mut widget: ExtensionWidget,
        layout: WidgetLayout,
    ) -> VlcResult<WidgetHandle> {
        let dlg = Arc::clone(handle.require_dialog()?);
        let widget_id = widget.id;
        widget.apply_layout(layout);

        {
            let mut guard = dlg
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
            add_widget(&mut guard, widget);
        }

        self.set_dialog_update(true);

        Ok(WidgetHandle {
            inner: Some((dlg, widget_id)),
        })
    }

    /// Equivalent to `vlclua_dialog_delete_widget(L)` (`Dialog:del_widget(widget)`).
    pub fn dialog_delete_widget(
        &mut self,
        dlg_handle: &DialogHandle,
        widget_handle: &mut WidgetHandle,
        host: &mut dyn DialogHost,
    ) -> VlcResult<()> {
        let dlg = dlg_handle.require_dialog()?;
        let (widget_dlg, widget_id) = widget_handle
            .inner
            .take()
            .ok_or_else(|| VlcError::InvalidArg("Can't get pointer to widget".to_string()))?;

        if !Arc::ptr_eq(dlg, &widget_dlg) {
            return Err(VlcError::InvalidArg(
                "Widget does not belong to this dialog".to_string(),
            ));
        }

        let is_button = {
            let mut guard = dlg
                .lock
                .lock()
                .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
            let w = find_widget_mut(&mut guard, widget_id).ok_or_else(|| {
                VlcError::Generic("Could not remove widget from list".to_string())
            })?;
            let is_button = w.widget_type == ExtensionWidgetType::Button;
            w.kill = true;
            is_button
        };

        if is_button {
            self.button_callbacks.remove(&widget_id);
        }

        self.set_dialog_update(false);
        host.ext_dialog_update(dlg).map_err(|_| {
            VlcError::Generic("Could not delete widget".to_string())
        })?;

        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;

        let deadline = Instant::now() + self.teardown_timeout;
        loop {
            let still_attached = find_widget(&guard, widget_id)
                .map(|w| w.sys_intf.is_some())
                .unwrap_or(false);
            if !still_attached || guard.kill || guard.sys_intf.is_none() {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (new_guard, wait_res) = dlg
                .cond
                .wait_timeout(guard, deadline - now)
                .map_err(|_| VlcError::Generic("Dialog condvar poisoned".to_string()))?;
            guard = new_guard;
            if wait_res.timed_out() {
                let attached_after = find_widget(&guard, widget_id)
                    .map(|w| w.sys_intf.is_some())
                    .unwrap_or(false);
                if attached_after && !guard.kill && guard.sys_intf.is_some() {
                    return Err(VlcError::Timeout);
                }
            }
        }

        delete_widget(&mut guard, widget_id)
    }

    /// Equivalent to `vlclua_widget_set_text(L)` (`Widget:set_text(text)`).
    pub fn widget_set_text(&mut self, handle: &WidgetHandle, text: &str) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if !widget.widget_type.supports_text() {
            return Err(VlcError::InvalidArg(
                "method set_text not valid for this widget".to_string(),
            ));
        }

        widget.update = true;
        widget.text = Some(text.to_string());
        drop(guard);

        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_widget_get_text(L)` (`Widget:get_text()`).
    pub fn widget_get_text(&self, handle: &WidgetHandle) -> VlcResult<Option<String>> {
        let (dlg, widget_id) = handle.require_widget()?;
        let guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget(&guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if !widget.widget_type.supports_text() {
            return Err(VlcError::InvalidArg(
                "method get_text not valid for this widget".to_string(),
            ));
        }

        Ok(widget.text.clone())
    }

    /// Equivalent to `vlclua_widget_get_checked(L)` (`Widget:get_checked()`).
    pub fn widget_get_checked(&self, handle: &WidgetHandle) -> VlcResult<bool> {
        let (dlg, widget_id) = handle.require_widget()?;
        let guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget(&guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::CheckBox {
            return Err(VlcError::InvalidArg(
                "method get_checked not valid for this widget".to_string(),
            ));
        }

        Ok(widget.checked)
    }

    /// Equivalent to `vlclua_widget_set_checked(L)` (`Widget:set_checked(checked)`).
    pub fn widget_set_checked(&mut self, handle: &WidgetHandle, checked: bool) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::CheckBox {
            return Err(VlcError::InvalidArg(
                "method set_checked not valid for this widget".to_string(),
            ));
        }

        let old_check = widget.checked;
        widget.checked = checked;
        if old_check != checked {
            widget.update = true;
            drop(guard);
            self.set_dialog_update(true);
        }

        Ok(())
    }

    /// Equivalent to `vlclua_widget_add_value(L)` (`Widget:add_value(text, id = 0)`).
    pub fn widget_add_value(
        &mut self,
        handle: &WidgetHandle,
        text: &str,
        id: i64,
    ) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if !widget.widget_type.supports_values() {
            return Err(VlcError::InvalidArg(
                "method add_value not valid for this widget".to_string(),
            ));
        }

        let selected =
            widget.values.is_empty() && widget.widget_type == ExtensionWidgetType::Dropdown;
        widget.values.push(ExtensionWidgetValue {
            id,
            text: text.to_string(),
            selected,
        });
        widget.update = true;
        drop(guard);

        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_widget_get_value(L)` (`Widget:get_value()`).
    ///
    /// Returns `(-1, None)` if no item is selected, matching the C Lua API.
    pub fn widget_get_value(&self, handle: &WidgetHandle) -> VlcResult<(i64, Option<String>)> {
        let (dlg, widget_id) = handle.require_widget()?;
        let guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget(&guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::Dropdown {
            return Err(VlcError::InvalidArg(
                "method get_value not valid for this widget".to_string(),
            ));
        }

        for val in &widget.values {
            if val.selected {
                return Ok((val.id, Some(val.text.clone())));
            }
        }

        Ok((-1, None))
    }

    /// Equivalent to `vlclua_widget_clear(L)` (`Widget:clear()`).
    pub fn widget_clear(&mut self, handle: &WidgetHandle) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if !widget.widget_type.supports_values() {
            return Err(VlcError::InvalidArg(
                "method clear not valid for this widget".to_string(),
            ));
        }

        widget.values.clear();
        widget.update = true;
        drop(guard);

        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_widget_get_selection(L)` (`Widget:get_selection()`).
    ///
    /// Returns a map from selected item `id` to item `text`.
    pub fn widget_get_selection(&self, handle: &WidgetHandle) -> VlcResult<BTreeMap<i64, String>> {
        let (dlg, widget_id) = handle.require_widget()?;
        let guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget(&guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::List {
            return Err(VlcError::InvalidArg(
                "method get_selection not valid for this widget".to_string(),
            ));
        }

        let mut selection = BTreeMap::new();
        for val in &widget.values {
            if val.selected {
                selection.insert(val.id, val.text.clone());
            }
        }
        Ok(selection)
    }

    /// Equivalent to `vlclua_widget_animate(L)` (`Widget:animate([loops])`).
    ///
    /// When `loops` is `None`, defaults to `-1` (infinite).
    pub fn widget_animate(&mut self, handle: &WidgetHandle, loops: Option<i32>) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::SpinIcon {
            return Err(VlcError::InvalidArg(
                "method animate not valid for this widget".to_string(),
            ));
        }

        widget.spin_loops = loops.unwrap_or(-1);
        widget.update = true;
        drop(guard);

        self.set_dialog_update(true);
        Ok(())
    }

    /// Equivalent to `vlclua_widget_stop(L)` (`Widget:stop()`).
    pub fn widget_stop(&mut self, handle: &WidgetHandle) -> VlcResult<()> {
        let (dlg, widget_id) = handle.require_widget()?;
        let mut guard = dlg
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("Dialog lock poisoned".to_string()))?;
        let widget = find_widget_mut(&mut guard, widget_id)
            .ok_or_else(|| VlcError::NotFound("Widget not found".to_string()))?;

        if widget.widget_type != ExtensionWidgetType::SpinIcon {
            return Err(VlcError::InvalidArg(
                "method stop not valid for this widget".to_string(),
            ));
        }

        let needs_update = widget.spin_loops != 0;
        widget.spin_loops = 0;
        if needs_update {
            widget.update = true;
            drop(guard);
            self.set_dialog_update(true);
        }

        Ok(())
    }
}

/// Helper matching C `AddWidget(extension_dialog_t *, extension_widget_t *)`.
pub fn add_widget(dialog: &mut ExtensionDialogInner, widget: ExtensionWidget) {
    dialog.widgets.push(widget);
}

/// Helper matching C `DeleteWidget(extension_dialog_t *, extension_widget_t *)`.
pub fn delete_widget(dialog: &mut ExtensionDialogInner, widget_id: WidgetId) -> VlcResult<()> {
    let Some(pos) = dialog.widgets.iter().position(|w| w.id == widget_id) else {
        return Err(VlcError::Generic("Could not remove widget from list".to_string()));
    };
    dialog.widgets.remove(pos);
    Ok(())
}

fn find_widget(dialog: &ExtensionDialogInner, widget_id: WidgetId) -> Option<&ExtensionWidget> {
    dialog.widgets.iter().find(|w| w.id == widget_id)
}

fn find_widget_mut(
    dialog: &mut ExtensionDialogInner,
    widget_id: WidgetId,
) -> Option<&mut ExtensionWidget> {
    dialog.widgets.iter_mut().find(|w| w.id == widget_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_lifecycle_single_instance_and_flush() {
        let mut host = NoopDialogHost::default();
        let mut lua = LuaDialogState::luaopen_dialog("ext_test", Some(OpaquePtr(42)));
        assert_eq!(lua.opaque(), Some(OpaquePtr(42)));
        assert!(!lua.get_dialog_update());
        assert!(!lua.dialog_flush(&mut host).unwrap());

        let mut dlg = lua.dialog_create("Preferences", &mut host).unwrap();
        assert!(lua.dialog_create("Second", &mut host).is_err());

        lua.dialog_set_title(&dlg, "New Title").unwrap();
        assert!(lua.get_dialog_update());
        lua.dialog_hide(&dlg).unwrap();
        lua.dialog_show(&dlg).unwrap();

        {
            let guard = dlg.require_dialog().unwrap().lock.lock().unwrap();
            assert_eq!(guard.title, "New Title");
            assert!(!guard.hide);
            assert_eq!(guard.sys, Some(OpaquePtr(42)));
        }

        assert!(lua.dialog_flush(&mut host).unwrap());
        assert!(!lua.get_dialog_update());
        assert_eq!(host.update_count, 1);

        lua.dialog_update(&dlg, &mut host).unwrap();
        assert_eq!(host.update_count, 2);

        lua.dialog_delete(&mut dlg, &mut host).unwrap();
        assert!(lua.active_dialog().is_none());
        assert!(lua.dialog_show(&dlg).is_err());
    }

    #[test]
    fn widget_layout_parsing_and_type_checks() {
        let layout = WidgetLayout::from_lua_args(&[
            LuaArg::Integer(2),
            LuaArg::Integer(3),
            LuaArg::Integer(4),
            LuaArg::String("not-a-number".to_string()),
            LuaArg::Integer(100),
        ]);
        assert_eq!(
            layout,
            WidgetLayout {
                col: 2,
                row: 3,
                col_span: 4,
                row_span: 0,
                width: 0,
                height: 0,
            }
        );

        let mut host = NoopDialogHost::default();
        let mut lua = LuaDialogState::luaopen_dialog("ext_widgets", None);
        let dlg = lua.dialog_create("Widgets", &mut host).unwrap();

        let lbl = lua.dialog_add_label(&dlg, "Hello", layout).unwrap();
        assert_eq!(lua.widget_get_text(&lbl).unwrap().as_deref(), Some("Hello"));
        lua.widget_set_text(&lbl, "World").unwrap();
        assert_eq!(lua.widget_get_text(&lbl).unwrap().as_deref(), Some("World"));

        let cb = lua
            .dialog_add_check_box(&dlg, "Enable", true, WidgetLayout::default())
            .unwrap();
        assert!(lua.widget_get_checked(&cb).unwrap());
        lua.set_dialog_update(false);
        // Setting identical state must not mark dialog dirty.
        lua.widget_set_checked(&cb, true).unwrap();
        assert!(!lua.get_dialog_update());
        lua.widget_set_checked(&cb, false).unwrap();
        assert!(lua.get_dialog_update());

        let img = lua
            .dialog_add_image(&dlg, "/tmp/icon.png", WidgetLayout::default())
            .unwrap();
        assert!(lua.widget_set_text(&img, "nope").is_err());
        assert!(lua.widget_get_text(&img).is_err());
        assert!(lua.widget_get_checked(&lbl).is_err());

        let spin = lua
            .dialog_add_spin_icon(&dlg, "-1", WidgetLayout::default())
            .unwrap();
        lua.set_dialog_update(false);
        // Stop when spin_loops == 0 does not mark dirty.
        lua.widget_stop(&spin).unwrap();
        assert!(!lua.get_dialog_update());
        lua.widget_animate(&spin, None).unwrap();
        assert!(lua.get_dialog_update());
        lua.set_dialog_update(false);
        lua.widget_stop(&spin).unwrap();
        assert!(lua.get_dialog_update());
    }

    #[test]
    fn dropdown_and_list_selection_behavior() {
        let mut host = NoopDialogHost::default();
        let mut lua = LuaDialogState::luaopen_dialog("ext_lists", None);
        let dlg = lua.dialog_create("Lists", &mut host).unwrap();

        let dd = lua
            .dialog_add_dropdown(&dlg, WidgetLayout::default())
            .unwrap();
        assert_eq!(lua.widget_get_value(&dd).unwrap(), (-1, None));

        lua.widget_add_value(&dd, "First", 10).unwrap();
        lua.widget_add_value(&dd, "Second", 20).unwrap();
        // Dropdown auto-selects its first item.
        assert_eq!(
            lua.widget_get_value(&dd).unwrap(),
            (10, Some("First".to_string()))
        );
        lua.widget_clear(&dd).unwrap();
        assert_eq!(lua.widget_get_value(&dd).unwrap(), (-1, None));

        let list = lua.dialog_add_list(&dlg, WidgetLayout::default()).unwrap();
        lua.widget_add_value(&list, "Alpha", 1).unwrap();
        lua.widget_add_value(&list, "Beta", 2).unwrap();
        assert!(lua.widget_get_selection(&list).unwrap().is_empty());

        // Simulate UI selecting items in the list.
        {
            let mut guard = dlg.require_dialog().unwrap().lock.lock().unwrap();
            let w = find_widget_mut(&mut guard, list.require_widget().unwrap().1).unwrap();
            w.values[0].selected = true;
            w.values[1].selected = true;
        }
        let sel = lua.widget_get_selection(&list).unwrap();
        assert_eq!(sel.get(&1).map(String::as_str), Some("Alpha"));
        assert_eq!(sel.get(&2).map(String::as_str), Some("Beta"));
    }

    #[test]
    fn del_widget_cleans_button_registry_and_invalidates_handle() {
        let mut host = NoopDialogHost::default();
        let mut lua = LuaDialogState::luaopen_dialog("ext_del", None);
        let mut dlg = lua.dialog_create("Delete Widget", &mut host).unwrap();

        let mut btn = lua
            .dialog_add_button(&dlg, "Run", "on_run", WidgetLayout::default())
            .unwrap();
        let btn_id = btn.require_widget().unwrap().1;
        assert_eq!(lua.button_callback(btn_id), Some("on_run"));

        // Attach a simulated UI pointer and rely on NoopDialogHost to clear it on update.
        {
            let mut guard = dlg.require_dialog().unwrap().lock.lock().unwrap();
            guard.sys_intf = Some(OpaquePtr(99));
            let w = find_widget_mut(&mut guard, btn_id).unwrap();
            w.sys_intf = Some(OpaquePtr(100));
        }

        lua.dialog_delete_widget(&dlg, &mut btn, &mut host).unwrap();
        assert_eq!(lua.button_callback(btn_id), None);
        assert!(lua.widget_set_text(&btn, "stale").is_err());

        {
            let guard = dlg.require_dialog().unwrap().lock.lock().unwrap();
            assert!(guard.widgets.is_empty());
        }

        lua.dialog_delete(&mut dlg, &mut host).unwrap();
    }
}
