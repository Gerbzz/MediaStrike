//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/custom_menus.cpp`
//! (with declarations from `modules/gui/qt/menus/custom_menus.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2006-2018 VideoLAN authors, 2018 VideoLabs
//! - License: GPL-2.0-or-later (ported for `vlc-rust` / MediaStrike preserving
//!   upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Implements custom Qt-style menu abstractions in pure safe Rust:
//! - [`RendererMenu`] for renderer discovery status & local/remote selection
//! - [`CheckableListMenu`] for checkable list-model-backed menus
//! - [`ListMenuHelper`] for synchronizing `QMenu` actions with a list model
//! - [`BooleanPropertyAction`] for two-way binding to a boolean model property
//! - [`RecentMenu`] for recent media playback & history clearing
//! - [`BookmarkMenu`] for media bookmark selection & management

use std::collections::HashSet;

use crate::prelude::*;

/// Title for [`RendererMenu`] (`qtr("&Renderer")`).
pub const RENDERER_MENU_TITLE: &str = "&Renderer";

/// Action label for selecting local playback in [`RendererMenu`] (`qtr("<Local>")`).
pub const RENDERER_LOCAL_LABEL: &str = "<Local>";

/// Prefix displayed while renderer discovery is running (`qtr("Scanning...")`).
pub const RENDERER_SCANNING_PREFIX: &str = "Scanning...";

/// Status message displayed when no renderer discovery module is available.
pub const RENDERER_STATUS_FAILED: &str = "Failed (no discovery module available)";

/// Maximum height (in px) of the renderer scan progress bar.
pub const PROGRESS_BAR_MAX_HEIGHT: u32 = 10;

/// Indeterminate range `(min, max)` configured on the renderer scan progress bar.
pub const PROGRESS_BAR_RANGE: (i32, i32) = (0, 0);

/// Target icon dimensions `{64, 64}` requested by [`ListMenuHelper::set_icon`].
pub const ICON_REQUEST_SIZE: (u32, u32) = (64, 64);

/// Action label for clearing recent media in [`RecentMenu`] (`qtr("&Clear")`).
pub const RECENT_CLEAR_LABEL: &str = "&Clear";

/// Action label for opening the bookmark manager in [`BookmarkMenu`] (`qtr("&Manage")`).
pub const BOOKMARK_MANAGE_LABEL: &str = "&Manage";

/// Keyboard shortcut bound to [`BOOKMARK_MANAGE_LABEL`] in [`BookmarkMenu`].
pub const BOOKMARK_MANAGE_SHORTCUT: &str = "Ctrl+B";

/// Exact Qt stylesheet applied to the [`RendererMenu`] scan progress bar.
pub const PROGRESS_BAR_STYLESHEET: &str = r#"
        QProgressBar:horizontal {
            border: none;
            background: transparent;
            padding: 1px;
        }
        QProgressBar::chunk:horizontal {
            background: qlineargradient(x1: 0, y1: 0.5, x2: 1, y2: 0.5,
                        stop: 0 white, stop: 0.4 orange, stop: 0.6 orange, stop: 1 white);
        }"#;

/// Opaque action identifier within a [`MenuContainer`].
pub type ActionId = usize;

/// Opaque handle representing a `vlc_player_t` instance.
pub type PlayerHandle = u64;

/// Opaque handle representing a `MediaLib` instance.
pub type MediaLibHandle = u64;

/// Item data roles corresponding to `Qt::ItemDataRole` and MediaLibrary roles.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemRole {
    /// `Qt::DisplayRole`
    Display,
    /// `Qt::CheckStateRole`
    CheckState,
    /// `Qt::DecorationRole`
    Decoration,
    /// `MLRecentMediaModel::MEDIA_ID`
    MediaId,
    /// Any additional custom role ID.
    Custom(i32),
}

/// Action-group exclusion policy matching `QActionGroup::ExclusionPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ExclusionPolicy {
    /// Actions can be checked/unchecked independently.
    #[default]
    None,
    /// Exactly one action in the group stays checked; unchecking the active one is ignored.
    Exclusive,
    /// At most one action in the group is checked; clicking the active one unchecks it.
    ExclusiveOptional,
}

/// Renderer discovery status matching `RendererManager::RendererStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RendererStatus {
    Failed = -2,
    #[default]
    Idle = -1,
    Running = 0,
}

/// Media library item identifier matching `MLItemId`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: i32,
}

impl MlItemId {
    pub const fn new(id: i64, item_type: i32) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id > 0
    }
}

/// Structural kind of a [`MenuAction`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MenuItemKind {
    #[default]
    Normal,
    Separator,
    WidgetAction,
}

/// Tracks an asynchronous icon request issued via `VLCAccessImageProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IconLoadRequest {
    pub action_id: ActionId,
    pub url: String,
    pub size: (u32, u32),
    pub cancelled: bool,
}

impl IconLoadRequest {
    pub fn new(action_id: ActionId, url: impl Into<String>) -> Self {
        Self {
            action_id,
            url: url.into(),
            size: ICON_REQUEST_SIZE,
            cancelled: false,
        }
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
}

/// Pure-Rust representation of a `QAction` / `QWidgetAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuAction {
    pub id: ActionId,
    pub text: String,
    pub kind: MenuItemKind,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    pub visible: bool,
    pub shortcut: Option<String>,
    pub icon_url: Option<String>,
    pub has_icon: bool,
}

impl MenuAction {
    pub fn new(id: ActionId, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
            kind: MenuItemKind::Normal,
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            shortcut: None,
            icon_url: None,
            has_icon: false,
        }
    }

    pub fn separator(id: ActionId) -> Self {
        Self {
            id,
            text: String::new(),
            kind: MenuItemKind::Separator,
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            shortcut: None,
            icon_url: None,
            has_icon: false,
        }
    }

    pub fn widget_action(id: ActionId) -> Self {
        Self {
            id,
            text: String::new(),
            kind: MenuItemKind::WidgetAction,
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            shortcut: None,
            icon_url: None,
            has_icon: false,
        }
    }

    pub fn clear_icon(&mut self) {
        self.icon_url = None;
        self.has_icon = false;
    }
}

/// Pure-Rust representation of `QActionGroup` managing exclusion policies.
#[derive(Debug, Clone, Default)]
pub struct ActionGroup {
    policy: ExclusionPolicy,
    member_ids: Vec<ActionId>,
}

impl ActionGroup {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn exclusion_policy(&self) -> ExclusionPolicy {
        self.policy
    }

    pub fn set_exclusion_policy(&mut self, policy: ExclusionPolicy) {
        self.policy = policy;
    }

    pub fn add_action(&mut self, id: ActionId) {
        if !self.member_ids.contains(&id) {
            self.member_ids.push(id);
        }
    }

    pub fn remove_action(&mut self, id: ActionId) {
        self.member_ids.retain(|&existing| existing != id);
    }

    pub fn members(&self) -> &[ActionId] {
        &self.member_ids
    }

    pub fn contains(&self, id: ActionId) -> bool {
        self.member_ids.contains(&id)
    }

    /// Applies the group's exclusion policy when `target_id` is triggered with `desired_checked`.
    /// Returns the effective checked state of `target_id`.
    pub fn apply_trigger(
        &self,
        menu: &mut MenuContainer,
        target_id: ActionId,
        desired_checked: bool,
    ) -> bool {
        if !self.contains(target_id) {
            if let Some(action) = menu.action_mut(target_id) {
                if action.checkable {
                    action.checked = desired_checked;
                    return action.checked;
                }
            }
            return desired_checked;
        }

        match self.policy {
            ExclusionPolicy::None => {
                if let Some(action) = menu.action_mut(target_id) {
                    if action.checkable {
                        action.checked = desired_checked;
                        return action.checked;
                    }
                }
                desired_checked
            }
            ExclusionPolicy::Exclusive => {
                // In Exclusive mode, at least one checkable action remains checked;
                // attempting to uncheck the already-checked action keeps it checked.
                let currently_checked = menu
                    .action(target_id)
                    .map(|a| a.checked)
                    .unwrap_or(false);
                if !desired_checked && currently_checked {
                    return true;
                }
                if desired_checked {
                    for &member_id in &self.member_ids {
                        if let Some(action) = menu.action_mut(member_id) {
                            if action.checkable {
                                action.checked = member_id == target_id;
                            }
                        }
                    }
                    return true;
                }
                currently_checked
            }
            ExclusionPolicy::ExclusiveOptional => {
                if desired_checked {
                    for &member_id in &self.member_ids {
                        if let Some(action) = menu.action_mut(member_id) {
                            if action.checkable {
                                action.checked = member_id == target_id;
                            }
                        }
                    }
                    true
                } else {
                    if let Some(action) = menu.action_mut(target_id) {
                        if action.checkable {
                            action.checked = false;
                        }
                    }
                    false
                }
            }
        }
    }
}

/// Ordered menu container modeling `QMenu`.
#[derive(Debug, Clone, Default)]
pub struct MenuContainer {
    title: String,
    tear_off_enabled: bool,
    next_id: ActionId,
    actions: Vec<MenuAction>,
}

impl MenuContainer {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            tear_off_enabled: false,
            next_id: 1,
            actions: Vec::new(),
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn is_tear_off_enabled(&self) -> bool {
        self.tear_off_enabled
    }

    pub fn set_tear_off_enabled(&mut self, enabled: bool) {
        self.tear_off_enabled = enabled;
    }

    fn alloc_id(&mut self) -> ActionId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn add_action(&mut self, text: impl Into<String>) -> ActionId {
        let id = self.alloc_id();
        self.actions.push(MenuAction::new(id, text));
        id
    }

    pub fn add_separator(&mut self) -> ActionId {
        let id = self.alloc_id();
        self.actions.push(MenuAction::separator(id));
        id
    }

    pub fn add_widget_action(&mut self) -> ActionId {
        let id = self.alloc_id();
        self.actions.push(MenuAction::widget_action(id));
        id
    }

    /// Inserts a new action immediately before `before_id` (or at the end if `None`
    /// or `before_id` is not present), matching `QMenu::insertAction(before, action)`.
    pub fn insert_action_before(
        &mut self,
        before_id: Option<ActionId>,
        text: impl Into<String>,
    ) -> ActionId {
        let id = self.alloc_id();
        let action = MenuAction::new(id, text);
        match before_id.and_then(|bid| self.actions.iter().position(|a| a.id == bid)) {
            Some(pos) => self.actions.insert(pos, action),
            None => self.actions.push(action),
        }
        id
    }

    pub fn remove_action(&mut self, id: ActionId) -> Option<MenuAction> {
        self.actions
            .iter()
            .position(|a| a.id == id)
            .map(|pos| self.actions.remove(pos))
    }

    pub fn action(&self, id: ActionId) -> Option<&MenuAction> {
        self.actions.iter().find(|a| a.id == id)
    }

    pub fn action_mut(&mut self, id: ActionId) -> Option<&mut MenuAction> {
        self.actions.iter_mut().find(|a| a.id == id)
    }

    pub fn actions(&self) -> &[MenuAction] {
        &self.actions
    }
}

/// Signals emitted by [`ListMenuHelper`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ListMenuEvent {
    Select { row: usize, checked: bool },
    CountChanged(usize),
}

/// Minimal pure-Rust abstraction over `QAbstractListModel`.
pub trait ListModel {
    fn row_count(&self) -> usize;
    fn data(&self, row: usize, role: ItemRole) -> Option<VlcValue>;
    fn set_data(&mut self, row: usize, role: ItemRole, value: VlcValue) -> bool;
}

/// Validates and parses an encoded icon URL string (equivalent to `QUrl::fromEncoded` / `isValid`).
pub fn parse_valid_icon_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_string())
}

/// Helper that populates and maintains a [`MenuContainer`] from a [`ListModel`].
///
/// Mirrors `ListMenuHelper` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone)]
pub struct ListMenuHelper {
    group: ActionGroup,
    action_ids: Vec<ActionId>,
    before_id: Option<ActionId>,
    icon_loader: Option<IconLoadRequest>,
}

impl ListMenuHelper {
    /// Creates a new helper and performs the initial `on_model_reset()` synchronization.
    pub fn new(
        menu: &mut MenuContainer,
        model: &dyn ListModel,
        before_id: Option<ActionId>,
    ) -> Self {
        let mut helper = Self {
            group: ActionGroup::new(),
            action_ids: Vec::new(),
            before_id,
            icon_loader: None,
        };
        helper.on_model_reset(menu, model);
        helper
    }

    pub fn count(&self) -> usize {
        self.action_ids.len()
    }

    pub fn action_group(&self) -> &ActionGroup {
        &self.group
    }

    pub fn action_group_mut(&mut self) -> &mut ActionGroup {
        &mut self.group
    }

    pub fn action_ids(&self) -> &[ActionId] {
        &self.action_ids
    }

    pub fn active_icon_loader(&self) -> Option<&IconLoadRequest> {
        self.icon_loader.as_ref()
    }

    /// Mirrors `ListMenuHelper::setIcon(QAction*, const QUrl&)`.
    pub fn set_icon(
        &mut self,
        menu: &mut MenuContainer,
        action_id: ActionId,
        icon_url: Option<&str>,
    ) {
        let valid_url = icon_url.and_then(parse_valid_icon_url);
        let Some(url) = valid_url else {
            if let Some(action) = menu.action_mut(action_id) {
                action.clear_icon();
            }
            return;
        };

        if let Some(prev) = self.icon_loader.as_mut() {
            prev.cancel();
        }
        self.icon_loader = Some(IconLoadRequest::new(action_id, url));
    }

    /// Completes the active `IconLoadRequest` when the image provider finishes.
    /// If `image_available` is `false` (empty `QQuickTextureFactory`), clears the icon.
    pub fn finish_icon_load(&mut self, menu: &mut MenuContainer, image_available: bool) {
        let Some(req) = self.icon_loader.take() else {
            return;
        };
        if req.cancelled {
            return;
        }
        if let Some(action) = menu.action_mut(req.action_id) {
            if image_available {
                action.icon_url = Some(req.url);
                action.has_icon = true;
            } else {
                action.clear_icon();
            }
        }
    }

    /// Mirrors `ListMenuHelper::onRowsInserted(parent, first, last)`.
    pub fn on_rows_inserted(
        &mut self,
        menu: &mut MenuContainer,
        model: &dyn ListModel,
        first: usize,
        last: usize,
    ) -> Vec<ListMenuEvent> {
        if first > last || last >= model.row_count() || first > self.action_ids.len() {
            return Vec::new();
        }

        let before = if first < self.action_ids.len() {
            Some(self.action_ids[first])
        } else {
            self.before_id
        };

        for row in first..=last {
            let name = match model.data(row, ItemRole::Display) {
                Some(VlcValue::String(s)) => s,
                Some(VlcValue::Int(n)) => n.to_string(),
                Some(VlcValue::Bool(b)) => b.to_string(),
                Some(VlcValue::Float(f)) => f.to_string(),
                _ => String::new(),
            };

            let action_id = menu.insert_action_before(before, name);

            if let Some(VlcValue::Bool(checked)) = model.data(row, ItemRole::CheckState) {
                if let Some(action) = menu.action_mut(action_id) {
                    action.checkable = true;
                    action.checked = checked;
                }
            }

            if let Some(VlcValue::String(icon_path)) = model.data(row, ItemRole::Decoration) {
                self.set_icon(menu, action_id, Some(&icon_path));
            }

            self.group.add_action(action_id);
            self.action_ids.insert(row, action_id);
        }

        vec![ListMenuEvent::CountChanged(self.action_ids.len())]
    }

    /// Mirrors `ListMenuHelper::onRowsRemoved(parent, first, last)`.
    pub fn on_rows_removed(
        &mut self,
        menu: &mut MenuContainer,
        first: usize,
        last: usize,
    ) -> Vec<ListMenuEvent> {
        if first > last || last >= self.action_ids.len() {
            return Vec::new();
        }

        for row in first..=last {
            let action_id = self.action_ids[row];
            self.group.remove_action(action_id);
            menu.remove_action(action_id);
        }

        self.action_ids.drain(first..=last);
        vec![ListMenuEvent::CountChanged(self.action_ids.len())]
    }

    /// Mirrors `ListMenuHelper::onDataChanged(topLeft, bottomRight, roles)`.
    pub fn on_data_changed(
        &mut self,
        menu: &mut MenuContainer,
        model: &dyn ListModel,
        first_row: usize,
        last_row: usize,
        roles: &[ItemRole],
    ) {
        if first_row > last_row || last_row >= self.action_ids.len() {
            return;
        }

        let update_display = roles.contains(&ItemRole::Display);
        let update_checked = roles.contains(&ItemRole::CheckState);
        let update_icon = roles.contains(&ItemRole::Decoration);

        for row in first_row..=last_row {
            let action_id = self.action_ids[row];

            if update_display {
                let name = match model.data(row, ItemRole::Display) {
                    Some(VlcValue::String(s)) => s,
                    Some(VlcValue::Int(n)) => n.to_string(),
                    Some(VlcValue::Bool(b)) => b.to_string(),
                    Some(VlcValue::Float(f)) => f.to_string(),
                    _ => String::new(),
                };
                if let Some(action) = menu.action_mut(action_id) {
                    action.text = name;
                }
            }

            if update_checked {
                if let Some(VlcValue::Bool(checked)) = model.data(row, ItemRole::CheckState) {
                    if let Some(action) = menu.action_mut(action_id) {
                        action.checked = checked;
                    }
                }
            }

            if update_icon {
                if let Some(VlcValue::String(icon_path)) = model.data(row, ItemRole::Decoration) {
                    self.set_icon(menu, action_id, Some(&icon_path));
                }
            }
        }
    }

    /// Mirrors `ListMenuHelper::onModelReset()`.
    pub fn on_model_reset(
        &mut self,
        menu: &mut MenuContainer,
        model: &dyn ListModel,
    ) -> Vec<ListMenuEvent> {
        for &action_id in &self.action_ids {
            self.group.remove_action(action_id);
            menu.remove_action(action_id);
        }
        self.action_ids.clear();
        if let Some(loader) = self.icon_loader.as_mut() {
            loader.cancel();
        }
        self.icon_loader = None;

        let count = model.row_count();
        if count > 0 {
            self.on_rows_inserted(menu, model, 0, count - 1)
        } else {
            Vec::new()
        }
    }

    /// Mirrors `ListMenuHelper::onTriggered(bool checked)`.
    pub fn on_triggered(
        &self,
        menu: &mut MenuContainer,
        action_id: ActionId,
        checked: bool,
    ) -> Option<ListMenuEvent> {
        let row = self.action_ids.iter().position(|&id| id == action_id)?;
        let effective_checked = self.group.apply_trigger(menu, action_id, checked);
        Some(ListMenuEvent::Select {
            row,
            checked: effective_checked,
        })
    }
}

/// Abstract backend trait matching `RendererManager` as used by [`RendererMenu`].
pub trait RendererBackend: ListModel {
    fn use_renderer(&self) -> bool;
    fn disable_renderer(&mut self);
    fn start_scan(&mut self);
    fn status(&self) -> RendererStatus;
    fn scan_remain(&self) -> i32;
}

/// Status bar widget state inside [`RendererMenu`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererStatusWidget {
    pub label: String,
    pub progress_bar_visible: bool,
    pub progress_bar_max_height: u32,
    pub progress_bar_range: (i32, i32),
    pub progress_bar_stylesheet: &'static str,
    pub action_visible: bool,
    pub action_disabled: bool,
}

impl Default for RendererStatusWidget {
    fn default() -> Self {
        Self {
            label: String::new(),
            progress_bar_visible: false,
            progress_bar_max_height: PROGRESS_BAR_MAX_HEIGHT,
            progress_bar_range: PROGRESS_BAR_RANGE,
            progress_bar_stylesheet: PROGRESS_BAR_STYLESHEET,
            action_visible: false,
            action_disabled: true,
        }
    }
}

/// Menu for discovering and selecting a local or remote media renderer.
///
/// Mirrors `RendererMenu` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone)]
pub struct RendererMenu {
    pub menu: MenuContainer,
    pub local_action_id: ActionId,
    pub separator_id: ActionId,
    pub status_action_id: ActionId,
    pub status_widget: RendererStatusWidget,
    pub helper: ListMenuHelper,
}

impl RendererMenu {
    pub fn new(backend: &dyn RendererBackend) -> Self {
        let mut menu = MenuContainer::new(RENDERER_MENU_TITLE);

        let local_action_id = menu.add_action(RENDERER_LOCAL_LABEL);
        if let Some(local_action) = menu.action_mut(local_action_id) {
            local_action.checkable = true;
            local_action.checked = !backend.use_renderer();
        }

        let separator_id = menu.add_separator();
        let mut helper = ListMenuHelper::new(&mut menu, backend, Some(separator_id));
        helper
            .action_group_mut()
            .set_exclusion_policy(ExclusionPolicy::Exclusive);
        helper.action_group_mut().add_action(local_action_id);

        let status_action_id = menu.add_widget_action();
        if let Some(status_action) = menu.action_mut(status_action_id) {
            status_action.enabled = false;
        }

        let mut instance = Self {
            menu,
            local_action_id,
            separator_id,
            status_action_id,
            status_widget: RendererStatusWidget::default(),
            helper,
        };
        instance.update_status(backend);
        instance
    }

    /// Mirrors `RendererMenu::updateStatus()`.
    pub fn update_status(&mut self, backend: &dyn RendererBackend) {
        match backend.status() {
            RendererStatus::Running => {
                let scan_remain = backend.scan_remain();
                self.status_widget.label =
                    format!("{RENDERER_SCANNING_PREFIX} ({scan_remain}s)");
                self.status_widget.progress_bar_visible = true;
                self.status_widget.action_visible = true;
            }
            RendererStatus::Failed => {
                self.status_widget.label = RENDERER_STATUS_FAILED.to_string();
                self.status_widget.progress_bar_visible = false;
                self.status_widget.action_visible = true;
            }
            RendererStatus::Idle => {
                self.status_widget.action_visible = false;
            }
        }
        if let Some(status_action) = self.menu.action_mut(self.status_action_id) {
            status_action.visible = self.status_widget.action_visible;
        }
    }

    /// Mirrors `RendererMenu::aboutToShow` -> `RendererManager::StartScan`.
    pub fn on_about_to_show(&mut self, backend: &mut dyn RendererBackend) {
        backend.start_scan();
        self.update_status(backend);
    }

    /// Mirrors `RendererManager::useRendererChanged` updating `<Local>`.
    pub fn on_use_renderer_changed(&mut self, backend: &dyn RendererBackend) {
        let is_local = !backend.use_renderer();
        if let Some(local) = self.menu.action_mut(self.local_action_id) {
            local.checked = is_local;
        }
    }

    /// Handles triggering any action in [`RendererMenu`] (`<Local>` or a discovered renderer).
    pub fn trigger_action(
        &mut self,
        backend: &mut dyn RendererBackend,
        action_id: ActionId,
        checked: bool,
    ) -> bool {
        if action_id == self.local_action_id {
            let effective = self
                .helper
                .action_group()
                .apply_trigger(&mut self.menu, action_id, checked);
            if effective {
                backend.disable_renderer();
            }
            self.on_use_renderer_changed(backend);
            return true;
        }

        if let Some(ListMenuEvent::Select { row, checked }) =
            self.helper.on_triggered(&mut self.menu, action_id, checked)
        {
            return backend.set_data(row, ItemRole::CheckState, VlcValue::Bool(checked));
        }

        false
    }
}

/// Menu populated from a checkable [`ListModel`].
///
/// Mirrors `CheckableListMenu` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone)]
pub struct CheckableListMenu {
    pub menu: MenuContainer,
    pub helper: ListMenuHelper,
}

impl CheckableListMenu {
    pub fn new(
        title: impl Into<String>,
        model: &dyn ListModel,
        grouping: ExclusionPolicy,
    ) -> Self {
        let mut menu = MenuContainer::new(title);
        let mut helper = ListMenuHelper::new(&mut menu, model, None);
        helper.action_group_mut().set_exclusion_policy(grouping);
        Self { menu, helper }
    }

    /// Triggers an action by ID and forwards `CheckStateRole` updates to `model`.
    pub fn trigger_action(
        &mut self,
        model: &mut dyn ListModel,
        action_id: ActionId,
        checked: bool,
    ) -> bool {
        if let Some(ListMenuEvent::Select { row, checked }) =
            self.helper.on_triggered(&mut self.menu, action_id, checked)
        {
            return model.set_data(row, ItemRole::CheckState, VlcValue::Bool(checked));
        }
        false
    }
}

/// Abstraction over a `QObject` exposing introspectable boolean properties with notify signals.
pub trait PropertyObject {
    fn has_property(&self, name: &str) -> bool;
    fn is_bool_property(&self, name: &str) -> bool;
    fn has_notify_signal(&self, name: &str) -> bool;
    fn get_bool_property(&self, name: &str) -> VlcResult<bool>;
    fn set_bool_property(&mut self, name: &str, value: bool) -> VlcResult<()>;
}

/// Action bound bidirectionally to a boolean property on a [`PropertyObject`].
///
/// Mirrors `BooleanPropertyAction` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BooleanPropertyAction {
    pub title: String,
    pub property_name: String,
    pub checkable: bool,
    pub checked: bool,
}

impl BooleanPropertyAction {
    /// Validates that `property_name` exists on `model`, is boolean, and has a notify signal,
    /// then initializes `checked` from the property's current value.
    pub fn new(
        title: impl Into<String>,
        model: &dyn PropertyObject,
        property_name: impl Into<String>,
    ) -> VlcResult<Self> {
        let property_name = property_name.into();
        if !model.has_property(&property_name) {
            return Err(VlcError::NoVar);
        }
        if !model.is_bool_property(&property_name) {
            return Err(VlcError::BadVar);
        }
        if !model.has_notify_signal(&property_name) {
            return Err(VlcError::Unsupported(format!(
                "property '{property_name}' does not have a notify signal"
            )));
        }
        let initial = model.get_bool_property(&property_name)?;
        Ok(Self {
            title: title.into(),
            property_name,
            checkable: true,
            checked: initial,
        })
    }

    /// Mirrors `BooleanPropertyAction::setModelChecked(bool checked)`.
    pub fn set_model_checked(
        &mut self,
        model: &mut dyn PropertyObject,
        checked: bool,
    ) -> VlcResult<()> {
        self.checked = checked;
        model.set_bool_property(&self.property_name, checked)
    }

    /// Mirrors the connected notify signal slot (`setChecked(bool)`).
    pub fn on_property_notified(&mut self, checked: bool) {
        self.checked = checked;
    }
}

/// Model trait matching `MLRecentMediaModel` as used by [`RecentMenu`].
pub trait RecentMediaModel: ListModel {
    fn media_id(&self, row: usize) -> Option<MlItemId>;
    fn clear_history(&mut self);
}

/// Backend trait matching `MediaLib` as used by [`RecentMenu`].
pub trait MediaLibraryBackend {
    fn add_and_play(&mut self, id: MlItemId) -> VlcResult<()>;
}

/// Menu listing recently played media items followed by a separator and `&Clear`.
///
/// Mirrors `RecentMenu` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone)]
pub struct RecentMenu {
    pub menu: MenuContainer,
    pub separator_id: ActionId,
    pub clear_action_id: ActionId,
    pub helper: ListMenuHelper,
}

impl RecentMenu {
    pub fn new(model: &dyn RecentMediaModel) -> Self {
        let mut menu = MenuContainer::new("");
        let separator_id = menu.add_separator();
        let helper = ListMenuHelper::new(&mut menu, model, Some(separator_id));
        let clear_action_id = menu.add_action(RECENT_CLEAR_LABEL);

        Self {
            menu,
            separator_id,
            clear_action_id,
            helper,
        }
    }

    /// Triggers either a recent media row (calling `MediaLib::addAndPlay`) or `&Clear`.
    pub fn trigger_action(
        &mut self,
        model: &mut dyn RecentMediaModel,
        ml: &mut dyn MediaLibraryBackend,
        action_id: ActionId,
    ) -> VlcResult<bool> {
        if action_id == self.clear_action_id {
            model.clear_history();
            self.helper.on_model_reset(&mut self.menu, model);
            return Ok(true);
        }

        if let Some(ListMenuEvent::Select { row, .. }) =
            self.helper.on_triggered(&mut self.menu, action_id, false)
        {
            let id = model.media_id(row).ok_or_else(|| {
                VlcError::NotFound(format!("missing MEDIA_ID at recent row {row}"))
            })?;
            ml.add_and_play(id)?;
            return Ok(true);
        }

        Ok(false)
    }
}

/// Model trait matching `MLBookmarkModel` as used by [`BookmarkMenu`].
pub trait BookmarkModel: ListModel {
    fn set_player(&mut self, player: PlayerHandle);
    fn set_ml(&mut self, media_lib: MediaLibHandle);
    fn select(&mut self, row: usize) -> VlcResult<()>;
}

/// Events emitted by [`BookmarkMenu`] when user actions are triggered.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BookmarkMenuOutcome {
    OpenBookmarksDialog,
    SelectedBookmark(usize),
    Ignored,
}

/// Tear-off menu providing `&Manage` (`Ctrl+B`) and dynamic media bookmarks.
///
/// Mirrors `BookmarkMenu` in `modules/gui/qt/menus/custom_menus.cpp`.
#[derive(Debug, Clone)]
pub struct BookmarkMenu {
    pub menu: MenuContainer,
    pub manage_action_id: ActionId,
    pub separator_id: ActionId,
    pub helper: ListMenuHelper,
}

impl BookmarkMenu {
    pub fn new(
        media_lib: MediaLibHandle,
        player: PlayerHandle,
        model: &mut dyn BookmarkModel,
    ) -> Self {
        let mut menu = MenuContainer::new("");
        let manage_action_id = menu.add_action(BOOKMARK_MANAGE_LABEL);
        if let Some(manage) = menu.action_mut(manage_action_id) {
            manage.shortcut = Some(BOOKMARK_MANAGE_SHORTCUT.to_string());
        }

        let separator_id = menu.add_separator();

        model.set_player(player);
        model.set_ml(media_lib);

        let helper = ListMenuHelper::new(&mut menu, model, None);
        menu.set_tear_off_enabled(true);

        Self {
            menu,
            manage_action_id,
            separator_id,
            helper,
        }
    }

    pub fn trigger_action(
        &mut self,
        model: &mut dyn BookmarkModel,
        action_id: ActionId,
    ) -> VlcResult<BookmarkMenuOutcome> {
        if action_id == self.manage_action_id {
            return Ok(BookmarkMenuOutcome::OpenBookmarksDialog);
        }

        if let Some(ListMenuEvent::Select { row, .. }) =
            self.helper.on_triggered(&mut self.menu, action_id, false)
        {
            model.select(row)?;
            return Ok(BookmarkMenuOutcome::SelectedBookmark(row));
        }

        Ok(BookmarkMenuOutcome::Ignored)
    }
}

/// Utility helper checking whether a role set triggers any visual update in [`ListMenuHelper`].
pub fn roles_require_update(roles: &[ItemRole]) -> bool {
    let seen: HashSet<ItemRole> = roles.iter().copied().collect();
    seen.contains(&ItemRole::Display)
        || seen.contains(&ItemRole::CheckState)
        || seen.contains(&ItemRole::Decoration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockRendererBackend {
        items: Vec<(String, bool, String)>,
        use_renderer_flag: bool,
        status: RendererStatus,
        scan_remain: i32,
        scan_started: usize,
    }

    impl ListModel for MockRendererBackend {
        fn row_count(&self) -> usize {
            self.items.len()
        }

        fn data(&self, row: usize, role: ItemRole) -> Option<VlcValue> {
            let (name, checked, icon) = self.items.get(row)?;
            match role {
                ItemRole::Display => Some(VlcValue::String(name.clone())),
                ItemRole::CheckState => Some(VlcValue::Bool(*checked)),
                ItemRole::Decoration => Some(VlcValue::String(icon.clone())),
                _ => None,
            }
        }

        fn set_data(&mut self, row: usize, role: ItemRole, value: VlcValue) -> bool {
            if role != ItemRole::CheckState || row >= self.items.len() {
                return false;
            }
            if let VlcValue::Bool(checked) = value {
                for (idx, item) in self.items.iter_mut().enumerate() {
                    item.1 = idx == row && checked;
                }
                self.use_renderer_flag = checked;
                return true;
            }
            false
        }
    }

    impl RendererBackend for MockRendererBackend {
        fn use_renderer(&self) -> bool {
            self.use_renderer_flag
        }

        fn disable_renderer(&mut self) {
            for item in &mut self.items {
                item.1 = false;
            }
            self.use_renderer_flag = false;
        }

        fn start_scan(&mut self) {
            self.scan_started += 1;
            self.status = RendererStatus::Running;
            self.scan_remain = 12;
        }

        fn status(&self) -> RendererStatus {
            self.status
        }

        fn scan_remain(&self) -> i32 {
            self.scan_remain
        }
    }

    #[derive(Default)]
    struct MockPropertyObject {
        bool_props: HashMap<String, (bool, bool)>,
        int_props: HashMap<String, i64>,
    }

    impl PropertyObject for MockPropertyObject {
        fn has_property(&self, name: &str) -> bool {
            self.bool_props.contains_key(name) || self.int_props.contains_key(name)
        }

        fn is_bool_property(&self, name: &str) -> bool {
            self.bool_props.contains_key(name)
        }

        fn has_notify_signal(&self, name: &str) -> bool {
            self.bool_props
                .get(name)
                .map(|(_, notify)| *notify)
                .unwrap_or(false)
        }

        fn get_bool_property(&self, name: &str) -> VlcResult<bool> {
            self.bool_props
                .get(name)
                .map(|(v, _)| *v)
                .ok_or(VlcError::NoVar)
        }

        fn set_bool_property(&mut self, name: &str, value: bool) -> VlcResult<()> {
            let entry = self.bool_props.get_mut(name).ok_or(VlcError::NoVar)?;
            entry.0 = value;
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockRecentAndBookmark {
        recent: Vec<(String, MlItemId)>,
        played: Vec<MlItemId>,
        cleared: bool,
        bookmarks: Vec<String>,
        player: PlayerHandle,
        ml: MediaLibHandle,
        selected_bookmark: Option<usize>,
    }

    impl ListModel for MockRecentAndBookmark {
        fn row_count(&self) -> usize {
            if !self.bookmarks.is_empty() {
                self.bookmarks.len()
            } else {
                self.recent.len()
            }
        }

        fn data(&self, row: usize, role: ItemRole) -> Option<VlcValue> {
            if !self.bookmarks.is_empty() {
                return match role {
                    ItemRole::Display => self.bookmarks.get(row).cloned().map(VlcValue::String),
                    _ => None,
                };
            }
            let (title, id) = self.recent.get(row)?;
            match role {
                ItemRole::Display => Some(VlcValue::String(title.clone())),
                ItemRole::MediaId => Some(VlcValue::Int(id.id)),
                _ => None,
            }
        }

        fn set_data(&mut self, _row: usize, _role: ItemRole, _value: VlcValue) -> bool {
            false
        }
    }

    impl RecentMediaModel for MockRecentAndBookmark {
        fn media_id(&self, row: usize) -> Option<MlItemId> {
            self.recent.get(row).map(|(_, id)| *id)
        }

        fn clear_history(&mut self) {
            self.recent.clear();
            self.cleared = true;
        }
    }

    impl MediaLibraryBackend for MockRecentAndBookmark {
        fn add_and_play(&mut self, id: MlItemId) -> VlcResult<()> {
            self.played.push(id);
            Ok(())
        }
    }

    impl BookmarkModel for MockRecentAndBookmark {
        fn set_player(&mut self, player: PlayerHandle) {
            self.player = player;
        }

        fn set_ml(&mut self, media_lib: MediaLibHandle) {
            self.ml = media_lib;
        }

        fn select(&mut self, row: usize) -> VlcResult<()> {
            if row >= self.bookmarks.len() {
                return Err(VlcError::InvalidArg("bookmark row out of range".into()));
            }
            self.selected_bookmark = Some(row);
            Ok(())
        }
    }

    #[test]
    fn renderer_menu_status_and_exclusive_selection() {
        let mut backend = MockRendererBackend {
            items: vec![
                ("Living Room TV".into(), false, "qrc:///tv.svg".into()),
                ("Studio Speaker".into(), false, String::new()),
            ],
            use_renderer_flag: false,
            status: RendererStatus::Idle,
            scan_remain: 0,
            scan_started: 0,
        };

        let mut rmenu = RendererMenu::new(&backend);
        assert_eq!(rmenu.menu.title(), RENDERER_MENU_TITLE);
        assert!(!rmenu.status_widget.action_visible);
        assert!(rmenu.menu.action(rmenu.local_action_id).unwrap().checked);

        // Verify layout order: <Local>, 2 renderers inserted before separator, separator, status widget.
        let labels: Vec<&str> = rmenu
            .menu
            .actions()
            .iter()
            .map(|a| a.text.as_str())
            .collect();
        assert_eq!(labels, vec!["<Local>", "Living Room TV", "Studio Speaker", "", ""]);

        // Trigger scan via aboutToShow -> Running status.
        rmenu.on_about_to_show(&mut backend);
        assert_eq!(backend.scan_started, 1);
        assert_eq!(rmenu.status_widget.label, "Scanning... (12s)");
        assert!(rmenu.status_widget.progress_bar_visible);
        assert!(rmenu.status_widget.action_visible);

        // Select first renderer; <Local> becomes unchecked.
        let tv_id = rmenu.helper.action_ids()[0];
        assert!(rmenu.trigger_action(&mut backend, tv_id, true));
        assert!(backend.use_renderer());
        assert!(rmenu.menu.action(tv_id).unwrap().checked);
        assert!(!rmenu.menu.action(rmenu.local_action_id).unwrap().checked);

        // Select <Local> again; renderer is disabled and TV is unchecked.
        assert!(rmenu.trigger_action(&mut backend, rmenu.local_action_id, true));
        assert!(!backend.use_renderer());
        assert!(rmenu.menu.action(rmenu.local_action_id).unwrap().checked);
        assert!(!rmenu.menu.action(tv_id).unwrap().checked);

        // Failed discovery state hides progress bar and shows failure text.
        backend.status = RendererStatus::Failed;
        rmenu.update_status(&backend);
        assert_eq!(rmenu.status_widget.label, RENDERER_STATUS_FAILED);
        assert!(!rmenu.status_widget.progress_bar_visible);
        assert!(rmenu.status_widget.action_visible);
    }

    #[test]
    fn list_menu_helper_rows_insert_remove_and_icon_cancel() {
        let mut backend = MockRendererBackend {
            items: vec![("First".into(), true, "http://host/1.png".into())],
            ..Default::default()
        };
        let mut menu = MenuContainer::new("Test");
        let mut helper = ListMenuHelper::new(&mut menu, &backend, None);
        assert_eq!(helper.count(), 1);
        assert_eq!(
            helper.active_icon_loader().map(|r| r.size),
            Some(ICON_REQUEST_SIZE)
        );

        // Replacing icon cancels the previous loader and updates once finished.
        let first_id = helper.action_ids()[0];
        helper.set_icon(&mut menu, first_id, Some("http://host/2.png"));
        helper.finish_icon_load(&mut menu, true);
        assert_eq!(
            menu.action(first_id).unwrap().icon_url.as_deref(),
            Some("http://host/2.png")
        );
        assert!(menu.action(first_id).unwrap().has_icon);

        // Insert a row at index 0 and update its display/check state.
        backend.items.insert(0, ("Zero".into(), false, String::new()));
        let events = helper.on_rows_inserted(&mut menu, &backend, 0, 0);
        assert_eq!(events, vec![ListMenuEvent::CountChanged(2)]);
        assert_eq!(menu.actions()[0].text, "Zero");

        backend.items[0].0 = "Zero Updated".into();
        backend.items[0].1 = true;
        helper.on_data_changed(
            &mut menu,
            &backend,
            0,
            0,
            &[ItemRole::Display, ItemRole::CheckState],
        );
        assert_eq!(menu.actions()[0].text, "Zero Updated");
        assert!(menu.actions()[0].checked);

        // Remove row 0 and verify menu & helper stay synchronized.
        let rm_events = helper.on_rows_removed(&mut menu, 0, 0);
        assert_eq!(rm_events, vec![ListMenuEvent::CountChanged(1)]);
        assert_eq!(menu.actions().len(), 1);
        assert_eq!(menu.actions()[0].text, "First");
    }

    #[test]
    fn boolean_property_action_validation_and_sync() {
        let mut obj = MockPropertyObject::default();
        obj.bool_props.insert("repeat".into(), (true, true));
        obj.bool_props.insert("noNotify".into(), (false, false));
        obj.int_props.insert("volume".into(), 50);

        assert_eq!(
            BooleanPropertyAction::new("Missing", &obj, "missing"),
            Err(VlcError::NoVar)
        );
        assert_eq!(
            BooleanPropertyAction::new("Volume", &obj, "volume"),
            Err(VlcError::BadVar)
        );
        assert!(matches!(
            BooleanPropertyAction::new("NoNotify", &obj, "noNotify"),
            Err(VlcError::Unsupported(_))
        ));

        let mut action = BooleanPropertyAction::new("Repeat", &obj, "repeat").unwrap();
        assert!(action.checkable);
        assert!(action.checked);

        action.set_model_checked(&mut obj, false).unwrap();
        assert!(!obj.get_bool_property("repeat").unwrap());
        action.on_property_notified(true);
        assert!(action.checked);
    }

    #[test]
    fn recent_and_bookmark_menus_behavior() {
        let mut recent_store = MockRecentAndBookmark {
            recent: vec![
                ("clip_a.mp4".into(), MlItemId::new(101, 1)),
                ("clip_b.mkv".into(), MlItemId::new(202, 1)),
            ],
            ..Default::default()
        };
        let mut ml = MockRecentAndBookmark::default();
        let mut recent_menu = RecentMenu::new(&recent_store);
        assert_eq!(recent_menu.helper.count(), 2);

        let second_id = recent_menu.helper.action_ids()[1];
        assert!(recent_menu.trigger_action(&mut recent_store, &mut ml, second_id).unwrap());
        assert_eq!(ml.played, vec![MlItemId::new(202, 1)]);

        let clear_id = recent_menu.clear_action_id;
        assert!(recent_menu.trigger_action(&mut recent_store, &mut ml, clear_id).unwrap());
        assert!(recent_store.cleared);
        assert_eq!(recent_menu.helper.count(), 0);

        let mut bm_model = MockRecentAndBookmark {
            bookmarks: vec!["Intro".into(), "Chorus".into()],
            ..Default::default()
        };
        let mut bm_menu = BookmarkMenu::new(7, 42, &mut bm_model);
        assert!(bm_menu.menu.is_tear_off_enabled());
        assert_eq!(bm_model.ml, 7);
        assert_eq!(bm_model.player, 42);
        assert_eq!(
            bm_menu.menu.action(bm_menu.manage_action_id).unwrap().shortcut.as_deref(),
            Some("Ctrl+B")
        );

        assert_eq!(
            bm_menu
                .trigger_action(&mut bm_model, bm_menu.manage_action_id)
                .unwrap(),
            BookmarkMenuOutcome::OpenBookmarksDialog
        );
        let chorus_id = bm_menu.helper.action_ids()[1];
        assert_eq!(
            bm_menu.trigger_action(&mut bm_model, chorus_id).unwrap(),
            BookmarkMenuOutcome::SelectedBookmark(1)
        );
        assert_eq!(bm_model.selected_bookmark, Some(1));
    }

    #[test]
    fn checkable_list_menu_exclusion_policies() {
        let mut model = MockRendererBackend {
            items: vec![
                ("Track 1".into(), true, String::new()),
                ("Track 2".into(), false, String::new()),
            ],
            ..Default::default()
        };

        let mut clm = CheckableListMenu::new("Audio Tracks", &model, ExclusionPolicy::ExclusiveOptional);
        assert_eq!(clm.menu.title(), "Audio Tracks");
        assert_eq!(clm.helper.count(), 2);

        let id0 = clm.helper.action_ids()[0];
        let id1 = clm.helper.action_ids()[1];

        // Checking Track 2 unchecks Track 1 and updates the model.
        assert!(clm.trigger_action(&mut model, id1, true));
        assert!(!clm.menu.action(id0).unwrap().checked);
        assert!(clm.menu.action(id1).unwrap().checked);
        assert_eq!(model.data(0, ItemRole::CheckState), Some(VlcValue::Bool(false)));
        assert_eq!(model.data(1, ItemRole::CheckState), Some(VlcValue::Bool(true)));

        // In ExclusiveOptional, Track 2 can also be unchecked.
        assert!(clm.trigger_action(&mut model, id1, false));
        assert!(!clm.menu.action(id1).unwrap().checked);
        assert_eq!(model.data(1, ItemRole::CheckState), Some(VlcValue::Bool(false)));
    }
}
