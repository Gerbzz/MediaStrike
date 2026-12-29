//! Pure-Rust port of `videolan/vlc` [`include/vlc_extensions.h`].
//!
//! Upstream provenance:
//! - File: `include/vlc_extensions.h` ("Extensions (meta data, web information, ...)")
//! - Copyright (C) 2009-2010 VideoLAN and authors (Jean-Philippe André)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Spin-loop sentinel for [`ExtensionWidget::spin_loops`] meaning infinite animation.
pub const EXTENSION_SPIN_INFINITE: i32 = -1;

/// Spin-loop sentinel for [`ExtensionWidget::spin_loops`] meaning stop animation.
pub const EXTENSION_SPIN_STOP: i32 = 0;

/// Opaque extension/manager private state handle (`void *p_sys`).
pub type ExtensionSysData = Arc<dyn Any + Send + Sync>;

/// Lightweight logger callback sink mirroring `struct vlc_logger *`.
pub type ExtensionLogger = Arc<dyn Fn(&str) + Send + Sync>;

/// Lightweight representation of an input item passed to [`ExtensionControlCode::SetInput`]
/// (`input_item_t *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionInputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl ExtensionInputItem {
    /// Creates a new extension input item descriptor with unknown duration.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Menu entry returned by [`ExtensionsManagerOperations::get_menu`]
/// (combining the parallel `char ***` and `uint16_t **` outputs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionMenuEntry {
    pub id: u16,
    pub title: String,
}

impl ExtensionMenuEntry {
    pub fn new(id: u16, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
        }
    }
}

/// Extension descriptor: name, title, author, icon, and runtime metadata (`extension_t`).
///
/// Metadata fields marked `(ro)` in upstream C are intended as read-only for the GUI.
#[derive(Clone)]
pub struct Extension {
    /// Reserved for the extensions manager module (`p_sys`).
    pub sys: Option<ExtensionSysData>,
    /// Logger sink associated with this extension (`logger`).
    pub logger: Option<ExtensionLogger>,
    /// Real name of the extension (`psz_name`, read-only for GUI).
    pub name: String,
    /// Display title (`psz_title`, read-only for GUI).
    pub title: String,
    /// Author of the extension (`psz_author`, read-only for GUI).
    pub author: Option<String>,
    /// Version string (`psz_version`, read-only for GUI).
    pub version: Option<String>,
    /// Official URL (`psz_url`, read-only for GUI).
    pub url: Option<String>,
    /// Full description (`psz_description`, read-only for GUI).
    pub description: Option<String>,
    /// Short one-line description (`psz_shortdescription`, read-only for GUI).
    pub short_description: Option<String>,
    /// Embedded icon bytes (`p_icondata` / `i_icondata_size`, read-only for GUI).
    pub icon_data: Vec<u8>,
}

impl fmt::Debug for Extension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Extension")
            .field("name", &self.name)
            .field("title", &self.title)
            .field("author", &self.author)
            .field("version", &self.version)
            .field("url", &self.url)
            .field("short_description", &self.short_description)
            .field("icon_data_len", &self.icon_data.len())
            .field("has_sys", &self.sys.is_some())
            .field("has_logger", &self.logger.is_some())
            .finish()
    }
}

impl Extension {
    /// Creates a new extension descriptor with the given internal name and display title.
    pub fn new(name: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            sys: None,
            logger: None,
            name: name.into(),
            title: title.into(),
            author: None,
            version: None,
            url: None,
            description: None,
            short_description: None,
            icon_data: Vec::new(),
        }
    }

    /// Size of the embedded icon payload (`i_icondata_size`).
    pub fn icon_data_size(&self) -> usize {
        self.icon_data.len()
    }

    /// Emits a log line through the extension's attached logger, if any.
    pub fn log(&self, message: &str) {
        if let Some(logger) = &self.logger {
            logger(message);
        }
    }
}

/// Extension manager control commands (`EXTENSION_*`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionControlCode {
    Activate = 0,
    Deactivate = 1,
    IsActivated = 2,
    HasMenu = 3,
    GetMenu = 4,
    TriggerOnly = 5,
    Trigger = 6,
    TriggerMenu = 7,
    SetInput = 8,
    PlayingChanged = 9,
    MetaChanged = 10,
}

impl TryFrom<i32> for ExtensionControlCode {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Activate),
            1 => Ok(Self::Deactivate),
            2 => Ok(Self::IsActivated),
            3 => Ok(Self::HasMenu),
            4 => Ok(Self::GetMenu),
            5 => Ok(Self::TriggerOnly),
            6 => Ok(Self::Trigger),
            7 => Ok(Self::TriggerMenu),
            8 => Ok(Self::SetInput),
            9 => Ok(Self::PlayingChanged),
            10 => Ok(Self::MetaChanged),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown extension control code: {value}"
            ))),
        }
    }
}

/// Typed control request passed to [`ExtensionsManager::vlc_extension_va_control`].
#[derive(Debug, Clone)]
pub enum ExtensionControlRequest<'a> {
    Activate,
    Deactivate,
    IsActivated,
    HasMenu,
    GetMenu,
    TriggerOnly,
    Trigger,
    TriggerMenu(u16),
    SetInput(Option<&'a ExtensionInputItem>),
    PlayingChanged(i32),
    MetaChanged,
}

impl ExtensionControlRequest<'_> {
    /// Returns the numeric [`ExtensionControlCode`] corresponding to this request.
    pub const fn code(&self) -> ExtensionControlCode {
        match self {
            Self::Activate => ExtensionControlCode::Activate,
            Self::Deactivate => ExtensionControlCode::Deactivate,
            Self::IsActivated => ExtensionControlCode::IsActivated,
            Self::HasMenu => ExtensionControlCode::HasMenu,
            Self::GetMenu => ExtensionControlCode::GetMenu,
            Self::TriggerOnly => ExtensionControlCode::TriggerOnly,
            Self::Trigger => ExtensionControlCode::Trigger,
            Self::TriggerMenu(_) => ExtensionControlCode::TriggerMenu,
            Self::SetInput(_) => ExtensionControlCode::SetInput,
            Self::PlayingChanged(_) => ExtensionControlCode::PlayingChanged,
            Self::MetaChanged => ExtensionControlCode::MetaChanged,
        }
    }
}

/// Typed control response returned by [`ExtensionsManager::vlc_extension_va_control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionControlResponse {
    None,
    Bool(bool),
    Menu(Vec<ExtensionMenuEntry>),
}

/// Operations table implemented by an extension manager module
/// (`struct vlc_extensions_manager_operations`).
pub trait ExtensionsManagerOperations: Send + Sync {
    fn activate(&self, mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()>;

    fn deactivate(&self, mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()>;

    fn is_activated(&self, mgr: &ExtensionsManager, ext: &Extension) -> bool;

    fn has_menu(&self, mgr: &ExtensionsManager, ext: &Extension) -> bool {
        let _ = (mgr, ext);
        false
    }

    fn get_menu(
        &self,
        mgr: &ExtensionsManager,
        ext: &Extension,
    ) -> VlcResult<Vec<ExtensionMenuEntry>> {
        let _ = (mgr, ext);
        Err(VlcError::Unsupported(
            "extension manager does not implement get_menu".to_owned(),
        ))
    }

    fn trigger_only(&self, mgr: &ExtensionsManager, ext: &Extension) -> bool {
        let _ = (mgr, ext);
        false
    }

    fn trigger(&self, mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
        let _ = (mgr, ext);
        Err(VlcError::Unsupported(
            "extension manager does not implement trigger".to_owned(),
        ))
    }

    fn trigger_menu(
        &self,
        mgr: &ExtensionsManager,
        ext: &mut Extension,
        entry_id: u16,
    ) -> VlcResult<()> {
        let _ = (mgr, ext, entry_id);
        Err(VlcError::Unsupported(
            "extension manager does not implement trigger_menu".to_owned(),
        ))
    }

    fn set_input(
        &self,
        mgr: &ExtensionsManager,
        ext: &mut Extension,
        item: Option<&ExtensionInputItem>,
    ) -> VlcResult<()> {
        let _ = (mgr, ext, item);
        Ok(())
    }

    fn playing_changed(
        &self,
        mgr: &ExtensionsManager,
        ext: &mut Extension,
        state: i32,
    ) -> VlcResult<()> {
        let _ = (mgr, ext, state);
        Ok(())
    }

    fn meta_changed(&self, mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
        let _ = (mgr, ext);
        Ok(())
    }
}

/// Legacy variadic control callback (`pf_control`), used when [`ExtensionsManager::ops`] is `None`.
pub type LegacyExtensionControlFn = Arc<
    dyn Fn(
            &ExtensionsManager,
            &mut Extension,
            ExtensionControlRequest<'_>,
        ) -> VlcResult<ExtensionControlResponse>
        + Send
        + Sync,
>;

/// Extensions manager object (`struct extensions_manager_t`).
pub struct ExtensionsManager {
    /// Name of the loaded extensions manager module (`p_module`).
    pub module_name: Option<String>,
    /// Reserved for the module (`p_sys`).
    pub sys: Option<ExtensionSysData>,
    /// Optional attached player handle (`struct vlc_player_t *player`).
    pub player: Option<ExtensionSysData>,
    /// Mutex-protected array of extension descriptors (`extensions` + `lock`).
    pub extensions: Mutex<Vec<Extension>>,
    /// Legacy control callback (`pf_control`).
    pub legacy_control: Option<LegacyExtensionControlFn>,
    /// Preferred operations table (`ops`). When `Some`, takes precedence over `legacy_control`.
    pub ops: Option<Arc<dyn ExtensionsManagerOperations>>,
}

impl fmt::Debug for ExtensionsManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.extensions.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("ExtensionsManager")
            .field("module_name", &self.module_name)
            .field("has_sys", &self.sys.is_some())
            .field("has_player", &self.player.is_some())
            .field("extensions_count", &count)
            .field("has_legacy_control", &self.legacy_control.is_some())
            .field("has_ops", &self.ops.is_some())
            .finish()
    }
}

impl Default for ExtensionsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtensionsManager {
    /// Creates an empty extensions manager with no registered operations.
    pub fn new() -> Self {
        Self {
            module_name: None,
            sys: None,
            player: None,
            extensions: Mutex::new(Vec::new()),
            legacy_control: None,
            ops: None,
        }
    }

    /// Creates an extensions manager backed by an [`ExtensionsManagerOperations`] implementation.
    pub fn with_ops(
        module_name: impl Into<String>,
        ops: Arc<dyn ExtensionsManagerOperations>,
    ) -> Self {
        Self {
            module_name: Some(module_name.into()),
            ops: Some(ops),
            ..Self::new()
        }
    }

    /// Creates an extensions manager backed by a legacy [`LegacyExtensionControlFn`].
    pub fn with_legacy_control(
        module_name: impl Into<String>,
        control: LegacyExtensionControlFn,
    ) -> Self {
        Self {
            module_name: Some(module_name.into()),
            legacy_control: Some(control),
            ..Self::new()
        }
    }

    /// Registers an extension descriptor under the manager lock.
    pub fn push_extension(&self, ext: Extension) -> VlcResult<usize> {
        let mut guard = self
            .extensions
            .lock()
            .map_err(|_| VlcError::Generic("extensions mutex poisoned".to_owned()))?;
        guard.push(ext);
        Ok(guard.len() - 1)
    }

    /// Returns the number of registered extensions.
    pub fn extension_count(&self) -> VlcResult<usize> {
        let guard = self
            .extensions
            .lock()
            .map_err(|_| VlcError::Generic("extensions mutex poisoned".to_owned()))?;
        Ok(guard.len())
    }

    /// Dispatches a control request to [`Self::ops`] if present, or falls back to
    /// [`Self::legacy_control`] (`vlc_extension_VaControl`).
    pub fn vlc_extension_va_control(
        &self,
        ext: &mut Extension,
        req: ExtensionControlRequest<'_>,
    ) -> VlcResult<ExtensionControlResponse> {
        if let Some(ops) = &self.ops {
            return match req {
                ExtensionControlRequest::Activate => {
                    ops.activate(self, ext)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::Deactivate => {
                    ops.deactivate(self, ext)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::IsActivated => {
                    Ok(ExtensionControlResponse::Bool(ops.is_activated(self, ext)))
                }
                ExtensionControlRequest::HasMenu => {
                    Ok(ExtensionControlResponse::Bool(ops.has_menu(self, ext)))
                }
                ExtensionControlRequest::GetMenu => {
                    Ok(ExtensionControlResponse::Menu(ops.get_menu(self, ext)?))
                }
                ExtensionControlRequest::TriggerOnly => {
                    Ok(ExtensionControlResponse::Bool(ops.trigger_only(self, ext)))
                }
                ExtensionControlRequest::Trigger => {
                    ops.trigger(self, ext)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::TriggerMenu(entry_id) => {
                    ops.trigger_menu(self, ext, entry_id)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::SetInput(item) => {
                    ops.set_input(self, ext, item)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::PlayingChanged(state) => {
                    ops.playing_changed(self, ext, state)?;
                    Ok(ExtensionControlResponse::None)
                }
                ExtensionControlRequest::MetaChanged => {
                    ops.meta_changed(self, ext)?;
                    Ok(ExtensionControlResponse::None)
                }
            };
        }

        if let Some(pf_control) = &self.legacy_control {
            return pf_control(self, ext, req);
        }

        Err(VlcError::Unsupported(
            "no extension manager ops or legacy control registered".to_owned(),
        ))
    }
}

/// Control entry point for extensions (`extension_Control`).
/// Every GUI -> extension command goes through this function.
pub fn extension_control(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
    req: ExtensionControlRequest<'_>,
) -> VlcResult<ExtensionControlResponse> {
    mgr.vlc_extension_va_control(ext, req)
}

/// Helper for boolean extension queries (`vlc_extension_GetBool`).
/// Returns `default` if the control call fails or returns a non-boolean response.
pub fn vlc_extension_get_bool(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
    code: ExtensionControlCode,
    default: bool,
) -> bool {
    let req = match code {
        ExtensionControlCode::IsActivated => ExtensionControlRequest::IsActivated,
        ExtensionControlCode::HasMenu => ExtensionControlRequest::HasMenu,
        ExtensionControlCode::TriggerOnly => ExtensionControlRequest::TriggerOnly,
        _ => return default,
    };

    match extension_control(mgr, ext, req) {
        Ok(ExtensionControlResponse::Bool(value)) => value,
        _ => default,
    }
}

/// Activate an extension (`extension_Activate`).
pub fn extension_activate(mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::Activate)?;
    Ok(())
}

/// Trigger an extension (`extension_Trigger`).
/// Attention: not multithreaded in upstream callers.
pub fn extension_trigger(mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::Trigger)?;
    Ok(())
}

/// Deactivate an extension (`extension_Deactivate`).
pub fn extension_deactivate(mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::Deactivate)?;
    Ok(())
}

/// Returns whether the extension is activated (`extension_IsActivated`).
pub fn extension_is_activated(mgr: &ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_get_bool(mgr, ext, ExtensionControlCode::IsActivated, false)
}

/// Returns whether the extension has a sub-menu (`extension_HasMenu`).
pub fn extension_has_menu(mgr: &ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_get_bool(mgr, ext, ExtensionControlCode::HasMenu, false)
}

/// Gets this extension's sub-menu entries (`extension_GetMenu`).
pub fn extension_get_menu(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
) -> VlcResult<Vec<ExtensionMenuEntry>> {
    match extension_control(mgr, ext, ExtensionControlRequest::GetMenu)? {
        ExtensionControlResponse::Menu(entries) => Ok(entries),
        other => Err(VlcError::Generic(format!(
            "unexpected get_menu response: {other:?}"
        ))),
    }
}

/// Triggers an entry of the extension menu (`extension_TriggerMenu`).
pub fn extension_trigger_menu(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
    entry_id: u16,
) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::TriggerMenu(entry_id))?;
    Ok(())
}

/// Updates the current input item for the extension (`extension_SetInput`).
pub fn extension_set_input(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
    item: Option<&ExtensionInputItem>,
) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::SetInput(item))?;
    Ok(())
}

/// Notifies the extension that playing state changed (`extension_PlayingChanged`).
pub fn extension_playing_changed(
    mgr: &ExtensionsManager,
    ext: &mut Extension,
    state: i32,
) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::PlayingChanged(state))?;
    Ok(())
}

/// Notifies the extension that metadata changed (`extension_MetaChanged`).
pub fn extension_meta_changed(mgr: &ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_control(mgr, ext, ExtensionControlRequest::MetaChanged)?;
    Ok(())
}

/// Returns whether this extension can only be triggered and not activated
/// (`extension_TriggerOnly`). Not compatible with [`extension_has_menu`].
pub fn extension_trigger_only(mgr: &ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_get_bool(mgr, ext, ExtensionControlCode::TriggerOnly, false)
}

// ============================================================================
// Extension dialogs
// ============================================================================

/// User interface event types (`extension_dialog_event_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEvent {
    /// Click on a widget (`EXTENSION_EVENT_CLICK`).
    Click = 0,
    /// Close the dialog (`EXTENSION_EVENT_CLOSE`).
    Close = 1,
}

/// Payload associated with an [`ExtensionDialogCommand`].
#[derive(Debug, Clone)]
pub enum ExtensionDialogData {
    /// Index of the clicked widget inside [`ExtensionDialogState::widgets`].
    WidgetIndex(usize),
    /// Opaque custom payload.
    Custom(ExtensionSysData),
}

/// Command passed to the extension dialog owner (`extension_dialog_command_t`).
#[derive(Debug, Clone)]
pub struct ExtensionDialogCommand {
    /// Identifier of the destination dialog (`p_dlg`).
    pub dialog_id: u64,
    /// Dialog event (`event`).
    pub event: ExtensionDialogEvent,
    /// Optional event payload (`p_data`).
    pub data: Option<ExtensionDialogData>,
}

/// Callback invoked for `"dialog-event"` notifications on the owning object.
pub type DialogEventCallback = Arc<dyn Fn(&ExtensionDialogCommand) + Send + Sync>;

/// Widget types (`extension_widget_type_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionWidgetType {
    /// Text label.
    Label = 0,
    /// Clickable button.
    Button = 1,
    /// Image label (`text` is local URI).
    Image = 2,
    /// HTML or rich text area (non-editable).
    Html = 3,
    /// Editable text line for user input.
    TextField = 4,
    /// Editable password input (`******`).
    Password = 5,
    /// Drop-down box.
    Dropdown = 6,
    /// Vertical list box of strings.
    List = 7,
    /// Checkable box with label.
    CheckBox = 8,
    /// Loading spinning icon.
    SpinIcon = 9,
}

/// Entry in a drop-down or list widget (`struct extension_widget_value_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionWidgetValue {
    /// Identifier for the extension module (should be unique within the widget).
    pub id: i32,
    /// String value (`psz_text`).
    pub text: String,
    /// `true` if this item is selected (`b_selected`).
    pub selected: bool,
}

impl ExtensionWidgetValue {
    pub fn new(id: i32, text: impl Into<String>, selected: bool) -> Self {
        Self {
            id,
            text: text.into(),
            selected,
        }
    }
}

/// Widget descriptor for extensions (`struct extension_widget_t`).
#[derive(Debug, Clone)]
pub struct ExtensionWidget {
    /// Widget type (`type`).
    pub widget_type: ExtensionWidgetType,
    /// Text content, may be `None` or modified by the UI (`psz_text`).
    pub text: Option<String>,
    /// Ordered list of values for [`ExtensionWidgetType::Dropdown`] and
    /// [`ExtensionWidgetType::List`] (`p_values`).
    pub values: Vec<ExtensionWidgetValue>,
    /// Checked state for [`ExtensionWidgetType::CheckBox`] (`b_checked`).
    pub checked: bool,
    /// Row in the grid (`i_row`).
    pub row: i32,
    /// Column in the grid (`i_column`).
    pub column: i32,
    /// Horizontal grid span (`i_horiz_span`).
    pub horiz_span: i32,
    /// Vertical grid span (`i_vert_span`).
    pub vert_span: i32,
    /// Width hint in pixels (`i_width`).
    pub width: i32,
    /// Height hint in pixels (`i_height`).
    pub height: i32,
    /// Hide this widget (`b_hide`).
    pub hide: bool,
    /// Spin animation loop count (`i_spin_loops`; `-1` = infinite, `0` = stop).
    pub spin_loops: i32,
    /// Order to destroy this widget (`b_kill`).
    pub kill: bool,
    /// Order to update this widget (`b_update`).
    pub update: bool,
    /// Reserved for the extension manager (`p_sys`).
    pub sys: Option<ExtensionSysData>,
    /// Reserved for the UI (`p_sys_intf`): `None` means the UI has destroyed or not yet created it.
    pub sys_intf: Option<ExtensionSysData>,
    /// Identifier of the parent dialog (`p_dialog`).
    pub dialog_id: Option<u64>,
}

impl ExtensionWidget {
    /// Creates a new widget descriptor with sensible grid defaults (`horiz_span = 1`, `vert_span = 1`).
    pub fn new(widget_type: ExtensionWidgetType) -> Self {
        Self {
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
            spin_loops: EXTENSION_SPIN_STOP,
            kill: false,
            update: false,
            sys: None,
            sys_intf: None,
            dialog_id: None,
        }
    }

    /// Returns `true` when the UI currently owns a live representation (`p_sys_intf != NULL`).
    pub fn is_ui_created(&self) -> bool {
        self.sys_intf.is_some()
    }

    /// Selects an entry by [`ExtensionWidgetValue::id`].
    /// When `exclusive` is `true`, all other entries are deselected.
    /// Returns `true` if a matching entry was found.
    pub fn select_value_by_id(&mut self, id: i32, exclusive: bool) -> bool {
        let mut found = false;
        for entry in &mut self.values {
            if entry.id == id {
                entry.selected = true;
                found = true;
            } else if exclusive {
                entry.selected = false;
            }
        }
        found
    }

    /// Returns all currently selected entries.
    pub fn selected_values(&self) -> Vec<&ExtensionWidgetValue> {
        self.values.iter().filter(|v| v.selected).collect()
    }
}

/// Mutex-protected state of an [`ExtensionDialog`].
#[derive(Debug, Clone)]
pub struct ExtensionDialogState {
    /// Title for the dialog title bar (`psz_title`).
    pub title: String,
    /// Width hint in pixels (`i_width`).
    pub width: i32,
    /// Height hint in pixels (`i_height`).
    pub height: i32,
    /// Widgets owned by the dialog (`widgets`).
    pub widgets: Vec<ExtensionWidget>,
    /// Hide this dialog (`b_hide`, `!hide` shows).
    pub hide: bool,
    /// Kill this dialog (`b_kill`).
    pub kill: bool,
    /// Dialog private data (`p_sys`).
    pub sys: Option<ExtensionSysData>,
    /// GUI private data (`p_sys_intf`).
    pub sys_intf: Option<ExtensionSysData>,
}

/// Dialog descriptor for extensions (`struct extension_dialog_t`).
pub struct ExtensionDialog {
    /// Dialog identifier.
    pub id: u64,
    /// Optional owner object identifier (`p_object`).
    pub owner_object_id: Option<u64>,
    /// Optional `"dialog-event"` callback handler on the owner object.
    pub on_dialog_event: Option<DialogEventCallback>,
    /// Dialog mutex and guarded fields (`lock`).
    pub state: Mutex<ExtensionDialogState>,
    /// Signaled when the UI is done working on the dialog (`cond`).
    pub cond: Condvar,
}

impl fmt::Debug for ExtensionDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionDialog")
            .field("id", &self.id)
            .field("owner_object_id", &self.owner_object_id)
            .field("has_on_dialog_event", &self.on_dialog_event.is_some())
            .field("state", &self.state)
            .finish()
    }
}

impl ExtensionDialog {
    /// Creates a new extension dialog descriptor with an optional owner and `"dialog-event"` sink.
    pub fn new(
        id: u64,
        owner_object_id: Option<u64>,
        title: impl Into<String>,
        on_dialog_event: Option<DialogEventCallback>,
    ) -> Self {
        Self {
            id,
            owner_object_id,
            on_dialog_event,
            state: Mutex::new(ExtensionDialogState {
                title: title.into(),
                width: 0,
                height: 0,
                widgets: Vec::new(),
                hide: false,
                kill: false,
                sys: None,
                sys_intf: None,
            }),
            cond: Condvar::new(),
        }
    }

    /// Adds a widget to this dialog, setting its `dialog_id` to `Some(self.id)`,
    /// and returns its index in `widgets`.
    pub fn add_widget(&self, mut widget: ExtensionWidget) -> VlcResult<usize> {
        widget.dialog_id = Some(self.id);
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("dialog mutex poisoned".to_owned()))?;
        guard.widgets.push(widget);
        Ok(guard.widgets.len() - 1)
    }

    /// Signals `cond` to wake threads waiting for the UI to finish working on the dialog.
    pub fn signal_ui_done(&self) {
        self.cond.notify_all();
    }

    /// Blocks until `predicate` returns `false` on the guarded [`ExtensionDialogState`],
    /// returning the updated lock guard.
    pub fn wait_ui_done_while<F>(
        &self,
        predicate: F,
    ) -> VlcResult<std::sync::MutexGuard<'_, ExtensionDialogState>>
    where
        F: FnMut(&mut ExtensionDialogState) -> bool,
    {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("dialog mutex poisoned".to_owned()))?;
        self.cond
            .wait_while(guard, predicate)
            .map_err(|_| VlcError::Generic("dialog mutex poisoned while waiting".to_owned()))
    }
}

/// Sends a command to an extension dialog (`extension_DialogCommand`).
pub fn extension_dialog_command(
    dialog: &ExtensionDialog,
    event: ExtensionDialogEvent,
    data: Option<ExtensionDialogData>,
) -> VlcResult<()> {
    if dialog.owner_object_id.is_none() && dialog.on_dialog_event.is_none() {
        return Err(VlcError::NoObj);
    }

    let command = ExtensionDialogCommand {
        dialog_id: dialog.id,
        event,
        data,
    };
    if let Some(callback) = &dialog.on_dialog_event {
        callback(&command);
    }
    Ok(())
}

/// Sends a close event for the dialog (`extension_DialogClosed`).
pub fn extension_dialog_closed(dialog: &ExtensionDialog) -> VlcResult<()> {
    extension_dialog_command(dialog, ExtensionDialogEvent::Close, None)
}

/// Forwards a click event on a widget (`extension_WidgetClicked`).
pub fn extension_widget_clicked(dialog: &ExtensionDialog, widget_index: usize) -> VlcResult<()> {
    extension_dialog_command(
        dialog,
        ExtensionDialogEvent::Click,
        Some(ExtensionDialogData::WidgetIndex(widget_index)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

    struct MockOps {
        activated: AtomicBool,
        playing_state: AtomicI32,
        last_menu_id: AtomicUsize,
    }

    impl MockOps {
        fn new() -> Self {
            Self {
                activated: AtomicBool::new(false),
                playing_state: AtomicI32::new(0),
                last_menu_id: AtomicUsize::new(0),
            }
        }
    }

    impl ExtensionsManagerOperations for MockOps {
        fn activate(&self, _mgr: &ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
            self.activated.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn deactivate(&self, _mgr: &ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
            self.activated.store(false, Ordering::SeqCst);
            Ok(())
        }

        fn is_activated(&self, _mgr: &ExtensionsManager, _ext: &Extension) -> bool {
            self.activated.load(Ordering::SeqCst)
        }

        fn has_menu(&self, _mgr: &ExtensionsManager, _ext: &Extension) -> bool {
            true
        }

        fn get_menu(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &Extension,
        ) -> VlcResult<Vec<ExtensionMenuEntry>> {
            Ok(vec![
                ExtensionMenuEntry::new(1, "Search"),
                ExtensionMenuEntry::new(2, "Settings"),
            ])
        }

        fn trigger_menu(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &mut Extension,
            entry_id: u16,
        ) -> VlcResult<()> {
            self.last_menu_id.store(entry_id as usize, Ordering::SeqCst);
            Ok(())
        }

        fn playing_changed(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &mut Extension,
            state: i32,
        ) -> VlcResult<()> {
            self.playing_state.store(state, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn control_codes_and_ops_lifecycle() {
        assert_eq!(ExtensionControlCode::try_from(0), Ok(ExtensionControlCode::Activate));
        assert_eq!(
            ExtensionControlCode::try_from(10),
            Ok(ExtensionControlCode::MetaChanged)
        );
        assert!(ExtensionControlCode::try_from(99).is_err());

        let ops = Arc::new(MockOps::new());
        let mgr = ExtensionsManager::with_ops("lua", ops.clone());
        let mut ext = Extension::new("vlsub.lua", "VLSub");
        ext.icon_data = vec![0x89, 0x50, 0x4E, 0x47];
        assert_eq!(ext.icon_data_size(), 4);

        assert!(!extension_is_activated(&mgr, &mut ext));
        extension_activate(&mgr, &mut ext).unwrap();
        assert!(extension_is_activated(&mgr, &mut ext));
        assert!(extension_has_menu(&mgr, &mut ext));
        assert!(!extension_trigger_only(&mgr, &mut ext));

        let menu = extension_get_menu(&mgr, &mut ext).unwrap();
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[1].title, "Settings");

        extension_trigger_menu(&mgr, &mut ext, 2).unwrap();
        assert_eq!(ops.last_menu_id.load(Ordering::SeqCst), 2);

        extension_playing_changed(&mgr, &mut ext, 3).unwrap();
        assert_eq!(ops.playing_state.load(Ordering::SeqCst), 3);

        extension_deactivate(&mgr, &mut ext).unwrap();
        assert!(!extension_is_activated(&mgr, &mut ext));
    }

    #[test]
    fn get_bool_falls_back_to_default_on_unimplemented_manager() {
        let mgr = ExtensionsManager::new();
        let mut ext = Extension::new("dummy", "Dummy");

        assert!(!extension_is_activated(&mgr, &mut ext));
        assert!(vlc_extension_get_bool(
            &mgr,
            &mut ext,
            ExtensionControlCode::HasMenu,
            true
        ));
        assert!(!vlc_extension_get_bool(
            &mgr,
            &mut ext,
            ExtensionControlCode::Activate,
            false
        ));
    }

    #[test]
    fn legacy_control_fallback_handles_trigger_and_input() {
        let triggered = Arc::new(AtomicBool::new(false));
        let triggered_clone = triggered.clone();
        let legacy: LegacyExtensionControlFn = Arc::new(move |_mgr, _ext, req| match req {
            ExtensionControlRequest::Trigger => {
                triggered_clone.store(true, Ordering::SeqCst);
                Ok(ExtensionControlResponse::None)
            }
            ExtensionControlRequest::TriggerOnly => Ok(ExtensionControlResponse::Bool(true)),
            ExtensionControlRequest::SetInput(Some(item)) => {
                assert_eq!(item.name, "Sample");
                Ok(ExtensionControlResponse::None)
            }
            _ => Err(VlcError::Unsupported("unhandled".to_owned())),
        });

        let mgr = ExtensionsManager::with_legacy_control("legacy", legacy);
        let mut ext = Extension::new("oneshot", "One Shot");
        let item = ExtensionInputItem::new("Sample", "file:///sample.mkv");

        assert!(extension_trigger_only(&mgr, &mut ext));
        extension_set_input(&mgr, &mut ext, Some(&item)).unwrap();
        extension_trigger(&mgr, &mut ext).unwrap();
        assert!(triggered.load(Ordering::SeqCst));
    }

    #[test]
    fn dialog_commands_and_widget_selection() {
        let events = Arc::new(Mutex::new(Vec::<ExtensionDialogCommand>::new()));
        let events_sink = events.clone();
        let cb: DialogEventCallback = Arc::new(move |cmd| {
            events_sink.lock().unwrap().push(cmd.clone());
        });

        let dialog = ExtensionDialog::new(42, Some(1), "Subtitle Search", Some(cb));
        let mut dropdown = ExtensionWidget::new(ExtensionWidgetType::Dropdown);
        dropdown.values = vec![
            ExtensionWidgetValue::new(10, "English", true),
            ExtensionWidgetValue::new(20, "French", false),
        ];
        assert!(dropdown.select_value_by_id(20, true));
        let selected = dropdown.selected_values();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].id, 20);
        assert!(!dropdown.is_ui_created());

        let idx = dialog.add_widget(dropdown).unwrap();
        extension_widget_clicked(&dialog, idx).unwrap();
        extension_dialog_closed(&dialog).unwrap();

        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].dialog_id, 42);
        assert_eq!(recorded[0].event, ExtensionDialogEvent::Click);
        assert_eq!(recorded[1].event, ExtensionDialogEvent::Close);

        let detached = ExtensionDialog::new(99, None, "Detached", None);
        assert_eq!(extension_dialog_closed(&detached), Err(VlcError::NoObj));
    }
}
