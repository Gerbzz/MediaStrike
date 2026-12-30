//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/custom_menus.hpp`
//! (Qt custom menus classes).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/menus/custom_menus.hpp`
//! - Copyright © 2006-2018 VideoLAN authors, 2018 VideoLabs
//! - License: GNU General Public License v2.0 or later / GNU Lesser General Public License v2.1 or later

use std::collections::HashMap;

use crate::prelude::*;

/// Exclusion policy mirroring `QActionGroup::ExclusionPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ExclusionPolicy {
    #[default]
    None,
    Exclusive,
    ExclusiveOptional,
}

/// Model item data roles mirroring `Qt::ItemDataRole` and custom model roles.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemRole {
    Display,
    Decoration,
    CheckState,
    MediaId,
    Custom(i32),
}

/// Icon loading state mirroring `ListMenuHelper::m_iconLoader` (`QQuickImageResponse`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum IconLoadState {
    Empty,
    Pending { url: String, cancelled: bool },
    Loaded { url: String },
}

impl Default for IconLoadState {
    fn default() -> Self {
        Self::Empty
    }
}

/// Menu action representation mirroring `QAction` / `QWidgetAction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuAction {
    pub id: u64,
    pub text: String,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    pub visible: bool,
    pub is_separator: bool,
    pub shortcut: Option<String>,
    pub icon_url: Option<String>,
}

impl MenuAction {
    pub fn new(id: u64, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            is_separator: false,
            shortcut: None,
            icon_url: None,
        }
    }

    pub fn separator(id: u64) -> Self {
        Self {
            id,
            text: String::new(),
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            is_separator: true,
            shortcut: None,
            icon_url: None,
        }
    }

    pub fn set_icon(&mut self, icon_url: Option<String>) {
        self.icon_url = icon_url;
    }
}

/// Action group managing mutual exclusion across actions (`QActionGroup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionGroup {
    pub exclusion_policy: ExclusionPolicy,
    pub action_ids: Vec<u64>,
}

impl Default for ActionGroup {
    fn default() -> Self {
        Self {
            exclusion_policy: ExclusionPolicy::None,
            action_ids: Vec::new(),
        }
    }
}

impl ActionGroup {
    pub fn new(policy: ExclusionPolicy) -> Self {
        Self {
            exclusion_policy: policy,
            action_ids: Vec::new(),
        }
    }

    pub fn set_exclusion_policy(&mut self, policy: ExclusionPolicy) {
        self.exclusion_policy = policy;
    }

    pub fn add_action(&mut self, action_id: u64) {
        if !self.action_ids.contains(&action_id) {
            self.action_ids.push(action_id);
        }
    }

    pub fn remove_action(&mut self, action_id: u64) {
        self.action_ids.retain(|&id| id != action_id);
    }

    /// Applies the group's exclusion policy when `target_id` is toggled.
    pub fn apply_trigger(&self, actions: &mut [MenuAction], target_id: u64, requested_checked: bool) -> bool {
        let in_group = self.action_ids.contains(&target_id);
        match self.exclusion_policy {
            ExclusionPolicy::None => {
                if let Some(act) = actions.iter_mut().find(|a| a.id == target_id) {
                    if act.checkable {
                        act.checked = requested_checked;
                        return act.checked;
                    }
                }
                requested_checked
            }
            ExclusionPolicy::Exclusive => {
                if !in_group {
                    return requested_checked;
                }
                for act in actions.iter_mut() {
                    if self.action_ids.contains(&act.id) && act.checkable {
                        act.checked = act.id == target_id;
                    }
                }
                true
            }
            ExclusionPolicy::ExclusiveOptional => {
                if !in_group {
                    return requested_checked;
                }
                for act in actions.iter_mut() {
                    if self.action_ids.contains(&act.id) && act.checkable {
                        if act.id == target_id {
                            act.checked = requested_checked;
                        } else if requested_checked {
                            act.checked = false;
                        }
                    }
                }
                requested_checked
            }
        }
    }
}

/// Pure-Rust representation of a `QMenu` holding ordered `MenuAction` items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub actions: Vec<MenuAction>,
    pub tear_off_enabled: bool,
    next_id: u64,
}

impl Default for Menu {
    fn default() -> Self {
        Self::new("")
    }
}

impl Menu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            actions: Vec::new(),
            tear_off_enabled: false,
            next_id: 1,
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_tear_off_enabled(&mut self, enabled: bool) {
        self.tear_off_enabled = enabled;
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn add_action(&mut self, text: impl Into<String>) -> u64 {
        let id = self.alloc_id();
        self.actions.push(MenuAction::new(id, text));
        id
    }

    pub fn add_separator(&mut self) -> u64 {
        let id = self.alloc_id();
        self.actions.push(MenuAction::separator(id));
        id
    }

    pub fn insert_action_before(&mut self, before_id: Option<u64>, mut action: MenuAction) -> u64 {
        if action.id == 0 {
            action.id = self.alloc_id();
        }
        let id = action.id;
        if let Some(target_id) = before_id {
            if let Some(pos) = self.actions.iter().position(|a| a.id == target_id) {
                self.actions.insert(pos, action);
                return id;
            }
        }
        self.actions.push(action);
        id
    }

    pub fn remove_action_by_id(&mut self, action_id: u64) -> Option<MenuAction> {
        let pos = self.actions.iter().position(|a| a.id == action_id)?;
        Some(self.actions.remove(pos))
    }

    pub fn find_action(&self, action_id: u64) -> Option<&MenuAction> {
        self.actions.iter().find(|a| a.id == action_id)
    }

    pub fn find_action_mut(&mut self, action_id: u64) -> Option<&mut MenuAction> {
        self.actions.iter_mut().find(|a| a.id == action_id)
    }
}

/// Abstract list model interface mirroring `QAbstractListModel`.
pub trait AbstractListModel {
    fn row_count(&self) -> usize;
    fn data(&self, row: usize, role: ItemRole) -> Option<VlcValue>;
    fn set_data(&mut self, row: usize, value: VlcValue, role: ItemRole) -> bool;
}

/// Row entry for `SimpleListModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct ListModelItem {
    pub display: String,
    pub checked: Option<bool>,
    pub decoration_url: Option<String>,
    pub media_id: Option<i64>,
}

impl ListModelItem {
    pub fn new(display: impl Into<String>) -> Self {
        Self {
            display: display.into(),
            checked: None,
            decoration_url: None,
            media_id: None,
        }
    }

    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn with_decoration(mut self, url: impl Into<String>) -> Self {
        self.decoration_url = Some(url.into());
        self
    }

    pub fn with_media_id(mut self, media_id: i64) -> Self {
        self.media_id = Some(media_id);
        self
    }
}

/// In-memory `AbstractListModel` backing list-driven custom menus.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimpleListModel {
    pub items: Vec<ListModelItem>,
}

impl SimpleListModel {
    pub fn new(items: Vec<ListModelItem>) -> Self {
        Self { items }
    }
}

impl AbstractListModel for SimpleListModel {
    fn row_count(&self) -> usize {
        self.items.len()
    }

    fn data(&self, row: usize, role: ItemRole) -> Option<VlcValue> {
        let item = self.items.get(row)?;
        match role {
            ItemRole::Display => Some(VlcValue::String(item.display.clone())),
            ItemRole::CheckState => item.checked.map(VlcValue::Bool),
            ItemRole::Decoration => item
                .decoration_url
                .as_ref()
                .map(|url| VlcValue::String(url.clone())),
            ItemRole::MediaId => item.media_id.map(VlcValue::Int),
            ItemRole::Custom(_) => None,
        }
    }

    fn set_data(&mut self, row: usize, value: VlcValue, role: ItemRole) -> bool {
        let Some(item) = self.items.get_mut(row) else {
            return false;
        };
        match (role, value) {
            (ItemRole::Display, VlcValue::String(s)) => {
                item.display = s;
                true
            }
            (ItemRole::CheckState, VlcValue::Bool(b)) => {
                item.checked = Some(b);
                true
            }
            (ItemRole::Decoration, VlcValue::String(url)) => {
                item.decoration_url = if url.is_empty() { None } else { Some(url) };
                true
            }
            (ItemRole::MediaId, VlcValue::Int(id)) => {
                item.media_id = Some(id);
                true
            }
            _ => false,
        }
    }
}

/// Signal payload emitted when a helper action is triggered (`ListMenuHelper::select`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SelectSignal {
    pub index: usize,
    pub checked: bool,
}

/// Helper to populate and maintain a `Menu` from an `AbstractListModel`
/// (`ListMenuHelper` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListMenuHelper {
    pub group: ActionGroup,
    pub action_ids: Vec<u64>,
    pub before_action_id: Option<u64>,
    pub icon_loader: IconLoadState,
    pub emitted_selects: Vec<SelectSignal>,
    pub emitted_counts: Vec<usize>,
}

impl ListMenuHelper {
    /// Creates a helper targeting `menu`, inserting model actions before
    /// `before_action_id` (or at the end if `None`), and performs an initial reset.
    pub fn new<M: AbstractListModel>(
        menu: &mut Menu,
        model: &M,
        before_action_id: Option<u64>,
    ) -> Self {
        let mut helper = Self {
            group: ActionGroup::new(ExclusionPolicy::None),
            action_ids: Vec::new(),
            before_action_id,
            icon_loader: IconLoadState::Empty,
            emitted_selects: Vec::new(),
            emitted_counts: Vec::new(),
        };
        helper.on_model_reset(menu, model);
        helper
    }

    pub fn count(&self) -> usize {
        self.action_ids.len()
    }

    pub fn get_action_group(&self) -> &ActionGroup {
        &self.group
    }

    pub fn get_action_group_mut(&mut self) -> &mut ActionGroup {
        &mut self.group
    }

    /// Mirrors `ListMenuHelper::setIcon(QAction*, const QUrl&)`.
    pub fn set_icon(&mut self, menu: &mut Menu, action_id: u64, icon_url: &str) {
        if !is_valid_icon_url(icon_url) {
            if let Some(action) = menu.find_action_mut(action_id) {
                action.set_icon(None);
            }
            return;
        }

        if let IconLoadState::Pending { cancelled, .. } = &mut self.icon_loader {
            *cancelled = true;
        }

        self.icon_loader = IconLoadState::Loaded {
            url: icon_url.to_string(),
        };
        if let Some(action) = menu.find_action_mut(action_id) {
            action.set_icon(Some(icon_url.to_string()));
        }
    }

    /// Mirrors `ListMenuHelper::onRowsInserted(const QModelIndex&, int first, int last)`.
    pub fn on_rows_inserted<M: AbstractListModel>(
        &mut self,
        menu: &mut Menu,
        model: &M,
        first: usize,
        last: usize,
    ) -> VlcResult<()> {
        let row_count = model.row_count();
        if first > last || last >= row_count {
            return Err(VlcError::InvalidArg(format!(
                "invalid inserted range [{first}..={last}] for row_count={row_count}"
            )));
        }
        if first > self.action_ids.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert offset {first} exceeds current action count {}",
                self.action_ids.len()
            )));
        }

        let before = if first < self.action_ids.len() {
            Some(self.action_ids[first])
        } else {
            self.before_action_id
        };

        for i in first..=last {
            let name = match model.data(i, ItemRole::Display) {
                Some(VlcValue::String(s)) => s,
                _ => String::new(),
            };
            let id = menu.alloc_id();
            let mut action = MenuAction::new(id, name);

            if let Some(VlcValue::Bool(checked)) = model.data(i, ItemRole::CheckState) {
                action.checkable = true;
                action.checked = checked;
            }

            let icon_url = match model.data(i, ItemRole::Decoration) {
                Some(VlcValue::String(s)) if !s.is_empty() => Some(s),
                _ => None,
            };

            menu.insert_action_before(before, action);
            if let Some(url) = icon_url {
                self.set_icon(menu, id, &url);
            }
            self.group.add_action(id);
            self.action_ids.insert(i, id);
        }

        self.emitted_counts.push(self.action_ids.len());
        Ok(())
    }

    /// Mirrors `ListMenuHelper::onRowsRemoved(const QModelIndex&, int first, int last)`.
    pub fn on_rows_removed(&mut self, menu: &mut Menu, first: usize, last: usize) -> VlcResult<()> {
        if first > last || last >= self.action_ids.len() {
            return Err(VlcError::InvalidArg(format!(
                "invalid removed range [{first}..={last}] for count={}",
                self.action_ids.len()
            )));
        }

        for i in first..=last {
            let action_id = self.action_ids[i];
            self.group.remove_action(action_id);
            menu.remove_action_by_id(action_id);
        }
        self.action_ids.drain(first..=last);
        self.emitted_counts.push(self.action_ids.len());
        Ok(())
    }

    /// Mirrors `ListMenuHelper::onDataChanged(topLeft, bottomRight, roles)`.
    pub fn on_data_changed<M: AbstractListModel>(
        &mut self,
        menu: &mut Menu,
        model: &M,
        first: usize,
        last: usize,
        roles: &[ItemRole],
    ) -> VlcResult<()> {
        if first > last || last >= self.action_ids.len() || last >= model.row_count() {
            return Err(VlcError::InvalidArg(format!(
                "invalid dataChanged range [{first}..={last}]"
            )));
        }

        let update_all = roles.is_empty();
        let update_display = update_all || roles.contains(&ItemRole::Display);
        let update_checked = update_all || roles.contains(&ItemRole::CheckState);
        let update_icon = update_all || roles.contains(&ItemRole::Decoration);

        for i in first..=last {
            let action_id = self.action_ids[i];

            if update_display {
                if let Some(VlcValue::String(name)) = model.data(i, ItemRole::Display) {
                    if let Some(action) = menu.find_action_mut(action_id) {
                        action.text = name;
                    }
                }
            }

            if update_checked {
                if let Some(VlcValue::Bool(checked)) = model.data(i, ItemRole::CheckState) {
                    if let Some(action) = menu.find_action_mut(action_id) {
                        action.checked = checked;
                    }
                }
            }

            if update_icon {
                if let Some(VlcValue::String(url)) = model.data(i, ItemRole::Decoration) {
                    self.set_icon(menu, action_id, &url);
                }
            }
        }

        Ok(())
    }

    /// Mirrors `ListMenuHelper::onModelReset()`.
    pub fn on_model_reset<M: AbstractListModel>(&mut self, menu: &mut Menu, model: &M) {
        for action_id in self.action_ids.drain(..) {
            self.group.remove_action(action_id);
            menu.remove_action_by_id(action_id);
        }

        let count = model.row_count();
        if count > 0 {
            let _ = self.on_rows_inserted(menu, model, 0, count - 1);
        }
    }

    /// Mirrors `ListMenuHelper::onTriggered(bool checked)`.
    pub fn on_triggered(
        &mut self,
        menu: &mut Menu,
        action_id: u64,
        checked: bool,
    ) -> Option<SelectSignal> {
        let index = self.action_ids.iter().position(|&id| id == action_id)?;
        let effective = self.group.apply_trigger(&mut menu.actions, action_id, checked);
        let signal = SelectSignal {
            index,
            checked: effective,
        };
        self.emitted_selects.push(signal);
        Some(signal)
    }
}

fn is_valid_icon_url(url: &str) -> bool {
    let trimmed = url.trim();
    !trimmed.is_empty() && (trimmed.contains("://") || trimmed.starts_with('/'))
}

/// Construct a menu from an `AbstractListModel` with `Display` and `CheckState` roles
/// (`CheckableListMenu` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct CheckableListMenu<M: AbstractListModel> {
    pub menu: Menu,
    pub helper: ListMenuHelper,
    pub model: M,
}

impl<M: AbstractListModel> CheckableListMenu<M> {
    pub fn new(title: impl Into<String>, model: M, grouping: ExclusionPolicy) -> Self {
        let mut menu = Menu::new(title);
        let mut helper = ListMenuHelper::new(&mut menu, &model, None);
        helper.get_action_group_mut().set_exclusion_policy(grouping);
        Self {
            menu,
            helper,
            model,
        }
    }

    pub fn title(&self) -> &str {
        &self.menu.title
    }

    pub fn trigger_row(&mut self, row: usize, checked: bool) -> VlcResult<bool> {
        let &action_id = self
            .helper
            .action_ids
            .get(row)
            .ok_or_else(|| VlcError::NotFound(format!("row {row} out of range")))?;

        let Some(sig) = self.helper.on_triggered(&mut self.menu, action_id, checked) else {
            return Err(VlcError::Generic("action missing from helper".into()));
        };

        if self.helper.get_action_group().exclusion_policy == ExclusionPolicy::Exclusive {
            for idx in 0..self.model.row_count() {
                let _ = self
                    .model
                    .set_data(idx, VlcValue::Bool(idx == sig.index), ItemRole::CheckState);
            }
        } else {
            let _ = self.model.set_data(
                sig.index,
                VlcValue::Bool(sig.checked),
                ItemRole::CheckState,
            );
        }

        Ok(sig.checked)
    }
}

/// Property target abstraction for `BooleanPropertyAction` (`QObject` with boolean `Q_PROPERTY`).
pub trait BooleanPropertyTarget {
    fn get_bool_property(&self, property_name: &str) -> VlcResult<bool>;
    fn set_bool_property(&mut self, property_name: &str, value: bool) -> VlcResult<()>;
}

/// Simple `VlcValue`-backed property store implementing `BooleanPropertyTarget`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropertyObject {
    pub properties: HashMap<String, VlcValue>,
}

impl PropertyObject {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn define_bool(&mut self, name: impl Into<String>, initial: bool) {
        self.properties.insert(name.into(), VlcValue::Bool(initial));
    }
}

impl BooleanPropertyTarget for PropertyObject {
    fn get_bool_property(&self, property_name: &str) -> VlcResult<bool> {
        match self.properties.get(property_name) {
            Some(VlcValue::Bool(b)) => Ok(*b),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    fn set_bool_property(&mut self, property_name: &str, value: bool) -> VlcResult<()> {
        match self.properties.get_mut(property_name) {
            Some(slot @ VlcValue::Bool(_)) => {
                *slot = VlcValue::Bool(value);
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }
}

/// Action bound bidirectionally to a boolean property (`BooleanPropertyAction` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BooleanPropertyAction {
    pub action: MenuAction,
    pub property_name: String,
}

impl BooleanPropertyAction {
    pub fn new<T: BooleanPropertyTarget>(
        title: impl Into<String>,
        model: &T,
        property_name: impl Into<String>,
    ) -> VlcResult<Self> {
        let property_name = property_name.into();
        let initial = model.get_bool_property(&property_name)?;
        let mut action = MenuAction::new(1, title);
        action.checkable = true;
        action.checked = initial;
        Ok(Self {
            action,
            property_name,
        })
    }

    /// Mirrors `BooleanPropertyAction::setModelChecked(bool checked)`.
    pub fn set_model_checked<T: BooleanPropertyTarget>(
        &mut self,
        model: &mut T,
        checked: bool,
    ) -> VlcResult<()> {
        self.action.checked = checked;
        model.set_bool_property(&self.property_name, checked)
    }

    /// Syncs action checked state from the target property's notify signal.
    pub fn sync_from_model<T: BooleanPropertyTarget>(&mut self, model: &T) -> VlcResult<bool> {
        let current = model.get_bool_property(&self.property_name)?;
        self.action.checked = current;
        Ok(current)
    }
}

/// Renderer discovery status mirroring `RendererManager::RendererStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RendererStatus {
    #[default]
    Idle,
    Running,
    Failed,
}

/// Renderer discovery and selection model backing `RendererMenu`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RendererManagerModel {
    pub status: RendererStatus,
    pub scan_remain_secs: i32,
    pub use_renderer: bool,
    pub renderers: SimpleListModel,
}

impl RendererManagerModel {
    pub fn new(renderers: Vec<ListModelItem>) -> Self {
        Self {
            status: RendererStatus::Idle,
            scan_remain_secs: 0,
            use_renderer: false,
            renderers: SimpleListModel::new(renderers),
        }
    }

    pub fn disable_renderer(&mut self) {
        self.use_renderer = false;
        for item in &mut self.renderers.items {
            item.checked = Some(false);
        }
    }
}

/// Menu listing local output and discovered renderers (`RendererMenu` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct RendererMenu {
    pub menu: Menu,
    pub status_label: String,
    pub status_progress_visible: bool,
    pub status_action_id: u64,
    pub local_action_id: u64,
    pub helper: ListMenuHelper,
    pub render_manager: RendererManagerModel,
}

impl RendererMenu {
    pub fn new(mut render_manager: RendererManagerModel) -> Self {
        let mut menu = Menu::new("&Renderer");

        let local_id = menu.alloc_id();
        let mut local_action = MenuAction::new(local_id, "<Local>");
        local_action.checkable = true;
        local_action.checked = !render_manager.use_renderer;
        menu.insert_action_before(None, local_action);

        let separator_id = menu.add_separator();

        let mut helper = ListMenuHelper::new(&mut menu, &render_manager.renderers, Some(separator_id));
        helper
            .get_action_group_mut()
            .set_exclusion_policy(ExclusionPolicy::Exclusive);
        helper.get_action_group_mut().add_action(local_id);

        let status_id = menu.alloc_id();
        let mut status_action = MenuAction::new(status_id, "");
        status_action.enabled = false;
        menu.insert_action_before(None, status_action);

        if !render_manager.use_renderer {
            render_manager.disable_renderer();
        }

        let mut this = Self {
            menu,
            status_label: String::new(),
            status_progress_visible: false,
            status_action_id: status_id,
            local_action_id: local_id,
            helper,
            render_manager,
        };
        this.update_status();
        this
    }

    /// Mirrors `RendererMenu::updateStatus()`.
    pub fn update_status(&mut self) {
        match self.render_manager.status {
            RendererStatus::Running => {
                self.status_label = format!("Scanning... ({}s)", self.render_manager.scan_remain_secs);
                self.status_progress_visible = true;
                if let Some(act) = self.menu.find_action_mut(self.status_action_id) {
                    act.text = self.status_label.clone();
                    act.visible = true;
                }
            }
            RendererStatus::Failed => {
                self.status_label = "Failed (no discovery module available)".to_string();
                self.status_progress_visible = false;
                if let Some(act) = self.menu.find_action_mut(self.status_action_id) {
                    act.text = self.status_label.clone();
                    act.visible = true;
                }
            }
            RendererStatus::Idle => {
                self.status_progress_visible = false;
                if let Some(act) = self.menu.find_action_mut(self.status_action_id) {
                    act.visible = false;
                }
            }
        }
    }

    pub fn select_local(&mut self) {
        self.helper
            .get_action_group()
            .apply_trigger(&mut self.menu.actions, self.local_action_id, true);
        self.render_manager.disable_renderer();
    }

    pub fn select_renderer(&mut self, index: usize) -> VlcResult<()> {
        let &action_id = self
            .helper
            .action_ids
            .get(index)
            .ok_or_else(|| VlcError::NotFound(format!("renderer index {index} out of range")))?;
        self.helper.on_triggered(&mut self.menu, action_id, true);
        self.render_manager.use_renderer = true;
        for row in 0..self.render_manager.renderers.row_count() {
            let _ = self.render_manager.renderers.set_data(
                row,
                VlcValue::Bool(row == index),
                ItemRole::CheckState,
            );
        }
        Ok(())
    }
}

/// Entry stored in `RecentMenu`'s recent media model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentMediaEntry {
    pub media_id: i64,
    pub title: String,
    pub last_played: VlcTick,
}

/// Menu displaying recently played media items and a `&Clear` action (`RecentMenu` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecentMenu {
    pub menu: Menu,
    pub helper: ListMenuHelper,
    pub model: SimpleListModel,
    pub clear_action_id: u64,
    pub played_ids: Vec<i64>,
}

impl RecentMenu {
    pub fn new(entries: Vec<RecentMediaEntry>) -> Self {
        let items = entries
            .into_iter()
            .map(|e| ListModelItem::new(e.title).with_media_id(e.media_id))
            .collect();
        let model = SimpleListModel::new(items);
        let mut menu = Menu::new("&Open Recent Media");
        let separator_id = menu.add_separator();
        let helper = ListMenuHelper::new(&mut menu, &model, Some(separator_id));
        let clear_action_id = menu.add_action("&Clear");
        Self {
            menu,
            helper,
            model,
            clear_action_id,
            played_ids: Vec::new(),
        }
    }

    pub fn select_recent(&mut self, row: usize) -> VlcResult<i64> {
        let &action_id = self
            .helper
            .action_ids
            .get(row)
            .ok_or_else(|| VlcError::NotFound(format!("recent row {row} out of range")))?;
        self.helper.on_triggered(&mut self.menu, action_id, false);
        match self.model.data(row, ItemRole::MediaId) {
            Some(VlcValue::Int(id)) => {
                self.played_ids.push(id);
                Ok(id)
            }
            _ => Err(VlcError::NotFound("missing media id on recent item".into())),
        }
    }

    pub fn clear_history(&mut self) {
        self.model.items.clear();
        self.helper.on_model_reset(&mut self.menu, &self.model);
    }
}

/// Entry stored in `BookmarkMenu`'s bookmark model (`MLBookmarkModel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkEntry {
    pub name: String,
    pub time: VlcTick,
}

/// Menu displaying `&Manage` (`Ctrl+B`), a separator, and media bookmarks
/// (`BookmarkMenu` in `custom_menus.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkMenu {
    pub menu: Menu,
    pub manage_action_id: u64,
    pub helper: ListMenuHelper,
    pub model: SimpleListModel,
    pub bookmarks: Vec<BookmarkEntry>,
    pub selected_time: Option<VlcTick>,
}

impl BookmarkMenu {
    pub fn new(bookmarks: Vec<BookmarkEntry>) -> Self {
        let mut menu = Menu::new("&Bookmarks");
        let manage_action_id = menu.add_action("&Manage");
        if let Some(act) = menu.find_action_mut(manage_action_id) {
            act.shortcut = Some("Ctrl+B".to_string());
        }
        menu.add_separator();

        let items = bookmarks
            .iter()
            .map(|b| ListModelItem::new(b.name.clone()))
            .collect();
        let model = SimpleListModel::new(items);
        let helper = ListMenuHelper::new(&mut menu, &model, None);
        menu.set_tear_off_enabled(true);

        Self {
            menu,
            manage_action_id,
            helper,
            model,
            bookmarks,
            selected_time: None,
        }
    }

    pub fn select_bookmark(&mut self, index: usize) -> VlcResult<VlcTick> {
        let &action_id = self
            .helper
            .action_ids
            .get(index)
            .ok_or_else(|| VlcError::NotFound(format!("bookmark index {index} out of range")))?;
        self.helper.on_triggered(&mut self.menu, action_id, false);
        let entry = self
            .bookmarks
            .get(index)
            .ok_or_else(|| VlcError::NotFound(format!("bookmark index {index} out of range")))?;
        self.selected_time = Some(entry.time);
        Ok(entry.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkable_list_menu_exclusive_selection() {
        let model = SimpleListModel::new(vec![
            ListModelItem::new("Track 1").with_checked(true),
            ListModelItem::new("Track 2").with_checked(false),
            ListModelItem::new("Track 3").with_checked(false),
        ]);
        let mut menu = CheckableListMenu::new("Audio Track", model, ExclusionPolicy::Exclusive);
        assert_eq!(menu.title(), "Audio Track");
        assert_eq!(menu.helper.count(), 3);

        menu.trigger_row(2, true).expect("row 2 should trigger");
        assert_eq!(menu.model.data(0, ItemRole::CheckState), Some(VlcValue::Bool(false)));
        assert_eq!(menu.model.data(2, ItemRole::CheckState), Some(VlcValue::Bool(true)));
        assert!(!menu.menu.actions[0].checked);
        assert!(menu.menu.actions[2].checked);
    }

    #[test]
    fn list_menu_helper_insert_remove_and_data_changed() {
        let mut menu = Menu::new("Test");
        let sep_id = menu.add_separator();
        let mut model = SimpleListModel::new(vec![ListModelItem::new("First")]);
        let mut helper = ListMenuHelper::new(&mut menu, &model, Some(sep_id));
        assert_eq!(helper.count(), 1);
        assert_eq!(menu.actions.len(), 2);
        assert!(menu.actions[1].is_separator);

        model.items.insert(1, ListModelItem::new("Second").with_decoration("file:///icon.png"));
        helper.on_rows_inserted(&mut menu, &model, 1, 1).unwrap();
        assert_eq!(helper.count(), 2);
        assert_eq!(menu.actions[1].text, "Second");
        assert_eq!(menu.actions[1].icon_url.as_deref(), Some("file:///icon.png"));
        assert!(menu.actions[2].is_separator);

        model.set_data(0, VlcValue::String("Renamed".into()), ItemRole::Display);
        helper
            .on_data_changed(&mut menu, &model, 0, 0, &[ItemRole::Display])
            .unwrap();
        assert_eq!(menu.actions[0].text, "Renamed");

        helper.on_rows_removed(&mut menu, 0, 0).unwrap();
        assert_eq!(helper.count(), 1);
        assert_eq!(menu.actions[0].text, "Second");
    }

    #[test]
    fn boolean_property_action_roundtrip() {
        let mut obj = PropertyObject::new();
        obj.define_bool("fullscreen", false);

        let mut act = BooleanPropertyAction::new("Fullscreen", &obj, "fullscreen").unwrap();
        assert!(act.action.checkable);
        assert!(!act.action.checked);

        act.set_model_checked(&mut obj, true).unwrap();
        assert_eq!(obj.get_bool_property("fullscreen"), Ok(true));

        obj.set_bool_property("fullscreen", false).unwrap();
        assert_eq!(act.sync_from_model(&obj), Ok(false));
        assert!(!act.action.checked);
        assert_eq!(
            BooleanPropertyAction::new("Bad", &obj, "missing"),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn renderer_menu_status_and_selection() {
        let mut rm = RendererManagerModel::new(vec![
            ListModelItem::new("Living Room TV").with_checked(false),
            ListModelItem::new("Bedroom Speaker").with_checked(false),
        ]);
        rm.status = RendererStatus::Running;
        rm.scan_remain_secs = 12;

        let mut menu = RendererMenu::new(rm);
        assert_eq!(menu.status_label, "Scanning... (12s)");
        assert!(menu.status_progress_visible);
        assert!(menu.menu.find_action(menu.local_action_id).unwrap().checked);

        menu.select_renderer(1).unwrap();
        assert!(menu.render_manager.use_renderer);
        assert!(!menu.menu.find_action(menu.local_action_id).unwrap().checked);
        assert_eq!(
            menu.render_manager.renderers.data(1, ItemRole::CheckState),
            Some(VlcValue::Bool(true))
        );

        menu.render_manager.status = RendererStatus::Failed;
        menu.update_status();
        assert_eq!(menu.status_label, "Failed (no discovery module available)");
        assert!(!menu.status_progress_visible);

        menu.render_manager.status = RendererStatus::Idle;
        menu.update_status();
        assert!(!menu.menu.find_action(menu.status_action_id).unwrap().visible);
    }

    #[test]
    fn recent_and_bookmark_menus() {
        let mut recent = RecentMenu::new(vec![
            RecentMediaEntry {
                media_id: 42,
                title: "Clip A".into(),
                last_played: vlc_tick_from_sec(10),
            },
            RecentMediaEntry {
                media_id: 99,
                title: "Clip B".into(),
                last_played: vlc_tick_from_sec(20),
            },
        ]);
        assert_eq!(recent.select_recent(1), Ok(99));
        assert_eq!(recent.played_ids, vec![99]);
        recent.clear_history();
        assert_eq!(recent.helper.count(), 0);
        assert_eq!(recent.menu.actions.len(), 2); // separator + &Clear

        let mut bookmarks = BookmarkMenu::new(vec![BookmarkEntry {
            name: "Intro".into(),
            time: vlc_tick_from_sec(5),
        }]);
        assert!(bookmarks.menu.tear_off_enabled);
        assert_eq!(
            bookmarks
                .menu
                .find_action(bookmarks.manage_action_id)
                .and_then(|a| a.shortcut.as_deref()),
            Some("Ctrl+B")
        );
        assert_eq!(bookmarks.select_bookmark(0), Ok(vlc_tick_from_sec(5)));
        assert_eq!(bookmarks.selected_time, Some(vlc_tick_from_sec(5)));
    }
}
