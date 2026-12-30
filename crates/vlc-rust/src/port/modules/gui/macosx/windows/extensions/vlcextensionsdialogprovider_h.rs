//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/extensions/VLCExtensionsDialogProvider.h`.
//!
//! Upstream provenance:
//! - `modules/gui/macosx/windows/extensions/VLCExtensionsDialogProvider.h`
//!   Copyright (C) 2005-2012 VLC authors and VideoLAN, licensed under GPL-2.0-or-later.
//! - Companion extension dialog contracts from `include/vlc_extensions.h`
//!   Copyright (C) 2009-2010 VideoLAN and authors, licensed under LGPL-2.1-or-later.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Event type string handled by `VLCExtensionsDialogProvider::perform_event_with_object`.
pub const DIALOG_EXTENSION_EVENT_TYPE: &str = "dialog-extension";

/// Default minimum chrome insets (horizontal/vertical) when computing window frame size.
pub const DEFAULT_CHROME_WIDTH_PADDING: f64 = 0.0;
pub const DEFAULT_CHROME_HEIGHT_PADDING: f64 = 28.0;
pub const DEFAULT_MIN_CELL_SIZE: f64 = 24.0;

/// Two-dimensional size mirroring Cocoa's `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DialogSize {
    pub width: f64,
    pub height: f64,
}

impl DialogSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Extension dialog UI event types (`extension_dialog_event_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEvent {
    /// Click on a widget (`EXTENSION_EVENT_CLICK`).
    Click,
    /// Close the dialog (`EXTENSION_EVENT_CLOSE`).
    Close,
}

/// Command dispatched by the UI to the extension dialog owner (`extension_dialog_command_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionDialogCommand {
    pub dialog_id: u64,
    pub event: ExtensionDialogEvent,
    pub widget_index: Option<usize>,
}

/// Supported extension widget types (`extension_widget_type_e`).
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

/// Item entry for dropdown and list widgets (`struct extension_widget_value_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidgetValue {
    pub i_id: i32,
    pub psz_text: String,
    pub b_selected: bool,
}

impl ExtensionWidgetValue {
    pub fn new(i_id: i32, psz_text: impl Into<String>) -> Self {
        Self {
            i_id,
            psz_text: psz_text.into(),
            b_selected: false,
        }
    }
}

/// Extension dialog widget descriptor (`extension_widget_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionWidget {
    pub widget_type: ExtensionWidgetType,
    pub psz_text: Option<String>,
    pub values: Vec<ExtensionWidgetValue>,
    pub b_checked: bool,
    pub i_row: i32,
    pub i_column: i32,
    pub i_horiz_span: i32,
    pub i_vert_span: i32,
    pub i_width: i32,
    pub i_height: i32,
    pub b_hide: bool,
    pub i_spin_loops: i32,
    pub b_kill: bool,
    pub b_update: bool,
    /// Mirrors whether `p_sys_intf` has been allocated by the GUI.
    pub has_control: bool,
}

impl ExtensionWidget {
    pub fn new(widget_type: ExtensionWidgetType) -> Self {
        Self {
            widget_type,
            psz_text: None,
            values: Vec::new(),
            b_checked: false,
            i_row: 1,
            i_column: 1,
            i_horiz_span: 1,
            i_vert_span: 1,
            i_width: 0,
            i_height: 0,
            b_hide: false,
            i_spin_loops: 0,
            b_kill: false,
            b_update: true,
            has_control: false,
        }
    }
}

/// Extension dialog descriptor (`extension_dialog_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionDialog {
    pub id: u64,
    pub psz_title: String,
    pub i_width: i32,
    pub i_height: i32,
    pub widgets: Vec<Option<ExtensionWidget>>,
    pub b_hide: bool,
    pub b_kill: bool,
    /// Mirrors non-null `p_sys_intf` (`VLCDialogWindow *`).
    pub has_window: bool,
    /// Set when `vlc_cond_signal(&p_dialog->cond)` is raised after UI processing.
    pub cond_signaled: bool,
    /// Recorded commands emitted via `extension_DialogCommand`.
    pub emitted_commands: Vec<ExtensionDialogCommand>,
}

impl ExtensionDialog {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            psz_title: title.into(),
            i_width: 0,
            i_height: 0,
            widgets: Vec::new(),
            b_hide: false,
            b_kill: false,
            has_window: false,
            cond_signaled: false,
            emitted_commands: Vec::new(),
        }
    }

    pub fn push_widget(&mut self, widget: ExtensionWidget) -> usize {
        let idx = self.widgets.len();
        self.widgets.push(Some(widget));
        idx
    }

    fn emit_command(&mut self, event: ExtensionDialogEvent, widget_index: Option<usize>) -> ExtensionDialogCommand {
        let cmd = ExtensionDialogCommand {
            dialog_id: self.id,
            event,
            widget_index,
        };
        self.emitted_commands.push(cmd.clone());
        cmd
    }
}

/// Layout placement of a widget inside `VLCDialogGridView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GridCellPlacement {
    pub widget_index: usize,
    pub widget_type: ExtensionWidgetType,
    pub row: i32,
    pub column: i32,
    pub row_span: i32,
    pub col_span: i32,
    pub hidden: bool,
    pub text: Option<String>,
    pub checked: bool,
    pub spin_active: bool,
    pub items: Vec<String>,
}

/// Pure-Rust representation of `@class VLCDialogWindow` declared in `VLCExtensionsDialogProvider.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogWindow {
    pub dialog_id: u64,
    pub title: String,
    pub visible: bool,
    pub closed: bool,
    pub has_lock: bool,
    pub has_delegate: bool,
    pub chrome_padding: DialogSize,
    pub content_size: DialogSize,
    pub placements: BTreeMap<usize, GridCellPlacement>,
}

impl VlcDialogWindow {
    pub fn new(dialog_id: u64, title: impl Into<String>) -> Self {
        Self {
            dialog_id,
            title: title.into(),
            visible: false,
            closed: false,
            has_lock: false,
            has_delegate: true,
            chrome_padding: DialogSize::new(
                DEFAULT_CHROME_WIDTH_PADDING,
                DEFAULT_CHROME_HEIGHT_PADDING,
            ),
            content_size: DialogSize::new(1.0, 1.0),
            placements: BTreeMap::new(),
        }
    }

    /// Computes minimum grid dimensions required by currently placed visible controls.
    pub fn minimum_content_size(&self) -> DialogSize {
        let mut max_col = 1_i32;
        let mut max_row = 1_i32;
        for placement in self.placements.values() {
            max_col = max_col.max(placement.column.saturating_add(placement.col_span));
            max_row = max_row.max(placement.row.saturating_add(placement.row_span));
        }
        DialogSize::new(
            (max_col as f64) * DEFAULT_MIN_CELL_SIZE,
            (max_row as f64) * DEFAULT_MIN_CELL_SIZE,
        )
    }

    /// Mirrors `[gridView flexSize:contentSize]`.
    pub fn flex_content_size(&self, requested_content: DialogSize) -> DialogSize {
        let min_size = self.minimum_content_size();
        DialogSize::new(
            requested_content.width.max(min_size.width),
            requested_content.height.max(min_size.height),
        )
    }
}

/// Pure-Rust port of the `@interface VLCExtensionsDialogProvider : NSObject <NSWindowDelegate>`
/// contract from `VLCExtensionsDialogProvider.h`.
#[derive(Debug, Default)]
pub struct VLCExtensionsDialogProvider {
    windows: HashMap<u64, VlcDialogWindow>,
}

impl VLCExtensionsDialogProvider {
    /// Creates a new `VLCExtensionsDialogProvider` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a read-only view of a managed dialog window, if present.
    pub fn window(&self, dialog_id: u64) -> Option<&VlcDialogWindow> {
        self.windows.get(&dialog_id)
    }

    /// `- (void)performEventWithObject:(NSValue *)o_value ofType:(const char *)type;`
    ///
    /// Dispatches `"dialog-extension"` events to `update_extension_dialog`.
    /// Returns `VlcError::Unsupported` for unrecognized dialog event types.
    pub fn perform_event_with_object(
        &mut self,
        dialog: &mut ExtensionDialog,
        event_type: &str,
    ) -> VlcResult<Option<VlcDialogWindow>> {
        if event_type == DIALOG_EXTENSION_EVENT_TYPE {
            self.update_extension_dialog(dialog)
        } else {
            Err(VlcError::Unsupported(format!(
                "unhandled dialog type: '{event_type}'"
            )))
        }
    }

    /// `- (void)triggerClick:(id)sender;`
    ///
    /// Handles button clicks (emitting `ExtensionDialogEvent::Click`) and checkbox toggles.
    pub fn trigger_click(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        checked_state: Option<bool>,
    ) -> VlcResult<Option<ExtensionDialogCommand>> {
        let widget_type = {
            let widget = dialog
                .widgets
                .get_mut(widget_index)
                .and_then(|slot| slot.as_mut())
                .ok_or_else(|| {
                    VlcError::NotFound(format!("widget index {widget_index} not found"))
                })?;
            match widget.widget_type {
                ExtensionWidgetType::Button => ExtensionWidgetType::Button,
                ExtensionWidgetType::CheckBox => {
                    widget.b_checked = checked_state.unwrap_or(!widget.b_checked);
                    ExtensionWidgetType::CheckBox
                }
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "triggerClick expected button or check box, got {other:?}"
                    )));
                }
            }
        };

        if widget_type == ExtensionWidgetType::Button {
            let cmd = dialog.emit_command(ExtensionDialogEvent::Click, Some(widget_index));
            Ok(Some(cmd))
        } else {
            Ok(None)
        }
    }

    /// `- (void)syncTextField:(NSNotification *)notification;`
    ///
    /// Synchronizes text from a `TextField` or `Password` control back to the extension widget.
    pub fn sync_text_field(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        value: &str,
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|slot| slot.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget index {widget_index} not found")))?;

        match widget.widget_type {
            ExtensionWidgetType::TextField | ExtensionWidgetType::Password => {
                widget.psz_text = Some(value.to_owned());
                Ok(())
            }
            other => Err(VlcError::InvalidArg(format!(
                "syncTextField expected text or password field, got {other:?}"
            ))),
        }
    }

    /// `- (void)tableViewSelectionDidChange:(NSNotification *)notification;`
    ///
    /// Updates `b_selected` across all values in a `List` widget from selected row indices.
    pub fn table_view_selection_did_change(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        selected_indices: &[usize],
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|slot| slot.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget index {widget_index} not found")))?;

        if widget.widget_type != ExtensionWidgetType::List {
            return Err(VlcError::InvalidArg(format!(
                "tableViewSelectionDidChange expected List widget, got {:?}",
                widget.widget_type
            )));
        }

        for (idx, val) in widget.values.iter_mut().enumerate() {
            val.b_selected = selected_indices.contains(&idx);
        }
        Ok(())
    }

    /// `- (void)popUpSelectionChanged:(id)sender;`
    ///
    /// Marks only the item at `selected_index` as selected in a `Dropdown` widget.
    pub fn pop_up_selection_changed(
        &mut self,
        dialog: &mut ExtensionDialog,
        widget_index: usize,
        selected_index: Option<usize>,
    ) -> VlcResult<()> {
        let widget = dialog
            .widgets
            .get_mut(widget_index)
            .and_then(|slot| slot.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("widget index {widget_index} not found")))?;

        if widget.widget_type != ExtensionWidgetType::Dropdown {
            return Err(VlcError::InvalidArg(format!(
                "popUpSelectionChanged expected Dropdown widget, got {:?}",
                widget.widget_type
            )));
        }

        for (idx, val) in widget.values.iter_mut().enumerate() {
            val.b_selected = selected_index == Some(idx);
        }
        Ok(())
    }

    /// `- (NSSize)windowWillResize:(NSWindow *)sender toSize:(NSSize)frameSize;`
    ///
    /// Converts `frameSize` to content rect size, applies `flexSize`, and restores frame chrome.
    pub fn window_will_resize(
        &self,
        window: &VlcDialogWindow,
        frame_size: DialogSize,
    ) -> DialogSize {
        let content_req = DialogSize::new(
            (frame_size.width - window.chrome_padding.width).max(0.0),
            (frame_size.height - window.chrome_padding.height).max(0.0),
        );
        let flexed = window.flex_content_size(content_req);
        DialogSize::new(
            flexed.width + window.chrome_padding.width,
            flexed.height + window.chrome_padding.height,
        )
    }

    /// `- (BOOL)windowShouldClose:(id)sender;`
    ///
    /// Emits `ExtensionDialogEvent::Close`, clears the window attachment, and allows closing.
    pub fn window_should_close(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<bool> {
        dialog.emit_command(ExtensionDialogEvent::Close, None);
        dialog.has_window = false;
        if let Some(mut window) = self.windows.remove(&dialog.id) {
            window.closed = true;
            window.visible = false;
            window.has_delegate = false;
        }
        Ok(true)
    }

    /// `- (void)updateWidgets:(extension_dialog_t *)dialog;`
    ///
    /// Creates, updates, positions, or destroys UI widget placements for all widgets in `dialog`.
    pub fn update_widgets(
        &mut self,
        dialog: &mut ExtensionDialog,
        window: &mut VlcDialogWindow,
    ) -> VlcResult<()> {
        for idx in 0..dialog.widgets.len() {
            let Some(widget) = dialog.widgets[idx].as_mut() else {
                continue;
            };

            let should_destroy = widget.b_kill;
            let mut update = widget.b_update;

            if !widget.has_control && !should_destroy {
                widget.has_control = true;
                update = true;
            }

            if update && !should_destroy {
                // Normalize 1-based grid coordinates as in upstream VLCExtensionsDialogProvider.m
                let mut row = widget.i_row - 1;
                let mut col = widget.i_column - 1;
                let hsp = widget.i_horiz_span.max(1);
                let vsp = widget.i_vert_span.max(1);
                if row < 0 {
                    row = 4;
                    col = 0;
                }

                if widget.widget_type == ExtensionWidgetType::Dropdown {
                    let has_selected = widget.values.iter().any(|v| v.b_selected);
                    if !has_selected {
                        if let Some(first) = widget.values.first_mut() {
                            first.b_selected = true;
                        }
                    }
                }

                let placement = GridCellPlacement {
                    widget_index: idx,
                    widget_type: widget.widget_type,
                    row,
                    column: col,
                    row_span: vsp,
                    col_span: hsp,
                    hidden: widget.b_hide,
                    text: widget.psz_text.clone(),
                    checked: widget.b_checked,
                    spin_active: widget.widget_type == ExtensionWidgetType::SpinIcon
                        && widget.i_spin_loops != 0,
                    items: widget
                        .values
                        .iter()
                        .map(|v| v.psz_text.clone())
                        .collect(),
                };
                window.placements.insert(idx, placement);
                widget.b_update = false;
            }

            if should_destroy {
                window.placements.remove(&idx);
                widget.has_control = false;
            }
        }

        window.content_size = window.minimum_content_size();
        Ok(())
    }

    /// `- (VLCDialogWindow *)createExtensionDialog:(extension_dialog_t *)p_dialog;`
    ///
    /// Allocates a new `VlcDialogWindow`, initializes its widgets, and tears it down if `b_kill` is set.
    pub fn create_extension_dialog(
        &mut self,
        dialog: &mut ExtensionDialog,
    ) -> VlcResult<Option<VlcDialogWindow>> {
        let should_destroy = dialog.b_kill;
        let mut window = VlcDialogWindow::new(dialog.id, dialog.psz_title.clone());
        if !should_destroy {
            dialog.has_window = true;
        }

        self.update_widgets(dialog, &mut window)?;

        if should_destroy {
            window.has_delegate = false;
            window.closed = true;
            window.visible = false;
            dialog.has_window = false;
            self.windows.remove(&dialog.id);
            Ok(None)
        } else {
            self.windows.insert(dialog.id, window.clone());
            Ok(Some(window))
        }
    }

    /// `- (int)destroyExtensionDialog:(extension_dialog_t *)o_value;`
    ///
    /// Destroys the active dialog window and signals the dialog condition flag.
    pub fn destroy_extension_dialog(&mut self, dialog: &mut ExtensionDialog) -> VlcResult<()> {
        if !dialog.has_window {
            return Err(VlcError::NotFound("dialog window not found".into()));
        }

        if let Some(mut window) = self.windows.remove(&dialog.id) {
            window.has_delegate = false;
            window.closed = true;
            window.visible = false;
        }

        dialog.has_window = false;
        dialog.cond_signaled = true;
        Ok(())
    }

    /// `- (VLCDialogWindow *)updateExtensionDialog:(NSValue *)o_value;`
    ///
    /// Creates, updates, or destroys the dialog window to match `dialog` state and signals `cond`.
    pub fn update_extension_dialog(
        &mut self,
        dialog: &mut ExtensionDialog,
    ) -> VlcResult<Option<VlcDialogWindow>> {
        if dialog.b_kill && !dialog.has_window {
            return Ok(None);
        }

        let result_window = if !dialog.b_kill && !dialog.has_window {
            let mut window = self
                .create_extension_dialog(dialog)?
                .ok_or_else(|| VlcError::Generic("failed to create dialog window".into()))?;
            window.visible = !dialog.b_hide;
            window.has_lock = false;
            self.windows.insert(dialog.id, window.clone());
            Some(window)
        } else if !dialog.b_kill && dialog.has_window {
            let mut window = self
                .windows
                .remove(&dialog.id)
                .unwrap_or_else(|| VlcDialogWindow::new(dialog.id, dialog.psz_title.clone()));
            window.has_lock = true;
            self.update_widgets(dialog, &mut window)?;
            if window.title != dialog.psz_title {
                window.title = dialog.psz_title.clone();
            }
            window.has_lock = false;
            window.visible = !dialog.b_hide;
            self.windows.insert(dialog.id, window.clone());
            Some(window)
        } else {
            self.destroy_extension_dialog(dialog)?;
            None
        };

        dialog.cond_signaled = true;
        Ok(result_window)
    }

    /// `- (void)manageDialog:(extension_dialog_t *)p_dialog;`
    ///
    /// Thread-safe entry point forwarding dialog lifecycle management to `update_extension_dialog`.
    pub fn manage_dialog(
        &mut self,
        dialog: &mut ExtensionDialog,
    ) -> VlcResult<Option<VlcDialogWindow>> {
        self.update_extension_dialog(dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_update_and_destroy_dialog_lifecycle() {
        let mut provider = VLCExtensionsDialogProvider::new();
        let mut dialog = ExtensionDialog::new(1, "Extension Settings");

        let mut label = ExtensionWidget::new(ExtensionWidgetType::Label);
        label.psz_text = Some("Status".into());
        label.i_row = 1;
        label.i_column = 1;

        let mut button = ExtensionWidget::new(ExtensionWidgetType::Button);
        button.psz_text = Some("Apply".into());
        button.i_row = 2;
        button.i_column = 1;

        dialog.push_widget(label);
        dialog.push_widget(button);

        let win = provider
            .perform_event_with_object(&mut dialog, DIALOG_EXTENSION_EVENT_TYPE)
            .expect("valid event type")
            .expect("window should be created");
        assert!(dialog.has_window);
        assert!(dialog.cond_signaled);
        assert!(win.visible);
        assert_eq!(win.title, "Extension Settings");
        assert_eq!(win.placements.len(), 2);

        dialog.psz_title = "Updated Settings".into();
        dialog.b_hide = true;
        let updated = provider
            .manage_dialog(&mut dialog)
            .expect("update should succeed")
            .expect("window remains open");
        assert_eq!(updated.title, "Updated Settings");
        assert!(!updated.visible);

        dialog.b_kill = true;
        let destroyed = provider
            .manage_dialog(&mut dialog)
            .expect("destroy should succeed");
        assert!(destroyed.is_none());
        assert!(!dialog.has_window);
    }

    #[test]
    fn widget_interactions_sync_state_and_emit_commands() {
        let mut provider = VLCExtensionsDialogProvider::new();
        let mut dialog = ExtensionDialog::new(42, "Interactive");

        let mut btn = ExtensionWidget::new(ExtensionWidgetType::Button);
        btn.psz_text = Some("Run".into());
        let btn_idx = dialog.push_widget(btn);

        let mut chk = ExtensionWidget::new(ExtensionWidgetType::CheckBox);
        chk.b_checked = false;
        let chk_idx = dialog.push_widget(chk);

        let mut txt = ExtensionWidget::new(ExtensionWidgetType::TextField);
        txt.psz_text = Some("initial".into());
        let txt_idx = dialog.push_widget(txt);

        let mut list = ExtensionWidget::new(ExtensionWidgetType::List);
        list.values = vec![
            ExtensionWidgetValue::new(10, "Alpha"),
            ExtensionWidgetValue::new(20, "Beta"),
            ExtensionWidgetValue::new(30, "Gamma"),
        ];
        let list_idx = dialog.push_widget(list);

        let mut dropdown = ExtensionWidget::new(ExtensionWidgetType::Dropdown);
        dropdown.values = vec![
            ExtensionWidgetValue::new(1, "Low"),
            ExtensionWidgetValue::new(2, "High"),
        ];
        let dd_idx = dialog.push_widget(dropdown);

        let cmd = provider
            .trigger_click(&mut dialog, btn_idx, None)
            .expect("button click")
            .expect("emits command");
        assert_eq!(cmd.event, ExtensionDialogEvent::Click);
        assert_eq!(cmd.widget_index, Some(btn_idx));

        assert!(provider
            .trigger_click(&mut dialog, chk_idx, Some(true))
            .expect("checkbox toggle")
            .is_none());
        assert!(dialog.widgets[chk_idx].as_ref().unwrap().b_checked);

        provider
            .sync_text_field(&mut dialog, txt_idx, "updated text")
            .expect("sync text");
        assert_eq!(
            dialog.widgets[txt_idx].as_ref().unwrap().psz_text.as_deref(),
            Some("updated text")
        );

        provider
            .table_view_selection_did_change(&mut dialog, list_idx, &[0, 2])
            .expect("list selection");
        let list_vals = &dialog.widgets[list_idx].as_ref().unwrap().values;
        assert!(list_vals[0].b_selected);
        assert!(!list_vals[1].b_selected);
        assert!(list_vals[2].b_selected);

        provider
            .pop_up_selection_changed(&mut dialog, dd_idx, Some(1))
            .expect("dropdown selection");
        let dd_vals = &dialog.widgets[dd_idx].as_ref().unwrap().values;
        assert!(!dd_vals[0].b_selected);
        assert!(dd_vals[1].b_selected);
    }

    #[test]
    fn window_will_resize_and_should_close_and_error_paths() {
        let mut provider = VLCExtensionsDialogProvider::new();
        let mut dialog = ExtensionDialog::new(7, "ResizeTest");

        let mut wide = ExtensionWidget::new(ExtensionWidgetType::Html);
        wide.i_row = 1;
        wide.i_column = 1;
        wide.i_horiz_span = 3;
        wide.i_vert_span = 2;
        dialog.push_widget(wide);

        let win = provider
            .create_extension_dialog(&mut dialog)
            .expect("create dialog")
            .expect("window");

        // Requested frame smaller than minimum grid content should clamp up to flexSize + chrome.
        let resized = provider.window_will_resize(&win, DialogSize::new(10.0, 10.0));
        let expected_min = win.minimum_content_size();
        assert_eq!(resized.width, expected_min.width + win.chrome_padding.width);
        assert_eq!(resized.height, expected_min.height + win.chrome_padding.height);

        let err = provider
            .perform_event_with_object(&mut dialog, "unknown-event")
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        assert!(provider.window_should_close(&mut dialog).expect("close"));
        assert!(!dialog.has_window);
        assert_eq!(
            dialog.emitted_commands.last().map(|c| c.event),
            Some(ExtensionDialogEvent::Close)
        );
        assert!(matches!(
            provider.destroy_extension_dialog(&mut dialog),
            Err(VlcError::NotFound(_))
        ));
    }
}
