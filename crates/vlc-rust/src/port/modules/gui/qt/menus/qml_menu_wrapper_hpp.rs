//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/qml_menu_wrapper.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/menus/qml_menu_wrapper.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! This module provides pure-Rust models for all QML-exposed Qt menu wrappers,
//! menu positioner geometry clamping, track/sort/global/menubar/context menus,
//! and their property/signal state transitions without requiring Qt or C++ FFI.

use crate::prelude::{VlcError, VlcResult};
use std::collections::BTreeMap;

/// 2D integer point mirroring Qt's `QPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuPoint {
    pub x: i32,
    pub y: i32,
}

impl MenuPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuSize {
    pub width: i32,
    pub height: i32,
}

impl MenuSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle mirroring `QRect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MenuRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn contains(&self, point: MenuPoint) -> bool {
        point.x >= self.x
            && point.x < self.x.saturating_add(self.width)
            && point.y >= self.y
            && point.y < self.y.saturating_add(self.height)
    }
}

/// Sort order mirroring `Qt::SortOrder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuSortOrder {
    Ascending,
    Descending,
}

/// Video grouping mode mirroring `MainCtx::Grouping`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GroupingMode {
    #[default]
    None,
    Name,
    Folder,
}

/// Key navigation events used by `QmlMenuBarMenu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuNavKey {
    Left,
    Right,
    Up,
    Down,
    Escape,
    Return,
}

/// Model index mirroring `QModelIndex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
}

impl ModelIndex {
    pub const fn new(row: usize, column: usize) -> Self {
        Self { row, column }
    }
}

/// Action/entry stored inside a [`MenuModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuActionKind {
    Action {
        id: String,
        title: String,
        icon: Option<String>,
        shortcut: Option<String>,
        checkable: bool,
        checked: bool,
        visible: bool,
        exclusive_group: Option<String>,
    },
    Section {
        title: String,
        visible: bool,
    },
    Separator,
    SubMenu {
        title: String,
        icon: Option<String>,
        menu: MenuModel,
    },
}

/// Pure-Rust representation of a `QMenu` / `VLCMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuModel {
    pub entries: Vec<MenuActionKind>,
    pub position: MenuPoint,
    pub size_hint: MenuSize,
    pub is_open: bool,
    pub active_action_index: Option<usize>,
    pub event_filter_installed: bool,
}

impl MenuModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_action(&mut self, id: impl Into<String>, title: impl Into<String>) -> usize {
        let idx = self.entries.len();
        self.entries.push(MenuActionKind::Action {
            id: id.into(),
            title: title.into(),
            icon: None,
            shortcut: None,
            checkable: false,
            checked: false,
            visible: true,
            exclusive_group: None,
        });
        idx
    }

    pub fn add_checkable_action(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        checked: bool,
        exclusive_group: Option<String>,
    ) -> usize {
        let idx = self.entries.len();
        self.entries.push(MenuActionKind::Action {
            id: id.into(),
            title: title.into(),
            icon: None,
            shortcut: None,
            checkable: true,
            checked,
            visible: true,
            exclusive_group,
        });
        idx
    }

    pub fn add_section(&mut self, title: impl Into<String>, visible: bool) -> usize {
        let idx = self.entries.len();
        self.entries.push(MenuActionKind::Section {
            title: title.into(),
            visible,
        });
        idx
    }

    pub fn add_separator(&mut self) -> usize {
        let idx = self.entries.len();
        self.entries.push(MenuActionKind::Separator);
        idx
    }

    pub fn add_submenu(
        &mut self,
        title: impl Into<String>,
        icon: Option<String>,
        menu: MenuModel,
    ) -> usize {
        let idx = self.entries.len();
        self.entries.push(MenuActionKind::SubMenu {
            title: title.into(),
            icon,
            menu,
        });
        idx
    }

    pub fn set_action_icon(&mut self, idx: usize, icon: impl Into<String>) {
        if let Some(MenuActionKind::Action { icon: slot, .. }) = self.entries.get_mut(idx) {
            *slot = Some(icon.into());
        }
    }

    pub fn set_action_shortcut(&mut self, idx: usize, shortcut: impl Into<String>) {
        if let Some(MenuActionKind::Action { shortcut: slot, .. }) = self.entries.get_mut(idx) {
            *slot = Some(shortcut.into());
        }
    }

    pub fn set_section_visible(&mut self, idx: usize, is_visible: bool) {
        if let Some(MenuActionKind::Section { visible, .. }) = self.entries.get_mut(idx) {
            *visible = is_visible;
        }
    }

    pub fn popup(&mut self, position: MenuPoint) {
        self.position = position;
        self.is_open = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }

    pub fn move_to(&mut self, position: MenuPoint) {
        self.position = position;
    }
}

/// Lightweight context state mirroring `MainCtx *`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuContextHandle {
    pub has_media_library: bool,
    pub grouping: GroupingMode,
    pub album_sections: bool,
    pub intf_ready: bool,
}

impl MenuContextHandle {
    pub fn new(has_media_library: bool) -> Self {
        Self {
            has_media_library,
            grouping: GroupingMode::None,
            album_sections: false,
            intf_ready: true,
        }
    }
}

/// Lightweight player state mirroring `PlayerController *`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerMenuState {
    pub titles: Vec<String>,
    pub active_title: Option<usize>,
    pub chapters: Vec<String>,
    pub active_chapter: Option<usize>,
    pub programs: Vec<String>,
    pub active_program: Option<usize>,
    pub bookmarks: Vec<String>,
    pub subtitle_multi_select: bool,
}

/// Entry passed to [`StringListMenu::popup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringListMenuEntry {
    Text(String),
    Rich { text: String, icon_svg: String },
}

impl StringListMenuEntry {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(s) => s.as_str(),
            Self::Rich { text, .. } => text.as_str(),
        }
    }

    pub fn icon_svg(&self) -> Option<&str> {
        match self {
            Self::Text(_) => None,
            Self::Rich { icon_svg, .. } if !icon_svg.is_empty() => Some(icon_svg.as_str()),
            Self::Rich { .. } => None,
        }
    }
}

/// Entry passed to [`SortMenu::popup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortMenuItem {
    pub text: String,
    pub checked: bool,
    pub order: Option<MenuSortOrder>,
}

/// Base menu container mirroring `BasicMenuContainer`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BasicMenuContainer {
    ctx: Option<MenuContextHandle>,
    visible: bool,
    visible_changed_count: usize,
    prev_menu: Option<MenuModel>,
}

impl BasicMenuContainer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn get_ctx_mut(&mut self) -> Option<&mut MenuContextHandle> {
        self.ctx.as_mut()
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn visible_changed_count(&self) -> usize {
        self.visible_changed_count
    }

    pub fn current_menu(&self) -> Option<&MenuModel> {
        self.prev_menu.as_ref()
    }

    pub fn current_menu_mut(&mut self) -> Option<&mut MenuModel> {
        self.prev_menu.as_mut()
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.prev_menu.as_mut() {
            menu.close();
        }
        self.set_visible(false);
    }

    /// Creates a new `MenuModel`, resetting visibility of any previous menu.
    pub fn new_menu(&mut self) -> VlcResult<&mut MenuModel> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        if self.prev_menu.is_some() {
            self.set_visible(false);
        }
        self.prev_menu = Some(MenuModel::new());
        Ok(self.prev_menu.as_mut().expect("just inserted"))
    }

    pub fn set_visible(&mut self, visible: bool) -> bool {
        if self.visible == visible {
            return false;
        }
        self.visible = visible;
        self.visible_changed_count += 1;
        true
    }
}

/// String list popup menu mirroring `StringListMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StringListMenu {
    pub base: BasicMenuContainer,
    selected_events: Vec<(usize, String)>,
}

impl StringListMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(
        &mut self,
        point: MenuPoint,
        string_list: &[StringListMenuEntry],
    ) -> VlcResult<()> {
        let menu = self.base.new_menu()?;
        for (i, item) in string_list.iter().enumerate() {
            let idx = menu.add_action(format!("item_{i}"), item.text());
            if let Some(icon) = item.icon_svg() {
                menu.set_action_icon(idx, icon);
            }
        }
        menu.popup(point);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn trigger(&mut self, index: usize) -> Option<(usize, String)> {
        let menu = self.base.current_menu()?;
        if let Some(MenuActionKind::Action { title, .. }) = menu.entries.get(index) {
            let event = (index, title.clone());
            self.selected_events.push(event.clone());
            self.base.close();
            Some(event)
        } else {
            None
        }
    }

    pub fn selected_events(&self) -> &[(usize, String)] {
        &self.selected_events
    }
}

/// Sort menu mirroring `SortMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortMenu {
    ctx: Option<MenuContextHandle>,
    shown: bool,
    shown_changed_count: usize,
    selected_events: Vec<usize>,
    menu: Option<MenuModel>,
}

impl SortMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn get_ctx_mut(&mut self) -> Option<&mut MenuContextHandle> {
        self.ctx.as_mut()
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn shown_changed_count(&self) -> usize {
        self.shown_changed_count
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn selected_events(&self) -> &[usize] {
        &self.selected_events
    }

    pub fn popup(
        &mut self,
        point: MenuPoint,
        popup_above_point: bool,
        model: &[SortMenuItem],
        size_hint: Option<MenuSize>,
    ) -> VlcResult<()> {
        self.popup_with_hook(point, popup_above_point, model, size_hint, |_| {})
    }

    pub fn popup_with_hook<F>(
        &mut self,
        point: MenuPoint,
        popup_above_point: bool,
        model: &[SortMenuItem],
        size_hint: Option<MenuSize>,
        on_popup: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&mut MenuModel),
    {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuModel::new();
        if let Some(hint) = size_hint {
            menu.size_hint = hint;
        }

        for (i, item) in model.iter().enumerate() {
            let idx = menu.add_checkable_action(
                format!("sort_{i}"),
                &item.text,
                item.checked,
                Some("sort_group".to_string()),
            );
            if item.checked {
                if let Some(order) = item.order {
                    let icon = match order {
                        MenuSortOrder::Ascending => "sort_asc",
                        MenuSortOrder::Descending => "sort_desc",
                    };
                    menu.set_action_icon(idx, icon);
                }
            }
        }

        on_popup(&mut menu);

        let popup_pos = if popup_above_point {
            MenuPoint::new(point.x, point.y.saturating_sub(menu.size_hint.height))
        } else {
            point
        };
        menu.popup(popup_pos);
        self.menu = Some(menu);

        if !self.shown {
            self.shown = true;
            self.shown_changed_count += 1;
        }
        Ok(())
    }

    pub fn trigger(&mut self, index: usize) -> Option<usize> {
        let menu = self.menu.as_mut()?;
        if matches!(menu.entries.get(index), Some(MenuActionKind::Action { .. })) {
            self.selected_events.push(index);
            self.close();
            Some(index)
        } else {
            None
        }
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close();
        }
        if self.shown {
            self.shown = false;
            self.shown_changed_count += 1;
        }
    }
}

/// Video sort menu with grouping options, mirroring `SortMenuVideo`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortMenuVideo {
    pub base: SortMenu,
    grouping_events: Vec<GroupingMode>,
}

impl SortMenuVideo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(
        &mut self,
        point: MenuPoint,
        popup_above_point: bool,
        model: &[SortMenuItem],
        size_hint: Option<MenuSize>,
    ) -> VlcResult<()> {
        let active_grouping = self
            .base
            .get_ctx()
            .map(|c| c.grouping)
            .unwrap_or(GroupingMode::None);

        self.base
            .popup_with_hook(point, popup_above_point, model, size_hint, |menu| {
                menu.add_separator();
                let entries = [
                    ("Do not group videos", GroupingMode::None),
                    ("Group by name", GroupingMode::Name),
                    ("Group by folder", GroupingMode::Folder),
                ];
                for (idx, (title, mode)) in entries.into_iter().enumerate() {
                    menu.add_checkable_action(
                        format!("grouping_{idx}"),
                        title,
                        active_grouping == mode,
                        Some("video_grouping".to_string()),
                    );
                }
            })
    }

    pub fn trigger_grouping(&mut self, mode: GroupingMode) {
        if let Some(ctx) = self.base.get_ctx_mut() {
            ctx.grouping = mode;
        }
        self.grouping_events.push(mode);
        self.base.close();
    }

    pub fn grouping_events(&self) -> &[GroupingMode] {
        &self.grouping_events
    }
}

/// Album sort menu with optional album sections toggle, mirroring `SortMenuAlbums`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortMenuAlbums {
    pub base: SortMenu,
    sections_visible: bool,
}

impl SortMenuAlbums {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_sections_visible(&mut self, visible: bool) {
        self.sections_visible = visible;
    }

    pub fn get_sections_visible(&self) -> bool {
        self.sections_visible
    }

    pub fn popup(
        &mut self,
        point: MenuPoint,
        popup_above_point: bool,
        model: &[SortMenuItem],
        size_hint: Option<MenuSize>,
    ) -> VlcResult<()> {
        let sections_visible = self.sections_visible;
        let album_sections_enabled = self
            .base
            .get_ctx()
            .map(|c| c.album_sections)
            .unwrap_or(false);

        self.base
            .popup_with_hook(point, popup_above_point, model, size_hint, |menu| {
                if !sections_visible {
                    return;
                }
                menu.add_separator();
                menu.add_checkable_action(
                    "album_sections",
                    "Album sections",
                    album_sections_enabled,
                    None,
                );
            })
    }

    pub fn toggle_album_sections(&mut self, enabled: bool) {
        if let Some(ctx) = self.base.get_ctx_mut() {
            ctx.album_sections = enabled;
        }
    }
}

/// Global VLC menu mirroring `QmlGlobalMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlGlobalMenu {
    ctx: Option<MenuContextHandle>,
    menu: Option<MenuModel>,
    shown: bool,
    about_to_show_count: usize,
    about_to_hide_count: usize,
    shown_changed_count: usize,
}

impl QmlGlobalMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn about_to_show_count(&self) -> usize {
        self.about_to_show_count
    }

    pub fn about_to_hide_count(&self) -> usize {
        self.about_to_hide_count
    }

    pub fn shown_changed_count(&self) -> usize {
        self.shown_changed_count
    }

    pub fn popup(&mut self, pos: MenuPoint) -> VlcResult<()> {
        let Some(ctx) = &self.ctx else {
            return Err(VlcError::NoObj);
        };
        if !ctx.intf_ready {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuModel::new();
        for title in [
            "&Media",
            "P&layback",
            "&Audio",
            "&Video",
            "Subti&tle",
            "Tool&s",
            "V&iew",
            "&Help",
        ] {
            menu.add_submenu(title, None, MenuModel::new());
        }
        menu.popup(pos);
        self.menu = Some(menu);
        self.shown = true;
        self.shown_changed_count += 1;
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close();
        }
        if self.shown {
            self.shown = false;
            self.shown_changed_count += 1;
            self.about_to_hide_count += 1;
        }
    }
}

/// Top-level menubar entries mirroring `QmlMenuBar::MenuEntry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuEntry {
    Media,
    Playback,
    Video,
    Audio,
    Subtitle,
    Tool,
    View,
    Help,
}

/// Lightweight geometry item mirroring `QQuickItem *` in `QmlMenuBar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuickItemGeometry {
    pub global_bounds: MenuRect,
}

impl QuickItemGeometry {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            global_bounds: MenuRect::new(x, y, width, height),
        }
    }

    pub const fn bottom_left(&self) -> MenuPoint {
        MenuPoint::new(
            self.global_bounds.x,
            self.global_bounds.y.saturating_add(self.global_bounds.height),
        )
    }
}

/// QML Menubar wrapper mirroring `QmlMenuBar`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlMenuBar {
    ctx: Option<MenuContextHandle>,
    menubar: Option<QuickItemGeometry>,
    open_menu_on_hover: bool,
    menu: Option<MenuModel>,
    button: Option<QuickItemGeometry>,
    navigate_events: Vec<i32>,
    menu_closed_count: usize,
}

impl QmlMenuBar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn set_menubar(&mut self, menubar: Option<QuickItemGeometry>) {
        self.menubar = menubar;
    }

    pub fn get_menubar(&self) -> Option<QuickItemGeometry> {
        self.menubar
    }

    pub fn set_open_menu_on_hover(&mut self, open: bool) {
        self.open_menu_on_hover = open;
    }

    pub fn get_open_menu_on_hover(&self) -> bool {
        self.open_menu_on_hover
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn navigate_events(&self) -> &[i32] {
        &self.navigate_events
    }

    pub fn menu_closed_count(&self) -> usize {
        self.menu_closed_count
    }

    /// Returns the localized/mnemonic title matching `QmlMenuBar::menuEntryTitle`.
    pub const fn menu_entry_title(entry: MenuEntry) -> &'static str {
        match entry {
            MenuEntry::Media => "&Media",
            MenuEntry::Playback => "&Playback",
            MenuEntry::Video => "&Video",
            MenuEntry::Audio => "&Audio",
            MenuEntry::Subtitle => "&Subtitle",
            MenuEntry::Tool => "&Tools",
            MenuEntry::View => "V&iew",
            MenuEntry::Help => "&Help",
        }
    }

    fn setup_menu_entry(menu: &mut MenuModel, entry: MenuEntry) {
        menu.add_action(format!("entry_{entry:?}"), Self::menu_entry_title(entry));
    }

    fn popup_menu_common<F>(
        &mut self,
        button: QuickItemGeometry,
        create_menu_fn: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&mut MenuModel),
    {
        let Some(ctx) = &self.ctx else {
            return Err(VlcError::NoObj);
        };
        if !ctx.intf_ready || self.menubar.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuModel::new();
        create_menu_fn(&mut menu);
        self.button = Some(button);
        self.open_menu_on_hover = false;
        menu.popup(button.bottom_left());
        self.menu = Some(menu);
        Ok(())
    }

    pub fn popup_menu_entry(
        &mut self,
        button: QuickItemGeometry,
        entry: MenuEntry,
    ) -> VlcResult<()> {
        self.popup_menu_common(button, |menu| Self::setup_menu_entry(menu, entry))
    }

    pub fn popup_media_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Media)
    }

    pub fn popup_playback_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Playback)
    }

    pub fn popup_audio_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Audio)
    }

    pub fn popup_video_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Video)
    }

    pub fn popup_subtitle_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Subtitle)
    }

    pub fn popup_tools_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Tool)
    }

    pub fn popup_view_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::View)
    }

    pub fn popup_help_menu(&mut self, button: QuickItemGeometry) -> VlcResult<()> {
        self.popup_menu_entry(button, MenuEntry::Help)
    }

    pub fn popup_extra_actions_menu(
        &mut self,
        button: QuickItemGeometry,
        extra_actions: &[MenuEntry],
    ) -> VlcResult<()> {
        self.popup_menu_common(button, |menu| {
            for &action in extra_actions {
                let mut submenu = MenuModel::new();
                Self::setup_menu_entry(&mut submenu, action);
                menu.add_submenu(Self::menu_entry_title(action), None, submenu);
            }
        })
    }

    pub fn on_menu_closed(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close();
        }
        if !self.open_menu_on_hover {
            self.menu_closed_count += 1;
        }
    }

    /// Mirrors `QmlMenuBarMenu::mouseMoveEvent`. Returns `true` if hover switched and closed menu.
    pub fn handle_menu_mouse_move(&mut self, global_pos: MenuPoint) -> bool {
        let Some(menubar) = self.menubar else {
            return false;
        };
        let Some(button) = self.button else {
            return false;
        };

        if menubar.global_bounds.contains(global_pos)
            && !button.global_bounds.contains(global_pos)
        {
            self.open_menu_on_hover = true;
            if let Some(menu) = self.menu.as_mut() {
                menu.close();
            }
            return true;
        }
        false
    }

    /// Mirrors `QmlMenuBarMenu::keyPressEvent` left/right navigation.
    pub fn handle_menu_key_press(&mut self, key: MenuNavKey, accepted: bool) -> Option<i32> {
        if accepted {
            return None;
        }
        let dir = match key {
            MenuNavKey::Left => -1,
            MenuNavKey::Right => 1,
            _ => return None,
        };
        self.navigate_events.push(dir);
        Some(dir)
    }
}

/// Positions a popup menu above or below an anchor point within screen bounds,
/// mirroring `QmlMenuPositioner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QmlMenuPositioner {
    position: MenuPoint,
}

impl QmlMenuPositioner {
    pub const fn new() -> Self {
        Self {
            position: MenuPoint::new(0, 0),
        }
    }

    pub const fn position(&self) -> MenuPoint {
        self.position
    }

    pub fn popup(&mut self, menu: &mut MenuModel, position: MenuPoint, above: bool) {
        menu.event_filter_installed = false;
        if !above {
            menu.popup(position);
            return;
        }
        self.position = position;
        menu.event_filter_installed = true;
        menu.popup(position);
    }

    /// Clamps the menu position on resize when `above` positioning is active.
    pub fn handle_resize(
        &self,
        menu: &mut MenuModel,
        menu_width: i32,
        menu_height: i32,
        available_geometry: MenuRect,
    ) -> bool {
        if !menu.event_filter_installed {
            return false;
        }

        let min_x = available_geometry.x;
        let max_x = available_geometry
            .x
            .saturating_add(available_geometry.width)
            .saturating_sub(menu_width)
            .max(min_x);
        let min_y = available_geometry.y;
        let max_y = available_geometry
            .y
            .saturating_add(available_geometry.height)
            .saturating_sub(menu_height)
            .max(min_y);

        let x = self.position.x.clamp(min_x, max_x);
        let y = self.position.y.saturating_sub(menu_height).clamp(min_y, max_y);
        menu.move_to(MenuPoint::new(x, y));
        true
    }
}

/// Bookmark/Title/Chapter menu mirroring `QmlBookmarkMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlBookmarkMenu {
    ctx: Option<MenuContextHandle>,
    player: Option<PlayerMenuState>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuModel>,
    about_to_show_count: usize,
    about_to_hide_count: usize,
}

impl QmlBookmarkMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn set_player(&mut self, player: Option<PlayerMenuState>) {
        self.player = player;
    }

    pub fn get_player(&self) -> Option<&PlayerMenuState> {
        self.player.as_ref()
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn positioner(&self) -> &QmlMenuPositioner {
        &self.positioner
    }

    pub fn about_to_show_count(&self) -> usize {
        self.about_to_show_count
    }

    pub fn about_to_hide_count(&self) -> usize {
        self.about_to_hide_count
    }

    pub fn popup(&mut self, position: MenuPoint, above: bool) -> VlcResult<()> {
        let (Some(ctx), Some(player)) = (&self.ctx, &self.player) else {
            return Err(VlcError::NoObj);
        };

        let mut menu = MenuModel::new();
        menu.add_section("Titles", !player.titles.is_empty());
        for (i, title) in player.titles.iter().enumerate() {
            menu.add_checkable_action(
                format!("title_{i}"),
                title,
                player.active_title == Some(i),
                Some("titles".to_string()),
            );
        }

        menu.add_section("Chapters", !player.chapters.is_empty());
        for (i, chapter) in player.chapters.iter().enumerate() {
            menu.add_checkable_action(
                format!("chapter_{i}"),
                chapter,
                player.active_chapter == Some(i),
                Some("chapters".to_string()),
            );
        }

        if ctx.has_media_library {
            menu.add_section("Bookmarks", true);
            let manage_idx = menu.add_action("manage_bookmarks", "&Manage");
            menu.set_action_shortcut(manage_idx, "Ctrl+B");
            menu.add_separator();
            for (i, bookmark) in player.bookmarks.iter().enumerate() {
                menu.add_action(format!("bookmark_{i}"), bookmark);
            }
        }

        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            if menu.is_open {
                menu.close();
                self.about_to_hide_count += 1;
            }
        }
    }
}

/// Program selection menu mirroring `QmlProgramMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlProgramMenu {
    ctx: Option<MenuContextHandle>,
    player: Option<PlayerMenuState>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuModel>,
    about_to_show_count: usize,
    about_to_hide_count: usize,
}

impl QmlProgramMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn set_player(&mut self, player: Option<PlayerMenuState>) {
        self.player = player;
    }

    pub fn get_player(&self) -> Option<&PlayerMenuState> {
        self.player.as_ref()
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn about_to_show_count(&self) -> usize {
        self.about_to_show_count
    }

    pub fn about_to_hide_count(&self) -> usize {
        self.about_to_hide_count
    }

    pub fn popup(&mut self, position: MenuPoint, above: bool) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        let Some(player) = &self.player else {
            return Err(VlcError::NoObj);
        };

        let mut menu = MenuModel::new();
        menu.add_section("Programs", true);
        for (i, program) in player.programs.iter().enumerate() {
            menu.add_checkable_action(
                format!("program_{i}"),
                program,
                player.active_program == Some(i),
                Some("programs".to_string()),
            );
        }

        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            if menu.is_open {
                menu.close();
                self.about_to_hide_count += 1;
            }
        }
    }
}

/// Renderer output selection menu mirroring `QmlRendererMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlRendererMenu {
    ctx: Option<MenuContextHandle>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuModel>,
    about_to_show_count: usize,
    about_to_hide_count: usize,
}

impl QmlRendererMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_ctx(&mut self, ctx: Option<MenuContextHandle>) {
        self.ctx = ctx;
    }

    pub fn get_ctx(&self) -> Option<&MenuContextHandle> {
        self.ctx.as_ref()
    }

    pub fn menu(&self) -> Option<&MenuModel> {
        self.menu.as_ref()
    }

    pub fn about_to_show_count(&self) -> usize {
        self.about_to_show_count
    }

    pub fn about_to_hide_count(&self) -> usize {
        self.about_to_hide_count
    }

    pub fn popup(&mut self, position: MenuPoint, above: bool) -> VlcResult<()> {
        let Some(ctx) = &self.ctx else {
            return Err(VlcError::NoObj);
        };
        if !ctx.intf_ready {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuModel::new();
        menu.add_section("Renderer", true);
        menu.add_checkable_action("renderer_local", "<Local>", true, Some("renderer".to_string()));
        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            if menu.is_open {
                menu.close();
                self.about_to_hide_count += 1;
            }
        }
    }
}

/// Track menu actions mirroring `QmlTrackMenu::Action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackMenuAction {
    Open,
    Synchronize,
    Download,
}

/// Shared track menu base mirroring `QmlTrackMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlTrackMenuState {
    pub ctx: Option<MenuContextHandle>,
    pub menu: Option<MenuModel>,
    pub triggered_actions: Vec<TrackMenuAction>,
}

/// Subtitle track menu mirroring `QmlSubtitleMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlSubtitleMenu {
    pub track: QmlTrackMenuState,
    pub player: Option<PlayerMenuState>,
}

impl QmlSubtitleMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(&mut self, position: MenuPoint) -> VlcResult<()> {
        if self.track.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        let multi_select = self
            .player
            .as_ref()
            .map(|p| p.subtitle_multi_select)
            .unwrap_or(false);

        let mut menu = MenuModel::new();
        menu.add_action("open", "Open file");
        let sync_idx = menu.add_action("synchronize", "Synchronize");
        menu.set_action_icon(sync_idx, ":/menu/sync.svg");
        let dl_idx = menu.add_action("download", "Search online");
        menu.set_action_icon(dl_idx, ":/menu/download.svg");
        menu.add_separator();
        menu.add_checkable_action("select_multiple", "Select multiple", multi_select, None);
        menu.popup(position);
        self.track.menu = Some(menu);
        Ok(())
    }

    pub fn trigger_action(&mut self, action: TrackMenuAction) {
        self.track.triggered_actions.push(action);
    }

    pub fn toggle_multi_select(&mut self) -> bool {
        let next = !self
            .player
            .as_ref()
            .map(|p| p.subtitle_multi_select)
            .unwrap_or(false);
        if let Some(player) = self.player.as_mut() {
            player.subtitle_multi_select = next;
        }
        next
    }
}

/// Audio track menu mirroring `QmlAudioMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlAudioMenu {
    pub track: QmlTrackMenuState,
}

impl QmlAudioMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(&mut self, position: MenuPoint) -> VlcResult<()> {
        if self.track.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuModel::new();
        menu.add_action("open", "Open file");
        let sync_idx = menu.add_action("synchronize", "Synchronize");
        menu.set_action_icon(sync_idx, ":/menu/sync.svg");
        menu.popup(position);
        self.track.menu = Some(menu);
        Ok(())
    }

    pub fn trigger_action(&mut self, action: TrackMenuAction) {
        self.track.triggered_actions.push(action);
    }
}

/// Context menu for the audio player view mirroring `QmlAudioContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QmlAudioContextMenu {
    pub ctx: Option<MenuContextHandle>,
    pub menu: Option<MenuModel>,
}

impl QmlAudioContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(&mut self, position: MenuPoint) -> VlcResult<()> {
        let Some(ctx) = &self.ctx else {
            return Err(VlcError::NoObj);
        };
        if !ctx.intf_ready {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuModel::new();
        menu.add_action("play_pause", "Play/Pause");
        menu.add_action("stop", "Stop");
        menu.popup(position);
        self.menu = Some(menu);
        Ok(())
    }
}

/// Playlist list context menu mirroring `PlaylistListContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistListContextMenu {
    pub base: BasicMenuContainer,
    pub model_attached: bool,
    pub delete_requests: usize,
}

impl PlaylistListContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(
        &mut self,
        selected: &[ModelIndex],
        pos: MenuPoint,
        _options: &BTreeMap<String, String>,
    ) -> VlcResult<()> {
        if !self.model_attached {
            return Err(VlcError::NoObj);
        }
        let menu = self.base.new_menu()?;
        menu.add_action("add_and_play", "Add and play");
        menu.add_action("enqueue", "Enqueue");
        if selected.len() == 1 {
            menu.add_action("rename", "Rename");
        }
        menu.add_action("delete", "Delete");
        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn request_delete_selected_playlists(&mut self) {
        self.delete_requests += 1;
    }
}

/// Playlist media items context menu mirroring `PlaylistMediaContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistMediaContextMenu {
    pub base: BasicMenuContainer,
    pub model_attached: bool,
    pub shown_media_information: Vec<i32>,
}

impl PlaylistMediaContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(
        &mut self,
        _selected: &[ModelIndex],
        pos: MenuPoint,
        information_index: Option<i32>,
    ) -> VlcResult<()> {
        if !self.model_attached {
            return Err(VlcError::NoObj);
        }
        let menu = self.base.new_menu()?;
        menu.add_action("add_and_play", "Add and play");
        menu.add_action("enqueue", "Enqueue");
        menu.add_action("add_to_playlist", "Add to playlist");
        menu.add_action("play_as_audio", "Play as audio");
        if information_index.is_some() {
            menu.add_action("information", "Information");
        }
        menu.add_separator();
        let remove_idx = menu.add_action("remove_selected", "Remove Selected");
        menu.set_action_icon(remove_idx, ":/menu/remove.svg");
        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn trigger_show_media_information(&mut self, index: i32) {
        self.shown_media_information.push(index);
    }
}

/// Network media item metadata used by [`NetworkMediaContextMenu`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkIndexCapabilities {
    pub can_index: bool,
    pub is_indexed: bool,
}

/// Network media context menu mirroring `NetworkMediaContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkMediaContextMenu {
    pub base: BasicMenuContainer,
    pub model_attached: bool,
}

impl NetworkMediaContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(
        &mut self,
        _selected: &[ModelIndex],
        pos: MenuPoint,
        capabilities: &[NetworkIndexCapabilities],
    ) -> VlcResult<()> {
        if !self.model_attached {
            return Err(VlcError::NoObj);
        }
        let can_be_indexed = capabilities.iter().any(|c| c.can_index);
        let count_indexed = capabilities
            .iter()
            .filter(|c| c.can_index && c.is_indexed)
            .count();

        let menu = self.base.new_menu()?;
        menu.add_action("add_and_play", "Add and play");
        menu.add_action("enqueue", "Enqueue");
        menu.add_action("information", "Information");

        if can_be_indexed {
            let label = if count_indexed > 0 {
                "Remove from Media Library"
            } else {
                "Add to Media Library"
            };
            menu.add_action("toggle_ml_index", label);
        }

        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn table_view_popup(
        &mut self,
        _current: i32,
        selected: &[ModelIndex],
        pos: MenuPoint,
        capabilities: &[NetworkIndexCapabilities],
    ) -> VlcResult<()> {
        self.popup(selected, pos, capabilities)
    }
}

/// Network device context menu mirroring `NetworkDeviceContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkDeviceContextMenu {
    pub base: BasicMenuContainer,
    pub model_attached: bool,
}

impl NetworkDeviceContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(&mut self, _selected: &[ModelIndex], pos: MenuPoint) -> VlcResult<()> {
        if !self.model_attached {
            return Err(VlcError::NoObj);
        }
        let menu = self.base.new_menu()?;
        menu.add_action("add_and_play", "Add and play");
        menu.add_action("enqueue", "Enqueue");
        menu.add_action("information", "Information");
        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn table_view_popup(
        &mut self,
        _current: i32,
        selected: &[ModelIndex],
        pos: MenuPoint,
    ) -> VlcResult<()> {
        self.popup(selected, pos)
    }
}

/// Play-queue context menu mirroring `PlaylistContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistContextMenu {
    pub ctx: Option<MenuContextHandle>,
    pub model_row_count: usize,
    pub proxy_row_count: Option<usize>,
    pub current_playing_index: Option<usize>,
    pub selected_urls: Vec<String>,
    pub sort_keys: Vec<String>,
    pub active_sort_key: Option<String>,
    pub active_sort_order: Option<MenuSortOrder>,
    pub menu: Option<MenuModel>,
    pub jump_to_current_playing_count: usize,
    pub discarded_filtered_out_count: usize,
}

impl PlaylistContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup(&mut self, current_index: i32, pos: MenuPoint) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuModel::new();
        let has_selected_item = current_index >= 0 && (current_index as usize) < self.model_row_count;

        if has_selected_item {
            menu.add_action("play", "Play");
            menu.add_separator();
        }

        if self.current_playing_index.is_some() {
            menu.add_action("jump_to_current", "Jump to current playing");
        }

        if !self.selected_urls.is_empty() {
            menu.add_action("stream", "Stream");
            menu.add_action("save", "Save");
            menu.add_separator();
        }

        if has_selected_item {
            let info_idx = menu.add_action("information", "Information");
            menu.set_action_icon(info_idx, ":/menu/info.svg");
            menu.add_separator();
            let dir_idx = menu.add_action("show_dir", "Show Containing Directory...");
            menu.set_action_icon(dir_idx, ":/menu/folder.svg");
            menu.add_separator();
        }

        for (id, title) in [
            ("add_file", "Add File..."),
            ("add_dir", "Add Directory..."),
            ("advanced_open", "Advanced Open..."),
        ] {
            let idx = menu.add_action(id, title);
            menu.set_action_icon(idx, ":/menu/add.svg");
        }
        menu.add_separator();

        if !self.selected_urls.is_empty() {
            menu.add_action("save_queue", "Save Play Queue to File...");
            menu.add_separator();
            let rem_idx = menu.add_action("remove_selected", "Remove Selected");
            menu.set_action_icon(rem_idx, ":/menu/remove.svg");
        }

        if self.model_row_count > 0 {
            let clr_idx = menu.add_action("clear_queue", "Clear the play queue");
            menu.set_action_icon(clr_idx, ":/menu/clear.svg");
            menu.add_separator();

            let mut sort_menu = MenuModel::new();
            for key in &self.sort_keys {
                let asc_checked = self.active_sort_key.as_deref() == Some(key.as_str())
                    && self.active_sort_order == Some(MenuSortOrder::Ascending);
                sort_menu.add_checkable_action(
                    format!("sort_{key}_asc"),
                    format!("{key} Ascending"),
                    asc_checked,
                    Some("playlist_sort".to_string()),
                );

                let desc_checked = self.active_sort_key.as_deref() == Some(key.as_str())
                    && self.active_sort_order == Some(MenuSortOrder::Descending);
                sort_menu.add_checkable_action(
                    format!("sort_{key}_desc"),
                    format!("{key} Descending"),
                    desc_checked,
                    Some("playlist_sort".to_string()),
                );
            }
            menu.add_submenu("Sort by", None, sort_menu);

            let shuf_idx = menu.add_action("shuffle", "Shuffle the play queue");
            menu.set_action_icon(shuf_idx, ":/menu/ic_fluent_arrow_shuffle.svg");

            if let Some(proxy_rows) = self.proxy_row_count {
                if proxy_rows != self.model_row_count {
                    menu.add_separator();
                    menu.add_action("discard_filtered", "Discard the filtered out items");
                }
            }
        }

        menu.popup(pos);
        self.menu = Some(menu);
        Ok(())
    }

    pub fn trigger_jump_to_current_playing(&mut self) {
        self.jump_to_current_playing_count += 1;
    }

    pub fn trigger_discard_filtered_out_items(&mut self) {
        self.discarded_filtered_out_count += 1;
    }
}

/// Navigation model node data mirroring `NavigationModelItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavigationModelItemData {
    pub name: String,
    pub uri: Vec<String>,
    pub icon_svg: String,
    pub expandable: bool,
    pub depth: i32,
    pub children: Vec<NavigationModelItemData>,
}

/// Navigation bar context menu mirroring `NavigationBarContextMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavigationBarContextMenu {
    pub base: BasicMenuContainer,
    pub model_items: Vec<NavigationModelItemData>,
    pub requested_pages: Vec<Vec<String>>,
}

impl NavigationBarContextMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn popup_at_index(
        &mut self,
        index: usize,
        pos: MenuPoint,
        set_first_action_as_active: bool,
    ) -> VlcResult<()> {
        let Some(item) = self.model_items.get(index).cloned() else {
            return Err(VlcError::NotFound(format!("navigation index {index}")));
        };

        let menu = self.base.new_menu()?;
        if item.children.is_empty() {
            self.requested_pages.push(item.uri);
            return Ok(());
        }

        Self::populate_menu_for_children(menu, &item.children, set_first_action_as_active);
        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    pub fn popup(&mut self, pos: MenuPoint, set_first_action_as_active: bool) -> VlcResult<()> {
        let items = self.model_items.clone();
        let menu = self.base.new_menu()?;
        let mut active_action_set = !set_first_action_as_active;
        let mut menu_added = false;

        for (i, item) in items.iter().enumerate() {
            if item.depth != 0 {
                continue;
            }
            if item.expandable && !item.children.is_empty() {
                let mut submenu = MenuModel::new();
                Self::populate_menu_for_children(
                    &mut submenu,
                    &item.children,
                    set_first_action_as_active,
                );
                let icon = (!item.icon_svg.is_empty()).then(|| item.icon_svg.clone());
                menu.add_submenu(&item.name, icon, submenu);
                menu_added = true;
            } else {
                let idx = menu.add_action(format!("nav_{i}"), &item.name);
                if !item.icon_svg.is_empty() {
                    menu.set_action_icon(idx, &item.icon_svg);
                }
                if !active_action_set && !menu_added {
                    menu.active_action_index = Some(idx);
                    active_action_set = true;
                }
            }
        }

        menu.popup(pos);
        self.base.set_visible(true);
        Ok(())
    }

    fn populate_menu_for_children(
        menu: &mut MenuModel,
        children: &[NavigationModelItemData],
        set_first_action_as_active: bool,
    ) {
        let mut active_action_set = !set_first_action_as_active;
        for (i, child) in children.iter().enumerate() {
            let idx = menu.add_action(format!("child_{i}"), &child.name);
            if !child.icon_svg.is_empty() {
                menu.set_action_icon(idx, &child.icon_svg);
            }
            if !active_action_set {
                menu.active_action_index = Some(idx);
                active_action_set = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_entry_titles_and_hover_close_semantics() {
        assert_eq!(QmlMenuBar::menu_entry_title(MenuEntry::Media), "&Media");
        assert_eq!(QmlMenuBar::menu_entry_title(MenuEntry::Tool), "&Tools");
        assert_eq!(QmlMenuBar::menu_entry_title(MenuEntry::View), "V&iew");

        let mut bar = QmlMenuBar::new();
        bar.set_ctx(Some(MenuContextHandle::new(true)));
        bar.set_menubar(Some(QuickItemGeometry::new(0, 0, 500, 30)));
        let media_btn = QuickItemGeometry::new(0, 0, 60, 30);
        bar.popup_media_menu(media_btn).unwrap();
        assert_eq!(bar.menu().unwrap().position, MenuPoint::new(0, 30));

        // Hovering onto another button on the menubar enables open_menu_on_hover
        // and suppresses menuClosed emission on close.
        assert!(bar.handle_menu_mouse_move(MenuPoint::new(100, 10)));
        assert!(bar.get_open_menu_on_hover());
        bar.on_menu_closed();
        assert_eq!(bar.menu_closed_count(), 0);

        assert_eq!(bar.handle_menu_key_press(MenuNavKey::Right, false), Some(1));
        assert_eq!(bar.handle_menu_key_press(MenuNavKey::Left, false), Some(-1));
        assert_eq!(bar.navigate_events(), &[1, -1]);
    }

    #[test]
    fn positioner_clamps_above_anchor_within_screen_bounds() {
        let mut positioner = QmlMenuPositioner::new();
        let mut menu = MenuModel::new();
        positioner.popup(&mut menu, MenuPoint::new(10, 40), true);
        assert!(menu.event_filter_installed);

        // Screen starts at (0, 0) size 800x600; menu height 100 above y=40 would be -60 -> clamped to 0.
        let screen = MenuRect::new(0, 0, 800, 600);
        assert!(positioner.handle_resize(&mut menu, 150, 100, screen));
        assert_eq!(menu.position, MenuPoint::new(10, 0));

        // Near bottom-right edge: x clamped to 800-150 = 650.
        positioner.popup(&mut menu, MenuPoint::new(780, 590), true);
        assert!(positioner.handle_resize(&mut menu, 150, 100, screen));
        assert_eq!(menu.position, MenuPoint::new(650, 490));
    }

    #[test]
    fn sort_menu_video_and_albums_extensions() {
        let mut video = SortMenuVideo::new();
        let mut ctx = MenuContextHandle::new(false);
        ctx.grouping = GroupingMode::Name;
        video.base.set_ctx(Some(ctx));

        let items = [SortMenuItem {
            text: "Title".into(),
            checked: true,
            order: Some(MenuSortOrder::Ascending),
        }];
        video
            .popup(MenuPoint::new(20, 100), true, &items, Some(MenuSize::new(120, 40)))
            .unwrap();
        assert!(video.base.is_shown());
        assert_eq!(video.base.menu().unwrap().position, MenuPoint::new(20, 60));
        // 1 sort item + 1 separator + 3 grouping items = 5 entries
        assert_eq!(video.base.menu().unwrap().entries.len(), 5);

        video.trigger_grouping(GroupingMode::Folder);
        assert!(!video.base.is_shown());
        assert_eq!(video.base.get_ctx().unwrap().grouping, GroupingMode::Folder);
        assert_eq!(video.grouping_events(), &[GroupingMode::Folder]);

        let mut albums = SortMenuAlbums::new();
        albums.base.set_ctx(Some(MenuContextHandle::new(true)));
        albums.set_sections_visible(true);
        albums.toggle_album_sections(true);
        albums
            .popup(MenuPoint::new(0, 0), false, &items, None)
            .unwrap();
        // 1 sort item + 1 separator + 1 "Album sections" = 3 entries
        assert_eq!(albums.base.menu().unwrap().entries.len(), 3);
    }

    #[test]
    fn navigation_and_playlist_context_menus() {
        let mut nav = NavigationBarContextMenu::new();
        nav.base.set_ctx(Some(MenuContextHandle::new(true)));
        nav.model_items = vec![
            NavigationModelItemData {
                name: "Video".into(),
                uri: vec!["mc".into(), "video".into()],
                icon_svg: String::new(),
                expandable: false,
                depth: 0,
                children: vec![],
            },
            NavigationModelItemData {
                name: "Music".into(),
                uri: vec!["mc".into(), "music".into()],
                icon_svg: ":/music.svg".into(),
                expandable: true,
                depth: 0,
                children: vec![NavigationModelItemData {
                    name: "Albums".into(),
                    uri: vec!["mc".into(), "music".into(), "albums".into()],
                    icon_svg: String::new(),
                    expandable: false,
                    depth: 1,
                    children: vec![],
                }],
            },
        ];

        // Leaf node requests page immediately instead of popping up a menu.
        nav.popup_at_index(0, MenuPoint::new(5, 5), true).unwrap();
        assert_eq!(
            nav.requested_pages,
            vec![vec!["mc".to_string(), "video".to_string()]]
        );

        // Root popup sets first non-submenu action as active when requested.
        nav.popup(MenuPoint::new(10, 10), true).unwrap();
        assert_eq!(nav.base.current_menu().unwrap().active_action_index, Some(0));

        // Expandable node opens children menu and honors set_first_action_as_active.
        nav.popup_at_index(1, MenuPoint::new(8, 8), true).unwrap();
        assert_eq!(nav.base.current_menu().unwrap().active_action_index, Some(0));
        nav.popup_at_index(1, MenuPoint::new(8, 8), false).unwrap();
        assert_eq!(nav.base.current_menu().unwrap().active_action_index, None);

        let mut pl = PlaylistContextMenu::new();
        pl.ctx = Some(MenuContextHandle::new(true));
        pl.model_row_count = 3;
        pl.proxy_row_count = Some(2);
        pl.current_playing_index = Some(1);
        pl.selected_urls = vec!["file:///track.mp3".into()];
        pl.sort_keys = vec!["Title".into()];
        pl.active_sort_key = Some("Title".into());
        pl.active_sort_order = Some(MenuSortOrder::Ascending);
        pl.popup(0, MenuPoint::new(12, 24)).unwrap();
        let entries = &pl.menu.as_ref().unwrap().entries;
        assert!(entries.iter().any(|e| matches!(
            e,
            MenuActionKind::Action { id, .. } if id == "discard_filtered"
        )));
    }
}
