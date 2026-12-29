//! Pure-Rust port of `videolan/vlc` `src/misc/extensions.c` (with core
//! definitions from `include/vlc_extensions.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/extensions.c`
//! - Copyright (C) 2024 VideoLabs (Vikram Kangotra)
//! - Header `include/vlc_extensions.h`: Copyright (C) 2009-2010 VideoLAN and authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Dispatches extension manager control commands either through the modern
//! [`VlcExtensionsManagerOperations`] callback table or through the legacy
//! [`ExtensionsManager::pf_control`] handler when `ops` is `None`.

use std::any::Any;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/* -------------------------------------------------------------------------- */
/* Control command constants & enums (include/vlc_extensions.h)               */
/* -------------------------------------------------------------------------- */

pub const EXTENSION_ACTIVATE: i32 = 0;
pub const EXTENSION_DEACTIVATE: i32 = 1;
pub const EXTENSION_IS_ACTIVATED: i32 = 2;
pub const EXTENSION_HAS_MENU: i32 = 3;
pub const EXTENSION_GET_MENU: i32 = 4;
pub const EXTENSION_TRIGGER_ONLY: i32 = 5;
pub const EXTENSION_TRIGGER: i32 = 6;
pub const EXTENSION_TRIGGER_MENU: i32 = 7;
pub const EXTENSION_SET_INPUT: i32 = 8;
pub const EXTENSION_PLAYING_CHANGED: i32 = 9;
pub const EXTENSION_META_CHANGED: i32 = 10;

/// Extension control command identifiers (`enum` in `vlc_extensions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ExtensionControlCommand {
    Activate = EXTENSION_ACTIVATE,
    Deactivate = EXTENSION_DEACTIVATE,
    IsActivated = EXTENSION_IS_ACTIVATED,
    HasMenu = EXTENSION_HAS_MENU,
    GetMenu = EXTENSION_GET_MENU,
    TriggerOnly = EXTENSION_TRIGGER_ONLY,
    Trigger = EXTENSION_TRIGGER,
    TriggerMenu = EXTENSION_TRIGGER_MENU,
    SetInput = EXTENSION_SET_INPUT,
    PlayingChanged = EXTENSION_PLAYING_CHANGED,
    MetaChanged = EXTENSION_META_CHANGED,
}

impl TryFrom<i32> for ExtensionControlCommand {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            EXTENSION_ACTIVATE => Ok(Self::Activate),
            EXTENSION_DEACTIVATE => Ok(Self::Deactivate),
            EXTENSION_IS_ACTIVATED => Ok(Self::IsActivated),
            EXTENSION_HAS_MENU => Ok(Self::HasMenu),
            EXTENSION_GET_MENU => Ok(Self::GetMenu),
            EXTENSION_TRIGGER_ONLY => Ok(Self::TriggerOnly),
            EXTENSION_TRIGGER => Ok(Self::Trigger),
            EXTENSION_TRIGGER_MENU => Ok(Self::TriggerMenu),
            EXTENSION_SET_INPUT => Ok(Self::SetInput),
            EXTENSION_PLAYING_CHANGED => Ok(Self::PlayingChanged),
            EXTENSION_META_CHANGED => Ok(Self::MetaChanged),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown extension control command: {value}"
            ))),
        }
    }
}

/* -------------------------------------------------------------------------- */
/* Input item & extension descriptors                                         */
/* -------------------------------------------------------------------------- */

/// Lightweight pure-Rust representation of `input_item_t` passed to extensions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionInputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl ExtensionInputItem {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Extension descriptor (`extension_t` in `vlc_extensions.h`).
#[derive(Default)]
pub struct Extension {
    /// Reserved for the manager module (`p_sys`).
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    /// Real name of the extension (read-only for GUI).
    pub name: String,
    /// Display title (read-only for GUI).
    pub title: String,
    /// Author of the extension (read-only for GUI).
    pub author: String,
    /// Version string (read-only for GUI).
    pub version: String,
    /// Official URL (read-only for GUI).
    pub url: String,
    /// Full description (read-only for GUI).
    pub description: String,
    /// Short one-line description (read-only for GUI).
    pub short_description: String,
    /// Embedded icon bytes (`p_icondata` / `i_icondata_size`).
    pub icon_data: Vec<u8>,
}

impl Extension {
    pub fn new(name: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            title: title.into(),
            ..Default::default()
        }
    }
}

impl fmt::Debug for Extension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Extension")
            .field("name", &self.name)
            .field("title", &self.title)
            .field("author", &self.author)
            .field("version", &self.version)
            .field("url", &self.url)
            .field("icon_data_len", &self.icon_data.len())
            .finish()
    }
}

/* -------------------------------------------------------------------------- */
/* Typed control arguments (replaces C va_list safely)                        */
/* -------------------------------------------------------------------------- */

/// Type-safe representation of the control command and variadic arguments
/// passed to `vlc_extension_VaControl`.
pub enum ExtensionControl<'a> {
    Activate,
    Deactivate,
    IsActivated(&'a mut bool),
    HasMenu(&'a mut bool),
    GetMenu {
        titles: &'a mut Vec<String>,
        ids: &'a mut Vec<u16>,
    },
    TriggerOnly(&'a mut bool),
    Trigger,
    TriggerMenu(i32),
    SetInput(Option<&'a ExtensionInputItem>),
    PlayingChanged(i32),
    MetaChanged,
}

impl ExtensionControl<'_> {
    /// Returns the numeric command ID matching `enum` in `vlc_extensions.h`.
    pub const fn command(&self) -> ExtensionControlCommand {
        match self {
            Self::Activate => ExtensionControlCommand::Activate,
            Self::Deactivate => ExtensionControlCommand::Deactivate,
            Self::IsActivated(_) => ExtensionControlCommand::IsActivated,
            Self::HasMenu(_) => ExtensionControlCommand::HasMenu,
            Self::GetMenu { .. } => ExtensionControlCommand::GetMenu,
            Self::TriggerOnly(_) => ExtensionControlCommand::TriggerOnly,
            Self::Trigger => ExtensionControlCommand::Trigger,
            Self::TriggerMenu(_) => ExtensionControlCommand::TriggerMenu,
            Self::SetInput(_) => ExtensionControlCommand::SetInput,
            Self::PlayingChanged(_) => ExtensionControlCommand::PlayingChanged,
            Self::MetaChanged => ExtensionControlCommand::MetaChanged,
        }
    }
}

/* -------------------------------------------------------------------------- */
/* Operations table & manager object                                          */
/* -------------------------------------------------------------------------- */

pub type ExtensionControlFn =
    fn(&mut ExtensionsManager, &mut Extension, ExtensionControl<'_>) -> VlcResult<()>;

/// Callback table for extension managers (`struct vlc_extensions_manager_operations`).
#[derive(Copy, Clone, Default)]
pub struct VlcExtensionsManagerOperations {
    pub activate: Option<fn(&mut ExtensionsManager, &mut Extension) -> VlcResult<()>>,
    pub deactivate: Option<fn(&mut ExtensionsManager, &mut Extension) -> VlcResult<()>>,
    pub is_activated: Option<fn(&mut ExtensionsManager, &mut Extension) -> bool>,
    pub has_menu: Option<fn(&mut ExtensionsManager, &mut Extension) -> bool>,
    pub get_menu: Option<
        fn(&mut ExtensionsManager, &mut Extension, &mut Vec<String>, &mut Vec<u16>) -> VlcResult<()>,
    >,
    pub trigger_only: Option<fn(&mut ExtensionsManager, &mut Extension) -> bool>,
    pub trigger: Option<fn(&mut ExtensionsManager, &mut Extension) -> VlcResult<()>>,
    pub trigger_menu: Option<fn(&mut ExtensionsManager, &mut Extension, i32) -> VlcResult<()>>,
    pub set_input: Option<
        fn(&mut ExtensionsManager, &mut Extension, Option<&ExtensionInputItem>) -> VlcResult<()>,
    >,
    pub playing_changed: Option<fn(&mut ExtensionsManager, &mut Extension, i32) -> VlcResult<()>>,
    pub meta_changed: Option<fn(&mut ExtensionsManager, &mut Extension) -> VlcResult<()>>,
}

impl fmt::Debug for VlcExtensionsManagerOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcExtensionsManagerOperations")
            .field("activate", &self.activate.is_some())
            .field("deactivate", &self.deactivate.is_some())
            .field("is_activated", &self.is_activated.is_some())
            .field("has_menu", &self.has_menu.is_some())
            .field("get_menu", &self.get_menu.is_some())
            .field("trigger_only", &self.trigger_only.is_some())
            .field("trigger", &self.trigger.is_some())
            .field("trigger_menu", &self.trigger_menu.is_some())
            .field("set_input", &self.set_input.is_some())
            .field("playing_changed", &self.playing_changed.is_some())
            .field("meta_changed", &self.meta_changed.is_some())
            .finish()
    }
}

/// Extensions manager object (`struct extensions_manager_t`).
#[derive(Default)]
pub struct ExtensionsManager {
    /// Reserved for the manager module (`p_sys`).
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    /// Array of extension descriptors (`extensions`).
    pub extensions: Vec<Extension>,
    /// Lock for the extensions array (`lock`).
    pub lock: Mutex<()>,
    /// Legacy control callback used when `ops` is `None`.
    pub pf_control: Option<ExtensionControlFn>,
    /// Modern operations callback table; if `None`, calls redirect to `pf_control`.
    pub ops: Option<VlcExtensionsManagerOperations>,
}

impl ExtensionsManager {
    pub fn with_ops(ops: VlcExtensionsManagerOperations) -> Self {
        Self {
            ops: Some(ops),
            ..Default::default()
        }
    }

    pub fn with_legacy_control(pf_control: ExtensionControlFn) -> Self {
        Self {
            pf_control: Some(pf_control),
            ..Default::default()
        }
    }
}

impl fmt::Debug for ExtensionsManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionsManager")
            .field("extensions_len", &self.extensions.len())
            .field("has_pf_control", &self.pf_control.is_some())
            .field("ops", &self.ops)
            .finish()
    }
}

/* -------------------------------------------------------------------------- */
/* Core dispatcher: vlc_extension_VaControl (src/misc/extensions.c)           */
/* -------------------------------------------------------------------------- */

/// Dispatches an extension control request through `mgr.ops`, or falls back to
/// `mgr.pf_control` if `mgr.ops` is `None`.
///
/// Mirrors `vlc_extension_VaControl` in `src/misc/extensions.c`:
/// - `IsActivated`, `HasMenu`, and `TriggerOnly` default the output `bool` to
///   `false` and return `Ok(())` when the corresponding op callback is `None`.
/// - All other commands return `Err(VlcError::Generic(...))` (`VLC_EGENERIC`)
///   when their op callback is `None`.
pub fn vlc_extension_VaControl(
    mgr: &mut ExtensionsManager,
    control: ExtensionControl<'_>,
    ext: &mut Extension,
) -> VlcResult<()> {
    let Some(ops) = mgr.ops else {
        return if let Some(pf_control) = mgr.pf_control {
            pf_control(mgr, ext, control)
        } else {
            Err(VlcError::Unsupported(
                "extensions manager has neither ops nor pf_control".into(),
            ))
        };
    };

    match control {
        ExtensionControl::Activate => {
            if let Some(activate) = ops.activate {
                activate(mgr, ext)
            } else {
                Err(VlcError::Generic(
                    "extension activate callback is not set".into(),
                ))
            }
        }
        ExtensionControl::Deactivate => {
            if let Some(deactivate) = ops.deactivate {
                deactivate(mgr, ext)
            } else {
                Err(VlcError::Generic(
                    "extension deactivate callback is not set".into(),
                ))
            }
        }
        ExtensionControl::IsActivated(is_activated) => {
            *is_activated = match ops.is_activated {
                Some(f) => f(mgr, ext),
                None => false,
            };
            Ok(())
        }
        ExtensionControl::HasMenu(has_menu) => {
            *has_menu = match ops.has_menu {
                Some(f) => f(mgr, ext),
                None => false,
            };
            Ok(())
        }
        ExtensionControl::GetMenu { titles, ids } => {
            if let Some(get_menu) = ops.get_menu {
                get_menu(mgr, ext, titles, ids)
            } else {
                Err(VlcError::Generic(
                    "extension get_menu callback is not set".into(),
                ))
            }
        }
        ExtensionControl::TriggerOnly(trigger_only) => {
            *trigger_only = match ops.trigger_only {
                Some(f) => f(mgr, ext),
                None => false,
            };
            Ok(())
        }
        ExtensionControl::Trigger => {
            if let Some(trigger) = ops.trigger {
                trigger(mgr, ext)
            } else {
                Err(VlcError::Generic(
                    "extension trigger callback is not set".into(),
                ))
            }
        }
        ExtensionControl::TriggerMenu(id) => {
            if let Some(trigger_menu) = ops.trigger_menu {
                trigger_menu(mgr, ext, id)
            } else {
                Err(VlcError::Generic(
                    "extension trigger_menu callback is not set".into(),
                ))
            }
        }
        ExtensionControl::SetInput(item) => {
            if let Some(set_input) = ops.set_input {
                set_input(mgr, ext, item)
            } else {
                Err(VlcError::Generic(
                    "extension set_input callback is not set".into(),
                ))
            }
        }
        ExtensionControl::PlayingChanged(state) => {
            if let Some(playing_changed) = ops.playing_changed {
                playing_changed(mgr, ext, state)
            } else {
                Err(VlcError::Generic(
                    "extension playing_changed callback is not set".into(),
                ))
            }
        }
        ExtensionControl::MetaChanged => {
            if let Some(meta_changed) = ops.meta_changed {
                meta_changed(mgr, ext)
            } else {
                Err(VlcError::Generic(
                    "extension meta_changed callback is not set".into(),
                ))
            }
        }
    }
}

/* -------------------------------------------------------------------------- */
/* Convenience wrappers (inline helpers & macros from vlc_extensions.h)       */
/* -------------------------------------------------------------------------- */

#[inline]
pub fn extension_Control(
    mgr: &mut ExtensionsManager,
    control: ExtensionControl<'_>,
    ext: &mut Extension,
) -> VlcResult<()> {
    vlc_extension_VaControl(mgr, control, ext)
}

#[inline]
pub fn vlc_extension_GetBool(
    mgr: &mut ExtensionsManager,
    ext: &mut Extension,
    cmd: ExtensionControlCommand,
    default: bool,
) -> bool {
    let mut b = default;
    let res = match cmd {
        ExtensionControlCommand::IsActivated => {
            extension_Control(mgr, ExtensionControl::IsActivated(&mut b), ext)
        }
        ExtensionControlCommand::HasMenu => {
            extension_Control(mgr, ExtensionControl::HasMenu(&mut b), ext)
        }
        ExtensionControlCommand::TriggerOnly => {
            extension_Control(mgr, ExtensionControl::TriggerOnly(&mut b), ext)
        }
        _ => return default,
    };
    if res.is_ok() { b } else { default }
}

#[inline]
pub fn extension_Activate(mgr: &mut ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::Activate, ext)
}

#[inline]
pub fn extension_Trigger(mgr: &mut ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::Trigger, ext)
}

#[inline]
pub fn extension_Deactivate(mgr: &mut ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::Deactivate, ext)
}

#[inline]
pub fn extension_IsActivated(mgr: &mut ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_GetBool(mgr, ext, ExtensionControlCommand::IsActivated, false)
}

#[inline]
pub fn extension_HasMenu(mgr: &mut ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_GetBool(mgr, ext, ExtensionControlCommand::HasMenu, false)
}

#[inline]
pub fn extension_GetMenu(
    mgr: &mut ExtensionsManager,
    ext: &mut Extension,
) -> VlcResult<(Vec<String>, Vec<u16>)> {
    let mut titles = Vec::new();
    let mut ids = Vec::new();
    extension_Control(
        mgr,
        ExtensionControl::GetMenu {
            titles: &mut titles,
            ids: &mut ids,
        },
        ext,
    )?;
    Ok((titles, ids))
}

#[inline]
pub fn extension_TriggerMenu(
    mgr: &mut ExtensionsManager,
    ext: &mut Extension,
    id: u16,
) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::TriggerMenu(i32::from(id)), ext)
}

#[inline]
pub fn extension_SetInput(
    mgr: &mut ExtensionsManager,
    ext: &mut Extension,
    item: Option<&ExtensionInputItem>,
) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::SetInput(item), ext)
}

#[inline]
pub fn extension_PlayingChanged(
    mgr: &mut ExtensionsManager,
    ext: &mut Extension,
    state: i32,
) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::PlayingChanged(state), ext)
}

#[inline]
pub fn extension_MetaChanged(mgr: &mut ExtensionsManager, ext: &mut Extension) -> VlcResult<()> {
    extension_Control(mgr, ExtensionControl::MetaChanged, ext)
}

#[inline]
pub fn extension_TriggerOnly(mgr: &mut ExtensionsManager, ext: &mut Extension) -> bool {
    vlc_extension_GetBool(mgr, ext, ExtensionControlCommand::TriggerOnly, false)
}

/* -------------------------------------------------------------------------- */
/* Extension dialogs & widgets (include/vlc_extensions.h)                     */
/* -------------------------------------------------------------------------- */

/// User interface event types (`extension_dialog_event_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEvent {
    Click,
    Close,
}

/// Widget types (`extension_widget_type_e`).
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

/// Drop-down or list widget entry (`struct extension_widget_value_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionWidgetValue {
    pub id: i32,
    pub text: String,
    pub selected: bool,
}

/// Widget descriptor for extension dialogs (`struct extension_widget_t`).
#[derive(Debug, Clone)]
pub struct ExtensionWidget {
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
}

impl ExtensionWidget {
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
            spin_loops: 0,
            kill: false,
            update: false,
        }
    }
}

/// Dialog descriptor for extensions (`struct extension_dialog_t`).
#[derive(Debug, Default)]
pub struct ExtensionDialog {
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub widgets: Vec<ExtensionWidget>,
    pub hide: bool,
    pub kill: bool,
}

/* -------------------------------------------------------------------------- */
/* Unit tests                                                                 */
/* -------------------------------------------------------------------------- */

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockState {
        activated: bool,
        triggered_count: u32,
        last_menu_id: Option<i32>,
        last_input_uri: Option<String>,
        last_playing_state: Option<i32>,
        meta_changed_count: u32,
    }

    fn mock_activate(mgr: &mut ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.activated = true;
        Ok(())
    }

    fn mock_deactivate(mgr: &mut ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.activated = false;
        Ok(())
    }

    fn mock_is_activated(mgr: &mut ExtensionsManager, _ext: &mut Extension) -> bool {
        mgr.sys
            .as_ref()
            .and_then(|s| s.downcast_ref::<MockState>())
            .is_some_and(|s| s.activated)
    }

    fn mock_has_menu(_mgr: &mut ExtensionsManager, _ext: &mut Extension) -> bool {
        true
    }

    fn mock_get_menu(
        _mgr: &mut ExtensionsManager,
        _ext: &mut Extension,
        titles: &mut Vec<String>,
        ids: &mut Vec<u16>,
    ) -> VlcResult<()> {
        titles.push("Fetch Metadata".into());
        ids.push(42);
        Ok(())
    }

    fn mock_trigger(mgr: &mut ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.triggered_count += 1;
        Ok(())
    }

    fn mock_trigger_menu(
        mgr: &mut ExtensionsManager,
        _ext: &mut Extension,
        id: i32,
    ) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.last_menu_id = Some(id);
        Ok(())
    }

    fn mock_set_input(
        mgr: &mut ExtensionsManager,
        _ext: &mut Extension,
        item: Option<&ExtensionInputItem>,
    ) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.last_input_uri = item.map(|i| i.uri.clone());
        Ok(())
    }

    fn mock_playing_changed(
        mgr: &mut ExtensionsManager,
        _ext: &mut Extension,
        playing_state: i32,
    ) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.last_playing_state = Some(playing_state);
        Ok(())
    }

    fn mock_meta_changed(mgr: &mut ExtensionsManager, _ext: &mut Extension) -> VlcResult<()> {
        let state = mgr
            .sys
            .as_mut()
            .and_then(|s| s.downcast_mut::<MockState>())
            .ok_or_else(|| VlcError::Generic("missing mock state".into()))?;
        state.meta_changed_count += 1;
        Ok(())
    }

    #[test]
    fn ops_dispatch_covers_all_extension_controls() {
        let mut mgr = ExtensionsManager::with_ops(VlcExtensionsManagerOperations {
            activate: Some(mock_activate),
            deactivate: Some(mock_deactivate),
            is_activated: Some(mock_is_activated),
            has_menu: Some(mock_has_menu),
            get_menu: Some(mock_get_menu),
            trigger_only: None,
            trigger: Some(mock_trigger),
            trigger_menu: Some(mock_trigger_menu),
            set_input: Some(mock_set_input),
            playing_changed: Some(mock_playing_changed),
            meta_changed: Some(mock_meta_changed),
        });
        mgr.sys = Some(Box::new(MockState::default()));
        let mut ext = Extension::new("vlsub", "VLSub");

        assert!(!extension_IsActivated(&mut mgr, &mut ext));
        assert!(extension_Activate(&mut mgr, &mut ext).is_ok());
        assert!(extension_IsActivated(&mut mgr, &mut ext));

        assert!(extension_HasMenu(&mut mgr, &mut ext));
        let (titles, ids) = extension_GetMenu(&mut mgr, &mut ext).unwrap();
        assert_eq!(titles, vec!["Fetch Metadata"]);
        assert_eq!(ids, vec![42]);

        // Unset `trigger_only` defaults to `false` with Ok(()).
        assert!(!extension_TriggerOnly(&mut mgr, &mut ext));

        assert!(extension_Trigger(&mut mgr, &mut ext).is_ok());
        assert!(extension_TriggerMenu(&mut mgr, &mut ext, 42).is_ok());

        let item = ExtensionInputItem::new("Demo", "file:///demo.mkv");
        assert!(extension_SetInput(&mut mgr, &mut ext, Some(&item)).is_ok());
        assert!(extension_PlayingChanged(&mut mgr, &mut ext, 2).is_ok());
        assert!(extension_MetaChanged(&mut mgr, &mut ext).is_ok());

        assert!(extension_Deactivate(&mut mgr, &mut ext).is_ok());
        assert!(!extension_IsActivated(&mut mgr, &mut ext));

        let state = mgr.sys.as_ref().unwrap().downcast_ref::<MockState>().unwrap();
        assert_eq!(state.triggered_count, 1);
        assert_eq!(state.last_menu_id, Some(42));
        assert_eq!(state.last_input_uri.as_deref(), Some("file:///demo.mkv"));
        assert_eq!(state.last_playing_state, Some(2));
        assert_eq!(state.meta_changed_count, 1);
    }

    #[test]
    fn unset_ops_defaults_match_c_behavior() {
        let mut mgr = ExtensionsManager::with_ops(VlcExtensionsManagerOperations::default());
        let mut ext = Extension::new("empty", "Empty");

        let mut flag = true;
        assert!(vlc_extension_VaControl(
            &mut mgr,
            ExtensionControl::IsActivated(&mut flag),
            &mut ext
        )
        .is_ok());
        assert!(!flag);

        flag = true;
        assert!(vlc_extension_VaControl(
            &mut mgr,
            ExtensionControl::HasMenu(&mut flag),
            &mut ext
        )
        .is_ok());
        assert!(!flag);

        flag = true;
        assert!(vlc_extension_VaControl(
            &mut mgr,
            ExtensionControl::TriggerOnly(&mut flag),
            &mut ext
        )
        .is_ok());
        assert!(!flag);

        assert!(matches!(
            extension_Activate(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_Deactivate(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_GetMenu(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_Trigger(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_TriggerMenu(&mut mgr, &mut ext, 1),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_SetInput(&mut mgr, &mut ext, None),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_PlayingChanged(&mut mgr, &mut ext, 1),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            extension_MetaChanged(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn legacy_pf_control_fallback_when_ops_none() {
        fn legacy_handler(
            _mgr: &mut ExtensionsManager,
            ext: &mut Extension,
            control: ExtensionControl<'_>,
        ) -> VlcResult<()> {
            match control {
                ExtensionControl::Activate => {
                    ext.version = "1.0".into();
                    Ok(())
                }
                ExtensionControl::IsActivated(b) => {
                    *b = ext.version == "1.0";
                    Ok(())
                }
                _ => Err(VlcError::Generic("unsupported in legacy handler".into())),
            }
        }

        let mut mgr = ExtensionsManager::with_legacy_control(legacy_handler);
        let mut ext = Extension::new("legacy", "Legacy");

        assert!(!extension_IsActivated(&mut mgr, &mut ext));
        assert!(extension_Activate(&mut mgr, &mut ext).is_ok());
        assert!(extension_IsActivated(&mut mgr, &mut ext));
        assert!(matches!(
            extension_Trigger(&mut mgr, &mut ext),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn control_command_conversion_round_trip() {
        assert_eq!(
            ExtensionControlCommand::try_from(EXTENSION_ACTIVATE),
            Ok(ExtensionControlCommand::Activate)
        );
        assert_eq!(
            ExtensionControlCommand::try_from(EXTENSION_META_CHANGED),
            Ok(ExtensionControlCommand::MetaChanged)
        );
        assert!(matches!(
            ExtensionControlCommand::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
