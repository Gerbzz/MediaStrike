//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/qml_menu_wrapper.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/menus/qml_menu_wrapper.cpp` (and companion declarations in
//!   `modules/gui/qt/menus/qml_menu_wrapper.hpp`)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! This module ports the QML menu wrapper controllers, popup menu construction,
//! screen-clamped menu positioning (`QmlMenuPositioner`), sort/grouping menus,
//! global & menubar navigation (`QmlGlobalMenu`, `QmlMenuBar`, `QmlMenuBarMenu`),
//! track/bookmark/program/renderer menus, media-library & network context menus,
//! play-queue context menu with proxy filtering (`PlaylistContextMenu`), and
//! navigation bar context menus (`NavigationBarContextMenu`) into self-contained
//! safe pure Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// 2D integer screen/widget coordinate mirroring `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D integer rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Mirrors `QRect::contains(const QPoint&)`: half-open `[x, x + width) x [y, y + height)`.
    pub const fn contains(self, pt: Point) -> bool {
        self.width > 0
            && self.height > 0
            && pt.x >= self.x
            && pt.x < self.x.saturating_add(self.width)
            && pt.y >= self.y
            && pt.y < self.y.saturating_add(self.height)
    }
}

/// Mirrors `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortOrder {
    Ascending = 0,
    Descending = 1,
}

impl SortOrder {
    pub fn from_i32(val: i32) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::Ascending),
            1 => Ok(Self::Descending),
            _ => Err(VlcError::InvalidArg(format!("invalid SortOrder: {val}"))),
        }
    }
}

/// Mirrors `QStyleOptionHeader::SortIndicator` direction for `sortIcon`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortIndicator {
    SortDown,
    SortUp,
}

/// Pure-Rust representation of the icon metrics computed by `sortIcon()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SortIconSpec {
    pub indicator: SortIndicator,
    pub arrow_size: i32,
    pub dpr: f64,
    pub pixel_size: i32,
}

/// Port of anonymous-namespace `sortIcon(QWidget *widget, int order)`.
pub fn build_sort_icon_spec(
    order: SortOrder,
    header_mark_size: i32,
    device_pixel_ratio: Option<f64>,
) -> SortIconSpec {
    let indicator = match order {
        SortOrder::Ascending => SortIndicator::SortDown,
        SortOrder::Descending => SortIndicator::SortUp,
    };
    let arrow_size = if header_mark_size <= 0 {
        32
    } else {
        header_mark_size
    };
    let dpr = match device_pixel_ratio {
        Some(v) if v.is_finite() && v > 0.0 => v,
        _ => 1.0,
    };
    let pixel_size = ((arrow_size as f64) * dpr).round() as i32;
    SortIconSpec {
        indicator,
        arrow_size,
        dpr,
        pixel_size,
    }
}

/// Mirrors `MainCtx::Grouping`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Grouping {
    #[default]
    None = 0,
    Name = 1,
    Folder = 2,
}

/// Mirrors `QmlMenuBar::MenuEntry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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

/// Mirrors `QmlTrackMenu::Action`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackMenuAction {
    Open,
    Synchronize,
    Download,
}

/// Mirrors `vlc::playlist::PlaylistController::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortOrder {
    #[default]
    Asc = 0,
    Desc = 1,
}

/// Icon source specification mirroring `QIcon` and `ColorizedSvgIcon`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MenuIcon {
    Static(String),
    ColorizedSvg(String),
    SortArrow(SortIndicator),
}

/// Semantic commands emitted or bound by menu actions in `qml_menu_wrapper.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuCommand {
    None,
    StringListSelected { index: usize, text: String },
    SortSelected { index: usize },
    GroupingSelected(Grouping),
    AlbumSectionsToggled(bool),
    SetupMenuEntry(MenuEntry),
    NavigateMenu(i32),
    SelectTitle(usize),
    SelectChapter(usize),
    OpenBookmarksDialog,
    SelectBookmark(usize),
    SelectProgram(usize),
    TrackAction(TrackMenuAction),
    ToggleSubtitleMultiSelect(bool),
    MediaLibAddAndPlay(Vec<i64>),
    MediaLibEnqueue(Vec<i64>),
    MediaLibPlayAsAudio(Vec<i64>),
    RenamePlaylist(usize),
    DeleteSelectedPlaylists,
    OpenPlaylistsDialog(Vec<i64>),
    ShowMediaInformation(i32),
    RemovePlaylistMedia(Vec<usize>),
    NetworkAddAndPlay(Vec<usize>),
    NetworkEnqueue(Vec<usize>),
    NetworkMediaInfo(Vec<usize>),
    NetworkSetIndexed { rows: Vec<usize>, indexed: bool },
    PlaylistPlay(usize),
    JumpToCurrentPlaying,
    StreamSelected(Vec<String>),
    SaveSelected(Vec<String>),
    PlaylistMediaInfo(usize),
    ExploreItem(usize),
    AddFile,
    AddDirectory,
    AdvancedOpen,
    SavePlayQueueToFile,
    RemoveSelectedPlaylistItems(Vec<usize>),
    ClearPlayQueue,
    SortPlaylist { key: i32, order: PlaylistSortOrder },
    ShufflePlayQueue,
    DiscardFilteredOutItems(Vec<usize>),
    PageRequested(Vec<String>),
}

/// A single entry inside a constructed `MenuDescriptor`.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuItem {
    Action {
        text: String,
        icon: Option<MenuIcon>,
        shortcut: Option<String>,
        checkable: bool,
        checked: bool,
        action_group: Option<usize>,
        active: bool,
        command: MenuCommand,
    },
    Separator,
    Section {
        title: String,
        visible: bool,
    },
    SubMenu {
        title: String,
        icon: Option<MenuIcon>,
        menu: MenuDescriptor,
    },
}

/// Pure-Rust representation of a built `QMenu` / `VLCMenu`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuDescriptor {
    pub items: Vec<MenuItem>,
    pub popup_pos: Option<Point>,
    pub is_open: bool,
    pub delete_on_close: bool,
    next_group_id: usize,
}

impl MenuDescriptor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc_group(&mut self) -> usize {
        let id = self.next_group_id;
        self.next_group_id += 1;
        id
    }

    pub fn add_action(&mut self, text: impl Into<String>, command: MenuCommand) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::Action {
            text: text.into(),
            icon: None,
            shortcut: None,
            checkable: false,
            checked: false,
            action_group: None,
            active: false,
            command,
        });
        idx
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::Separator);
    }

    pub fn add_section(&mut self, title: impl Into<String>) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::Section {
            title: title.into(),
            visible: true,
        });
        idx
    }

    pub fn set_section_visible(&mut self, idx: usize, visible: bool) {
        if let Some(MenuItem::Section { visible: v, .. }) = self.items.get_mut(idx) {
            *v = visible;
        }
    }

    pub fn add_submenu(&mut self, title: impl Into<String>, menu: MenuDescriptor) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::SubMenu {
            title: title.into(),
            icon: None,
            menu,
        });
        idx
    }

    pub fn set_action_icon(&mut self, idx: usize, icon: MenuIcon) {
        if let Some(MenuItem::Action { icon: slot, .. }) = self.items.get_mut(idx) {
            *slot = Some(icon);
        }
    }

    pub fn set_submenu_icon(&mut self, idx: usize, icon: MenuIcon) {
        if let Some(MenuItem::SubMenu { icon: slot, .. }) = self.items.get_mut(idx) {
            *slot = Some(icon);
        }
    }

    pub fn set_action_shortcut(&mut self, idx: usize, shortcut: impl Into<String>) {
        if let Some(MenuItem::Action { shortcut: slot, .. }) = self.items.get_mut(idx) {
            *slot = Some(shortcut.into());
        }
    }

    pub fn set_action_checkable(&mut self, idx: usize, checkable: bool, checked: bool, group: Option<usize>) {
        if let Some(MenuItem::Action {
            checkable: ck,
            checked: cd,
            action_group: grp,
            ..
        }) = self.items.get_mut(idx)
        {
            *ck = checkable;
            *cd = checked;
            *grp = group;
        }
    }

    pub fn set_active_action(&mut self, idx: usize) {
        for (i, item) in self.items.iter_mut().enumerate() {
            if let MenuItem::Action { active, .. } = item {
                *active = i == idx;
            }
        }
    }

    pub fn popup(&mut self, pos: Point) {
        self.popup_pos = Some(pos);
        self.is_open = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }

    /// Triggers the command associated with action `idx`, enforcing exclusive action-group check state.
    pub fn trigger_action(&mut self, idx: usize) -> Option<MenuCommand> {
        let mut group_to_clear = None;
        let mut cmd_out = None;

        if let Some(MenuItem::Action {
            checkable,
            checked,
            action_group,
            command,
            ..
        }) = self.items.get_mut(idx)
        {
            if *checkable {
                if let Some(gid) = *action_group {
                    group_to_clear = Some(gid);
                    *checked = true;
                } else {
                    *checked = !*checked;
                }
            }
            cmd_out = Some(command.clone());
        }

        if let Some(gid) = group_to_clear {
            for (i, item) in self.items.iter_mut().enumerate() {
                if i != idx {
                    if let MenuItem::Action {
                        checked,
                        action_group: Some(g),
                        ..
                    } = item
                    {
                        if *g == gid {
                            *checked = false;
                        }
                    }
                }
            }
        }

        cmd_out
    }
}

/// Shared UI context parameters mirroring `MainCtx` properties used by menus.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuContext {
    pub has_intf: bool,
    pub has_media_library: bool,
    pub grouping: Grouping,
    pub album_sections: bool,
    pub device_pixel_ratio: f64,
    pub header_mark_size: i32,
}

impl Default for MenuContext {
    fn default() -> Self {
        Self {
            has_intf: true,
            has_media_library: false,
            grouping: Grouping::None,
            album_sections: false,
            device_pixel_ratio: 1.0,
            header_mark_size: 32,
        }
    }
}

/// Port of `BasicMenuContainer`.
#[derive(Debug, Clone, Default)]
pub struct BasicMenuContainer {
    pub ctx: Option<MenuContext>,
    visible: bool,
    prev_menu: Option<MenuDescriptor>,
    pub visible_changed_count: usize,
}

impl BasicMenuContainer {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self {
            ctx,
            visible: false,
            prev_menu: None,
            visible_changed_count: 0,
        }
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        self.visible_changed_count += 1;
    }

    /// Mirrors `BasicMenuContainer::newMenu()`.
    pub fn new_menu(&mut self) -> VlcResult<&mut MenuDescriptor> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        if self.prev_menu.is_some() {
            self.set_visible(false);
        }
        let mut m = MenuDescriptor::new();
        m.delete_on_close = true;
        self.prev_menu = Some(m);
        Ok(self.prev_menu.as_mut().expect("prev_menu was just set"))
    }

    pub fn show_current(&mut self, pos: Point) {
        if let Some(menu) = self.prev_menu.as_mut() {
            menu.popup(pos);
            self.set_visible(true);
        }
    }

    pub fn hide_current(&mut self) {
        if let Some(menu) = self.prev_menu.as_mut() {
            menu.close();
        }
        self.set_visible(false);
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.prev_menu.as_ref()
    }

    pub fn current_menu_mut(&mut self) -> Option<&mut MenuDescriptor> {
        self.prev_menu.as_mut()
    }
}

/// Entry in `StringListMenu` mirroring either a `QString` or a `{text, icon_svg}` map.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StringListEntry {
    Text(String),
    TextWithIcon { text: String, icon_svg: String },
}

/// Port of `StringListMenu`.
#[derive(Debug, Clone, Default)]
pub struct StringListMenu {
    pub base: BasicMenuContainer,
}

impl StringListMenu {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
        }
    }

    pub fn popup(&mut self, point: Point, string_list: &[StringListEntry]) -> VlcResult<()> {
        let menu = self.base.new_menu()?;
        for (i, entry) in string_list.iter().enumerate() {
            let (text, icon) = match entry {
                StringListEntry::Text(s) => (s.clone(), String::new()),
                StringListEntry::TextWithIcon { text, icon_svg } => (text.clone(), icon_svg.clone()),
            };
            let idx = menu.add_action(
                text.clone(),
                MenuCommand::StringListSelected { index: i, text },
            );
            if !icon.is_empty() {
                menu.set_action_icon(idx, MenuIcon::ColorizedSvg(icon));
            }
        }
        self.base.show_current(point);
        Ok(())
    }
}

/// Model item for `SortMenu::popup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortMenuItem {
    pub text: String,
    pub checked: bool,
    pub order: Option<SortOrder>,
}

/// Extension strategy mirroring `SortMenu::onPopup(QMenu*)` virtual overrides.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortMenuKind {
    #[default]
    Base,
    Video,
    Albums { sections_visible: bool },
}

/// Port of `SortMenu`, `SortMenuVideo`, and `SortMenuAlbums`.
#[derive(Debug, Clone, Default)]
pub struct SortMenu {
    pub ctx: Option<MenuContext>,
    pub kind: SortMenuKind,
    shown: bool,
    menu: Option<MenuDescriptor>,
    pub shown_changed_count: usize,
}

impl SortMenu {
    pub fn new(ctx: Option<MenuContext>, kind: SortMenuKind) -> Self {
        Self {
            ctx,
            kind,
            shown: false,
            menu: None,
            shown_changed_count: 0,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(
        &mut self,
        point: Point,
        popup_above_point: bool,
        model: &[SortMenuItem],
        menu_height_hint: i32,
    ) -> VlcResult<()> {
        let ctx = self.ctx.clone().ok_or(VlcError::NoObj)?;
        let mut menu = MenuDescriptor::new();
        let action_group = menu.alloc_group();

        for (i, obj) in model.iter().enumerate() {
            let idx = menu.add_action(obj.text.clone(), MenuCommand::SortSelected { index: i });
            menu.set_action_checkable(idx, true, obj.checked, Some(action_group));
            if obj.checked {
                let order = obj.order.unwrap_or(SortOrder::Ascending);
                let spec = build_sort_icon_spec(
                    order,
                    ctx.header_mark_size,
                    Some(ctx.device_pixel_ratio),
                );
                menu.set_action_icon(idx, MenuIcon::SortArrow(spec.indicator));
            }
        }

        // Virtual `onPopup` hook
        match self.kind {
            SortMenuKind::Base => {}
            SortMenuKind::Video => {
                menu.add_separator();
                let entries = [
                    ("Do not group videos", Grouping::None),
                    ("Group by name", Grouping::Name),
                    ("Group by folder", Grouping::Folder),
                ];
                let group = menu.alloc_group();
                let current_grouping = ctx.grouping;
                for (title, grouping) in entries {
                    let idx = menu.add_action(title, MenuCommand::GroupingSelected(grouping));
                    menu.set_action_checkable(
                        idx,
                        true,
                        current_grouping == grouping,
                        Some(group),
                    );
                }
            }
            SortMenuKind::Albums { sections_visible } => {
                if sections_visible {
                    menu.add_separator();
                    let next_val = !ctx.album_sections;
                    let idx = menu.add_action(
                        "Album sections",
                        MenuCommand::AlbumSectionsToggled(next_val),
                    );
                    menu.set_action_checkable(idx, true, ctx.album_sections, None);
                }
            }
        }

        let target = if popup_above_point {
            Point::new(point.x, point.y.saturating_sub(menu_height_hint))
        } else {
            point
        };
        menu.popup(target);
        self.menu = Some(menu);
        if !self.shown {
            self.shown = true;
            self.shown_changed_count += 1;
        }
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(m) = self.menu.as_mut() {
            m.close();
        }
        if self.shown {
            self.shown = false;
            self.shown_changed_count += 1;
        }
    }
}

/// Port of `QmlGlobalMenu`.
#[derive(Debug, Clone, Default)]
pub struct QmlGlobalMenu {
    pub ctx: Option<MenuContext>,
    shown: bool,
    menu: Option<MenuDescriptor>,
    pub about_to_show_count: usize,
    pub about_to_hide_count: usize,
    pub shown_changed_count: usize,
}

impl QmlGlobalMenu {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self {
            ctx,
            shown: false,
            menu: None,
            about_to_show_count: 0,
            about_to_hide_count: 0,
            shown_changed_count: 0,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(&mut self, pos: Point) -> VlcResult<()> {
        let ctx = self.ctx.as_ref().ok_or(VlcError::NoObj)?;
        if !ctx.has_intf {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuDescriptor::new();
        let entries = [
            ("&Media", MenuEntry::Media),
            ("P&layback", MenuEntry::Playback),
            ("&Audio", MenuEntry::Audio),
            ("&Video", MenuEntry::Video),
            ("Subti&tle", MenuEntry::Subtitle),
            ("Tool&s", MenuEntry::Tool),
            ("V&iew", MenuEntry::View),
            ("&Help", MenuEntry::Help),
        ];

        for (title, entry) in entries {
            let mut sub = MenuDescriptor::new();
            sub.add_action(title, MenuCommand::SetupMenuEntry(entry));
            menu.add_submenu(title, sub);
        }

        menu.popup(pos);
        self.menu = Some(menu);
        if !self.shown {
            self.shown = true;
            self.shown_changed_count += 1;
        }
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close();
            if self.shown {
                self.shown = false;
                self.shown_changed_count += 1;
            }
            self.about_to_hide_count += 1;
        }
    }
}

/// Port of `QmlMenuBar` and `QmlMenuBarMenu` hover/keyboard navigation logic.
#[derive(Debug, Clone, Default)]
pub struct QmlMenuBar {
    pub ctx: Option<MenuContext>,
    pub menubar_rect: Option<Rect>,
    pub button_rect: Option<Rect>,
    pub open_menu_on_hover: bool,
    menu: Option<MenuDescriptor>,
    pub menu_closed_count: usize,
    pub navigate_events: Vec<i32>,
}

impl QmlMenuBar {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self {
            ctx,
            menubar_rect: None,
            button_rect: None,
            open_menu_on_hover: false,
            menu: None,
            menu_closed_count: 0,
            navigate_events: Vec::new(),
        }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    /// Port of `QmlMenuBar::menuEntryTitle(MenuEntry)`.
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

    fn setup_menu_entry(menu: &mut MenuDescriptor, entry: MenuEntry) {
        menu.add_action(Self::menu_entry_title(entry), MenuCommand::SetupMenuEntry(entry));
    }

    fn popup_menu_common<F>(&mut self, button_rect: Rect, build: F) -> VlcResult<()>
    where
        F: FnOnce(&mut MenuDescriptor),
    {
        let ctx = self.ctx.as_ref().ok_or(VlcError::NoObj)?;
        if !ctx.has_intf || self.menubar_rect.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuDescriptor::new();
        build(&mut menu);
        self.button_rect = Some(button_rect);
        self.open_menu_on_hover = false;

        let position = Point::new(button_rect.x, button_rect.y.saturating_add(button_rect.height));
        menu.popup(position);
        self.menu = Some(menu);
        Ok(())
    }

    pub fn popup_menu_entry(&mut self, button_rect: Rect, entry: MenuEntry) -> VlcResult<()> {
        self.popup_menu_common(button_rect, |menu| Self::setup_menu_entry(menu, entry))
    }

    pub fn popup_extra_actions_menu(
        &mut self,
        button_rect: Rect,
        extra_actions: &[MenuEntry],
    ) -> VlcResult<()> {
        self.popup_menu_common(button_rect, |menu| {
            for &action in extra_actions {
                let mut sub = MenuDescriptor::new();
                Self::setup_menu_entry(&mut sub, action);
                menu.add_submenu(Self::menu_entry_title(action), sub);
            }
        })
    }

    /// Port of `QmlMenuBarMenu::mouseMoveEvent`: closes menu and sets `open_menu_on_hover`
    /// when moving over the menubar outside the active button. Returns `true` if handled.
    pub fn handle_mouse_move(&mut self, global_pos: Point) -> bool {
        let (Some(menubar), Some(button)) = (self.menubar_rect, self.button_rect) else {
            return false;
        };
        if menubar.contains(global_pos) && !button.contains(global_pos) {
            self.open_menu_on_hover = true;
            self.close_menu();
            return true;
        }
        false
    }

    /// Port of `QmlMenuBarMenu::keyPressEvent` left/right menu navigation.
    /// `direction`: negative for Left (`-1`), positive for Right (`+1`).
    pub fn handle_key_left_right(&mut self, direction: i32, already_accepted: bool) -> bool {
        if already_accepted || direction == 0 {
            return false;
        }
        let step = if direction < 0 { -1 } else { 1 };
        self.navigate_events.push(step);
        true
    }

    pub fn close_menu(&mut self) {
        if let Some(m) = self.menu.as_mut() {
            m.close();
        }
        self.on_menu_closed();
    }

    pub fn on_menu_closed(&mut self) {
        if !self.open_menu_on_hover {
            self.menu_closed_count += 1;
        }
    }
}

/// Qt's `qBound(min, val, max)` = `max(min, min(val, max))` (safe even when `max < min`).
#[inline]
const fn q_bound(min: i32, val: i32, max: i32) -> i32 {
    let clamped_hi = if val < max { val } else { max };
    if clamped_hi > min { clamped_hi } else { min }
}

/// Port of `QmlMenuPositioner`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QmlMenuPositioner {
    position: Point,
    event_filter_installed: bool,
}

impl QmlMenuPositioner {
    pub const fn new() -> Self {
        Self {
            position: Point::new(0, 0),
            event_filter_installed: false,
        }
    }

    pub fn is_event_filter_installed(&self) -> bool {
        self.event_filter_installed
    }

    pub fn popup(&mut self, menu: &mut MenuDescriptor, position: Point, above: bool) {
        self.event_filter_installed = false;
        if !above {
            menu.popup(position);
            return;
        }
        self.position = position;
        self.event_filter_installed = true;
        menu.popup(position);
    }

    /// Port of `QmlMenuPositioner::eventFilter` on `QEvent::Resize`.
    pub fn handle_resize(
        &self,
        menu: &mut MenuDescriptor,
        menu_width: i32,
        menu_height: i32,
        screen_available_geometry: Option<Rect>,
    ) -> Option<Point> {
        if !self.event_filter_installed {
            return None;
        }
        let geometry = screen_available_geometry?;
        let min_x = geometry.x;
        let min_y = geometry.y;
        let max_x = min_x.saturating_add(geometry.width).saturating_sub(menu_width);
        let max_y = min_y.saturating_add(geometry.height).saturating_sub(menu_height);

        let x = q_bound(min_x, self.position.x, max_x);
        let y = q_bound(min_y, self.position.y.saturating_sub(menu_height), max_y);
        let moved = Point::new(x, y);
        menu.popup_pos = Some(moved);
        Some(moved)
    }
}

/// Port of `QmlBookmarkMenu`.
#[derive(Debug, Clone, Default)]
pub struct QmlBookmarkMenu {
    pub ctx: Option<MenuContext>,
    pub has_player: bool,
    pub titles: Vec<String>,
    pub chapters: Vec<String>,
    pub bookmarks: Vec<String>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuDescriptor>,
    pub about_to_show_count: usize,
    pub about_to_hide_count: usize,
}

impl QmlBookmarkMenu {
    pub fn new(ctx: Option<MenuContext>, has_player: bool) -> Self {
        Self {
            ctx,
            has_player,
            ..Self::default()
        }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn positioner(&self) -> &QmlMenuPositioner {
        &self.positioner
    }

    pub fn popup(&mut self, position: Point, above: bool) -> VlcResult<()> {
        let ctx = self.ctx.as_ref().ok_or(VlcError::NoObj)?;
        if !self.has_player {
            return Err(VlcError::NoObj);
        }

        let mut menu = MenuDescriptor::new();
        let sec_titles = menu.add_section("Titles");
        menu.set_section_visible(sec_titles, !self.titles.is_empty());
        for (i, title) in self.titles.iter().enumerate() {
            let idx = menu.add_action(title.clone(), MenuCommand::SelectTitle(i));
            menu.set_action_checkable(idx, true, false, None);
        }

        let sec_chapters = menu.add_section("Chapters");
        menu.set_section_visible(sec_chapters, !self.chapters.is_empty());
        for (i, chapter) in self.chapters.iter().enumerate() {
            let idx = menu.add_action(chapter.clone(), MenuCommand::SelectChapter(i));
            menu.set_action_checkable(idx, true, false, None);
        }

        if ctx.has_media_library {
            let _sec_bookmarks = menu.add_section("Bookmarks");
            let manage_idx = menu.add_action("&Manage", MenuCommand::OpenBookmarksDialog);
            menu.set_action_shortcut(manage_idx, "Ctrl+B");
            menu.add_separator();
            for (i, bm) in self.bookmarks.iter().enumerate() {
                menu.add_action(bm.clone(), MenuCommand::SelectBookmark(i));
            }
        }

        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(m) = self.menu.as_mut() {
            m.close();
            self.about_to_hide_count += 1;
        }
    }
}

/// Port of `QmlProgramMenu`.
#[derive(Debug, Clone, Default)]
pub struct QmlProgramMenu {
    pub ctx: Option<MenuContext>,
    pub has_player: bool,
    pub programs: Vec<String>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuDescriptor>,
    pub about_to_show_count: usize,
    pub about_to_hide_count: usize,
}

impl QmlProgramMenu {
    pub fn new(ctx: Option<MenuContext>, has_player: bool) -> Self {
        Self {
            ctx,
            has_player,
            ..Self::default()
        }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(&mut self, position: Point, above: bool) -> VlcResult<()> {
        if self.ctx.is_none() || !self.has_player {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuDescriptor::new();
        menu.add_section("Programs");
        for (i, prog) in self.programs.iter().enumerate() {
            let idx = menu.add_action(prog.clone(), MenuCommand::SelectProgram(i));
            menu.set_action_checkable(idx, true, false, None);
        }
        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(m) = self.menu.as_mut() {
            m.close();
            self.about_to_hide_count += 1;
        }
    }
}

/// Port of `QmlRendererMenu`.
#[derive(Debug, Clone, Default)]
pub struct QmlRendererMenu {
    pub ctx: Option<MenuContext>,
    positioner: QmlMenuPositioner,
    menu: Option<MenuDescriptor>,
    pub about_to_show_count: usize,
    pub about_to_hide_count: usize,
}

impl QmlRendererMenu {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self {
            ctx,
            ..Self::default()
        }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(&mut self, position: Point, above: bool) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuDescriptor::new();
        self.positioner.popup(&mut menu, position, above);
        self.menu = Some(menu);
        self.about_to_show_count += 1;
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some(m) = self.menu.as_mut() {
            m.close();
            self.about_to_hide_count += 1;
        }
    }
}

/// Track menu variant covering `QmlSubtitleMenu` and `QmlAudioMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrackMenuKind {
    Subtitle,
    Audio,
}

/// Port of `QmlTrackMenu`, `QmlSubtitleMenu`, and `QmlAudioMenu`.
#[derive(Debug, Clone)]
pub struct QmlTrackMenu {
    pub ctx: Option<MenuContext>,
    pub kind: TrackMenuKind,
    pub subtitle_multi_select: bool,
    menu: Option<MenuDescriptor>,
}

impl QmlTrackMenu {
    pub fn new(ctx: Option<MenuContext>, kind: TrackMenuKind) -> Self {
        Self {
            ctx,
            kind,
            subtitle_multi_select: false,
            menu: None,
        }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(&mut self, position: Point) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuDescriptor::new();
        match self.kind {
            TrackMenuKind::Subtitle => {
                menu.add_action("Open file", MenuCommand::TrackAction(TrackMenuAction::Open));
                let sync_idx = menu.add_action(
                    "Synchronize",
                    MenuCommand::TrackAction(TrackMenuAction::Synchronize),
                );
                menu.set_action_icon(sync_idx, MenuIcon::Static(":/menu/sync.svg".to_string()));
                let dl_idx = menu.add_action(
                    "Search online",
                    MenuCommand::TrackAction(TrackMenuAction::Download),
                );
                menu.set_action_icon(
                    dl_idx,
                    MenuIcon::ColorizedSvg(":/menu/download.svg".to_string()),
                );
                menu.add_separator();
                let next_multi = !self.subtitle_multi_select;
                let multi_idx = menu.add_action(
                    "Select multiple",
                    MenuCommand::ToggleSubtitleMultiSelect(next_multi),
                );
                menu.set_action_checkable(multi_idx, true, self.subtitle_multi_select, None);
            }
            TrackMenuKind::Audio => {
                menu.add_action("Open file", MenuCommand::TrackAction(TrackMenuAction::Open));
                let sync_idx = menu.add_action(
                    "Synchronize",
                    MenuCommand::TrackAction(TrackMenuAction::Synchronize),
                );
                menu.set_action_icon(sync_idx, MenuIcon::Static(":/menu/sync.svg".to_string()));
            }
        }
        menu.popup(position);
        self.menu = Some(menu);
        Ok(())
    }
}

/// Port of `QmlAudioContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct QmlAudioContextMenu {
    pub ctx: Option<MenuContext>,
    menu: Option<MenuDescriptor>,
}

impl QmlAudioContextMenu {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self { ctx, menu: None }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(&mut self, position: Point) -> VlcResult<()> {
        let ctx = self.ctx.as_ref().ok_or(VlcError::NoObj)?;
        if !ctx.has_intf {
            return Err(VlcError::NoObj);
        }
        let mut menu = MenuDescriptor::new();
        menu.popup(position);
        self.menu = Some(menu);
        Ok(())
    }
}

/// Port of `PlaylistListContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct PlaylistListContextMenu {
    pub base: BasicMenuContainer,
    pub has_model: bool,
}

impl PlaylistListContextMenu {
    pub fn new(ctx: Option<MenuContext>, has_model: bool) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
            has_model,
        }
    }

    pub fn popup(&mut self, selected_rows: &[usize], playlist_ids: &[i64], pos: Point) -> VlcResult<()> {
        if !self.has_model {
            return Err(VlcError::NoObj);
        }
        let ids = playlist_ids.to_vec();
        let menu = self.base.new_menu()?;
        menu.add_action("Add and play", MenuCommand::MediaLibAddAndPlay(ids.clone()));
        menu.add_action("Enqueue", MenuCommand::MediaLibEnqueue(ids.clone()));
        if ids.len() == 1 {
            if let Some(&row) = selected_rows.first() {
                menu.add_action("Rename", MenuCommand::RenamePlaylist(row));
            }
        }
        menu.add_action("Delete", MenuCommand::DeleteSelectedPlaylists);
        self.base.show_current(pos);
        Ok(())
    }
}

/// Port of `PlaylistMediaContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct PlaylistMediaContextMenu {
    pub base: BasicMenuContainer,
    pub has_model: bool,
}

impl PlaylistMediaContextMenu {
    pub fn new(ctx: Option<MenuContext>, has_model: bool) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
            has_model,
        }
    }

    pub fn popup(
        &mut self,
        selected_rows: &[usize],
        media_ids: &[i64],
        pos: Point,
        options: &HashMap<String, VlcValue>,
    ) -> VlcResult<()> {
        if !self.has_model {
            return Err(VlcError::NoObj);
        }
        let ids = media_ids.to_vec();
        let rows = selected_rows.to_vec();
        let info_id = match options.get("information") {
            Some(VlcValue::Int(v)) => i32::try_from(*v).ok(),
            _ => None,
        };

        let menu = self.base.new_menu()?;
        menu.add_action("Add and play", MenuCommand::MediaLibAddAndPlay(ids.clone()));
        menu.add_action("Enqueue", MenuCommand::MediaLibEnqueue(ids.clone()));
        menu.add_action("Add to playlist", MenuCommand::OpenPlaylistsDialog(ids.clone()));
        menu.add_action("Play as audio", MenuCommand::MediaLibPlayAsAudio(ids));
        if let Some(id) = info_id {
            menu.add_action("Information", MenuCommand::ShowMediaInformation(id));
        }
        menu.add_separator();
        let rm_idx = menu.add_action("Remove Selected", MenuCommand::RemovePlaylistMedia(rows));
        menu.set_action_icon(rm_idx, MenuIcon::Static(":/menu/remove.svg".to_string()));
        self.base.show_current(pos);
        Ok(())
    }
}

/// Network item flags mirroring `NetworkMediaModel::NETWORK_CANINDEX` / `NETWORK_INDEXED`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NetworkMediaRowState {
    pub row: usize,
    pub can_index: Option<bool>,
    pub indexed: Option<bool>,
}

/// Port of `NetworkMediaContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct NetworkMediaContextMenu {
    pub base: BasicMenuContainer,
    pub has_model: bool,
}

impl NetworkMediaContextMenu {
    pub fn new(ctx: Option<MenuContext>, has_model: bool) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
            has_model,
        }
    }

    pub fn popup(&mut self, selected: &[NetworkMediaRowState], pos: Point) -> VlcResult<()> {
        if !self.has_model {
            return Err(VlcError::NoObj);
        }
        let rows: Vec<usize> = selected.iter().map(|s| s.row).collect();

        let mut can_be_indexed = false;
        let mut count_indexed: usize = 0;
        for item in selected {
            if item.can_index == Some(true) {
                can_be_indexed = true;
            } else {
                continue;
            }
            if item.indexed == Some(true) {
                count_indexed += 1;
            }
        }

        let menu = self.base.new_menu()?;
        menu.add_action("Add and play", MenuCommand::NetworkAddAndPlay(rows.clone()));
        menu.add_action("Enqueue", MenuCommand::NetworkEnqueue(rows.clone()));
        menu.add_action("Information", MenuCommand::NetworkMediaInfo(rows.clone()));

        if can_be_indexed {
            let remove_from_ml = count_indexed > 0;
            let label = if remove_from_ml {
                "Remove from Media Library"
            } else {
                "Add to Media Library"
            };
            menu.add_action(
                label,
                MenuCommand::NetworkSetIndexed {
                    rows,
                    indexed: !remove_from_ml,
                },
            );
        }

        self.base.show_current(pos);
        Ok(())
    }
}

/// Port of `NetworkDeviceContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct NetworkDeviceContextMenu {
    pub base: BasicMenuContainer,
    pub has_model: bool,
}

impl NetworkDeviceContextMenu {
    pub fn new(ctx: Option<MenuContext>, has_model: bool) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
            has_model,
        }
    }

    pub fn popup(&mut self, selected_rows: &[usize], pos: Point) -> VlcResult<()> {
        if !self.has_model {
            return Err(VlcError::NoObj);
        }
        let rows = selected_rows.to_vec();
        let menu = self.base.new_menu()?;
        menu.add_action("Add and play", MenuCommand::NetworkAddAndPlay(rows.clone()));
        menu.add_action("Enqueue", MenuCommand::NetworkEnqueue(rows.clone()));
        menu.add_action("Information", MenuCommand::NetworkMediaInfo(rows));
        self.base.show_current(pos);
        Ok(())
    }
}

/// Sort key descriptor mirroring `PlaylistController::getSortKeyTitleList()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistSortKeyTitle {
    pub key: i32,
    pub title: String,
}

/// Input snapshot for `PlaylistContextMenu::popup`.
#[derive(Debug, Clone, Default)]
pub struct PlaylistContextState {
    pub model_row_count: usize,
    pub proxy_row_count: Option<usize>,
    /// Maps a source row `i` (`0..model_row_count`) to `true` when visible in the proxy model.
    pub proxy_visible_source_rows: Vec<bool>,
    /// Selected rows in selection-model coordinates; mapped via `proxy_to_source` if `via_proxy`.
    pub selected_rows: Vec<usize>,
    pub via_proxy: bool,
    pub proxy_to_source: Vec<usize>,
    pub item_urls: Vec<String>,
    pub current_index: isize,
    pub sort_key: i32,
    pub sort_order: PlaylistSortOrder,
    pub sort_key_titles: Vec<PlaylistSortKeyTitle>,
}

/// Port of `PlaylistContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct PlaylistContextMenu {
    pub ctx: Option<MenuContext>,
    menu: Option<MenuDescriptor>,
}

impl PlaylistContextMenu {
    pub fn new(ctx: Option<MenuContext>) -> Self {
        Self { ctx, menu: None }
    }

    pub fn current_menu(&self) -> Option<&MenuDescriptor> {
        self.menu.as_ref()
    }

    pub fn popup(
        &mut self,
        selected_index: isize,
        pos: Point,
        state: &PlaylistContextState,
    ) -> VlcResult<()> {
        if self.ctx.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut selected_urls = Vec::with_capacity(state.selected_rows.len());

        for &row in &state.selected_rows {
            let src_row = if state.via_proxy {
                *state
                    .proxy_to_source
                    .get(row)
                    .ok_or_else(|| VlcError::InvalidArg(format!("invalid proxy row {row}")))?
            } else {
                row
            };
            let url = state
                .item_urls
                .get(src_row)
                .ok_or_else(|| VlcError::InvalidArg(format!("invalid source row {src_row}")))?;
            selected_urls.push(url.clone());
        }

        let has_selected_item =
            selected_index >= 0 && (selected_index as usize) < state.model_row_count;
        let selected_usize = if has_selected_item {
            Some(selected_index as usize)
        } else {
            None
        };

        let mut menu = MenuDescriptor::new();

        if let Some(sel) = selected_usize {
            menu.add_action("Play", MenuCommand::PlaylistPlay(sel));
            menu.add_separator();
        }

        if state.current_index != -1 {
            menu.add_action("Jump to current playing", MenuCommand::JumpToCurrentPlaying);
        }

        if !selected_urls.is_empty() {
            menu.add_action("Stream", MenuCommand::StreamSelected(selected_urls.clone()));
            menu.add_action("Save", MenuCommand::SaveSelected(selected_urls.clone()));
            menu.add_separator();
        }

        if let Some(sel) = selected_usize {
            let info_idx = menu.add_action("Information", MenuCommand::PlaylistMediaInfo(sel));
            menu.set_action_icon(info_idx, MenuIcon::Static(":/menu/info.svg".to_string()));
            menu.add_separator();

            let exp_idx = menu.add_action(
                "Show Containing Directory...",
                MenuCommand::ExploreItem(sel),
            );
            menu.set_action_icon(exp_idx, MenuIcon::Static(":/menu/folder.svg".to_string()));
            menu.add_separator();
        }

        let add_file = menu.add_action("Add File...", MenuCommand::AddFile);
        menu.set_action_icon(
            add_file,
            MenuIcon::ColorizedSvg(":/menu/add.svg".to_string()),
        );
        let add_dir = menu.add_action("Add Directory...", MenuCommand::AddDirectory);
        menu.set_action_icon(
            add_dir,
            MenuIcon::ColorizedSvg(":/menu/add.svg".to_string()),
        );
        let adv_open = menu.add_action("Advanced Open...", MenuCommand::AdvancedOpen);
        menu.set_action_icon(
            adv_open,
            MenuIcon::ColorizedSvg(":/menu/add.svg".to_string()),
        );
        menu.add_separator();

        if !selected_urls.is_empty() {
            menu.add_action(
                "Save Play Queue to File...",
                MenuCommand::SavePlayQueueToFile,
            );
            menu.add_separator();

            let rm_idx = menu.add_action(
                "Remove Selected",
                MenuCommand::RemoveSelectedPlaylistItems(state.selected_rows.clone()),
            );
            menu.set_action_icon(rm_idx, MenuIcon::Static(":/menu/remove.svg".to_string()));
        }

        if state.model_row_count > 0 {
            let clear_idx = menu.add_action("Clear the play queue", MenuCommand::ClearPlayQueue);
            menu.set_action_icon(clear_idx, MenuIcon::Static(":/menu/clear.svg".to_string()));
            menu.add_separator();

            let mut sort_menu = MenuDescriptor::new();
            let sort_group = sort_menu.alloc_group();
            for item in &state.sort_key_titles {
                for (order, suffix) in [
                    (PlaylistSortOrder::Asc, "Ascending"),
                    (PlaylistSortOrder::Desc, "Descending"),
                ] {
                    let label = format!("{} {}", item.title, suffix);
                    let idx = sort_menu.add_action(
                        label,
                        MenuCommand::SortPlaylist {
                            key: item.key,
                            order,
                        },
                    );
                    let checked = item.key == state.sort_key && order == state.sort_order;
                    sort_menu.set_action_checkable(idx, true, checked, Some(sort_group));
                }
            }
            menu.add_submenu("Sort by", sort_menu);

            let shuffle_idx = menu.add_action(
                "Shuffle the play queue",
                MenuCommand::ShufflePlayQueue,
            );
            menu.set_action_icon(
                shuffle_idx,
                MenuIcon::ColorizedSvg(":/menu/ic_fluent_arrow_shuffle.svg".to_string()),
            );

            if let Some(proxy_count) = state.proxy_row_count {
                if proxy_count != state.model_row_count {
                    menu.add_separator();
                    let mut discard_items = Vec::new();
                    for i in 0..state.model_row_count {
                        let visible = state.proxy_visible_source_rows.get(i).copied().unwrap_or(false);
                        if !visible {
                            discard_items.push(i);
                        }
                    }
                    menu.add_action(
                        "Discard the filtered out items",
                        MenuCommand::DiscardFilteredOutItems(discard_items),
                    );
                }
            }
        }

        menu.popup(pos);
        self.menu = Some(menu);
        Ok(())
    }
}

/// Port of `NavigationModelItem` as consumed by `NavigationBarContextMenu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NavigationItem {
    pub title: String,
    pub uri: Vec<String>,
    pub icon_svg: String,
    pub expandable: bool,
    pub children: Vec<NavigationItem>,
    pub depth: i32,
}

/// Outcome of `NavigationBarContextMenu::popup_at_index`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NavigationPopupResult {
    OpenedMenu,
    PageRequested(Vec<String>),
}

/// Port of `NavigationBarContextMenu`.
#[derive(Debug, Clone, Default)]
pub struct NavigationBarContextMenu {
    pub base: BasicMenuContainer,
    pub model: Vec<NavigationItem>,
}

impl NavigationBarContextMenu {
    pub fn new(ctx: Option<MenuContext>, model: Vec<NavigationItem>) -> Self {
        Self {
            base: BasicMenuContainer::new(ctx),
            model,
        }
    }

    /// Port of `NavigationBarContextMenu::popup(int index, const QPoint& pos, bool setFirstActionAsActive)`.
    pub fn popup_at_index(
        &mut self,
        index: usize,
        pos: Point,
        set_first_action_as_active: bool,
    ) -> VlcResult<NavigationPopupResult> {
        let item = self
            .model
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid navigation index {index}")))?
            .clone();

        if item.children.is_empty() {
            let _ = self.base.new_menu()?;
            return Ok(NavigationPopupResult::PageRequested(item.uri));
        }

        let menu = self.base.new_menu()?;
        Self::populate_menu_for_children(menu, &item.children, set_first_action_as_active)?;
        self.base.show_current(pos);
        Ok(NavigationPopupResult::OpenedMenu)
    }

    /// Port of `NavigationBarContextMenu::popup(const QPoint& pos, bool setFirstActionAsActive)`.
    pub fn popup_all(
        &mut self,
        pos: Point,
        set_first_action_as_active: bool,
    ) -> VlcResult<()> {
        let items = self.model.clone();
        let menu = self.base.new_menu()?;

        let mut active_action_set = !set_first_action_as_active;
        let mut menu_added = false;

        for item in &items {
            // Upstream: "We currently do not care about deeper levels"
            if item.depth != 0 {
                continue;
            }

            if item.expandable && !item.children.is_empty() {
                let mut sub_menu = MenuDescriptor::new();
                Self::populate_menu_for_children(
                    &mut sub_menu,
                    &item.children,
                    set_first_action_as_active,
                )?;
                let sub_idx = menu.add_submenu(item.title.clone(), sub_menu);
                if !item.icon_svg.is_empty() {
                    menu.set_submenu_icon(sub_idx, MenuIcon::ColorizedSvg(item.icon_svg.clone()));
                }
                menu_added = true;
            } else {
                let action_idx = menu.add_action(
                    item.title.clone(),
                    MenuCommand::PageRequested(item.uri.clone()),
                );
                if !item.icon_svg.is_empty() {
                    menu.set_action_icon(
                        action_idx,
                        MenuIcon::ColorizedSvg(item.icon_svg.clone()),
                    );
                }
                if !active_action_set && !menu_added {
                    menu.set_active_action(action_idx);
                    active_action_set = true;
                }
            }
        }

        self.base.show_current(pos);
        Ok(())
    }

    fn populate_menu_for_children(
        menu: &mut MenuDescriptor,
        children: &[NavigationItem],
        set_first_action_as_active: bool,
    ) -> VlcResult<()> {
        let mut active_action_set = !set_first_action_as_active;

        for child in children {
            if child.title.is_empty() || child.uri.is_empty() {
                return Err(VlcError::InvalidArg(
                    "navigation child must have non-empty title and uri".to_string(),
                ));
            }
            let action_idx = menu.add_action(
                child.title.clone(),
                MenuCommand::PageRequested(child.uri.clone()),
            );
            if !child.icon_svg.is_empty() {
                menu.set_action_icon(
                    action_idx,
                    MenuIcon::ColorizedSvg(child.icon_svg.clone()),
                );
            }
            if !active_action_set {
                menu.set_active_action(action_idx);
                active_action_set = true;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_icon_and_video_grouping_menu() {
        let spec_default = build_sort_icon_spec(SortOrder::Ascending, 0, Some(2.0));
        assert_eq!(spec_default.indicator, SortIndicator::SortDown);
        assert_eq!(spec_default.arrow_size, 32);
        assert_eq!(spec_default.pixel_size, 64);

        let ctx = MenuContext {
            grouping: Grouping::Name,
            ..MenuContext::default()
        };
        let mut sort_menu = SortMenu::new(Some(ctx), SortMenuKind::Video);
        let model = vec![
            SortMenuItem {
                text: "Title".to_string(),
                checked: true,
                order: Some(SortOrder::Descending),
            },
            SortMenuItem {
                text: "Duration".to_string(),
                checked: false,
                order: None,
            },
        ];
        sort_menu
            .popup(Point::new(100, 200), true, &model, 120)
            .expect("popup succeeds");
        assert!(sort_menu.is_shown());
        let menu = sort_menu.current_menu().expect("menu present");
        assert_eq!(menu.popup_pos, Some(Point::new(100, 80)));
        assert!(matches!(
            &menu.items[0],
            MenuItem::Action {
                checked: true,
                icon: Some(MenuIcon::SortArrow(SortIndicator::SortUp)),
                ..
            }
        ));
        assert!(matches!(menu.items[2], MenuItem::Separator));
        assert!(matches!(
            &menu.items[4],
            MenuItem::Action {
                text,
                checked: true,
                command: MenuCommand::GroupingSelected(Grouping::Name),
                ..
            } if text == "Group by name"
        ));
        sort_menu.close();
        assert!(!sort_menu.is_shown());
    }

    #[test]
    fn menu_positioner_clamps_within_screen_bounds() {
        let mut pos = QmlMenuPositioner::new();
        let mut menu = MenuDescriptor::new();
        pos.popup(&mut menu, Point::new(5, 30), true);
        assert!(pos.is_event_filter_installed());

        let screen = Rect::new(0, 0, 800, 600);
        let moved = pos
            .handle_resize(&mut menu, 200, 100, Some(screen))
            .expect("resize handled");
        // y = 30 - 100 = -70 clamped to screen top y = 0
        assert_eq!(moved, Point::new(5, 0));

        // Right-edge clamping when menu extends past screen width
        pos.popup(&mut menu, Point::new(750, 580), true);
        let moved2 = pos
            .handle_resize(&mut menu, 200, 100, Some(screen))
            .expect("resize handled");
        assert_eq!(moved2, Point::new(600, 480));
    }

    #[test]
    fn menubar_hover_and_key_navigation() {
        let mut bar = QmlMenuBar::new(Some(MenuContext::default()));
        bar.menubar_rect = Some(Rect::new(0, 0, 600, 30));
        let media_btn = Rect::new(0, 0, 60, 30);

        bar.popup_menu_entry(media_btn, MenuEntry::Media)
            .expect("popup media menu");
        assert_eq!(
            bar.current_menu().and_then(|m| m.popup_pos),
            Some(Point::new(0, 30))
        );
        assert_eq!(QmlMenuBar::menu_entry_title(MenuEntry::Help), "&Help");

        // Moving inside same button keeps menu open
        assert!(!bar.handle_mouse_move(Point::new(20, 10)));
        assert!(!bar.open_menu_on_hover);

        // Moving onto another menubar button triggers hover switch and suppresses menuClosed
        assert!(bar.handle_mouse_move(Point::new(90, 10)));
        assert!(bar.open_menu_on_hover);
        assert_eq!(bar.menu_closed_count, 0);

        assert!(bar.handle_key_left_right(-1, false));
        assert!(bar.handle_key_left_right(1, false));
        assert!(!bar.handle_key_left_right(1, true));
        assert_eq!(bar.navigate_events, vec![-1, 1]);
    }

    #[test]
    fn playlist_context_menu_proxy_discard_and_navigation_bar() {
        let mut pl = PlaylistContextMenu::new(Some(MenuContext::default()));
        let state = PlaylistContextState {
            model_row_count: 3,
            proxy_row_count: Some(1),
            proxy_visible_source_rows: vec![false, true, false],
            selected_rows: vec![0],
            via_proxy: true,
            proxy_to_source: vec![1],
            item_urls: vec![
                "file:///a.mp3".to_string(),
                "file:///b.mp3".to_string(),
                "file:///c.mp3".to_string(),
            ],
            current_index: 1,
            sort_key: 0,
            sort_order: PlaylistSortOrder::Asc,
            sort_key_titles: vec![PlaylistSortKeyTitle {
                key: 0,
                title: "Title".to_string(),
            }],
        };

        pl.popup(1, Point::new(40, 50), &state).expect("playlist popup");
        let menu = pl.current_menu().expect("menu created");
        let has_discard = menu.items.iter().any(|item| {
            matches!(
                item,
                MenuItem::Action {
                    command: MenuCommand::DiscardFilteredOutItems(rows),
                    ..
                } if rows == &[0, 2]
            )
        });
        assert!(has_discard);

        let nav_items = vec![
            NavigationItem {
                title: "Home".to_string(),
                uri: vec!["home".to_string()],
                icon_svg: String::new(),
                expandable: false,
                children: Vec::new(),
                depth: 0,
            },
            NavigationItem {
                title: "Music".to_string(),
                uri: vec!["mc".to_string(), "music".to_string()],
                icon_svg: ":/music.svg".to_string(),
                expandable: true,
                children: vec![NavigationItem {
                    title: "Albums".to_string(),
                    uri: vec!["mc".to_string(), "music".to_string(), "albums".to_string()],
                    icon_svg: String::new(),
                    expandable: false,
                    children: Vec::new(),
                    depth: 1,
                }],
                depth: 0,
            },
        ];

        let mut nav = NavigationBarContextMenu::new(Some(MenuContext::default()), nav_items);
        let res = nav
            .popup_at_index(0, Point::new(10, 10), true)
            .expect("leaf navigation");
        assert_eq!(
            res,
            NavigationPopupResult::PageRequested(vec!["home".to_string()])
        );

        let res_sub = nav
            .popup_at_index(1, Point::new(20, 20), true)
            .expect("child submenu");
        assert_eq!(res_sub, NavigationPopupResult::OpenedMenu);
        let nav_menu = nav.base.current_menu().expect("nav menu");
        assert!(matches!(
            &nav_menu.items[0],
            MenuItem::Action {
                text,
                active: true,
                ..
            } if text == "Albums"
        ));
    }
}
