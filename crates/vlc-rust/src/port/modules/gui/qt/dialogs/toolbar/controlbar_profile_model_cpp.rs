//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/toolbar/controlbar_profile_model.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/dialogs/toolbar/controlbar_profile_model.cpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements `ControlbarProfileModel` and its supporting self-contained models
//! (`ControlType`, `PlayerIdentifier`, `PlayerControlbarModel`, `ControlbarProfile`,
//! `SettingsStore`, default profile presets, unique profile naming, cloning,
//! linear control list generation, and QSettings-compatible serialization/reload).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Settings key for the selected profile index (`SETTINGS_KEY_SELECTEDPROFILE`).
pub const SETTINGS_KEY_SELECTEDPROFILE: &str = "SelectedProfile";
/// Settings array name for stored profiles (`SETTINGS_ARRAYNAME_PROFILES`).
pub const SETTINGS_ARRAYNAME_PROFILES: &str = "Profiles";
/// Settings key for a profile's display name (`SETTINGS_KEY_NAME`).
pub const SETTINGS_KEY_NAME: &str = "Name";
/// Settings key for a profile's serialized controlbar model (`SETTINGS_KEY_MODEL`).
pub const SETTINGS_KEY_MODEL: &str = "Model";
/// Default settings group name (`metaObject()->className()`).
pub const SETTINGS_GROUP_NAME: &str = "ControlbarProfileModel";

/// Separator between control IDs within an alignment list.
pub const SETTINGS_CONTROL_SEPARATOR: char = ',';
/// Separator between identifier and left/center/right alignment lists.
pub const SETTINGS_CONFIGURATION_SEPARATOR: char = '|';
/// Separator between player identifier configurations inside a profile string.
pub const SETTINGS_PROFILE_SEPARATOR: char = '$';

/// Qt model role IDs mirroring `Qt::DisplayRole` and `ControlbarProfileModel::MODEL_ROLE`.
pub const DISPLAY_ROLE: i32 = 0;
/// `Qt::UserRole` (`0x0100`).
pub const MODEL_ROLE: i32 = 0x0100;

/// Bitflags mirroring `Qt::ItemFlags` returned by `ControlbarProfileModel::flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NO_ITEM_FLAGS: Self = Self(0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_NEVER_HAS_CHILDREN: Self = Self(1 << 7);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Control identifiers mirroring `ControlListModel::ControlType`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ControlType {
    PlayButton = 0,
    StopButton = 1,
    OpenButton = 2,
    PreviousButton = 3,
    NextButton = 4,
    SlowerButton = 5,
    FasterButton = 6,
    FullscreenButton = 7,
    ExtendedButton = 8,
    PlaylistButton = 9,
    SnapshotButton = 10,
    RecordButton = 11,
    AtobButton = 12,
    FrameNextButton = 13,
    SkipBackButton = 14,
    SkipFwButton = 15,
    QuitButton = 16,
    RandomButton = 17,
    LoopButton = 18,
    InfoButton = 19,
    LangButton = 20,
    MenuButton = 21,
    BackButton = 22,
    ChapterPreviousButton = 23,
    ChapterNextButton = 24,
    ButtonMax = 25,
    PlayerSwitchButton = 26,
    ArtworkInfo = 27,
    PlaybackSpeedButton = 28,
    HighResolutionTimeWidget = 29,
    FramePrevButton = 30,
    Reserved0x1f = 0x1F,

    Splitter = 0x20,
    Volume = 0x21,
    TeletextButtons = 0x22,
    AspectRatioCombobox = 0x23,
    DvdMenusButton = 0x24,
    ReverseButton = 0x25,
    BookmarkButton = 0x26,
    RendererButton = 0x27,
    NavigationButtons = 0x28,
    ProgramButton = 0x29,
    NavigationBox = 0x2A,
    VolumeLegacy = 0x2B,
    Reserved0x2c = 0x2C,
    Reserved0x2d = 0x2D,
    Reserved0x2e = 0x2E,
    Reserved0x2f = 0x2F,
    Reserved0x30 = 0x30,
    Reserved0x31 = 0x31,
    Reserved0x32 = 0x32,
    Reserved0x33 = 0x33,
    Reserved0x34 = 0x34,
    Reserved0x35 = 0x35,
    Reserved0x36 = 0x36,
    Reserved0x37 = 0x37,
    Reserved0x38 = 0x38,
    Reserved0x39 = 0x39,
    Reserved0x3a = 0x3A,
    Reserved0x3b = 0x3B,
    Reserved0x3c = 0x3C,
    Reserved0x3d = 0x3D,
    Reserved0x3e = 0x3E,
    Reserved0x3f = 0x3F,

    WidgetSpacer = 0x40,
    WidgetSpacerExtend = 0x41,
    WidgetMax = 0x42,
}

const _: () = assert!(ControlType::Reserved0x1f as i32 == 0x1F);
const _: () = assert!(ControlType::Reserved0x2c as i32 == 0x2C);
const _: () = assert!(ControlType::Reserved0x3f as i32 == 0x3F);

impl ControlType {
    /// Returns the integer discriminant used in serialized profile configurations.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer ID into a known `ControlType`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::PlayButton),
            1 => Some(Self::StopButton),
            2 => Some(Self::OpenButton),
            3 => Some(Self::PreviousButton),
            4 => Some(Self::NextButton),
            5 => Some(Self::SlowerButton),
            6 => Some(Self::FasterButton),
            7 => Some(Self::FullscreenButton),
            8 => Some(Self::ExtendedButton),
            9 => Some(Self::PlaylistButton),
            10 => Some(Self::SnapshotButton),
            11 => Some(Self::RecordButton),
            12 => Some(Self::AtobButton),
            13 => Some(Self::FrameNextButton),
            14 => Some(Self::SkipBackButton),
            15 => Some(Self::SkipFwButton),
            16 => Some(Self::QuitButton),
            17 => Some(Self::RandomButton),
            18 => Some(Self::LoopButton),
            19 => Some(Self::InfoButton),
            20 => Some(Self::LangButton),
            21 => Some(Self::MenuButton),
            22 => Some(Self::BackButton),
            23 => Some(Self::ChapterPreviousButton),
            24 => Some(Self::ChapterNextButton),
            25 => Some(Self::ButtonMax),
            26 => Some(Self::PlayerSwitchButton),
            27 => Some(Self::ArtworkInfo),
            28 => Some(Self::PlaybackSpeedButton),
            29 => Some(Self::HighResolutionTimeWidget),
            30 => Some(Self::FramePrevButton),
            0x1F => Some(Self::Reserved0x1f),
            0x20 => Some(Self::Splitter),
            0x21 => Some(Self::Volume),
            0x22 => Some(Self::TeletextButtons),
            0x23 => Some(Self::AspectRatioCombobox),
            0x24 => Some(Self::DvdMenusButton),
            0x25 => Some(Self::ReverseButton),
            0x26 => Some(Self::BookmarkButton),
            0x27 => Some(Self::RendererButton),
            0x28 => Some(Self::NavigationButtons),
            0x29 => Some(Self::ProgramButton),
            0x2A => Some(Self::NavigationBox),
            0x2B => Some(Self::VolumeLegacy),
            0x2C => Some(Self::Reserved0x2c),
            0x2D => Some(Self::Reserved0x2d),
            0x2E => Some(Self::Reserved0x2e),
            0x2F => Some(Self::Reserved0x2f),
            0x30 => Some(Self::Reserved0x30),
            0x31 => Some(Self::Reserved0x31),
            0x32 => Some(Self::Reserved0x32),
            0x33 => Some(Self::Reserved0x33),
            0x34 => Some(Self::Reserved0x34),
            0x35 => Some(Self::Reserved0x35),
            0x36 => Some(Self::Reserved0x36),
            0x37 => Some(Self::Reserved0x37),
            0x38 => Some(Self::Reserved0x38),
            0x39 => Some(Self::Reserved0x39),
            0x3A => Some(Self::Reserved0x3a),
            0x3B => Some(Self::Reserved0x3b),
            0x3C => Some(Self::Reserved0x3c),
            0x3D => Some(Self::Reserved0x3d),
            0x3E => Some(Self::Reserved0x3e),
            0x3F => Some(Self::Reserved0x3f),
            0x40 => Some(Self::WidgetSpacer),
            0x41 => Some(Self::WidgetSpacerExtend),
            0x42 => Some(Self::WidgetMax),
            _ => None,
        }
    }
}

/// Player identifiers mirroring `PlayerControlbarModel::PlayerIdentifier`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum PlayerIdentifier {
    Videoplayer = 0,
    Audioplayer = 1,
    Miniplayer = 2,
}

impl PlayerIdentifier {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Videoplayer => "Video player",
            Self::Audioplayer => "Audio player",
            Self::Miniplayer => "Mini player",
        }
    }
}

/// Metadata entry returned by `ControlbarProfileModel::available_models()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerIdentifierInfo {
    pub identifier: i32,
    pub name: &'static str,
}

/// Built-in preset styles mirroring `ControlbarProfileModel::Style`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Style {
    EmptyStyle,
    DefaultStyle,
    MinimalistStyle,
    OneLinerStyle,
    SimplestStyle,
    ClassicStyle,
}

/// Configuration for a single player controlbar (left, center, right alignments).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ControlbarConfiguration {
    pub identifier: i32,
    pub data: [Vec<i32>; 3],
}

/// Static preset configuration entry used to define `m_defaults`.
#[derive(Debug, Copy, Clone)]
pub struct DefaultConfigSpec {
    pub identifier: PlayerIdentifier,
    pub left: &'static [ControlType],
    pub center: &'static [ControlType],
    pub right: &'static [ControlType],
}

/// Static default profile definition mirroring `ControlbarProfileModel::Profile`.
#[derive(Debug, Copy, Clone)]
pub struct DefaultProfileSpec {
    pub id: Style,
    pub name: &'static str,
    pub configs: &'static [DefaultConfigSpec],
}

impl DefaultProfileSpec {
    /// Materializes the static preset into owned `ControlbarConfiguration` entries.
    pub fn to_configurations(&self) -> Vec<ControlbarConfiguration> {
        self.configs
            .iter()
            .map(|cfg| ControlbarConfiguration {
                identifier: cfg.identifier.as_i32(),
                data: [
                    cfg.left.iter().map(|c| c.as_i32()).collect(),
                    cfg.center.iter().map(|c| c.as_i32()).collect(),
                    cfg.right.iter().map(|c| c.as_i32()).collect(),
                ],
            })
            .collect()
    }
}

/// Built-in controlbar presets (`ControlbarProfileModel::m_defaults`).
pub const DEFAULT_PROFILES: &[DefaultProfileSpec] = &[
    DefaultProfileSpec {
        id: Style::EmptyStyle,
        name: "Empty Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[],
                center: &[],
                right: &[],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[],
                center: &[],
                right: &[],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[],
                center: &[],
                right: &[],
            },
        ],
    },
    DefaultProfileSpec {
        id: Style::DefaultStyle,
        name: "Default Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[
                    ControlType::LangButton,
                    ControlType::BookmarkButton,
                    ControlType::ExtendedButton,
                    ControlType::NavigationButtons,
                ],
                center: &[
                    ControlType::SkipBackButton,
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::NextButton,
                    ControlType::SkipFwButton,
                ],
                right: &[
                    ControlType::Volume,
                    ControlType::RendererButton,
                    ControlType::FullscreenButton,
                ],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[
                    ControlType::LangButton,
                    ControlType::BookmarkButton,
                    ControlType::ExtendedButton,
                ],
                center: &[
                    ControlType::RandomButton,
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::NextButton,
                    ControlType::LoopButton,
                ],
                right: &[
                    ControlType::Volume,
                    ControlType::RendererButton,
                    ControlType::FullscreenButton,
                ],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[ControlType::ArtworkInfo],
                center: &[
                    ControlType::RandomButton,
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::NextButton,
                    ControlType::LoopButton,
                ],
                right: &[ControlType::Volume, ControlType::PlayerSwitchButton],
            },
        ],
    },
    DefaultProfileSpec {
        id: Style::MinimalistStyle,
        name: "Minimalist Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::RecordButton,
                    ControlType::WidgetSpacer,
                    ControlType::NavigationButtons,
                    ControlType::WidgetSpacer,
                    ControlType::PlaylistButton,
                ],
                center: &[],
                right: &[ControlType::Volume],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::RecordButton,
                    ControlType::WidgetSpacer,
                    ControlType::NavigationButtons,
                    ControlType::WidgetSpacer,
                    ControlType::PlaylistButton,
                ],
                center: &[],
                right: &[ControlType::Volume],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[ControlType::ArtworkInfo],
                center: &[
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                ],
                right: &[],
            },
        ],
    },
    DefaultProfileSpec {
        id: Style::OneLinerStyle,
        name: "One-liner Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::FullscreenButton,
                    ControlType::PlaylistButton,
                    ControlType::ExtendedButton,
                    ControlType::WidgetSpacer,
                    ControlType::RecordButton,
                    ControlType::SnapshotButton,
                    ControlType::AtobButton,
                    ControlType::FrameNextButton,
                ],
                center: &[],
                right: &[ControlType::Volume],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::FullscreenButton,
                    ControlType::PlaylistButton,
                    ControlType::ExtendedButton,
                    ControlType::WidgetSpacer,
                    ControlType::RecordButton,
                    ControlType::SnapshotButton,
                    ControlType::AtobButton,
                    ControlType::FrameNextButton,
                ],
                center: &[],
                right: &[ControlType::Volume],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[ControlType::ArtworkInfo],
                center: &[
                    ControlType::RandomButton,
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::LoopButton,
                ],
                right: &[],
            },
        ],
    },
    DefaultProfileSpec {
        id: Style::SimplestStyle,
        name: "Simplest Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[ControlType::Volume],
                center: &[
                    ControlType::PlayButton,
                    ControlType::NextButton,
                    ControlType::StopButton,
                ],
                right: &[ControlType::FullscreenButton],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[ControlType::Volume],
                center: &[
                    ControlType::PlayButton,
                    ControlType::NextButton,
                    ControlType::StopButton,
                ],
                right: &[ControlType::FullscreenButton],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[ControlType::ArtworkInfo],
                center: &[
                    ControlType::PreviousButton,
                    ControlType::PlayButton,
                    ControlType::NextButton,
                ],
                right: &[],
            },
        ],
    },
    DefaultProfileSpec {
        id: Style::ClassicStyle,
        name: "Classic Style",
        configs: &[
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Videoplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::FullscreenButton,
                    ControlType::ExtendedButton,
                    ControlType::WidgetSpacer,
                    ControlType::PlaylistButton,
                    ControlType::LoopButton,
                    ControlType::RandomButton,
                ],
                center: &[],
                right: &[ControlType::VolumeLegacy],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Audioplayer,
                left: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::FullscreenButton,
                    ControlType::ExtendedButton,
                    ControlType::WidgetSpacer,
                    ControlType::PlaylistButton,
                    ControlType::LoopButton,
                    ControlType::RandomButton,
                ],
                center: &[],
                right: &[ControlType::VolumeLegacy],
            },
            DefaultConfigSpec {
                identifier: PlayerIdentifier::Miniplayer,
                left: &[ControlType::ArtworkInfo],
                center: &[
                    ControlType::PlayButton,
                    ControlType::WidgetSpacer,
                    ControlType::PreviousButton,
                    ControlType::StopButton,
                    ControlType::NextButton,
                    ControlType::WidgetSpacer,
                    ControlType::FullscreenButton,
                    ControlType::ExtendedButton,
                    ControlType::WidgetSpacer,
                    ControlType::PlaylistButton,
                    ControlType::LoopButton,
                    ControlType::RandomButton,
                ],
                right: &[ControlType::VolumeLegacy],
            },
        ],
    },
];

/// Pure-Rust representation of `PlayerControlbarModel` (left, center, right control lists).
#[derive(Debug, Clone, Default)]
pub struct PlayerControlbarModel {
    dirty: bool,
    empty: bool,
    left: Vec<i32>,
    center: Vec<i32>,
    right: Vec<i32>,
}

impl PartialEq for PlayerControlbarModel {
    fn eq(&self, other: &Self) -> bool {
        self.left == other.left && self.center == other.center && self.right == other.right
    }
}

impl Eq for PlayerControlbarModel {}

impl PlayerControlbarModel {
    pub fn new() -> Self {
        Self {
            dirty: false,
            empty: true,
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
        }
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    pub fn empty(&self) -> bool {
        self.empty
    }

    pub fn left(&self) -> &[i32] {
        &self.left
    }

    pub fn center(&self) -> &[i32] {
        &self.center
    }

    pub fn right(&self) -> &[i32] {
        &self.right
    }

    pub fn serialize_models(&self) -> [Vec<i32>; 3] {
        [self.left.clone(), self.center.clone(), self.right.clone()]
    }

    pub fn load_models(&mut self, array: &[Vec<i32>; 3]) {
        self.left = array[0].clone();
        self.center = array[1].clone();
        self.right = array[2].clone();
        self.empty = self.left.is_empty() && self.center.is_empty() && self.right.is_empty();
        self.dirty = true;
    }
}

/// Pure-Rust representation of `ControlbarProfile`.
#[derive(Debug, Clone)]
pub struct ControlbarProfile {
    name: String,
    dirty_count: usize,
    pause_control_list_generation: bool,
    models: BTreeMap<i32, PlayerControlbarModel>,
    linear_control_list: Vec<i32>,
}

impl Default for ControlbarProfile {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for ControlbarProfile {
    /// Mirrors `ControlbarProfile::operator==` (deep comparison of `m_models`).
    fn eq(&self, other: &Self) -> bool {
        self.models == other.models
    }
}

impl Eq for ControlbarProfile {}

impl ControlbarProfile {
    pub fn new() -> Self {
        Self {
            name: String::from("N/A"),
            dirty_count: 0,
            pause_control_list_generation: false,
            models: BTreeMap::new(),
            linear_control_list: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        let name = name.into();
        if self.name != name {
            self.name = name;
        }
    }

    pub fn dirty(&self) -> bool {
        self.dirty_count > 0
    }

    pub fn reset_dirty(&mut self) {
        if !self.dirty() {
            return;
        }
        for model in self.models.values_mut() {
            model.set_dirty(false);
        }
        self.dirty_count = 0;
    }

    pub fn new_model(&mut self, identifier: i32) -> Option<&mut PlayerControlbarModel> {
        if self.models.contains_key(&identifier) {
            return None;
        }
        self.models.insert(identifier, PlayerControlbarModel::new());
        self.models.get_mut(&identifier)
    }

    pub fn get_model(&self, identifier: i32) -> Option<&PlayerControlbarModel> {
        self.models.get(&identifier)
    }

    pub fn delete_model(&mut self, identifier: i32) -> bool {
        let removed = self.models.remove(&identifier);
        if let Some(model) = removed {
            if model.dirty() {
                self.dirty_count = self.dirty_count.saturating_sub(1);
            }
            self.generate_linear_control_list();
            true
        } else {
            false
        }
    }

    pub fn set_model_data(&mut self, identifier: i32, data: &[Vec<i32>; 3]) {
        let was_dirty = self.models.get(&identifier).is_some_and(|m| m.dirty());
        let entry = self.models.entry(identifier).or_default();
        entry.load_models(data);
        if !was_dirty && entry.dirty() {
            self.dirty_count += 1;
        }
        if !self.pause_control_list_generation {
            self.generate_linear_control_list();
        }
    }

    pub fn get_model_data(&self, identifier: i32) -> [Vec<i32>; 3] {
        match self.models.get(&identifier) {
            Some(model) => model.serialize_models(),
            None => [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    pub fn models(&self) -> &BTreeMap<i32, PlayerControlbarModel> {
        &self.models
    }

    pub fn inject_model(&mut self, model_data: &[ControlbarConfiguration]) {
        self.pause_control_list_generation = true;
        for cfg in model_data {
            self.set_model_data(cfg.identifier, &cfg.data);
        }
        self.pause_control_list_generation = false;
        self.generate_linear_control_list();
    }

    pub fn generate_linear_control_list(&mut self) -> &[i32] {
        if self.pause_control_list_generation {
            return &self.linear_control_list;
        }
        self.linear_control_list.clear();
        for model in self.models.values() {
            self.linear_control_list.extend_from_slice(model.left());
            self.linear_control_list.extend_from_slice(model.center());
            self.linear_control_list.extend_from_slice(model.right());
        }
        &self.linear_control_list
    }

    pub fn linear_control_list(&self) -> &[i32] {
        &self.linear_control_list
    }
}

/// Pure-Rust in-memory equivalent of `QSettings` group/array persistence for
/// `ControlbarProfileModel::save` and `ControlbarProfileModel::reload`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SettingsStore {
    values: BTreeMap<String, String>,
    current_group: Option<String>,
    array_prefix: Option<String>,
    array_index: Option<usize>,
    array_size: usize,
}

impl SettingsStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn qualified_key(&self, key: &str) -> String {
        let mut prefix = String::new();
        if let Some(group) = &self.current_group {
            prefix.push_str(group);
            prefix.push('/');
        }
        if let Some(arr) = &self.array_prefix {
            prefix.push_str(arr);
            prefix.push('/');
            if let Some(idx) = self.array_index {
                prefix.push_str(&idx.to_string());
                prefix.push('/');
            }
        }
        prefix.push_str(key);
        prefix
    }

    pub fn begin_group(&mut self, group: &str) {
        self.current_group = Some(group.to_string());
    }

    pub fn end_group(&mut self) {
        self.current_group = None;
    }

    pub fn remove_group_contents(&mut self) {
        let prefix = match &self.current_group {
            Some(g) => format!("{g}/"),
            None => {
                self.values.clear();
                return;
            }
        };
        self.values.retain(|k, _| !k.starts_with(&prefix));
    }

    pub fn set_value(&mut self, key: &str, value: impl Into<String>) {
        let full = self.qualified_key(key);
        self.values.insert(full, value.into());
    }

    pub fn value(&self, key: &str) -> Option<&str> {
        let full = self.qualified_key(key);
        self.values.get(&full).map(String::as_str)
    }

    pub fn begin_write_array(&mut self, prefix: &str) {
        self.array_prefix = Some(prefix.to_string());
        self.array_index = None;
        self.array_size = 0;
    }

    pub fn begin_read_array(&mut self, prefix: &str) -> usize {
        self.array_prefix = Some(prefix.to_string());
        self.array_index = None;
        let size_key = self.qualified_key("size");
        let size = self
            .values
            .get(&size_key)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        self.array_size = size;
        size
    }

    pub fn set_array_index(&mut self, index: usize) {
        self.array_index = Some(index);
        if index + 1 > self.array_size {
            self.array_size = index + 1;
        }
    }

    pub fn end_array(&mut self) {
        if self.array_prefix.is_some() && self.array_index.is_some() || self.array_size > 0 {
            // Persist `size` if we wrote elements into the array.
            let saved_idx = self.array_index.take();
            let size_key = self.qualified_key("size");
            if saved_idx.is_some() || self.values.contains_key(&size_key) {
                self.values.insert(size_key, self.array_size.to_string());
            }
        }
        self.array_prefix = None;
        self.array_index = None;
        self.array_size = 0;
    }
}

/// Value returned by `ControlbarProfileModel::data()`.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileModelData<'a> {
    Name(&'a str),
    Profile(&'a ControlbarProfile),
}

/// Value accepted by `ControlbarProfileModel::set_data()`.
#[derive(Debug, Clone)]
pub enum ProfileModelEdit {
    Name(String),
    Profile(ControlbarProfile),
}

/// Change notifications tracked deterministically by `ControlbarProfileModel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ModelSignals {
    pub count_changed_emits: usize,
    pub selected_profile_changed_emits: usize,
    pub data_changed_rows: Vec<(usize, i32)>,
}

/// Pure-Rust port of `ControlbarProfileModel`.
#[derive(Debug, Clone)]
pub struct ControlbarProfileModel {
    profiles: Vec<ControlbarProfile>,
    selected_profile: i32,
    settings: SettingsStore,
    signals: ModelSignals,
}

impl Default for ControlbarProfileModel {
    fn default() -> Self {
        Self::new(SettingsStore::new())
    }
}

impl ControlbarProfileModel {
    /// Creates a new `ControlbarProfileModel`, performing initial reload from `settings`
    /// or falling back to `insert_defaults()` if reload yields no stored profiles.
    pub fn new(settings: SettingsStore) -> Self {
        let mut model = Self {
            profiles: Vec::new(),
            selected_profile: -1,
            settings,
            signals: ModelSignals::default(),
        };
        if !model.reload() {
            model.insert_defaults();
        }
        model
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut SettingsStore {
        &mut self.settings
    }

    pub fn signals(&self) -> &ModelSignals {
        &self.signals
    }

    /// Inserts all built-in default profiles (excluding `Style::EmptyStyle`) and selects index 0.
    pub fn insert_defaults(&mut self) {
        for spec in DEFAULT_PROFILES {
            if spec.id == Style::EmptyStyle {
                continue;
            }
            if let Some(idx) = self.new_profile_with_name(spec.name) {
                let configs = spec.to_configurations();
                if let Some(profile) = self.profiles.get_mut(idx) {
                    profile.inject_model(&configs);
                    profile.reset_dirty();
                }
            }
        }
        self.set_selected_profile(0);
    }

    /// Generates a unique profile name using the `"<name> (<count>)"` scheme.
    pub fn generate_unique_name(&self, name: &str) -> String {
        let same_name_count = |candidate: &str| -> usize {
            self.profiles.iter().filter(|p| p.name() == candidate).count()
        };

        let mut count = same_name_count(name);
        if count > 0 {
            let mut target = format!("{name} ({count})");
            while same_name_count(&target) >= 1 {
                count += 1;
                target = format!("{name} ({count})");
            }
            target
        } else {
            name.to_string()
        }
    }

    pub fn row_count(&self) -> usize {
        self.profiles.len()
    }

    pub fn data(&self, row: usize, role: i32) -> Option<ProfileModelData<'_>> {
        let profile = self.profiles.get(row)?;
        match role {
            DISPLAY_ROLE => Some(ProfileModelData::Name(profile.name())),
            MODEL_ROLE => Some(ProfileModelData::Profile(profile)),
            _ => None,
        }
    }

    pub fn role_names(&self) -> BTreeMap<i32, &'static str> {
        let mut map = BTreeMap::new();
        map.insert(DISPLAY_ROLE, "name");
        map.insert(MODEL_ROLE, "model");
        map
    }

    pub fn insert_rows(&mut self, row: usize, count: usize) -> bool {
        if count == 0 || row > self.profiles.len() {
            return false;
        }
        for _ in 0..count {
            let mut profile = Self::generate_profile_from_style(Style::EmptyStyle)
                .expect("EmptyStyle is always defined in DEFAULT_PROFILES");
            profile.set_name(format!("Profile {}", self.profiles.len()));
            self.profiles.insert(row, profile);
        }
        self.signals.count_changed_emits += 1;
        true
    }

    pub fn remove_rows(&mut self, row: usize, count: usize) -> bool {
        if count == 0 || row.saturating_add(count) > self.profiles.len() {
            return false;
        }
        self.profiles.drain(row..row + count);
        self.signals.count_changed_emits += 1;
        if self.profiles.is_empty() {
            self.selected_profile = -1;
            self.insert_defaults();
        }
        true
    }

    pub fn set_data(&mut self, row: usize, value: ProfileModelEdit, role: i32) -> bool {
        if row >= self.profiles.len() {
            return false;
        }
        match (role, value) {
            (DISPLAY_ROLE, ProfileModelEdit::Name(new_name)) => {
                if self.profiles[row].name() == new_name {
                    return false;
                }
                self.profiles[row].set_name(new_name);
                self.signals.data_changed_rows.push((row, role));
                true
            }
            (MODEL_ROLE, ProfileModelEdit::Profile(new_profile)) => {
                if self.profiles[row] == new_profile {
                    return false;
                }
                self.profiles[row] = new_profile;
                self.signals.data_changed_rows.push((row, role));
                true
            }
            _ => false,
        }
    }

    pub fn flags(&self, row: Option<usize>) -> ItemFlags {
        match row {
            Some(r) if r < self.profiles.len() => {
                ItemFlags(ItemFlags::ITEM_IS_EDITABLE.0 | ItemFlags::ITEM_NEVER_HAS_CHILDREN.0)
            }
            _ => ItemFlags::NO_ITEM_FLAGS,
        }
    }

    pub fn selected_profile(&self) -> i32 {
        self.selected_profile
    }

    pub fn current_model(&self) -> Option<&ControlbarProfile> {
        self.get_profile(self.selected_profile)
    }

    pub fn current_model_mut(&mut self) -> Option<&mut ControlbarProfile> {
        self.get_profile_mut(self.selected_profile)
    }

    /// Serializes a `ControlbarProfile`'s models into the VLC settings string format:
    /// `$<id>|<left_csv>|<center_csv>|<right_csv>...`.
    pub fn serialize_profile_models(profile: &ControlbarProfile) -> String {
        let mut val = String::new();
        for &identifier in profile.models().keys() {
            let serialized = profile.get_model_data(identifier);
            let join = |list: &[i32]| -> String {
                list.iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(&SETTINGS_CONTROL_SEPARATOR.to_string())
            };

            val.push(SETTINGS_PROFILE_SEPARATOR);
            val.push_str(&identifier.to_string());
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join(&serialized[0]));
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join(&serialized[1]));
            val.push(SETTINGS_CONFIGURATION_SEPARATOR);
            val.push_str(&join(&serialized[2]));
        }
        val
    }

    /// Parses a serialized profile model string into configurations.
    pub fn parse_profile_models(model_value: &str) -> VlcResult<Vec<ControlbarConfiguration>> {
        if model_value.is_empty() {
            return Err(VlcError::InvalidArg("empty profile model value".into()));
        }

        let mut configs = Vec::new();
        for entry in model_value.split(SETTINGS_PROFILE_SEPARATOR) {
            if entry.is_empty() {
                continue;
            }
            let alignments: Vec<&str> = entry.split(SETTINGS_CONFIGURATION_SEPARATOR).collect();
            if alignments.len() != 4 {
                continue;
            }
            let Ok(identifier) = alignments[0].parse::<i32>() else {
                continue;
            };
            if identifier < 0 {
                continue;
            }
            let split_controls = |segment: &str| -> Vec<i32> {
                if segment.is_empty() {
                    return Vec::new();
                }
                segment
                    .split(SETTINGS_CONTROL_SEPARATOR)
                    .filter_map(|tok| tok.parse::<i32>().ok())
                    .collect()
            };
            configs.push(ControlbarConfiguration {
                identifier,
                data: [
                    split_controls(alignments[1]),
                    split_controls(alignments[2]),
                    split_controls(alignments[3]),
                ],
            });
        }
        Ok(configs)
    }

    /// Saves all profiles and the selected profile index to the internal `SettingsStore`.
    pub fn save(&mut self, clear_dirty: bool) {
        self.settings.begin_group(SETTINGS_GROUP_NAME);
        self.settings.remove_group_contents();

        self.settings
            .set_value(SETTINGS_KEY_SELECTEDPROFILE, self.selected_profile.to_string());

        self.settings.begin_write_array(SETTINGS_ARRAYNAME_PROFILES);
        for i in 0..self.profiles.len() {
            self.settings.set_array_index(i);
            let val = Self::serialize_profile_models(&self.profiles[i]);
            if clear_dirty {
                self.profiles[i].reset_dirty();
            }
            let name = self.profiles[i].name().to_string();
            self.settings.set_value(SETTINGS_KEY_NAME, name);
            self.settings.set_value(SETTINGS_KEY_MODEL, val);
        }
        self.settings.end_array();
        self.settings.end_group();
    }

    /// Reloads profiles from the internal `SettingsStore`.
    /// Returns `false` if no profiles are stored.
    pub fn reload(&mut self) -> bool {
        self.settings.begin_group(SETTINGS_GROUP_NAME);
        let size = self.settings.begin_read_array(SETTINGS_ARRAYNAME_PROFILES);

        if size == 0 {
            self.settings.end_array();
            self.settings.end_group();
            return false;
        }

        let mut loaded_profiles = Vec::new();
        for i in 0..size {
            self.settings.set_array_index(i);
            let Some(model_value) = self.settings.value(SETTINGS_KEY_MODEL) else {
                continue;
            };
            if model_value.is_empty() {
                continue;
            }
            let Ok(configs) = Self::parse_profile_models(model_value) else {
                continue;
            };

            let mut profile = ControlbarProfile::new();
            let name = self
                .settings
                .value(SETTINGS_KEY_NAME)
                .unwrap_or("")
                .to_string();
            profile.set_name(name);

            for cfg in configs {
                profile.set_model_data(cfg.identifier, &cfg.data);
                profile.reset_dirty();
            }

            loaded_profiles.push(profile);
        }

        self.settings.end_array();

        self.selected_profile = -1;
        self.profiles = loaded_profiles;
        self.signals.count_changed_emits += 1;

        let selected_idx = self
            .settings
            .value(SETTINGS_KEY_SELECTEDPROFILE)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);

        self.settings.end_group();

        if self.profiles.is_empty() {
            self.insert_defaults();
        } else {
            self.set_selected_profile(selected_idx);
        }

        true
    }

    pub fn set_selected_profile(&mut self, selected_profile: i32) -> bool {
        if self.selected_profile == selected_profile {
            return false;
        }
        if self.get_profile(selected_profile).is_none() {
            return false;
        }
        self.selected_profile = selected_profile;
        if let Some(profile) = self.profiles.get_mut(selected_profile as usize) {
            profile.generate_linear_control_list();
        }
        self.signals.selected_profile_changed_emits += 1;
        true
    }

    /// Checked variant of `set_selected_profile` returning a `VlcResult`.
    pub fn try_set_selected_profile(&mut self, selected_profile: i32) -> VlcResult<()> {
        if self.selected_profile == selected_profile {
            return Ok(());
        }
        if self.get_profile(selected_profile).is_none() {
            return Err(VlcError::NotFound(format!(
                "profile index {selected_profile} out of range"
            )));
        }
        self.set_selected_profile(selected_profile);
        Ok(())
    }

    pub fn find_model(&self, profile: &ControlbarProfile) -> Option<usize> {
        self.profiles.iter().position(|p| p == profile)
    }

    pub fn insert_profile(&mut self, profile: ControlbarProfile, select: bool) {
        self.profiles.push(profile);
        self.signals.count_changed_emits += 1;
        if select {
            let last_idx = (self.profiles.len() - 1) as i32;
            self.set_selected_profile(last_idx);
        }
    }

    pub fn get_profile(&self, index: i32) -> Option<&ControlbarProfile> {
        if index < 0 {
            return None;
        }
        self.profiles.get(index as usize)
    }

    pub fn get_profile_mut(&mut self, index: i32) -> Option<&mut ControlbarProfile> {
        if index < 0 {
            return None;
        }
        self.profiles.get_mut(index as usize)
    }

    /// Creates and appends a new empty profile with a unique name derived from `name`.
    /// Returns `None` if `name` is empty.
    pub fn new_profile_with_name(&mut self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        let unique = self.generate_unique_name(name);
        let idx = self.new_profile();
        if let Some(profile) = self.profiles.get_mut(idx) {
            profile.set_name(unique);
        }
        Some(idx)
    }

    /// Creates and appends a new profile initialized from `Style::EmptyStyle`.
    pub fn new_profile(&mut self) -> usize {
        let profile = Self::generate_profile_from_style(Style::EmptyStyle)
            .expect("EmptyStyle is always defined in DEFAULT_PROFILES");
        self.profiles.push(profile);
        self.signals.count_changed_emits += 1;
        self.profiles.len() - 1
    }

    /// Clones `profile` into this model, assigning a unique name and resetting dirty state.
    pub fn clone_profile(&mut self, profile: &ControlbarProfile) -> Option<usize> {
        let idx = self.new_profile_with_name(profile.name())?;
        let entries: Vec<(i32, [Vec<i32>; 3])> = profile
            .models()
            .keys()
            .map(|&id| (id, profile.get_model_data(id)))
            .collect();
        if let Some(target) = self.profiles.get_mut(idx) {
            for (id, data) in entries {
                target.set_model_data(id, &data);
                target.reset_dirty();
            }
        }
        Some(idx)
    }

    pub fn clone_selected_profile(&mut self, new_profile_name: &str) {
        let Some(current) = self.current_model().cloned() else {
            return;
        };
        let Some(new_idx) = self.clone_profile(&current) else {
            return;
        };
        if !new_profile_name.is_empty() && new_profile_name != current.name() {
            let unique = self.generate_unique_name(new_profile_name);
            if let Some(profile) = self.profiles.get_mut(new_idx) {
                profile.set_name(unique);
            }
        }
    }

    pub fn delete_selected_profile(&mut self) {
        let selected = self.selected_profile;
        if self.get_profile(selected).is_none() {
            return;
        }
        self.selected_profile = -1;
        self.profiles.remove(selected as usize);
        self.signals.count_changed_emits += 1;

        if self.profiles.is_empty() {
            self.insert_defaults();
        }

        if self.get_profile(selected - 1).is_some() {
            self.set_selected_profile(selected - 1);
        } else {
            self.set_selected_profile(selected);
        }
    }

    pub fn generate_profile_from_style(style: Style) -> Option<ControlbarProfile> {
        for spec in DEFAULT_PROFILES {
            if spec.id == style {
                let mut profile = ControlbarProfile::new();
                profile.inject_model(&spec.to_configurations());
                profile.set_name(spec.name);
                profile.reset_dirty();
                return Some(profile);
            }
        }
        None
    }

    pub fn available_models() -> Vec<PlayerIdentifierInfo> {
        vec![
            PlayerIdentifierInfo {
                identifier: PlayerIdentifier::Videoplayer.as_i32(),
                name: PlayerIdentifier::Videoplayer.display_name(),
            },
            PlayerIdentifierInfo {
                identifier: PlayerIdentifier::Audioplayer.as_i32(),
                name: PlayerIdentifier::Audioplayer.display_name(),
            },
            PlayerIdentifierInfo {
                identifier: PlayerIdentifier::Miniplayer.as_i32(),
                name: PlayerIdentifier::Miniplayer.display_name(),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_loaded_and_empty_style_excluded() {
        let model = ControlbarProfileModel::default();
        // 6 presets minus EmptyStyle = 5 default profiles
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.selected_profile(), 0);
        let current = model.current_model().expect("selected profile exists");
        assert_eq!(current.name(), "Default Style");
        assert!(!current.dirty());

        let video_data = current.get_model_data(PlayerIdentifier::Videoplayer.as_i32());
        assert_eq!(
            video_data[0],
            vec![
                ControlType::LangButton.as_i32(),
                ControlType::BookmarkButton.as_i32(),
                ControlType::ExtendedButton.as_i32(),
                ControlType::NavigationButtons.as_i32(),
            ]
        );
        assert_eq!(ControlbarProfileModel::available_models().len(), 3);
    }

    #[test]
    fn unique_name_generation_and_cloning() {
        let mut model = ControlbarProfileModel::default();
        assert_eq!(model.generate_unique_name("Custom"), "Custom");
        assert_eq!(
            model.generate_unique_name("Default Style"),
            "Default Style (1)"
        );

        model.clone_selected_profile("");
        assert_eq!(model.row_count(), 6);
        assert_eq!(
            model.get_profile(5).unwrap().name(),
            "Default Style (1)"
        );
        assert_eq!(
            model.generate_unique_name("Default Style"),
            "Default Style (2)"
        );

        model.clone_selected_profile("Default Style (1)");
        assert_eq!(
            model.get_profile(6).unwrap().name(),
            "Default Style (1) (1)"
        );
    }

    #[test]
    fn save_and_reload_roundtrip_preserves_profiles_and_selection() {
        let mut model = ControlbarProfileModel::default();
        assert!(model.set_selected_profile(2)); // One-liner Style
        model.save(true);

        let saved_settings = model.settings().clone();
        let reloaded = ControlbarProfileModel::new(saved_settings);

        assert_eq!(reloaded.row_count(), 5);
        assert_eq!(reloaded.selected_profile(), 2);
        assert_eq!(reloaded.current_model().unwrap().name(), "One-liner Style");
        assert_eq!(
            reloaded.find_model(model.current_model().unwrap()),
            Some(2)
        );
        assert!(!reloaded.current_model().unwrap().dirty());
    }

    #[test]
    fn delete_all_profiles_reinserts_defaults_and_linear_controls() {
        let mut model = ControlbarProfileModel::default();
        while model.row_count() > 1 {
            model.delete_selected_profile();
        }
        // Deleting the last remaining profile triggers automatic reinsertion of defaults.
        model.delete_selected_profile();
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.selected_profile(), 0);
        assert!(!model.current_model().unwrap().linear_control_list().is_empty());
        assert!(model.try_set_selected_profile(99).is_err());
    }
}
