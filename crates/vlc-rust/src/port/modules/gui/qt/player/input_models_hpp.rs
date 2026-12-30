//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/input_models.hpp`
//! (with behavioral contracts from `modules/gui/qt/player/input_models.cpp`).
//!
//! # Upstream Provenance
//! - Original file: `modules/gui/qt/player/input_models.hpp`
//! - Copyright (C) 2018-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides Qt-style list model abstractions (`TrackListModel`, `TitleListModel`,
//! `ChapterListModel`, and `ProgramListModel`) exposing VLC player input
//! tracks, titles, chapters, and programs without requiring Qt/C++ FFI.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Standard Qt item data roles mirrored for list models.
pub mod item_role {
    pub const DISPLAY_ROLE: i32 = 0;
    pub const EDIT_ROLE: i32 = 2;
    pub const CHECK_STATE_ROLE: i32 = 10;
    pub const USER_ROLE: i32 = 0x0100;
}

/// Custom roles exposed by [`ChapterListModel`] (`ChapterListModel::ChapterListRoles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ChapterListRoles {
    TimeRole = item_role::USER_ROLE + 1,
    StartPositionRole = item_role::USER_ROLE + 2,
    EndPositionRole = item_role::USER_ROLE + 3,
}

impl ChapterListRoles {
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Bitflags mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NO_ITEM_FLAGS: Self = Self(0);
    pub const ITEM_IS_SELECTABLE: Self = Self(1 << 0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_IS_USER_CHECKABLE: Self = Self(1 << 4);
    pub const ITEM_IS_ENABLED: Self = Self(1 << 5);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Index into a list model mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: isize,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    pub const fn invalid() -> Self {
        Self { row: -1 }
    }

    pub const fn new(row: usize) -> Self {
        Self { row: row as isize }
    }

    pub const fn is_valid(self) -> bool {
        self.row >= 0
    }

    pub const fn row(self) -> isize {
        self.row
    }
}

/// Dynamically typed model value mirroring `QVariant`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ModelVariant {
    #[default]
    Invalid,
    Bool(bool),
    Int(i32),
    Tick(VlcTick),
    Float(f32),
    String(String),
}

impl ModelVariant {
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    pub fn can_convert_bool(&self) -> bool {
        matches!(self, Self::Bool(_) | Self::Int(_) | Self::Tick(_))
    }

    pub fn to_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            Self::Int(v) => Some(*v != 0),
            Self::Tick(v) => Some(*v != 0),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_tick(&self) -> Option<VlcTick> {
        match self {
            Self::Tick(t) => Some(*t),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }
}

/// List mutation actions mirroring `enum vlc_player_list_action`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerListAction {
    Added,
    Removed,
    Updated,
}

/// Elementary-stream selection policy mirroring `enum vlc_player_select_policy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerSelectPolicy {
    Exclusive,
    Simultaneous,
}

/// Elementary stream identifier mirroring `vlc_es_id_t`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub category: EsCategory,
}

impl VlcEsId {
    pub const fn new(id: u64, category: EsCategory) -> Self {
        Self { id, category }
    }

    pub const fn category(&self) -> EsCategory {
        self.category
    }
}

/// Track descriptor mirroring `struct vlc_player_track`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTrack {
    pub es_id: VlcEsId,
    pub name: String,
    pub selected: bool,
}

/// Chapter descriptor mirroring `struct vlc_player_chapter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
}

/// Title descriptor mirroring `struct vlc_player_title`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub chapters: Vec<VlcPlayerChapter>,
}

/// Reference-counted title list mirroring `vlc_player_title_list`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlayerTitleList {
    pub titles: Vec<Arc<VlcPlayerTitle>>,
}

impl VlcPlayerTitleList {
    pub fn new(titles: Vec<VlcPlayerTitle>) -> Self {
        Self {
            titles: titles.into_iter().map(Arc::new).collect(),
        }
    }

    pub fn get_count(&self) -> usize {
        self.titles.len()
    }

    pub fn get_at(&self, index: usize) -> Option<&Arc<VlcPlayerTitle>> {
        self.titles.get(index)
    }
}

/// Program descriptor mirroring `struct vlc_player_program`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerProgram {
    pub group_id: i32,
    pub name: String,
    pub selected: bool,
    pub scrambled: bool,
}

/// Signals emitted by the input models mirroring Qt `signals:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    CountChanged,
    MultiSelectChanged(bool),
    RowsInserted { first: usize, last: usize },
    RowsRemoved { first: usize, last: usize },
    DataChanged { row: usize, roles: Vec<i32> },
    ModelReset,
}

/// Player control commands issued by the models when user selection changes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlayerCommand {
    SelectEsId {
        es_id: VlcEsId,
        policy: VlcPlayerSelectPolicy,
    },
    UnselectEsId {
        es_id: VlcEsId,
    },
    SelectTitle {
        title_index: usize,
        title_name: String,
    },
    SelectChapter {
        title_name: String,
        chapter_index: usize,
    },
    SelectProgram {
        program_id: i32,
    },
}

/// Backend interface mirroring `vlc_player_t*` control calls made by `input_models`.
pub trait VlcPlayerBackend: Send + Sync {
    fn select_es_id(&self, es_id: &VlcEsId, policy: VlcPlayerSelectPolicy);
    fn unselect_es_id(&self, es_id: &VlcEsId);
    fn select_title(&self, title_index: usize, title: &VlcPlayerTitle);
    fn select_chapter(&self, title: &VlcPlayerTitle, chapter_index: usize);
    fn select_program(&self, program_id: i32);
}

/// Thread-safe recording player backend for tests and headless wiring.
#[derive(Debug, Default)]
pub struct RecordingPlayerBackend {
    commands: Mutex<Vec<PlayerCommand>>,
}

impl RecordingPlayerBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn take_commands(&self) -> Vec<PlayerCommand> {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }
}

impl VlcPlayerBackend for RecordingPlayerBackend {
    fn select_es_id(&self, es_id: &VlcEsId, policy: VlcPlayerSelectPolicy) {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PlayerCommand::SelectEsId {
            es_id: es_id.clone(),
            policy,
        });
    }

    fn unselect_es_id(&self, es_id: &VlcEsId) {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PlayerCommand::UnselectEsId {
            es_id: es_id.clone(),
        });
    }

    fn select_title(&self, title_index: usize, title: &VlcPlayerTitle) {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PlayerCommand::SelectTitle {
            title_index,
            title_name: title.name.clone(),
        });
    }

    fn select_chapter(&self, title: &VlcPlayerTitle, chapter_index: usize) {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PlayerCommand::SelectChapter {
            title_name: title.name.clone(),
            chapter_index,
        });
    }

    fn select_program(&self, program_id: i32) {
        let mut guard = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PlayerCommand::SelectProgram { program_id });
    }
}

fn default_list_role_names() -> HashMap<i32, &'static str> {
    let mut map = HashMap::new();
    map.insert(item_role::DISPLAY_ROLE, "display");
    map.insert(item_role::EDIT_ROLE, "edit");
    map
}

/// Entry data stored inside [`TrackListModel`] (`TrackListModel::Data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrackData {
    pub title: String,
    pub id: VlcEsId,
    pub selected: bool,
}

impl TrackData {
    pub fn new(track_info: &VlcPlayerTrack) -> Self {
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

/// Model representing the elementary stream tracks (audio/video/spu) of an input.
///
/// Mirrors `TrackListModel` from `modules/gui/qt/player/input_models.hpp`.
pub struct TrackListModel {
    player: Option<Arc<dyn VlcPlayerBackend>>,
    data: Vec<TrackData>,
    multi_select: bool,
    signals: Vec<ModelSignal>,
}

impl TrackListModel {
    pub fn new(player: Option<Arc<dyn VlcPlayerBackend>>) -> Self {
        Self {
            player,
            data: Vec::new(),
            multi_select: false,
            signals: Vec::new(),
        }
    }

    pub fn flags(&self, _index: ModelIndex) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    pub fn row_count(&self, _parent: ModelIndex) -> usize {
        self.data.len()
    }

    pub fn data(&self, index: ModelIndex, role: i32) -> ModelVariant {
        if index.row < 0 {
            return ModelVariant::Invalid;
        }
        let row = index.row as usize;
        let Some(item) = self.data.get(row) else {
            return ModelVariant::Invalid;
        };
        if role == item_role::DISPLAY_ROLE {
            ModelVariant::String(item.title.clone())
        } else if role == item_role::CHECK_STATE_ROLE {
            ModelVariant::Bool(item.selected)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: ModelIndex, value: &ModelVariant, role: i32) -> bool {
        if index.row < 0 {
            return false;
        }
        let row = index.row as usize;
        if row >= self.data.len() || role != item_role::CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.to_bool() else {
            return false;
        };

        if let Some(player) = &self.player {
            let es_id = &self.data[row].id;
            if select {
                let policy = if es_id.category() == EsCategory::Video || self.multi_select {
                    VlcPlayerSelectPolicy::Simultaneous
                } else {
                    VlcPlayerSelectPolicy::Exclusive
                };
                player.select_es_id(es_id, policy);
            } else {
                player.unselect_es_id(es_id);
            }
        }
        true
    }

    pub fn update_tracks(&mut self, action: VlcPlayerListAction, track_info: &VlcPlayerTrack) {
        match action {
            VlcPlayerListAction::Added => {
                let pos = self.data.len();
                self.data.push(TrackData::new(track_info));
                self.signals.push(ModelSignal::RowsInserted { first: pos, last: pos });
                self.signals.push(ModelSignal::CountChanged);
            }
            VlcPlayerListAction::Removed => {
                let Some(pos) = self.data.iter().position(|t| t.id == track_info.es_id) else {
                    return;
                };
                self.data.remove(pos);
                self.signals.push(ModelSignal::RowsRemoved { first: pos, last: pos });
                self.signals.push(ModelSignal::CountChanged);
            }
            VlcPlayerListAction::Updated => {
                let Some(pos) = self.data.iter().position(|d| d.id == track_info.es_id) else {
                    return;
                };
                self.data[pos].update(track_info);
                self.signals.push(ModelSignal::DataChanged {
                    row: pos,
                    roles: vec![item_role::DISPLAY_ROLE, item_role::CHECK_STATE_ROLE],
                });
            }
        }
    }

    pub fn update_track_selection(&mut self, track_id: Option<&VlcEsId>, selected: bool) {
        let Some(track_id) = track_id else {
            return;
        };
        let Some(pos) = self.data.iter().position(|track| &track.id == track_id) else {
            return;
        };
        self.data[pos].selected = selected;
        self.signals.push(ModelSignal::DataChanged {
            row: pos,
            roles: vec![item_role::CHECK_STATE_ROLE],
        });
    }

    pub fn clear(&mut self) {
        if !self.data.is_empty() {
            let last = self.data.len() - 1;
            self.data.clear();
            self.signals.push(ModelSignal::RowsRemoved { first: 0, last });
        }
        self.signals.push(ModelSignal::CountChanged);
    }

    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = default_list_role_names();
        roles.insert(item_role::CHECK_STATE_ROLE, "checked");
        roles
    }

    pub fn get_count(&self) -> usize {
        self.data.len()
    }

    pub fn get_multi_select(&self) -> bool {
        self.multi_select
    }

    pub fn set_multi_select(&mut self, multi_select: bool) {
        if self.multi_select == multi_select {
            return;
        }
        self.multi_select = multi_select;
        if !self.multi_select && self.get_count() > 1 {
            let mut first_selected_index: Option<usize> = None;
            let count = self.get_count();
            for i in 0..count {
                if self
                    .data(ModelIndex::new(i), item_role::CHECK_STATE_ROLE)
                    .to_bool()
                    .unwrap_or(false)
                {
                    if first_selected_index.is_some() {
                        self.set_data(
                            ModelIndex::new(i),
                            &ModelVariant::Bool(false),
                            item_role::CHECK_STATE_ROLE,
                        );
                    } else {
                        first_selected_index = Some(i);
                    }
                }
            }
            if let Some(first_idx) = first_selected_index {
                self.set_data(
                    ModelIndex::new(first_idx),
                    &ModelVariant::Bool(true),
                    item_role::CHECK_STATE_ROLE,
                );
            }
        }
        self.signals
            .push(ModelSignal::MultiSelectChanged(self.multi_select));
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }
}

/// Model representing the titles of an input.
///
/// Mirrors `TitleListModel` from `modules/gui/qt/player/input_models.hpp`.
pub struct TitleListModel {
    player: Option<Arc<dyn VlcPlayerBackend>>,
    title_list: Option<Arc<VlcPlayerTitleList>>,
    current: isize,
    count: usize,
    signals: Vec<ModelSignal>,
}

impl TitleListModel {
    pub fn new(player: Option<Arc<dyn VlcPlayerBackend>>) -> Self {
        Self {
            player,
            title_list: None,
            current: -1,
            count: 0,
            signals: Vec::new(),
        }
    }

    pub fn flags(&self, _index: ModelIndex) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    pub fn row_count(&self, _parent: ModelIndex) -> usize {
        self.count
    }

    pub fn data(&self, index: ModelIndex, role: i32) -> ModelVariant {
        if index.row < 0 {
            return ModelVariant::Invalid;
        }
        let row = index.row as usize;
        if row >= self.count {
            return ModelVariant::Invalid;
        }
        let Some(title) = self.get_title_at(row) else {
            return ModelVariant::Invalid;
        };
        if role == item_role::DISPLAY_ROLE {
            ModelVariant::String(title.name.clone())
        } else if role == item_role::CHECK_STATE_ROLE {
            ModelVariant::Bool(index.row == self.current)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: ModelIndex, value: &ModelVariant, role: i32) -> bool {
        if index.row < 0 {
            return false;
        }
        let row = index.row as usize;
        if row >= self.count || role != item_role::CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.to_bool() else {
            return false;
        };
        if select {
            let Some(title) = self.get_title_at(row) else {
                return false;
            };
            if let Some(player) = &self.player {
                player.select_title(row, title);
            }
        }
        true
    }

    pub fn set_current(&mut self, current: isize) {
        if self.count == 0 || self.current == current {
            return;
        }
        let old_current = self.current;
        self.current = current;
        if old_current >= 0 {
            self.signals.push(ModelSignal::DataChanged {
                row: old_current as usize,
                roles: vec![item_role::CHECK_STATE_ROLE],
            });
        }
        if current >= 0 {
            self.signals.push(ModelSignal::DataChanged {
                row: current as usize,
                roles: vec![item_role::CHECK_STATE_ROLE],
            });
        }
    }

    pub fn get_title_at(&self, index: usize) -> Option<&VlcPlayerTitle> {
        self.title_list
            .as_ref()
            .and_then(|list| list.get_at(index))
            .map(|arc| arc.as_ref())
    }

    pub fn get_title_arc_at(&self, index: usize) -> Option<Arc<VlcPlayerTitle>> {
        self.title_list
            .as_ref()
            .and_then(|list| list.get_at(index))
            .cloned()
    }

    pub fn reset_titles(&mut self, new_title_list: Option<Arc<VlcPlayerTitleList>>) {
        self.title_list = new_title_list;
        self.current = -1;
        self.count = self
            .title_list
            .as_ref()
            .map_or(0, |list| list.get_count());
        self.signals.push(ModelSignal::ModelReset);
        self.signals.push(ModelSignal::CountChanged);
    }

    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = default_list_role_names();
        roles.insert(item_role::CHECK_STATE_ROLE, "checked");
        roles
    }

    pub fn get_count(&self) -> usize {
        self.count
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }
}

/// Model representing the chapters of an input title.
///
/// Mirrors `ChapterListModel` from `modules/gui/qt/player/input_models.hpp`.
pub struct ChapterListModel {
    player: Option<Arc<dyn VlcPlayerBackend>>,
    title: Option<Arc<VlcPlayerTitle>>,
    current: isize,
    signals: Vec<ModelSignal>,
}

impl ChapterListModel {
    pub fn new(player: Option<Arc<dyn VlcPlayerBackend>>) -> Self {
        Self {
            player,
            title: None,
            current: -1,
            signals: Vec::new(),
        }
    }

    pub fn flags(&self, _index: ModelIndex) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    pub fn row_count(&self, _parent: ModelIndex) -> usize {
        self.get_count()
    }

    pub fn data(&self, index: ModelIndex, role: i32) -> ModelVariant {
        if index.row < 0 {
            return ModelVariant::Invalid;
        }
        let row = index.row as usize;
        let Some(title) = &self.title else {
            return ModelVariant::Invalid;
        };
        let Some(chapter) = title.chapters.get(row) else {
            return ModelVariant::Invalid;
        };

        if role == item_role::DISPLAY_ROLE {
            ModelVariant::String(chapter.name.clone())
        } else if role == item_role::CHECK_STATE_ROLE {
            ModelVariant::Bool(index.row == self.current)
        } else if role == ChapterListRoles::TimeRole.as_raw() {
            ModelVariant::Tick(chapter.time)
        } else if role == ChapterListRoles::StartPositionRole.as_raw() && title.length != 0 {
            ModelVariant::Float(chapter.time as f32 / title.length as f32)
        } else if role == ChapterListRoles::EndPositionRole.as_raw() && title.length != 0 {
            if row + 1 == title.chapters.len() {
                ModelVariant::Float(1.0)
            } else {
                ModelVariant::Float(title.chapters[row + 1].time as f32 / title.length as f32)
            }
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: ModelIndex, value: &ModelVariant, role: i32) -> bool {
        if index.row < 0 {
            return false;
        }
        let row = index.row as usize;
        let Some(title) = &self.title else {
            return false;
        };
        if row >= title.chapters.len() || role != item_role::CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.to_bool() else {
            return false;
        };
        if select {
            if let Some(player) = &self.player {
                player.select_chapter(title, row);
            }
        }
        true
    }

    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::new();
        roles.insert(item_role::DISPLAY_ROLE, "display");
        roles.insert(item_role::CHECK_STATE_ROLE, "checked");
        roles.insert(ChapterListRoles::TimeRole.as_raw(), "time");
        roles.insert(ChapterListRoles::StartPositionRole.as_raw(), "startPosition");
        roles.insert(ChapterListRoles::EndPositionRole.as_raw(), "endPosition");
        roles
    }

    pub fn set_current(&mut self, current: isize) {
        let count = self.get_count();
        if count == 0 || self.current == current {
            return;
        }
        let old_current = self.current;
        self.current = current;
        if old_current >= 0 {
            self.signals.push(ModelSignal::DataChanged {
                row: old_current as usize,
                roles: vec![item_role::CHECK_STATE_ROLE],
            });
        }
        if current >= 0 {
            self.signals.push(ModelSignal::DataChanged {
                row: current as usize,
                roles: vec![item_role::CHECK_STATE_ROLE],
            });
        }
    }

    pub fn reset_title(&mut self, new_title: Option<Arc<VlcPlayerTitle>>) {
        self.title = new_title;
        self.current = -1;
        self.signals.push(ModelSignal::ModelReset);
        self.signals.push(ModelSignal::CountChanged);
    }

    pub fn get_count(&self) -> usize {
        self.title.as_ref().map_or(0, |t| t.chapters.len())
    }

    pub fn select_chapter(&mut self, index: isize) {
        let Some(title) = &self.title else {
            return;
        };
        if index < 0 || (index as usize) >= title.chapters.len() {
            return;
        }
        if let Some(player) = &self.player {
            player.select_chapter(title, index as usize);
        }
    }

    pub fn get_closest_chapter_from_pos(&self, pos: f32, threshold: f32) -> i32 {
        let Some(title) = &self.title else {
            return -1;
        };
        if title.length == 0 || !pos.is_finite() || !threshold.is_finite() {
            return -1;
        }

        let pos_time = (pos * title.length as f32) as VlcTick;
        let mut closest_time = VLC_TICK_INVALID;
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

        if closest_time == VLC_TICK_INVALID {
            return -1;
        }

        let chapter_pos = closest_time as f32 / title.length as f32;
        if (chapter_pos - pos).abs() < threshold {
            chapter_index
        } else {
            -1
        }
    }

    pub fn get_name_at_position(&self, pos: f32) -> String {
        let Some(title) = &self.title else {
            return String::new();
        };
        if title.chapters.is_empty() {
            return String::new();
        }
        let pos_time = (pos * title.length as f32) as VlcTick;
        let mut prev_chapter_index = 0usize;
        let last_index = title.chapters.len() - 1;

        for (i, chapter) in title.chapters.iter().enumerate() {
            if chapter.time > pos_time {
                return title.chapters[prev_chapter_index].name.clone();
            } else if i == last_index {
                return chapter.name.clone();
            }
            prev_chapter_index = i;
        }
        String::new()
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }
}

/// Entry data stored inside [`ProgramListModel`] (`ProgramListModel::Data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProgramData {
    pub title: String,
    pub id: i32,
    pub selected: bool,
    pub scrambled: bool,
}

impl ProgramData {
    pub fn new(program: &VlcPlayerProgram) -> Self {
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

/// Model representing the programs (MPEG-TS / DVB services) of an input.
///
/// Mirrors `ProgramListModel` from `modules/gui/qt/player/input_models.hpp`.
pub struct ProgramListModel {
    player: Option<Arc<dyn VlcPlayerBackend>>,
    data: Vec<ProgramData>,
    signals: Vec<ModelSignal>,
}

impl ProgramListModel {
    pub fn new(player: Option<Arc<dyn VlcPlayerBackend>>) -> Self {
        Self {
            player,
            data: Vec::new(),
            signals: Vec::new(),
        }
    }

    pub fn flags(&self, _index: ModelIndex) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    pub fn row_count(&self, _parent: ModelIndex) -> usize {
        self.data.len()
    }

    pub fn data(&self, index: ModelIndex, role: i32) -> ModelVariant {
        if index.row < 0 {
            return ModelVariant::Invalid;
        }
        let row = index.row as usize;
        let Some(item) = self.data.get(row) else {
            return ModelVariant::Invalid;
        };
        if role == item_role::DISPLAY_ROLE {
            ModelVariant::String(item.title.clone())
        } else if role == item_role::CHECK_STATE_ROLE {
            ModelVariant::Bool(item.selected)
        } else {
            ModelVariant::Invalid
        }
    }

    pub fn set_data(&mut self, index: ModelIndex, value: &ModelVariant, role: i32) -> bool {
        if index.row < 0 {
            return false;
        }
        let row = index.row as usize;
        if row >= self.data.len() || role != item_role::CHECK_STATE_ROLE {
            return false;
        }
        let Some(select) = value.to_bool() else {
            return false;
        };
        if select {
            if let Some(player) = &self.player {
                player.select_program(self.data[row].id);
            }
        }
        true
    }

    pub fn update_programs(&mut self, action: VlcPlayerListAction, program: &VlcPlayerProgram) {
        match action {
            VlcPlayerListAction::Added => {
                let pos = self.data.len();
                self.data.push(ProgramData::new(program));
                self.signals.push(ModelSignal::RowsInserted { first: pos, last: pos });
                self.signals.push(ModelSignal::CountChanged);
            }
            VlcPlayerListAction::Removed => {
                let Some(pos) = self.data.iter().position(|t| t.id == program.group_id) else {
                    return;
                };
                self.data.remove(pos);
                self.signals.push(ModelSignal::RowsRemoved { first: pos, last: pos });
                self.signals.push(ModelSignal::CountChanged);
            }
            VlcPlayerListAction::Updated => {
                let Some(pos) = self.data.iter().position(|d| d.id == program.group_id) else {
                    return;
                };
                self.data[pos].update(program);
                self.signals.push(ModelSignal::DataChanged {
                    row: pos,
                    roles: vec![item_role::DISPLAY_ROLE, item_role::CHECK_STATE_ROLE],
                });
            }
        }
    }

    pub fn update_program_selection(&mut self, program_id: i32, selected: bool) {
        let Some(pos) = self.data.iter().position(|p| p.id == program_id) else {
            return;
        };
        self.data[pos].selected = selected;
        self.signals.push(ModelSignal::DataChanged {
            row: pos,
            roles: vec![item_role::CHECK_STATE_ROLE],
        });
    }

    pub fn clear(&mut self) {
        if !self.data.is_empty() {
            let last = self.data.len() - 1;
            self.data.clear();
            self.signals.push(ModelSignal::RowsRemoved { first: 0, last });
        }
    }

    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = default_list_role_names();
        roles.insert(item_role::CHECK_STATE_ROLE, "checked");
        roles
    }

    pub fn get_count(&self) -> usize {
        self.data.len()
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_list_lifecycle_and_multiselect_policy() {
        let backend = Arc::new(RecordingPlayerBackend::new());
        let mut model = TrackListModel::new(Some(backend.clone()));
        assert_eq!(model.get_count(), 0);
        assert!(model.flags(ModelIndex::new(0)).contains(ItemFlags::ITEM_IS_USER_CHECKABLE));

        let es_sub1 = VlcEsId::new(1, EsCategory::Spu);
        let es_sub2 = VlcEsId::new(2, EsCategory::Spu);
        let es_vid = VlcEsId::new(3, EsCategory::Video);

        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: es_sub1.clone(),
                name: "English".into(),
                selected: true,
            },
        );
        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: es_sub2.clone(),
                name: "French".into(),
                selected: true,
            },
        );
        model.update_tracks(
            VlcPlayerListAction::Added,
            &VlcPlayerTrack {
                es_id: es_vid.clone(),
                name: "Video 1".into(),
                selected: false,
            },
        );
        assert_eq!(model.get_count(), 3);
        assert_eq!(
            model.data(ModelIndex::new(0), item_role::DISPLAY_ROLE),
            ModelVariant::String("English".into())
        );

        // Video tracks always use Simultaneous policy, even when multi_select is false.
        assert!(model.set_data(
            ModelIndex::new(2),
            &ModelVariant::Bool(true),
            item_role::CHECK_STATE_ROLE,
        ));
        let cmds = backend.take_commands();
        assert_eq!(
            cmds,
            vec![PlayerCommand::SelectEsId {
                es_id: es_vid.clone(),
                policy: VlcPlayerSelectPolicy::Simultaneous,
            }]
        );

        // Toggling multi_select on then off unselects extra SPU tracks and re-selects the first.
        model.set_multi_select(true);
        model.set_multi_select(false);
        let cmds = backend.take_commands();
        assert_eq!(
            cmds,
            vec![
                PlayerCommand::UnselectEsId { es_id: es_sub2.clone() },
                PlayerCommand::SelectEsId {
                    es_id: es_sub1.clone(),
                    policy: VlcPlayerSelectPolicy::Exclusive,
                },
            ]
        );

        model.update_track_selection(Some(&es_sub2), false);
        assert_eq!(
            model.data(ModelIndex::new(1), item_role::CHECK_STATE_ROLE),
            ModelVariant::Bool(false)
        );
        model.clear();
        assert_eq!(model.get_count(), 0);
    }

    #[test]
    fn title_and_chapter_models_positions_and_selection() {
        let backend = Arc::new(RecordingPlayerBackend::new());
        let mut title_model = TitleListModel::new(Some(backend.clone()));
        let mut chapter_model = ChapterListModel::new(Some(backend.clone()));

        let title = VlcPlayerTitle {
            name: "Main Feature".into(),
            length: vlc_tick_from_sec(100),
            flags: 0,
            chapters: vec![
                VlcPlayerChapter {
                    name: "Intro".into(),
                    time: vlc_tick_from_sec(1),
                },
                VlcPlayerChapter {
                    name: "Act I".into(),
                    time: vlc_tick_from_sec(25),
                },
                VlcPlayerChapter {
                    name: "Finale".into(),
                    time: vlc_tick_from_sec(80),
                },
            ],
        };
        let list = Arc::new(VlcPlayerTitleList::new(vec![title]));
        title_model.reset_titles(Some(list));
        assert_eq!(title_model.get_count(), 1);
        title_model.set_current(0);
        assert_eq!(
            title_model.data(ModelIndex::new(0), item_role::CHECK_STATE_ROLE),
            ModelVariant::Bool(true)
        );

        chapter_model.reset_title(title_model.get_title_arc_at(0));
        assert_eq!(chapter_model.get_count(), 3);
        assert_eq!(chapter_model.get_name_at_position(0.30), "Act I");
        assert_eq!(chapter_model.get_name_at_position(0.95), "Finale");
        assert_eq!(chapter_model.get_closest_chapter_from_pos(0.24, 0.05), 1);
        assert_eq!(chapter_model.get_closest_chapter_from_pos(0.50, 0.02), -1);

        assert_eq!(
            chapter_model.data(
                ModelIndex::new(1),
                ChapterListRoles::StartPositionRole.as_raw(),
            ),
            ModelVariant::Float(0.25)
        );
        assert_eq!(
            chapter_model.data(
                ModelIndex::new(2),
                ChapterListRoles::EndPositionRole.as_raw(),
            ),
            ModelVariant::Float(1.0)
        );

        chapter_model.select_chapter(2);
        assert_eq!(
            backend.take_commands(),
            vec![PlayerCommand::SelectChapter {
                title_name: "Main Feature".into(),
                chapter_index: 2,
            }]
        );
    }

    #[test]
    fn program_list_model_crud_and_role_names() {
        let backend = Arc::new(RecordingPlayerBackend::new());
        let mut model = ProgramListModel::new(Some(backend.clone()));

        let roles = model.role_names();
        assert_eq!(roles.get(&item_role::DISPLAY_ROLE), Some(&"display"));
        assert_eq!(roles.get(&item_role::CHECK_STATE_ROLE), Some(&"checked"));

        model.update_programs(
            VlcPlayerListAction::Added,
            &VlcPlayerProgram {
                group_id: 101,
                name: "Program 1".into(),
                selected: false,
                scrambled: false,
            },
        );
        model.update_programs(
            VlcPlayerListAction::Updated,
            &VlcPlayerProgram {
                group_id: 101,
                name: "Program 1 HD".into(),
                selected: true,
                scrambled: true,
            },
        );
        assert_eq!(
            model.data(ModelIndex::new(0), item_role::DISPLAY_ROLE),
            ModelVariant::String("Program 1 HD".into())
        );

        assert!(model.set_data(
            ModelIndex::new(0),
            &ModelVariant::Bool(true),
            item_role::CHECK_STATE_ROLE,
        ));
        assert_eq!(
            backend.take_commands(),
            vec![PlayerCommand::SelectProgram { program_id: 101 }]
        );

        model.update_program_selection(101, false);
        assert_eq!(
            model.data(ModelIndex::new(0), item_role::CHECK_STATE_ROLE),
            ModelVariant::Bool(false)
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
        assert_eq!(model.get_count(), 0);
    }
}
