//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/windows/extensions/VLCExtensionsDialogProvider.m`
//!
//! Upstream provenance:
//! - `modules/gui/macosx/windows/extensions/VLCExtensionsDialogProvider.m` (GPL-2.0-or-later)
//! - `include/vlc_extensions.h` (LGPL-2.1-or-later)
//! - Copyright (C) 2010-2015 VLC authors and VideoLAN

use std::collections::HashMap;

use crate::prelude::*;

/// Event type dispatched for extension dialogs (`"dialog-extension"`).
pub const DIALOG_EXTENSION_EVENT_TYPE: &str = "dialog-extension";

/// Default CSS stylesheet prepended to HTML, label, and text-field widget content.
pub const DEFAULT_STYLE_CSS: &str =
    "<style>*{ font-family: -apple-system-body, -apple-system, HelveticaNeue, Arial, sans-serif; }</style>";

/// Fallback row index used when a widget specifies a 1-based row `< 1` (`row < 0` in 0-based coordinates).
pub const DEFAULT_FALLBACK_ROW: i32 = 4;

/// Window style mask bit: titled window (`NSWindowStyleMaskTitled`).
pub const WINDOW_STYLE_TITLED: u32 = 1 << 0;
/// Window style mask bit: closable window (`NSWindowStyleMaskClosable`).
pub const WINDOW_STYLE_CLOSABLE: u32 = 1 << 1;
/// Window style mask bit: resizable window (`NSWindowStyleMaskResizable`).
pub const WINDOW_STYLE_RESIZABLE: u32 = 1 << 3;

/// Widget types mirroring `extension_widget_type_e`.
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

/// A selectable value entry for drop-down and list widgets (`extension_widget_value_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidgetValue {
    pub id: i32,
    pub text: String,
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

/// User interface event types forwarded to the extension owner (`extension_dialog_event_e`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ExtensionDialogEvent {
    Click { widget_index: usize },
    Close,
}

/// Widget descriptor mirroring `extension_widget_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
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
    pub sys_intf_created: bool,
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
            sys_intf_created: false,
        }
    }
}

/// Dialog descriptor mirroring `extension_dialog_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionDialog {
    pub id: u64,
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub widgets: Vec<Option<ExtensionWidget>>,
    pub hide: bool,
    pub kill: bool,
    pub has_sys_intf: bool,
    pub cond_signaled_count: usize,
    pub events: Vec<ExtensionDialogEvent>,
}

impl ExtensionDialog {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            width: 0,
            height: 0,
            widgets: Vec::new(),
            hide: false,
            kill: false,
            has_sys_intf: false,
            cond_signaled_count: 0,
            events: Vec::new(),
        }
    }

    /// Equivalent to `extension_DialogClosed`.
    pub fn emit_closed(&mut self) {
        self.events.push(ExtensionDialogEvent::Close);
    }

    /// Equivalent to `extension_WidgetClicked`.
    pub fn emit_widget_clicked(&mut self, widget_index: usize) {
        self.events
            .push(ExtensionDialogEvent::Click { widget_index });
    }
}

/// Grid placement computed for a widget inside `VLCDialogGridView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GridPlacement {
    pub row: i32,
    pub column: i32,
    pub row_span: i32,
    pub col_span: i32,
}

impl GridPlacement {
    /// Computes zero-based grid coordinates and spans from a widget descriptor.
    ///
    /// Matches `updateWidgets:` in `VLCExtensionsDialogProvider.m`:
    /// - `row = widget->i_row - 1`
    /// - `col = widget->i_column - 1`
    /// - `hsp = MAX(1, widget->i_horiz_span)`
    /// - `vsp = MAX(1, widget->i_vert_span)`
    /// - if `row < 0`, falls back to `(row = 4, col = 0)`.
    pub fn from_widget(widget: &ExtensionWidget) -> Self {
        let mut row = widget.row - 1;
        let mut column = widget.column - 1;
        let col_span = widget.horiz_span.max(1);
        let row_span = widget.vert_span.max(1);
        if row < 0 {
            row = DEFAULT_FALLBACK_ROW;
            column = 0;
        }
        Self {
            row,
            column,
            row_span,
            col_span,
        }
    }
}

/// Row entry stored in a `VLCDialogList` control.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogListEntry {
    pub id: i32,
    pub text: String,
}

/// Concrete macOS dialog control state created by `createControlFromWidget`.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogControlKind {
    Html {
        html: String,
        needs_display: bool,
    },
    Label {
        styled_html: String,
        editable: bool,
        bordered: bool,
        draws_background: bool,
        selectable: bool,
    },
    TextField {
        text: String,
        styled_html: String,
    },
    PasswordField {
        text: String,
        styled_html: String,
    },
    CheckBox {
        title: String,
        checked: bool,
    },
    Button {
        title: String,
    },
    PopUpButton {
        items: Vec<String>,
        selected_index: Option<usize>,
    },
    List {
        entries: Vec<DialogListEntry>,
        selected_indices: Vec<usize>,
        allows_multiple_selection: bool,
    },
    Image {
        path: Option<String>,
    },
    SpinIcon {
        animating: bool,
        displayed_when_stopped: bool,
        uses_threaded_animation: bool,
    },
}

/// UI control wrapper associated with a widget index in a `DialogWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogControl {
    pub widget_index: usize,
    pub hidden: bool,
    pub placement: Option<GridPlacement>,
    pub kind: DialogControlKind,
}

/// Window state representing `VLCDialogWindow` and its `VLCDialogGridView` content.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogWindow {
    pub dialog_id: u64,
    pub title: String,
    pub visible: bool,
    pub centered: bool,
    pub has_lock: bool,
    pub released_when_closed: bool,
    pub style_mask: u32,
    pub size: (f64, f64),
    pub controls: HashMap<usize, DialogControl>,
}

impl DialogWindow {
    pub fn new(dialog_id: u64, title: impl Into<String>) -> Self {
        Self {
            dialog_id,
            title: title.into(),
            visible: false,
            centered: false,
            has_lock: false,
            released_when_closed: false,
            style_mask: WINDOW_STYLE_TITLED | WINDOW_STYLE_CLOSABLE | WINDOW_STYLE_RESIZABLE,
            size: (1.0, 1.0),
            controls: HashMap::new(),
        }
    }

    /// Computes constrained window frame size according to grid content bounds.
    pub fn flex_size(&self, frame_size: (f64, f64)) -> (f64, f64) {
        let mut max_col = 1_i32;
        let mut max_row = 1_i32;
        for control in self.controls.values() {
            if let Some(p) = control.placement {
                max_col = max_col.max(p.column.saturating_add(p.col_span));
                max_row = max_row.max(p.row.saturating_add(p.row_span));
            }
        }
        let min_width = (max_col as f64) * 32.0;
        let min_height = (max_row as f64) * 24.0;
        (frame_size.0.max(min_width), frame_size.1.max(min_height))
    }
}

/// Formats widget text with the default Cocoa extension dialog stylesheet.
pub fn format_styled_html(text: Option<&str>) -> String {
    let body = text.unwrap_or("");
    let mut out = String::with_capacity(DEFAULT_STYLE_CSS.len() + body.len());
    out.push_str(DEFAULT_STYLE_CSS);
    out.push_str(body);
    out
}

/// Creates a UI control from an `ExtensionWidget` (port of `createControlFromWidget`).
pub fn create_control_from_widget(
    widget: &ExtensionWidget,
    widget_index: usize,
) -> VlcResult<DialogControl> {
    if widget.sys_intf_created {
        return Err(VlcError::InvalidArg(format!(
            "widget {widget_index} already has an attached UI control"
        )));
    }

    let kind = match widget.widget_type {
        ExtensionWidgetType::Html => DialogControlKind::Html {
            html: String::new(),
            needs_display: false,
        },
        ExtensionWidgetType::Label => DialogControlKind::Label {
            styled_html: String::new(),
            editable: false,
            bordered: false,
            draws_background: false,
            selectable: true,
        },
        ExtensionWidgetType::TextField => DialogControlKind::TextField {
            text: String::new(),
            styled_html: String::new(),
        },
        ExtensionWidgetType::Password => DialogControlKind::PasswordField {
            text: String::new(),
            styled_html: String::new(),
        },
        ExtensionWidgetType::CheckBox => DialogControlKind::CheckBox {
            title: String::new(),
            checked: false,
        },
        ExtensionWidgetType::Button => DialogControlKind::Button {
            title: String::new(),
        },
        ExtensionWidgetType::Dropdown => DialogControlKind::PopUpButton {
            items: Vec::new(),
            selected_index: None,
        },
        ExtensionWidgetType::List => DialogControlKind::List {
            entries: Vec::new(),
            selected_indices: Vec::new(),
            allows_multiple_selection: true,
        },
        ExtensionWidgetType::Image => DialogControlKind::Image { path: None },
        ExtensionWidgetType::SpinIcon => DialogControlKind::SpinIcon {
            animating: true,
            displayed_when_stopped: true,
            uses_threaded_animation: true,
        },
    };

    Ok(DialogControl {
        widget_index,
        hidden: false,
        placement: None,
        kind,
    })
}

/// Updates an existing `DialogControl` from an `ExtensionWidget` (port of `updateControlFromWidget`).
///
/// For `Dropdown` controls, returns `Some(selected_index)` when a selection synchronization
/// (`popUpSelectionChanged:`) should be applied back onto `widget.values`.
pub fn update_control_from_widget(
    control: &mut DialogControl,
    widget: &ExtensionWidget,
) -> VlcResult<Option<Option<usize>>> {
    match (&mut control.kind, widget.widget_type) {
        (
            DialogControlKind::Html {
                html,
                needs_display,
            },
            ExtensionWidgetType::Html,
        ) => {
            *html = format_styled_html(widget.text.as_deref());
            *needs_display = true;
            Ok(None)
        }
        (DialogControlKind::Label { styled_html, .. }, ExtensionWidgetType::Label) => {
            if let Some(text) = widget.text.as_deref() {
                *styled_html = format_styled_html(Some(text));
            }
            Ok(None)
        }
        (
            DialogControlKind::TextField { text, styled_html },
            ExtensionWidgetType::TextField,
        )
        | (
            DialogControlKind::PasswordField { text, styled_html },
            ExtensionWidgetType::Password,
        ) => {
            if let Some(raw) = widget.text.as_deref() {
                *text = raw.to_string();
                *styled_html = format_styled_html(Some(raw));
            }
            Ok(None)
        }
        (
            DialogControlKind::CheckBox { title, checked },
            ExtensionWidgetType::CheckBox,
        ) => {
            *title = widget.text.clone().unwrap_or_default();
            *checked = widget.checked;
            Ok(None)
        }
        (DialogControlKind::Button { title }, ExtensionWidgetType::Button) => {
            *title = widget.text.clone().unwrap_or_default();
            Ok(None)
        }
        (
            DialogControlKind::PopUpButton {
                items,
                selected_index,
            },
            ExtensionWidgetType::Dropdown,
        ) => {
            items.clear();
            for value in &widget.values {
                items.push(value.text.clone());
            }
            *selected_index = widget
                .values
                .iter()
                .position(|v| v.selected)
                .or_else(|| (!items.is_empty()).then_some(0));
            Ok(Some(*selected_index))
        }
        (DialogControlKind::List { entries, .. }, ExtensionWidgetType::List) => {
            entries.clear();
            for value in &widget.values {
                entries.push(DialogListEntry {
                    id: value.id,
                    text: value.text.clone(),
                });
            }
            Ok(None)
        }
        (DialogControlKind::Image { path }, ExtensionWidgetType::Image) => {
            *path = widget.text.clone();
            Ok(None)
        }
        (DialogControlKind::SpinIcon { animating, .. }, ExtensionWidgetType::SpinIcon) => {
            *animating = widget.spin_loops != 0;
            Ok(None)
        }
        _ => Err(VlcError::BadVar),
    }
}

/// Pure-Rust provider managing macOS extension dialog windows and widget events
/// (port of `VLCExtensionsDialogProvider`).
#[derive(Debug)]
pub struct VlcExtensionsDialogProvider {
    callback_registered: bool,
    windows: HashMap<u64, DialogWindow>,
}

impl Default for VlcExtensionsDialogProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcExtensionsDialogProvider {
    /// Initializes the provider and registers the extension dialog callback (`init`).
    pub fn new() -> Self {
        Self {
            callback_registered: true,
            windows: HashMap::new(),
        }
    }

    pub fn is_callback_registered(&self) -> bool {
        self.callback_registered
    }

    pub fn window(&self, dialog_id: u64) -> Option<&DialogWindow> {
        self.windows.get(&dialog_id)
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    /// Handles an incoming dialog event by type (`performEventWithObject:ofType:`).
    pub fn perform_event_with_object(
        &mut self,
        event_type: &str,
        dialog: &mut ExtensionDialog,
    ) -> VlcResult<Option<&DialogWindow>> {
        if event_type == DIALOG_EXTENSION_EVENT_TYPE {
            self.update_extension_dialog(dialog)?;
            Ok(self.windows.get(&dialog.id))
        } else {
            Err(VlcError::Unsupported(format!(
                "unhandled dialog type: '{event_type}'"
            )))
        }
    }

    /// Handles button or checkbox click events (`triggerClick:`).
    pub fn trigger_click(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        checked_state: Option<bool>,
    ) -> VlcResult<()> {
        let slot = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|opt| opt.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget {widget_index} not found")))?;

        match slot.widget_type {
            ExtensionWidgetType::Button => {
                dialog.emit_widget_clicked(widget_index);
            }
            ExtensionWidgetType::CheckBox => {
                let next_checked = checked_state.unwrap_or(!slot.checked);
                slot.checked = next_checked;
                if let Some(window) = self.windows.get_mut(&dialog.id) {
                    if let Some(control) = window.controls.get_mut(&widget_index) {
                        if let DialogControlKind::CheckBox { checked, .. } = &mut control.kind {
                            *checked = next_checked;
                        }
                    }
                }
            }
            _ => {
                return Err(VlcError::BadVar);
            }
        }
        Ok(())
    }

    /// Synchronizes text or password field edits back into `widget.text` (`syncTextField:`).
    pub fn sync_text_field(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        new_value: &str,
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|opt| opt.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget {widget_index} not found")))?;

        match widget.widget_type {
            ExtensionWidgetType::TextField | ExtensionWidgetType::Password => {
                widget.text = Some(new_value.to_string());
                if let Some(window) = self.windows.get_mut(&dialog.id) {
                    if let Some(control) = window.controls.get_mut(&widget_index) {
                        match &mut control.kind {
                            DialogControlKind::TextField { text, .. }
                            | DialogControlKind::PasswordField { text, .. } => {
                                *text = new_value.to_string();
                            }
                            _ => {}
                        }
                    }
                }
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Synchronizes list selection changes (`tableViewSelectionDidChange:`).
    pub fn table_view_selection_did_change(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        selected_indices: &[usize],
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|opt| opt.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget {widget_index} not found")))?;

        if widget.widget_type != ExtensionWidgetType::List {
            return Err(VlcError::BadVar);
        }

        for (i, value) in widget.values.iter_mut().enumerate() {
            value.selected = selected_indices.contains(&i);
        }

        if let Some(window) = self.windows.get_mut(&dialog.id) {
            if let Some(control) = window.controls.get_mut(&widget_index) {
                if let DialogControlKind::List {
                    selected_indices: stored,
                    ..
                } = &mut control.kind
                {
                    *stored = selected_indices.to_vec();
                }
            }
        }
        Ok(())
    }

    /// Synchronizes pop-up selection changes (`popUpSelectionChanged:`).
    pub fn pop_up_selection_changed(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        selected_index: Option<usize>,
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|opt| opt.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget {widget_index} not found")))?;

        if widget.widget_type != ExtensionWidgetType::Dropdown {
            return Err(VlcError::BadVar);
        }

        for (i, value) in widget.values.iter_mut().enumerate() {
            value.selected = selected_index == Some(i);
        }

        if let Some(window) = self.windows.get_mut(&dialog.id) {
            if let Some(control) = window.controls.get_mut(&widget_index) {
                if let DialogControlKind::PopUpButton {
                    selected_index: stored,
                    ..
                } = &mut control.kind
                {
                    *stored = selected_index;
                }
            }
        }
        Ok(())
    }

    /// Computes constrained resize dimensions for a dialog window (`windowWillResize:toSize:`).
    pub fn window_will_resize(
        &self,
        dialog_id: u64,
        frame_size: (f64, f64),
    ) -> VlcResult<(f64, f64)> {
        let window = self
            .windows
            .get(&dialog_id)
            .ok_or_else(|| VlcError::NotFound(format!("dialog window {dialog_id} not found")))?;
        Ok(window.flex_size(frame_size))
    }

    /// Handles window close requests (`windowShouldClose:`).
    pub fn window_should_close(&mut self, dialog: &mut ExtensionDialog) -> bool {
        dialog.emit_closed();
        if dialog.has_sys_intf {
            self.windows.remove(&dialog.id);
            dialog.has_sys_intf = false;
        }
        true
    }

    /// Creates, updates, lays out, or destroys controls for all widgets (`updateWidgets:`).
    pub fn update_widgets(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        let dialog_id = dialog.id;
        let mut popup_syncs: Vec<(usize, Option<usize>)> = Vec::new();

        for (idx, widget_slot) in dialog.widgets.iter_mut().enumerate() {
            let Some(widget) = widget_slot.as_mut() else {
                continue;
            };

            let should_destroy = widget.kill;
            let mut needs_update = widget.update;

            if !widget.sys_intf_created && !should_destroy {
                let mut control = create_control_from_widget(widget, idx)?;
                if let Some(sel) = update_control_from_widget(&mut control, widget)? {
                    popup_syncs.push((idx, sel));
                }
                control.hidden = widget.hide;
                widget.sys_intf_created = true;
                needs_update = true;
                if let Some(window) = self.windows.get_mut(&dialog_id) {
                    window.controls.insert(idx, control);
                }
            }

            if needs_update && !should_destroy {
                if let Some(window) = self.windows.get_mut(&dialog_id) {
                    if let Some(control) = window.controls.get_mut(&idx) {
                        if let Some(sel) = update_control_from_widget(control, widget)? {
                            popup_syncs.push((idx, sel));
                        }
                        control.hidden = widget.hide;
                        control.placement = Some(GridPlacement::from_widget(widget));
                    }
                }
                widget.update = false;
            }

            if should_destroy {
                if let Some(window) = self.windows.get_mut(&dialog_id) {
                    window.controls.remove(&idx);
                }
                widget.sys_intf_created = false;
            }
        }

        for (idx, sel) in popup_syncs {
            self.pop_up_selection_changed(dialog, idx, sel)?;
        }
        Ok(())
    }

    /// Creates a new dialog window and builds its widgets (`createExtensionDialog:`).
    pub fn create_extension_dialog(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        let should_destroy = dialog.kill;
        if !should_destroy {
            let window = DialogWindow::new(dialog.id, dialog.title.clone());
            self.windows.insert(dialog.id, window);
            dialog.has_sys_intf = true;
        }

        self.update_widgets(dialog)?;

        if should_destroy {
            self.windows.remove(&dialog.id);
            dialog.has_sys_intf = false;
        }

        Ok(())
    }

    /// Destroys an existing dialog window (`destroyExtensionDialog:`).
    pub fn destroy_extension_dialog(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        if !dialog.has_sys_intf || self.windows.remove(&dialog.id).is_none() {
            return Err(VlcError::Generic("dialog window not found".to_string()));
        }

        for widget in dialog.widgets.iter_mut().flatten() {
            widget.sys_intf_created = false;
        }
        dialog.has_sys_intf = false;
        dialog.cond_signaled_count += 1;
        Ok(())
    }

    /// Creates, updates, or destroys a dialog window (`updateExtensionDialog:`).
    pub fn update_extension_dialog(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        let has_window = dialog.has_sys_intf && self.windows.contains_key(&dialog.id);
        if dialog.kill && !has_window {
            // Extension could not be activated properly but tried to create a dialog: ignore.
            return Ok(());
        }

        if !dialog.kill && !has_window {
            self.create_extension_dialog(dialog)?;
            let visible = !dialog.hide;
            if let Some(window) = self.windows.get_mut(&dialog.id) {
                if visible {
                    window.centered = true;
                    window.visible = true;
                } else {
                    window.visible = false;
                }
                window.has_lock = false;
            }
        } else if !dialog.kill && has_window {
            if let Some(window) = self.windows.get_mut(&dialog.id) {
                window.has_lock = true;
            }
            self.update_widgets(dialog)?;
            let visible = !dialog.hide;
            if let Some(window) = self.windows.get_mut(&dialog.id) {
                if window.title != dialog.title {
                    window.title = dialog.title.clone();
                }
                window.has_lock = false;
                window.visible = visible;
            }
        } else if dialog.kill {
            self.destroy_extension_dialog(dialog)?;
        }

        dialog.cond_signaled_count += 1;
        Ok(())
    }

    /// Thread-safe entry point asking the manager to create/update/kill a dialog (`manageDialog:`).
    pub fn manage_dialog(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        self.update_extension_dialog(dialog)
    }
}

impl Drop for VlcExtensionsDialogProvider {
    fn drop(&mut self) {
        self.callback_registered = false;
        self.windows.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_placement_and_fallback_row() {
        let mut normal = ExtensionWidget::new(ExtensionWidgetType::Button);
        normal.row = 2;
        normal.column = 3;
        normal.horiz_span = 0;
        normal.vert_span = 2;
        assert_eq!(
            GridPlacement::from_widget(&normal),
            GridPlacement {
                row: 1,
                column: 2,
                row_span: 2,
                col_span: 1,
            }
        );

        let mut unpositioned = ExtensionWidget::new(ExtensionWidgetType::Label);
        unpositioned.row = 0;
        unpositioned.column = 5;
        assert_eq!(
            GridPlacement::from_widget(&unpositioned),
            GridPlacement {
                row: DEFAULT_FALLBACK_ROW,
                column: 0,
                row_span: 1,
                col_span: 1,
            }
        );
    }

    #[test]
    fn test_dialog_lifecycle_create_update_and_destroy() {
        let mut provider = VlcExtensionsDialogProvider::new();
        assert!(provider.is_callback_registered());

        let mut label = ExtensionWidget::new(ExtensionWidgetType::Label);
        label.text = Some("Hello".to_string());
        label.row = 1;
        label.column = 1;

        let mut dialog = ExtensionDialog::new(42, "Extension Test");
        dialog.widgets.push(None);
        dialog.widgets.push(Some(label));

        provider
            .perform_event_with_object(DIALOG_EXTENSION_EVENT_TYPE, &mut dialog)
            .expect("dialog-extension event must succeed");

        let win = provider.window(42).expect("window should be created");
        assert!(win.visible);
        assert!(win.centered);
        assert!(!win.has_lock);
        assert_eq!(win.title, "Extension Test");
        assert_eq!(dialog.cond_signaled_count, 1);

        let label_ctrl = win.controls.get(&1).expect("label control must exist");
        assert_eq!(
            label_ctrl.placement,
            Some(GridPlacement {
                row: 0,
                column: 0,
                row_span: 1,
                col_span: 1
            })
        );
        match &label_ctrl.kind {
            DialogControlKind::Label { styled_html, .. } => {
                assert!(styled_html.starts_with(DEFAULT_STYLE_CSS));
                assert!(styled_html.ends_with("Hello"));
            }
            other => panic!("unexpected control kind: {other:?}"),
        }

        dialog.title = "Updated Title".to_string();
        dialog.hide = true;
        provider.manage_dialog(&mut dialog).unwrap();
        let win = provider.window(42).unwrap();
        assert_eq!(win.title, "Updated Title");
        assert!(!win.visible);

        dialog.kill = true;
        provider.manage_dialog(&mut dialog).unwrap();
        assert!(provider.window(42).is_none());
        assert!(!dialog.has_sys_intf);
    }

    #[test]
    fn test_widget_interactions_click_text_dropdown_and_list() {
        let mut provider = VlcExtensionsDialogProvider::new();

        let mut btn = ExtensionWidget::new(ExtensionWidgetType::Button);
        btn.text = Some("Go".to_string());

        let mut chk = ExtensionWidget::new(ExtensionWidgetType::CheckBox);
        chk.text = Some("Enable".to_string());

        let mut txt = ExtensionWidget::new(ExtensionWidgetType::TextField);
        txt.text = Some("initial".to_string());

        let mut dd = ExtensionWidget::new(ExtensionWidgetType::Dropdown);
        dd.values = vec![
            ExtensionWidgetValue::new(1, "Alpha", false),
            ExtensionWidgetValue::new(2, "Beta", false),
        ];

        let mut list = ExtensionWidget::new(ExtensionWidgetType::List);
        list.values = vec![
            ExtensionWidgetValue::new(10, "Row 0", false),
            ExtensionWidgetValue::new(11, "Row 1", false),
        ];

        let mut dialog = ExtensionDialog::new(7, "Controls");
        dialog.widgets = vec![
            Some(btn),
            Some(chk),
            Some(txt),
            Some(dd),
            Some(list),
        ];

        provider.manage_dialog(&mut dialog).unwrap();

        // Dropdown auto-selects first item during initial updateControlFromWidget
        assert!(dialog.widgets[3].as_ref().unwrap().values[0].selected);
        assert!(!dialog.widgets[3].as_ref().unwrap().values[1].selected);

        provider.trigger_click(&mut dialog, 0, None).unwrap();
        provider.trigger_click(&mut dialog, 1, Some(true)).unwrap();
        provider
            .sync_text_field(&mut dialog, 2, "updated")
            .unwrap();
        provider
            .pop_up_selection_changed(&mut dialog, 3, Some(1))
            .unwrap();
        provider
            .table_view_selection_did_change(&mut dialog, 4, &[1])
            .unwrap();

        assert_eq!(dialog.events, vec![ExtensionDialogEvent::Click { widget_index: 0 }]);
        assert!(dialog.widgets[1].as_ref().unwrap().checked);
        assert_eq!(
            dialog.widgets[2].as_ref().unwrap().text.as_deref(),
            Some("updated")
        );
        assert!(!dialog.widgets[3].as_ref().unwrap().values[0].selected);
        assert!(dialog.widgets[3].as_ref().unwrap().values[1].selected);
        assert!(!dialog.widgets[4].as_ref().unwrap().values[0].selected);
        assert!(dialog.widgets[4].as_ref().unwrap().values[1].selected);
    }

    #[test]
    fn test_unhandled_event_kill_before_create_and_window_close() {
        let mut provider = VlcExtensionsDialogProvider::new();
        let mut dialog = ExtensionDialog::new(99, "Dead On Arrival");
        dialog.kill = true;

        // Kill before window creation must be ignored without error.
        provider.manage_dialog(&mut dialog).unwrap();
        assert_eq!(provider.window_count(), 0);
        assert_eq!(dialog.cond_signaled_count, 0);

        // Unsupported event type returns Unsupported error.
        let err = provider
            .perform_event_with_object("dialog-unknown", &mut dialog)
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Destroying missing window returns Generic error.
        let destroy_err = provider.destroy_extension_dialog(&mut dialog).unwrap_err();
        assert!(matches!(destroy_err, VlcError::Generic(_)));

        // Open then close via window_should_close emits Close event.
        dialog.kill = false;
        provider.manage_dialog(&mut dialog).unwrap();
        assert!(provider.window_should_close(&mut dialog));
        assert!(!dialog.has_sys_intf);
        assert_eq!(dialog.events, vec![ExtensionDialogEvent::Close]);
    }
}
