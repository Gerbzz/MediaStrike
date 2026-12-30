//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/input_models.cpp`
//! (and its companion interface declarations in `modules/gui/qt/player/input_models.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2018-2019 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   for `input_models.cpp` and GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`) for `input_models.hpp`.
//!
//! Implements the four Qt-style list models backed by VLC player state:
//! - [`TrackListModel`]
//! - [`TitleListModel`]
//! - [`ChapterListModel`]
//! - [`ProgramListModel`]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Qt item flag indicating the item can be checked/unchecked by the user (`Qt::ItemIsUserCheckable`).
pub const QT_ITEM_IS_USER_CHECKABLE: u32 = 0x10;

/// Standard Qt model roles (`Qt::ItemDataRole`).
pub const QT_DISPLAY_ROLE: i32 = 0;
pub const QT_DECORATION_ROLE: i32 = 1;
pub const QT_EDIT_ROLE: i32 = 2;
pub const QT_TOOL_TIP_ROLE: i32 = 3;
pub const QT_STATUS_TIP_ROLE: i32 = 4;
pub const QT_WHATS_THIS_ROLE: i32 = 5;
pub const QT_CHECK_STATE_ROLE: i32 = 10;
pub const QT_USER_ROLE: i32 = 0x0100;

/// Custom item roles exposed by [`ChapterListModel`] (`ChapterListModel::ChapterListRoles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChapterListRole {
    TimeRole = QT_USER_ROLE + 1,
    StartPositionRole = QT_USER_ROLE + 2,
    EndPositionRole = QT_USER_ROLE + 3,
}

/// Bitflag wrapper mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const USER_CHECKABLE: Self = Self(QT_ITEM_IS_USER_CHECKABLE);
}

/// Row index wrapper mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: i32,
}

impl ModelIndex {
    pub const fn new(row: i32) -> Self {
        Self { row }
    }

    pub const fn invalid() -> Self {
        Self { row: -1 }
    }

    pub const fn is_valid(self) -> bool {
        self.row >= 0
    }
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Dynamic variant value returned/accepted by model `data` and `set_data` (`QVariant`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ModelVariant {
    #[default]
    Invalid,
    String(String),
    Bool(bool),
    Time(VlcTick),
    Float(f32),
}

impl ModelVariant {
    pub fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            Self::Bool(b) => Some(b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_time(&self) -> Option<VlcTick> {
        match *self {
            Self::Time(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match *self {
            Self::Float(v) => Some(v),
            _ => None,
        }
    }
}

/// Model change signals emitted by `QAbstractListModel` and the player models.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelEvent {
    RowsAboutToBeInserted { first: usize, last: usize },
    RowsInserted { first: usize, last: usize },
    RowsAboutToBeRemoved { first: usize, last: usize },
    RowsRemoved { first: usize, last: usize },
    ModelAboutToBeReset,
    ModelReset,
    DataChanged { top_left: usize, bottom_right: usize, roles: Vec<i32> },
    CountChanged(usize),
    MultiSelectChanged(bool),
}

/// List mutation action (`enum vlc_player_list_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerListAction {
    Added,
    Removed,
    Updated,
}

/// Track selection policy (`enum vlc_player_select_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerSelectPolicy {
    Exclusive,
    Simultaneous,
}

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub category: EsCategory,
}

impl VlcEsId {
    pub const fn new(id: u64, category: EsCategory) -> Self {
        Self { id, category }
    }

    /// Returns the ES format category (`vlc_es_id_GetCat`).
    pub const fn cat(&self) -> EsCategory {
        self.category
    }
}

/// Track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTrack {
    pub es_id: VlcEsId,
    pub name: String,
    pub selected: bool,
}

/// Chapter descriptor (`struct vlc_player_chapter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Title descriptor (`struct vlc_player_title`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

/// Reference-counted title collection (`vlc_player_title_list`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitleList {
    pub titles: Vec<VlcPlayerTitle>,
}

impl VlcPlayerTitleList {
    pub fn new(titles: Vec<VlcPlayerTitle>) -> Self {
        Self { titles }
    }

    /// `vlc_player_title_list_GetCount`
    pub fn get_count(&self) -> usize {
        self.titles.len()
    }

    /// `vlc_player_title_list_GetAt`
    pub fn get_at(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.titles.get(index)
    }
}

/// Program descriptor (`struct vlc_player_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// Commands issued to the underlying player (`vlc_player_t`) when model items are toggled.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlayerAction {
    SelectEsId {
        es_id: VlcEsId,
        policy: VlcPlayerSelectPolicy,
    },
    UnselectEsId {
        es_id: VlcEsId,
    },
    SelectTitle {
        index: usize,
        name: String,
    },
    SelectChapter {
        title_name: String,
        chapter_index: usize,
    },
    SelectProgram {
        program_id: i32,
    },
}

/// Backend interface representing `vlc_player_t` operations invoked under `vlc_player_locker`.
pub trait PlayerBackend: Send {
    fn select_es_id(&mut self, es_id: &VlcEsId, policy: VlcPlayerSelectPolicy);
    fn unselect_es_id(&mut self, es_id: &VlcEsId);
    fn select_title(&mut self, title_index: usize, title: &VlcPlayerTitle);
    fn select_chapter(&mut self, title: &VlcPlayerTitle, chapter_index: usize);
    fn select_program(&mut self, program_id: i32);
}

/// Default in-memory [`PlayerBackend`] implementation that records every player invocation.
#[derive(Debug, Default)]
pub struct RecordingPlayer {
    pub actions: Vec<PlayerAction>,
}

impl RecordingPlayer {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PlayerBackend for RecordingPlayer {
    fn select_es_id(&mut self, es_id: &VlcEsId, policy: VlcPlayerSelectPolicy) {
        self.actions.push(PlayerAction::SelectEsId {
            es_id: es_id.clone(),
            policy,
        });
    }

    fn unselect_es_id(&mut self, es_id: &VlcEsId) {
        self.actions.push(PlayerAction::UnselectEsId {
            es_id: es_id.clone(),
        });
    }

    fn select_title(&mut self, title_index: usize, title: &VlcPlayerTitle) {
        self.actions.push(PlayerAction::SelectTitle {
            index: title_index,
            name: title.name.clone(),
        });
    }

    fn select_chapter(&mut self, title: &VlcPlayerTitle, chapter_index: usize) {
        self.actions.push(PlayerAction::SelectChapter {
            title_name: title.name.clone(),
            chapter_index,
        });
    }

    fn select_program(&mut self, program_id: i32) {
        self.actions.push(PlayerAction::SelectProgram { program_id });
    }
}

/// Shared handle to a locked player instance (`vlc_player_t *` + `vlc_player_locker`).
pub type SharedPlayer = Arc<Mutex<dyn PlayerBackend>>;

fn default_base_role_names() -> HashMap<i32, String> {
    let mut roles = HashMap::new();
    roles.insert(QT_DISPLAY_ROLE, String::from("display"));
    roles.insert(QT_DECORATION_ROLE, String::from("decoration"));
    roles.insert(QT_EDIT_ROLE, String::from("edit"));
    roles.insert(QT_TOOL_TIP_ROLE, String::from("toolTip"));
    roles.insert(QT_STATUS_TIP_ROLE, String::from("statusTip"));
    roles.insert(QT_WHATS_THIS_ROLE, String::from("whatsThis"));
    roles
}

// ***************************
//   TrackListModel
// ***************************

/// Entry stored inside [`TrackListModel`] (`TrackListModel::Data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrackListData {
    pub title: String,
    pub id: VlcEsId,
    pub selected: bool,
}

impl TrackListData {
    pub fn from_track(track_info: &VlcPlayerTrack) -> Self {
        Self {
            title: track_info.name.clone(),
            id: track_info.es_id.clone(),
            selected: track_info.selected,
        }
    }

    pub fn update(&mut self, track_info: &VlcPlayerTrack) {
        self.id = track_info.es_id.clone();
        self.title = track_info.name.clone();
        self.selected = track_info.selected;
    }
}

/// List model representing the tracks (audio/video/SPU) of an input (`TrackListModel`).
pub struct TrackListModel {
    player: SharedPlayer,
    data: Vec<TrackListData>,
    multi_select: bool,
    events: Vec<ModelEvent>,
}

impl TrackListModel {
    pub fn new(player: SharedPlayer) -> Self {
        Self {
            player,
            data: Vec::new(),
            multi_select: false,
            events: Vec::new(),
        }
    }

    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::USER_CHECKABLE
    }

    pub fn row_count(&self) -> usize {
        self.data.len()
    }

    pub fn get_count(&self) -> usize {
        self.data.len()
    }

    pub fn get_multi_select(&self) -> bool {
        self.multi_select
    }

    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        let row = index.row;
        if row < 0 || (row as usize) >= self.data.len() {
            return ModelVariant::Invalid;
        }
        let item = &self.data[row as usize];
        if role == QT_DISPLAY_ROLE {
            ModelVariant::String(item.title.clone())
        } else if role == QT_CHECK_STATE_ROLE {
            ModelVariant::Bool(item.selected)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        let row = index.row;
        if row < 0 || (row as usize) >= self.data.len() {
            return false;
        }
        if role != QT_CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.as_bool() else {
            return false;
        };

        let es_id = self.data[row as usize].id.clone();
        let Ok(mut player) = self.player.lock() else {
            return false;
        };

        if select {
            let cat = es_id.cat();
            let policy = if cat == EsCategory::Video || self.multi_select {
                VlcPlayerSelectPolicy::Simultaneous
            } else {
                VlcPlayerSelectPolicy::Exclusive
            };
            player.select_es_id(&es_id, policy);
        } else {
            player.unselect_es_id(&es_id);
        }
        true
    }

    pub fn update_tracks(&mut self, action: VlcPlayerListAction, track_info: &VlcPlayerTrack) {
        match action {
            VlcPlayerListAction::Added => {
                let pos = self.data.len();
                self.events
                    .push(ModelEvent::RowsAboutToBeInserted { first: pos, last: pos });
                self.data.push(TrackListData::from_track(track_info));
                self.events
                    .push(ModelEvent::RowsInserted { first: pos, last: pos });
                self.events.push(ModelEvent::CountChanged(self.data.len()));
            }
            VlcPlayerListAction::Removed => {
                let Some(pos) = self.data.iter().position(|t| t.id == track_info.es_id) else {
                    return;
                };
                self.events
                    .push(ModelEvent::RowsAboutToBeRemoved { first: pos, last: pos });
                self.data.remove(pos);
                self.events
                    .push(ModelEvent::RowsRemoved { first: pos, last: pos });
                self.events.push(ModelEvent::CountChanged(self.data.len()));
            }
            VlcPlayerListAction::Updated => {
                let Some(pos) = self.data.iter().position(|d| d.id == track_info.es_id) else {
                    return;
                };
                self.data[pos].update(track_info);
                self.events.push(ModelEvent::DataChanged {
                    top_left: pos,
                    bottom_right: pos,
                    roles: vec![QT_DISPLAY_ROLE, QT_CHECK_STATE_ROLE],
                });
            }
        }
    }

    pub fn update_track_selection(&mut self, track_id: Option<&VlcEsId>, selected: bool) {
        let Some(track_id) = track_id else {
            return;
        };
        let Some(pos) = self.data.iter().position(|track| track.id == *track_id) else {
            return;
        };
        self.data[pos].selected = selected;
        self.events.push(ModelEvent::DataChanged {
            top_left: pos,
            bottom_right: pos,
            roles: vec![QT_CHECK_STATE_ROLE],
        });
    }

    pub fn clear(&mut self) {
        if !self.data.is_empty() {
            let last = self.data.len() - 1;
            self.events
                .push(ModelEvent::RowsAboutToBeRemoved { first: 0, last });
            self.data.clear();
            self.events
                .push(ModelEvent::RowsRemoved { first: 0, last });
        }
        self.events.push(ModelEvent::CountChanged(0));
    }

    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = default_base_role_names();
        roles.insert(QT_CHECK_STATE_ROLE, String::from("checked"));
        roles
    }

    pub fn set_multi_select(&mut self, multi_select: bool) {
        if self.multi_select == multi_select {
            return;
        }

        self.multi_select = multi_select;
        if !self.multi_select && self.get_count() > 1 {
            let mut first_selected_index: Option<i32> = None;
            let count = self.get_count() as i32;
            for i in 0..count {
                if self
                    .data(&ModelIndex::new(i), QT_CHECK_STATE_ROLE)
                    .as_bool()
                    .unwrap_or(false)
                {
                    if first_selected_index.is_some() {
                        self.set_data(
                            &ModelIndex::new(i),
                            &ModelVariant::Bool(false),
                            QT_CHECK_STATE_ROLE,
                        );
                    } else {
                        first_selected_index = Some(i);
                    }
                }
            }

            if let Some(first_idx) = first_selected_index {
                self.set_data(
                    &ModelIndex::new(first_idx),
                    &ModelVariant::Bool(true),
                    QT_CHECK_STATE_ROLE,
                );
            }
        }
        self.events
            .push(ModelEvent::MultiSelectChanged(self.multi_select));
    }

    pub fn take_events(&mut self) -> Vec<ModelEvent> {
        std::mem::take(&mut self.events)
    }
}

// ***************************
//   TitleListModel
// ***************************

/// List model representing the titles of an input (`TitleListModel`).
pub struct TitleListModel {
    player: SharedPlayer,
    title_list: Option<Arc<VlcPlayerTitleList>>,
    current: i32,
    count: usize,
    events: Vec<ModelEvent>,
}

impl TitleListModel {
    pub fn new(player: SharedPlayer) -> Self {
        Self {
            player,
            title_list: None,
            current: -1,
            count: 0,
            events: Vec::new(),
        }
    }

    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::USER_CHECKABLE
    }

    pub fn row_count(&self) -> usize {
        self.count
    }

    pub fn get_count(&self) -> usize {
        self.count
    }

    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        let row = index.row;
        if row < 0 || (row as usize) >= self.count {
            return ModelVariant::Invalid;
        }
        let Some(title) = self.get_title_at(row as usize) else {
            return ModelVariant::Invalid;
        };

        if role == QT_DISPLAY_ROLE {
            ModelVariant::String(title.name.clone())
        } else if role == QT_CHECK_STATE_ROLE {
            ModelVariant::Bool(row == self.current)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        let row = index.row;
        if row < 0 || (row as usize) >= self.count {
            return false;
        }
        if role != QT_CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.as_bool() else {
            return false;
        };

        if select {
            let Ok(mut player) = self.player.lock() else {
                return false;
            };
            let Some(title) = self.get_title_at(row as usize) else {
                return false;
            };
            player.select_title(row as usize, title);
        }
        true
    }

    pub fn set_current(&mut self, current: i32) {
        if self.count == 0 || self.current == current {
            return;
        }
        let old_current = self.current;
        self.current = current;

        if old_current >= 0 {
            let idx = old_current as usize;
            self.events.push(ModelEvent::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
        if current >= 0 {
            let idx = current as usize;
            self.events.push(ModelEvent::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
    }

    pub fn get_title_at(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.title_list.as_deref().and_then(|list| list.get_at(index))
    }

    pub fn reset_titles(&mut self, new_title_list: Option<Arc<VlcPlayerTitleList>>) {
        self.events.push(ModelEvent::ModelAboutToBeReset);
        self.title_list = new_title_list;
        self.current = -1;
        self.count = self
            .title_list
            .as_ref()
            .map_or(0, |list| list.get_count());
        self.events.push(ModelEvent::ModelReset);
        self.events.push(ModelEvent::CountChanged(self.count));
    }

    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = default_base_role_names();
        roles.insert(QT_CHECK_STATE_ROLE, String::from("checked"));
        roles
    }

    pub fn take_events(&mut self) -> Vec<ModelEvent> {
        std::mem::take(&mut self.events)
    }
}

// ***************************
//   ChapterListModel
// ***************************

/// List model representing the chapters of a title (`ChapterListModel`).
pub struct ChapterListModel {
    player: SharedPlayer,
    title: Option<Arc<VlcPlayerTitle>>,
    current: i32,
    events: Vec<ModelEvent>,
}

impl ChapterListModel {
    pub fn new(player: SharedPlayer) -> Self {
        Self {
            player,
            title: None,
            current: -1,
            events: Vec::new(),
        }
    }

    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::USER_CHECKABLE
    }

    pub fn row_count(&self) -> usize {
        self.get_count()
    }

    pub fn get_count(&self) -> usize {
        self.title.as_ref().map_or(0, |t| t.chapters.len())
    }

    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        let row = index.row;
        let Some(title) = self.title.as_ref() else {
            return ModelVariant::Invalid;
        };
        if row < 0 || (row as usize) >= title.chapters.len() {
            return ModelVariant::Invalid;
        }
        let row_idx = row as usize;
        let chapter = &title.chapters[row_idx];

        if role == QT_DISPLAY_ROLE {
            ModelVariant::String(chapter.name.clone())
        } else if role == QT_CHECK_STATE_ROLE {
            ModelVariant::Bool(row == self.current)
        } else if role == ChapterListRole::TimeRole as i32 {
            ModelVariant::Time(chapter.time)
        } else if role == ChapterListRole::StartPositionRole as i32 && title.length != 0 {
            ModelVariant::Float(chapter.time as f32 / title.length as f32)
        } else if role == ChapterListRole::EndPositionRole as i32 && title.length != 0 {
            if row_idx + 1 == title.chapters.len() {
                ModelVariant::Float(1.0)
            } else {
                ModelVariant::Float(title.chapters[row_idx + 1].time as f32 / title.length as f32)
            }
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        let row = index.row;
        let Some(title) = self.title.as_ref() else {
            return false;
        };
        if row < 0 || (row as usize) >= title.chapters.len() {
            return false;
        }
        if role != QT_CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.as_bool() else {
            return false;
        };

        if select {
            let Ok(mut player) = self.player.lock() else {
                return false;
            };
            player.select_chapter(title, row as usize);
        }
        true
    }

    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = HashMap::new();
        roles.insert(QT_DISPLAY_ROLE, String::from("display"));
        roles.insert(QT_CHECK_STATE_ROLE, String::from("checked"));
        roles.insert(ChapterListRole::TimeRole as i32, String::from("time"));
        roles.insert(
            ChapterListRole::StartPositionRole as i32,
            String::from("startPosition"),
        );
        roles.insert(
            ChapterListRole::EndPositionRole as i32,
            String::from("endPosition"),
        );
        roles
    }

    pub fn set_current(&mut self, current: i32) {
        let Some(title) = self.title.as_ref() else {
            return;
        };
        if title.chapters.is_empty() || self.current == current {
            return;
        }
        let old_current = self.current;
        self.current = current;

        if old_current >= 0 {
            let idx = old_current as usize;
            self.events.push(ModelEvent::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
        if current >= 0 {
            let idx = current as usize;
            self.events.push(ModelEvent::DataChanged {
                top_left: idx,
                bottom_right: idx,
                roles: vec![QT_CHECK_STATE_ROLE],
            });
        }
    }

    pub fn reset_title(&mut self, new_title: Option<Arc<VlcPlayerTitle>>) {
        self.events.push(ModelEvent::ModelAboutToBeReset);
        self.title = new_title;
        self.current = -1;
        self.events.push(ModelEvent::ModelReset);
        self.events.push(ModelEvent::CountChanged(self.get_count()));
    }

    pub fn select_chapter(&self, index: i32) {
        let Some(title) = self.title.as_ref() else {
            return;
        };
        if index < 0 || (index as usize) >= title.chapters.len() {
            return;
        }
        if let Ok(mut player) = self.player.lock() {
            player.select_chapter(title, index as usize);
        }
    }

    pub fn get_name_at_position(&self, pos: f32) -> String {
        let Some(title) = self.title.as_ref() else {
            return String::new();
        };

        let pos_time = (pos * title.length as f32) as VlcTick;
        let mut prev_chapter_index = 0usize;
        let count = title.chapters.len();

        for (i, chapter) in title.chapters.iter().enumerate() {
            let current_chapter_time = chapter.time;
            if current_chapter_time > pos_time {
                return title.chapters[prev_chapter_index].name.clone();
            } else if i == count - 1 {
                return chapter.name.clone();
            }
            prev_chapter_index = i;
        }
        String::new()
    }

    pub fn get_closest_chapter_from_pos(&self, pos: f32, threshold: f32) -> i32 {
        let Some(title) = self.title.as_ref() else {
            return -1;
        };

        let pos_time = (pos * title.length as f32) as VlcTick;
        let mut closest_time: VlcTick = VLC_TICK_INVALID;
        let mut chapter_index: i32 = -1;

        for (i, chapter) in title.chapters.iter().enumerate() {
            let current_chapter_time = chapter.time;
            if current_chapter_time == VLC_TICK_INVALID {
                continue;
            }
            if closest_time == VLC_TICK_INVALID
                || current_chapter_time.abs_diff(pos_time) < closest_time.abs_diff(pos_time)
            {
                closest_time = current_chapter_time;
                chapter_index = i as i32;
            } else {
                break;
            }
        }

        if closest_time == VLC_TICK_INVALID || title.length == 0 {
            -1
        } else {
            let chapter_pos = closest_time as f32 / title.length as f32;
            if (chapter_pos - pos).abs() < threshold {
                chapter_index
            } else {
                -1
            }
        }
    }

    pub fn take_events(&mut self) -> Vec<ModelEvent> {
        std::mem::take(&mut self.events)
    }
}

// ***************************
//   ProgramListModel
// ***************************

/// Entry stored inside [`ProgramListModel`] (`ProgramListModel::Data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProgramListData {
    pub title: String,
    pub id: i32,
    pub selected: bool,
    pub scrambled: bool,
}

impl ProgramListData {
    pub fn from_program(program: &VlcPlayerProgram) -> Self {
        Self {
            title: program.name.clone(),
            id: program.group_id,
            selected: program.selected,
            scrambled: program.scrambled,
        }
    }

    pub fn update(&mut self, program: &VlcPlayerProgram) {
        self.title = program.name.clone();
        self.id = program.group_id;
        self.selected = program.selected;
        self.scrambled = program.scrambled;
    }
}

/// List model representing the programs of an input (`ProgramListModel`).
pub struct ProgramListModel {
    player: SharedPlayer,
    data: Vec<ProgramListData>,
    events: Vec<ModelEvent>,
}

impl ProgramListModel {
    pub fn new(player: SharedPlayer) -> Self {
        Self {
            player,
            data: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::USER_CHECKABLE
    }

    pub fn row_count(&self) -> usize {
        self.data.len()
    }

    pub fn get_count(&self) -> usize {
        self.data.len()
    }

    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        let row = index.row;
        if row < 0 || (row as usize) >= self.data.len() {
            return ModelVariant::Invalid;
        }
        let item = &self.data[row as usize];
        if role == QT_DISPLAY_ROLE {
            ModelVariant::String(item.title.clone())
        } else if role == QT_CHECK_STATE_ROLE {
            ModelVariant::Bool(item.selected)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        let row = index.row;
        if row < 0 || (row as usize) >= self.data.len() {
            return false;
        }
        if role != QT_CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.as_bool() else {
            return false;
        };

        let program_id = self.data[row as usize].id;
        let Ok(mut player) = self.player.lock() else {
            return false;
        };

        if select {
            player.select_program(program_id);
        }
        true
    }

    pub fn update_programs(&mut self, action: VlcPlayerListAction, program: &VlcPlayerProgram) {
        match action {
            VlcPlayerListAction::Added => {
                let pos = self.data.len();
                self.events
                    .push(ModelEvent::RowsAboutToBeInserted { first: pos, last: pos });
                self.data.push(ProgramListData::from_program(program));
                self.events
                    .push(ModelEvent::RowsInserted { first: pos, last: pos });
                self.events.push(ModelEvent::CountChanged(self.data.len()));
            }
            VlcPlayerListAction::Removed => {
                let Some(pos) = self.data.iter().position(|t| t.id == program.group_id) else {
                    return;
                };
                self.events
                    .push(ModelEvent::RowsAboutToBeRemoved { first: pos, last: pos });
                self.data.remove(pos);
                self.events
                    .push(ModelEvent::RowsRemoved { first: pos, last: pos });
                self.events.push(ModelEvent::CountChanged(self.data.len()));
            }
            VlcPlayerListAction::Updated => {
                let Some(pos) = self.data.iter().position(|d| d.id == program.group_id) else {
                    return;
                };
                self.data[pos].update(program);
                self.events.push(ModelEvent::DataChanged {
                    top_left: pos,
                    bottom_right: pos,
                    roles: vec![QT_DISPLAY_ROLE, QT_CHECK_STATE_ROLE],
                });
            }
        }
    }

    pub fn update_program_selection(&mut self, program_id: i32, selected: bool) {
        let Some(pos) = self.data.iter().position(|p| p.id == program_id) else {
            return;
        };
        self.data[pos].selected = selected;
        self.events.push(ModelEvent::DataChanged {
            top_left: pos,
            bottom_right: pos,
            roles: vec![QT_CHECK_STATE_ROLE],
        });
    }

    pub fn clear(&mut self) {
        if !self.data.is_empty() {
            let last = self.data.len() - 1;
            self.events
                .push(ModelEvent::RowsAboutToBeRemoved { first: 0, last });
            self.data.clear();
            self.events
                .push(ModelEvent::RowsRemoved { first: 0, last });
        }
    }

    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = default_base_role_names();
        roles.insert(QT_CHECK_STATE_ROLE, String::from("checked"));
        roles
    }

    pub fn take_events(&mut self) -> Vec<ModelEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_list_model_crud_and_selection_policies() {
        let recorder = Arc::new(Mutex::new(RecordingPlayer::new()));
        let mut model = TrackListModel::new(recorder.clone());

        let video_id = VlcEsId::new(1, EsCategory::Video);
        let audio1_id = VlcEsId::new(2, EsCategory::Audio);
        let spu1_id = VlcEsId::new(3, EsCategory::Spu);
        let spu2_id = VlcEsId::new(4, EsCategory::Spu);

        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: video_id.clone(),
                name: "Video 1".into(),
                selected: false,
            },
        );
        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: audio1_id.clone(),
                name: "Audio EN".into(),
                selected: true,
            },
        );
        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: spu1_id.clone(),
                name: "Sub EN".into(),
                selected: true,
            },
        );
        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: spu2_id.clone(),
                name: "Sub FR".into(),
                selected: true,
            },
        );

        assert_eq!(model.row_count(), 4);
        assert_eq!(
            model.data(&ModelIndex::new(0), QT_DISPLAY_ROLE),
            ModelVariant::String("Video 1".into())
        );
        assert_eq!(
            model.data(&ModelIndex::new(1), QT_CHECK_STATE_ROLE),
            ModelVariant::Bool(true)
        );

        // Video tracks always select with Simultaneous policy even when multi_select is false.
        assert!(model.set_data(
            &ModelIndex::new(0),
            &ModelVariant::Bool(true),
            QT_CHECK_STATE_ROLE
        ));
        // Audio selects with Exclusive policy when multi_select is false.
        assert!(model.set_data(
            &ModelIndex::new(1),
            &ModelVariant::Bool(true),
            QT_CHECK_STATE_ROLE
        ));

        // Toggling multi_select on -> off keeps only first selected item via set_data.
        model.set_multi_select(true);
        model.set_multi_select(false);

        let actions = &recorder.lock().unwrap().actions;
        assert_eq!(
            actions[0],
            PlayerAction::SelectEsId {
                es_id: video_id,
                policy: VlcPlayerSelectPolicy::Simultaneous,
            }
        );
        assert_eq!(
            actions[1],
            PlayerAction::SelectEsId {
                es_id: audio1_id.clone(),
                policy: VlcPlayerSelectPolicy::Exclusive,
            }
        );
        // During multi_select(false), spu1 and spu2 were unselected, then audio1 re-selected.
        assert_eq!(actions[2], PlayerAction::UnselectEsId { es_id: spu1_id });
        assert_eq!(actions[3], PlayerAction::UnselectEsId { es_id: spu2_id });
        assert_eq!(
            actions[4],
            PlayerAction::SelectEsId {
                es_id: audio1_id,
                policy: VlcPlayerSelectPolicy::Exclusive,
            }
        );

        model.clear();
        assert_eq!(model.row_count(), 0);
    }

    #[test]
    fn title_list_model_reset_and_current() {
        let recorder = Arc::new(Mutex::new(RecordingPlayer::new()));
        let mut model = TitleListModel::new(recorder.clone());

        let titles = Arc::new(VlcPlayerTitleList::new(vec![
            VlcPlayerTitle {
                name: "Intro".into(),
                length: vlc_tick_from_sec(30),
                flags: 0,
                chapters: vec![],
            },
            VlcPlayerTitle {
                name: "Main Feature".into(),
                length: vlc_tick_from_sec(120),
                flags: 0,
                chapters: vec![],
            },
        ]));

        model.reset_titles(Some(titles));
        assert_eq!(model.row_count(), 2);
        assert_eq!(
            model.data(&ModelIndex::new(1), QT_DISPLAY_ROLE),
            ModelVariant::String("Main Feature".into())
        );

        model.set_current(1);
        assert_eq!(
            model.data(&ModelIndex::new(0), QT_CHECK_STATE_ROLE),
            ModelVariant::Bool(false)
        );
        assert_eq!(
            model.data(&ModelIndex::new(1), QT_CHECK_STATE_ROLE),
            ModelVariant::Bool(true)
        );

        assert!(model.set_data(
            &ModelIndex::new(0),
            &ModelVariant::Bool(true),
            QT_CHECK_STATE_ROLE
        ));
        assert_eq!(
            recorder.lock().unwrap().actions,
            vec![PlayerAction::SelectTitle {
                index: 0,
                name: "Intro".into(),
            }]
        );
    }

    #[test]
    fn chapter_list_model_positions_and_closest_lookup() {
        let recorder = Arc::new(Mutex::new(RecordingPlayer::new()));
        let mut model = ChapterListModel::new(recorder.clone());

        let title = Arc::new(VlcPlayerTitle {
            name: "Movie".into(),
            length: vlc_tick_from_sec(100),
            flags: 0,
            chapters: vec![
                VlcPlayerChapter {
                    name: "Opening".into(),
                    time: 0,
                },
                VlcPlayerChapter {
                    name: "Act I".into(),
                    time: vlc_tick_from_sec(20),
                },
                VlcPlayerChapter {
                    name: "Act II".into(),
                    time: vlc_tick_from_sec(60),
                },
            ],
        });

        model.reset_title(Some(title));
        assert_eq!(model.row_count(), 3);
        assert_eq!(
            model.data(
                &ModelIndex::new(1),
                ChapterListRole::StartPositionRole as i32
            ),
            ModelVariant::Float(0.2)
        );
        assert_eq!(
            model.data(&ModelIndex::new(1), ChapterListRole::EndPositionRole as i32),
            ModelVariant::Float(0.6)
        );
        assert_eq!(
            model.data(&ModelIndex::new(2), ChapterListRole::EndPositionRole as i32),
            ModelVariant::Float(1.0)
        );

        assert_eq!(model.get_name_at_position(0.15), "Opening");
        assert_eq!(model.get_name_at_position(0.35), "Act I");
        assert_eq!(model.get_name_at_position(0.80), "Act II");

        assert_eq!(model.get_closest_chapter_from_pos(0.21, 0.05), 1);
        assert_eq!(model.get_closest_chapter_from_pos(0.35, 0.05), -1);

        model.select_chapter(2);
        assert_eq!(
            recorder.lock().unwrap().actions,
            vec![PlayerAction::SelectChapter {
                title_name: "Movie".into(),
                chapter_index: 2,
            }]
        );
    }

    #[test]
    fn program_list_model_updates_and_selection() {
        let recorder = Arc::new(Mutex::new(RecordingPlayer::new()));
        let mut model = ProgramListModel::new(recorder.clone());

        model.update_programs(
            VlcPlayerListAction::Added,
            &VlcPlayerProgram {
                group_id: 101,
                name: "Channel A".into(),
                selected: false,
                scrambled: false,
            },
        );
        model.update_programs(
            VlcPlayerListAction::Added,
            &VlcPlayerProgram {
                group_id: 202,
                name: "Channel B".into(),
                selected: false,
                scrambled: true,
            },
        );

        model.update_programs(
            VlcPlayerListAction::Updated,
            &VlcPlayerProgram {
                group_id: 202,
                name: "Channel B HD".into(),
                selected: false,
                scrambled: false,
            },
        );
        model.update_program_selection(202, true);

        assert_eq!(
            model.data(&ModelIndex::new(1), QT_DISPLAY_ROLE),
            ModelVariant::String("Channel B HD".into())
        );
        assert_eq!(
            model.data(&ModelIndex::new(1), QT_CHECK_STATE_ROLE),
            ModelVariant::Bool(true)
        );

        assert!(model.set_data(
            &ModelIndex::new(0),
            &ModelVariant::Bool(true),
            QT_CHECK_STATE_ROLE
        ));
        assert_eq!(
            recorder.lock().unwrap().actions,
            vec![PlayerAction::SelectProgram { program_id: 101 }]
        );

        model.update_programs(
            VlcPlayerListAction::Removed,
            &VlcPlayerProgram {
                group_id: 101,
                name: String::new(),
                selected: false,
                scrambled: false,
            },
        );
        assert_eq!(model.row_count(), 1);
    }
}
