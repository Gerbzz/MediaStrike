//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/expert_model.cpp`
//! (and its companion header `modules/gui/qt/dialogs/preferences/expert_model.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/preferences/expert_model.cpp`
//! - Copyright (C) 2019-2022 VLC authors and VideoLAN
//! - Authors: Lyndon Brown <jnqnfe@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides the data model (`ExpertPrefsTableModel`) and row items
//! (`ExpertPrefsTableItem`) backing VLC's detailed expert preferences overview.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;

/// Number of columns exposed by [`ExpertPrefsTableModel`].
pub const COLUMN_COUNT: usize = 4;

// Configuration hint types (`include/vlc_plugin.h`).
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

// Configuration item types (`include/vlc_plugin.h`).
pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// Reduce a specific `CONFIG_ITEM_*` type code to its base class (`CONFIG_CLASS`).
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Return `true` when `item_type` is an actual option rather than a hint (`CONFIG_ITEM`).
pub const fn config_is_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Configuration subcategory (`enum vlc_config_subcat` from `include/vlc_plugin.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcConfigSubcat {
    Hidden = -1,
    #[default]
    Unknown = 0,
    InterfaceGeneral = 101,
    InterfaceMain = 102,
    InterfaceControl = 103,
    InterfaceHotkeys = 104,
    AudioGeneral = 201,
    AudioAout = 202,
    AudioAfilter = 203,
    AudioVisual = 204,
    AudioResampler = 206,
    VideoGeneral = 301,
    VideoVout = 302,
    VideoVfilter = 303,
    VideoSubpic = 305,
    VideoSplitter = 306,
    InputGeneral = 401,
    InputAccess = 402,
    InputDemux = 403,
    InputVcodec = 404,
    InputAcodec = 405,
    InputScodec = 406,
    InputStreamFilter = 407,
    SoutGeneral = 501,
    SoutStream = 502,
    SoutMux = 503,
    SoutAco = 504,
    SoutPacketizer = 505,
    SoutVod = 507,
    SoutRenderer = 508,
    AdvancedMisc = 602,
    AdvancedNetwork = 603,
    PlaylistGeneral = 701,
    PlaylistSd = 702,
    PlaylistExport = 703,
}

impl VlcConfigSubcat {
    /// Convert a raw integer subcategory value to [`VlcConfigSubcat`].
    pub const fn from_i64(value: i64) -> Self {
        match value {
            -1 => Self::Hidden,
            101 => Self::InterfaceGeneral,
            102 => Self::InterfaceMain,
            103 => Self::InterfaceControl,
            104 => Self::InterfaceHotkeys,
            201 => Self::AudioGeneral,
            202 => Self::AudioAout,
            203 => Self::AudioAfilter,
            204 => Self::AudioVisual,
            206 => Self::AudioResampler,
            301 => Self::VideoGeneral,
            302 => Self::VideoVout,
            303 => Self::VideoVfilter,
            305 => Self::VideoSubpic,
            306 => Self::VideoSplitter,
            401 => Self::InputGeneral,
            402 => Self::InputAccess,
            403 => Self::InputDemux,
            404 => Self::InputVcodec,
            405 => Self::InputAcodec,
            406 => Self::InputScodec,
            407 => Self::InputStreamFilter,
            501 => Self::SoutGeneral,
            502 => Self::SoutStream,
            503 => Self::SoutMux,
            504 => Self::SoutAco,
            505 => Self::SoutPacketizer,
            507 => Self::SoutVod,
            508 => Self::SoutRenderer,
            602 => Self::AdvancedMisc,
            603 => Self::AdvancedNetwork,
            701 => Self::PlaylistGeneral,
            702 => Self::PlaylistSd,
            703 => Self::PlaylistExport,
            _ => Self::Unknown,
        }
    }
}

/// Option value union (`module_value_t` from `include/vlc_configuration.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleValue {
    String(Option<String>),
    Int(i64),
    Float(f32),
}

impl Default for ModuleValue {
    fn default() -> Self {
        Self::Int(0)
    }
}

impl ModuleValue {
    /// Extract integer value if this variant is [`ModuleValue::Int`].
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Extract float value if this variant is [`ModuleValue::Float`].
    pub fn as_float(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }

    /// Extract string slice if this variant is [`ModuleValue::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(Some(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Configuration item metadata (`module_config_t` from `include/vlc_configuration.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_type: Option<String>,
    pub psz_name: String,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,
    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,
}

impl ModuleConfig {
    /// Construct a new configuration item with default min/max bounds.
    pub fn new(
        i_type: u8,
        psz_name: impl Into<String>,
        psz_text: Option<String>,
        psz_longtext: Option<String>,
        value: ModuleValue,
        orig: ModuleValue,
    ) -> Self {
        Self {
            i_type,
            psz_type: None,
            psz_name: psz_name.into(),
            psz_text,
            psz_longtext,
            value,
            orig,
            min: ModuleValue::Int(0),
            max: ModuleValue::Int(0),
        }
    }

    /// Construct a subcategory marker item (`CONFIG_SUBCATEGORY`).
    pub fn subcategory(subcat: VlcConfigSubcat) -> Self {
        Self {
            i_type: CONFIG_SUBCATEGORY,
            psz_type: None,
            psz_name: String::new(),
            psz_text: None,
            psz_longtext: None,
            value: ModuleValue::Int(subcat as i64),
            orig: ModuleValue::Int(subcat as i64),
            min: ModuleValue::Int(0),
            max: ModuleValue::Int(0),
        }
    }
}

/// Module descriptor input used to populate [`ExpertPrefsTableModel`].
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub object_name: String,
    pub pretty_name: String,
    pub is_core: bool,
    pub configs: Vec<ModuleConfig>,
}

/// Persistence backend mirroring VLC's `config_PutInt`, `config_PutFloat`, and `config_PutPsz`.
pub trait ConfigBackend {
    fn put_int(&mut self, name: &str, val: i64);
    fn put_float(&mut self, name: &str, val: f32);
    fn put_psz(&mut self, name: &str, val: Option<&str>);
}

/// Simple in-memory [`ConfigBackend`] suitable for testing and standalone embedding.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InMemoryConfigStore {
    pub ints: HashMap<String, i64>,
    pub floats: HashMap<String, f32>,
    pub strings: HashMap<String, Option<String>>,
}

impl ConfigBackend for InMemoryConfigStore {
    fn put_int(&mut self, name: &str, val: i64) {
        self.ints.insert(name.to_owned(), val);
    }

    fn put_float(&mut self, name: &str, val: f32) {
        self.floats.insert(name.to_owned(), val);
    }

    fn put_psz(&mut self, name: &str, val: Option<&str>) {
        self.strings
            .insert(name.to_owned(), val.map(ToOwned::to_owned));
    }
}

fn format_hex_i64(val: i64, uppercase: bool) -> String {
    if val < 0 {
        let abs = val.unsigned_abs();
        if uppercase {
            format!("-{abs:X}")
        } else {
            format!("-{abs:x}")
        }
    } else if uppercase {
        format!("{val:X}")
    } else {
        format!("{val:x}")
    }
}

/// Single row in the expert preferences table (`ExpertPrefsTableItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertPrefsTableItem {
    name: String,
    displayed_value: String,
    title: String,
    description: Option<String>,
    cfg_item: ModuleConfig,
    matches_default: bool,
}

impl ExpertPrefsTableItem {
    /// Construct a table item from a [`ModuleConfig`] and its owning module metadata.
    pub fn new(
        config: ModuleConfig,
        mod_name: &str,
        mod_name_pretty: &str,
        is_core: bool,
    ) -> VlcResult<Self> {
        // Dot-prefix module name to option name, stripping a redundant `<mod_name>-` prefix
        // on non-core modules and normalizing underscores to hyphens.
        let option_name = if !is_core {
            config
                .psz_name
                .strip_prefix(mod_name)
                .and_then(|rest| rest.strip_prefix('-'))
                .unwrap_or(config.psz_name.as_str())
        } else {
            config.psz_name.as_str()
        };
        let name = format!("{mod_name}.{option_name}").replace('_', "-");

        let title = format!(
            "{mod_name_pretty} :: {}",
            config.psz_text.as_deref().unwrap_or("")
        );

        let mut item = Self {
            name,
            displayed_value: String::new(),
            title,
            description: None,
            cfg_item: config,
            matches_default: false,
        };
        item.update_matches_default()?;
        item.update_value_display_string();
        Ok(item)
    }

    pub fn get_type(&self) -> u8 {
        self.cfg_item.i_type
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_displayed_value(&self) -> &str {
        &self.displayed_value
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Lazily resolve and cache the option's description (`psz_longtext`, falling back to `psz_text`).
    pub fn get_description(&mut self) -> &str {
        if self.description.is_none() {
            let text = if let Some(ref longtext) = self.cfg_item.psz_longtext {
                longtext.clone()
            } else if let Some(ref shorttext) = self.cfg_item.psz_text {
                shorttext.clone()
            } else {
                String::new()
            };
            self.description = Some(text);
        }
        self.description.as_deref().unwrap_or("")
    }

    pub fn get_config(&self) -> &ModuleConfig {
        &self.cfg_item
    }

    pub fn get_config_mut(&mut self) -> &mut ModuleConfig {
        &mut self.cfg_item
    }

    pub fn matches_default(&self) -> bool {
        self.matches_default
    }

    /// Recompute whether the item's local value equals its compile-time default.
    pub fn update_matches_default(&mut self) -> VlcResult<()> {
        self.matches_default = match config_class(self.get_type()) {
            CONFIG_ITEM_FLOAT => {
                let curr = self.cfg_item.value.as_float().ok_or(VlcError::BadVar)?;
                let orig = self.cfg_item.orig.as_float().ok_or(VlcError::BadVar)?;
                curr == orig
            }
            CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER => {
                let curr = self.cfg_item.value.as_int().ok_or(VlcError::BadVar)?;
                let orig = self.cfg_item.orig.as_int().ok_or(VlcError::BadVar)?;
                curr == orig
            }
            CONFIG_ITEM_STRING => {
                let orig = self.cfg_item.orig.as_str().unwrap_or("");
                let curr = self.cfg_item.value.as_str().unwrap_or("");
                orig == curr
            }
            _ => return Err(VlcError::BadVar),
        };
        Ok(())
    }

    /// Update `displayed_value` from `cfg_item.value` (no-op for booleans, handled at model level).
    pub fn update_value_display_string(&mut self) {
        match config_class(self.get_type()) {
            CONFIG_ITEM_BOOL => {
                // Set at the model level to reuse cached translation lookup.
            }
            CONFIG_ITEM_FLOAT => {
                if let Some(f) = self.cfg_item.value.as_float() {
                    self.displayed_value = format!("{f}");
                }
            }
            CONFIG_ITEM_INTEGER => {
                if let Some(i) = self.cfg_item.value.as_int() {
                    if self.cfg_item.i_type == CONFIG_ITEM_RGB {
                        self.displayed_value = format!("0x{}", format_hex_i64(i, true));
                    } else {
                        self.displayed_value = format!("{i}");
                    }
                }
            }
            CONFIG_ITEM_STRING => {
                let s = self.cfg_item.value.as_str().unwrap_or("");
                if self.cfg_item.i_type != CONFIG_ITEM_PASSWORD {
                    self.displayed_value = s.to_owned();
                } else if !s.is_empty() {
                    self.displayed_value = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}".to_owned();
                } else {
                    self.displayed_value.clear();
                }
            }
            _ => {}
        }
    }

    /// Search helper matching against the entry name and displayed value.
    pub fn contains(&self, text: &str, case_sensitive: bool) -> bool {
        if case_sensitive {
            self.name.contains(text) || self.displayed_value.contains(text)
        } else {
            let needle = text.to_lowercase();
            self.name.to_lowercase().contains(&needle)
                || self.displayed_value.to_lowercase().contains(&needle)
        }
    }

    fn set_to_default(&mut self) {
        self.cfg_item.value = self.cfg_item.orig.clone();
        self.matches_default = true;
        self.update_value_display_string();
    }

    fn toggle_boolean(&mut self) -> VlcResult<()> {
        if config_class(self.get_type()) != CONFIG_ITEM_BOOL {
            return Err(VlcError::BadVar);
        }
        let curr = self.cfg_item.value.as_int().ok_or(VlcError::BadVar)?;
        self.cfg_item.value = ModuleValue::Int(if curr == 0 { 1 } else { 0 });
        self.update_matches_default()
    }
}

/// Column identifiers matching `ExpertPrefsTableModel::ItemField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum ItemField {
    NameField = 0,
    StateField = 1,
    TypeField = 2,
    ValueField = 3,
}

impl ItemField {
    pub const fn from_usize(col: usize) -> Option<Self> {
        match col {
            0 => Some(Self::NameField),
            1 => Some(Self::StateField),
            2 => Some(Self::TypeField),
            3 => Some(Self::ValueField),
            _ => None,
        }
    }
}

/// Data roles matching Qt's `Qt::ItemDataRole` and `ExpertPrefsTableModel::DataRoles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DataRole {
    DisplayRole,
    FontRole,
    TypeClassRole,
    CopyValueRole,
}

/// Header orientation matching `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Typed cell value returned by [`ExpertPrefsTableModel::data`] and [`ExpertPrefsTableModel::header_data`].
#[derive(Debug, Clone, PartialEq)]
pub enum ModelVariant {
    Empty,
    String(String),
    Int(i64),
    Font { bold: bool },
}

/// Table model exposing all non-hidden, non-hotkey VLC configuration options sorted by dotted name.
#[derive(Debug, Clone)]
pub struct ExpertPrefsTableModel {
    items: Vec<ExpertPrefsTableItem>,
    updated_rows: Vec<usize>,
    // Cached translations of common text.
    state_same_text: String,
    state_different_text: String,
    true_text: String,
    false_text: String,
    type_boolean_text: String,
    type_float_text: String,
    type_integer_text: String,
    type_color_text: String,
    type_string_text: String,
    type_password_text: String,
    type_module_text: String,
    type_module_list_text: String,
    type_file_text: String,
    type_directory_text: String,
    type_font_text: String,
    type_unknown_text: String,
}

impl ExpertPrefsTableModel {
    /// Build a sorted [`ExpertPrefsTableModel`] from a slice of module descriptors.
    pub fn new(modules: &[ModuleDescriptor]) -> VlcResult<Self> {
        let mut model = Self {
            items: Vec::with_capacity(1400),
            updated_rows: Vec::new(),
            state_same_text: "default".to_owned(),
            state_different_text: "modified".to_owned(),
            true_text: "true".to_owned(),
            false_text: "false".to_owned(),
            type_boolean_text: "boolean".to_owned(),
            type_float_text: "float".to_owned(),
            type_integer_text: "integer".to_owned(),
            type_color_text: "color".to_owned(),
            type_string_text: "string".to_owned(),
            type_password_text: "password".to_owned(),
            type_module_text: "module".to_owned(),
            type_module_list_text: "module-list".to_owned(),
            type_file_text: "file".to_owned(),
            type_directory_text: "directory".to_owned(),
            type_font_text: "font".to_owned(),
            type_unknown_text: "unknown".to_owned(),
        };

        for module in modules {
            if module.configs.is_empty() {
                continue;
            }
            let mod_name_pretty = if module.is_core {
                "Core"
            } else {
                module.pretty_name.as_str()
            };

            let mut subcat = VlcConfigSubcat::Unknown;

            for cfg in &module.configs {
                if cfg.i_type == CONFIG_SUBCATEGORY {
                    subcat = VlcConfigSubcat::from_i64(cfg.value.as_int().unwrap_or(0));
                    continue;
                }
                if subcat == VlcConfigSubcat::Unknown || subcat == VlcConfigSubcat::Hidden {
                    continue;
                }
                // Exclude hotkey items in favour of the dedicated hotkey editor.
                if cfg.i_type == CONFIG_ITEM_KEY {
                    continue;
                }
                if config_is_item(cfg.i_type) {
                    let mut item = ExpertPrefsTableItem::new(
                        cfg.clone(),
                        &module.object_name,
                        mod_name_pretty,
                        module.is_core,
                    )?;

                    if config_class(cfg.i_type) == CONFIG_ITEM_BOOL {
                        let is_false = cfg.value.as_int().unwrap_or(0) == 0;
                        item.displayed_value = if is_false {
                            model.false_text.clone()
                        } else {
                            model.true_text.clone()
                        };
                    }

                    // Sorted list insertion by item name.
                    let insert_index = model
                        .items
                        .iter()
                        .position(|existing| item.name < existing.name)
                        .unwrap_or(model.items.len());
                    model.items.insert(insert_index, item);
                }
            }
        }

        Ok(model)
    }

    pub fn item_at(&self, row: usize) -> Option<&ExpertPrefsTableItem> {
        self.items.get(row)
    }

    pub fn item_at_mut(&mut self, row: usize) -> Option<&mut ExpertPrefsTableItem> {
        self.items.get_mut(row)
    }

    pub fn header_data(
        &self,
        section: usize,
        orientation: Orientation,
        role: DataRole,
    ) -> ModelVariant {
        if orientation == Orientation::Horizontal && role == DataRole::DisplayRole {
            return match ItemField::from_usize(section) {
                Some(ItemField::NameField) => ModelVariant::String("Option".to_owned()),
                Some(ItemField::StateField) => ModelVariant::String("Status".to_owned()),
                Some(ItemField::TypeField) => ModelVariant::String("Type".to_owned()),
                Some(ItemField::ValueField) => ModelVariant::String("Value".to_owned()),
                None => ModelVariant::Empty,
            };
        }
        ModelVariant::Empty
    }

    pub fn row_count(&self, has_valid_parent: bool) -> usize {
        if has_valid_parent {
            0
        } else {
            self.items.len()
        }
    }

    pub fn column_count(&self, has_valid_parent: bool) -> usize {
        if has_valid_parent { 0 } else { COLUMN_COUNT }
    }

    pub fn data(&self, row: usize, column: usize, role: DataRole) -> ModelVariant {
        let Some(item) = self.items.get(row) else {
            return ModelVariant::Empty;
        };
        match role {
            DataRole::DisplayRole => match ItemField::from_usize(column) {
                Some(ItemField::NameField) => ModelVariant::String(item.name.clone()),
                Some(ItemField::ValueField) => ModelVariant::String(item.displayed_value.clone()),
                Some(ItemField::StateField) => ModelVariant::String(if item.matches_default {
                    self.state_same_text.clone()
                } else {
                    self.state_different_text.clone()
                }),
                Some(ItemField::TypeField) => {
                    let type_label = match item.cfg_item.i_type {
                        CONFIG_ITEM_BOOL => &self.type_boolean_text,
                        CONFIG_ITEM_FLOAT => &self.type_float_text,
                        CONFIG_ITEM_INTEGER => &self.type_integer_text,
                        CONFIG_ITEM_RGB => &self.type_color_text,
                        CONFIG_ITEM_STRING => &self.type_string_text,
                        CONFIG_ITEM_PASSWORD => &self.type_password_text,
                        CONFIG_ITEM_MODULE_CAT | CONFIG_ITEM_MODULE => &self.type_module_text,
                        CONFIG_ITEM_MODULE_LIST_CAT | CONFIG_ITEM_MODULE_LIST => {
                            &self.type_module_list_text
                        }
                        CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => &self.type_file_text,
                        CONFIG_ITEM_DIRECTORY => &self.type_directory_text,
                        CONFIG_ITEM_FONT => &self.type_font_text,
                        _ => &self.type_unknown_text,
                    };
                    ModelVariant::String(type_label.clone())
                }
                None => ModelVariant::Empty,
            },
            DataRole::FontRole => ModelVariant::Font {
                bold: !item.matches_default,
            },
            DataRole::TypeClassRole => ModelVariant::Int(i64::from(config_class(item.get_type()))),
            DataRole::CopyValueRole => match config_class(item.get_type()) {
                CONFIG_ITEM_BOOL => {
                    // Note: no translation wanted here.
                    let is_false = item.cfg_item.value.as_int().unwrap_or(0) == 0;
                    ModelVariant::String(if is_false { "false" } else { "true" }.to_owned())
                }
                CONFIG_ITEM_FLOAT => match item.cfg_item.value.as_float() {
                    Some(f) => ModelVariant::String(format!("{f}")),
                    None => ModelVariant::Empty,
                },
                CONFIG_ITEM_INTEGER => match item.cfg_item.value.as_int() {
                    Some(i) => {
                        if item.get_type() == CONFIG_ITEM_RGB {
                            ModelVariant::String(format!("#{}", format_hex_i64(i, false)))
                        } else {
                            ModelVariant::String(format!("{i}"))
                        }
                    }
                    None => ModelVariant::Empty,
                },
                CONFIG_ITEM_STRING => {
                    ModelVariant::String(item.cfg_item.value.as_str().unwrap_or("").to_owned())
                }
                _ => ModelVariant::Empty,
            },
        }
    }

    /// Toggle a boolean option at `row` and update its cached display text.
    pub fn toggle_boolean(&mut self, row: usize) -> VlcResult<()> {
        let false_text = self.false_text.clone();
        let true_text = self.true_text.clone();
        let item = self
            .items
            .get_mut(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        item.toggle_boolean()?;
        let is_false = item.cfg_item.value.as_int().unwrap_or(0) == 0;
        item.displayed_value = if is_false { false_text } else { true_text };
        self.notify_updated_row(row);
        Ok(())
    }

    /// Reset the item at `row` to its default value.
    pub fn set_item_to_default(&mut self, row: usize) -> VlcResult<()> {
        let false_text = self.false_text.clone();
        let true_text = self.true_text.clone();
        let item = self
            .items
            .get_mut(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        item.set_to_default();
        if config_class(item.cfg_item.i_type) == CONFIG_ITEM_BOOL {
            let is_false = item.cfg_item.value.as_int().unwrap_or(0) == 0;
            item.displayed_value = if is_false { false_text } else { true_text };
        }
        self.notify_updated_row(row);
        Ok(())
    }

    /// Record a row-updated notification (equivalent to `emit dataChanged(...)`).
    pub fn notify_updated_row(&mut self, row: usize) {
        self.updated_rows.push(row);
    }

    /// Drain pending row-updated notifications.
    pub fn take_updated_rows(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.updated_rows)
    }

    /// Persist all local option values back into `backend`.
    pub fn submit(&self, backend: &mut dyn ConfigBackend) -> VlcResult<()> {
        for item in &self.items {
            match config_class(item.get_type()) {
                CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER => {
                    let val = item.cfg_item.value.as_int().ok_or(VlcError::BadVar)?;
                    backend.put_int(&item.cfg_item.psz_name, val);
                }
                CONFIG_ITEM_FLOAT => {
                    let val = item.cfg_item.value.as_float().ok_or(VlcError::BadVar)?;
                    backend.put_float(&item.cfg_item.psz_name, val);
                }
                CONFIG_ITEM_STRING => {
                    backend.put_psz(&item.cfg_item.psz_name, item.cfg_item.value.as_str());
                }
                _ => return Err(VlcError::BadVar),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_modules() -> Vec<ModuleDescriptor> {
        vec![
            ModuleDescriptor {
                object_name: "core".to_owned(),
                pretty_name: "IgnoredCoreName".to_owned(),
                is_core: true,
                configs: vec![
                    ModuleConfig::subcategory(VlcConfigSubcat::Hidden),
                    ModuleConfig::new(
                        CONFIG_ITEM_INTEGER,
                        "hidden-opt",
                        Some("Hidden".to_owned()),
                        None,
                        ModuleValue::Int(1),
                        ModuleValue::Int(1),
                    ),
                    ModuleConfig::subcategory(VlcConfigSubcat::VideoGeneral),
                    ModuleConfig::new(
                        CONFIG_ITEM_KEY,
                        "key-play-pause",
                        Some("Play/Pause".to_owned()),
                        None,
                        ModuleValue::String(Some("Space".to_owned())),
                        ModuleValue::String(Some("Space".to_owned())),
                    ),
                    ModuleConfig::new(
                        CONFIG_ITEM_BOOL,
                        "fullscreen",
                        Some("Fullscreen video output".to_owned()),
                        Some("Start video in fullscreen".to_owned()),
                        ModuleValue::Int(0),
                        ModuleValue::Int(0),
                    ),
                    ModuleConfig::new(
                        CONFIG_ITEM_RGB,
                        "osd_color",
                        Some("OSD color".to_owned()),
                        None,
                        ModuleValue::Int(0x1A2B3C),
                        ModuleValue::Int(0xFFFFFF),
                    ),
                ],
            },
            ModuleDescriptor {
                object_name: "x264".to_owned(),
                pretty_name: "H.264 encoder".to_owned(),
                is_core: false,
                configs: vec![
                    ModuleConfig::subcategory(VlcConfigSubcat::InputVcodec),
                    ModuleConfig::new(
                        CONFIG_ITEM_PASSWORD,
                        "x264-secret_key",
                        Some("Secret".to_owned()),
                        None,
                        ModuleValue::String(Some("hunter2".to_owned())),
                        ModuleValue::String(None),
                    ),
                    ModuleConfig::new(
                        CONFIG_ITEM_FLOAT,
                        "x264-crf",
                        Some("Quality".to_owned()),
                        None,
                        ModuleValue::Float(23.0),
                        ModuleValue::Float(23.0),
                    ),
                ],
            },
        ]
    }

    #[test]
    fn filters_hidden_and_hotkeys_and_sorts_dotted_names() {
        let mut model = ExpertPrefsTableModel::new(&sample_modules()).expect("model build");
        assert_eq!(model.row_count(false), 4);
        assert_eq!(model.row_count(true), 0);
        assert_eq!(model.column_count(false), 4);
        assert_eq!(model.column_count(true), 0);

        // Sorted alphabetically by normalized dotted name (`_` -> `-`, `mod-` stripped on plugins).
        assert_eq!(
            model.data(0, ItemField::NameField as usize, DataRole::DisplayRole),
            ModelVariant::String("core.fullscreen".to_owned())
        );
        assert_eq!(
            model.data(1, ItemField::NameField as usize, DataRole::DisplayRole),
            ModelVariant::String("core.osd-color".to_owned())
        );
        assert_eq!(
            model.data(2, ItemField::NameField as usize, DataRole::DisplayRole),
            ModelVariant::String("x264.crf".to_owned())
        );
        assert_eq!(
            model.data(3, ItemField::NameField as usize, DataRole::DisplayRole),
            ModelVariant::String("x264.secret-key".to_owned())
        );

        assert_eq!(
            model.item_at_mut(0).unwrap().get_title(),
            "Core :: Fullscreen video output"
        );
        assert_eq!(
            model.item_at_mut(0).unwrap().get_description(),
            "Start video in fullscreen"
        );
    }

    #[test]
    fn display_copy_and_password_masking_match_upstream() {
        let model = ExpertPrefsTableModel::new(&sample_modules()).expect("model build");

        // RGB row (row 1): DisplayRole is `0x1A2B3C`, CopyValueRole is `#1a2b3c`, State is `modified`.
        assert_eq!(
            model.data(1, ItemField::ValueField as usize, DataRole::DisplayRole),
            ModelVariant::String("0x1A2B3C".to_owned())
        );
        assert_eq!(
            model.data(1, 0, DataRole::CopyValueRole),
            ModelVariant::String("#1a2b3c".to_owned())
        );
        assert_eq!(
            model.data(1, ItemField::StateField as usize, DataRole::DisplayRole),
            ModelVariant::String("modified".to_owned())
        );
        assert_eq!(
            model.data(1, 0, DataRole::FontRole),
            ModelVariant::Font { bold: true }
        );

        // Password row (row 3): DisplayRole masked, CopyValueRole exposes raw string.
        assert_eq!(
            model.data(3, ItemField::ValueField as usize, DataRole::DisplayRole),
            ModelVariant::String("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}".to_owned())
        );
        assert_eq!(
            model.data(3, 0, DataRole::CopyValueRole),
            ModelVariant::String("hunter2".to_owned())
        );
    }

    #[test]
    fn toggle_reset_and_submit_roundtrip() {
        let mut model = ExpertPrefsTableModel::new(&sample_modules()).expect("model build");

        // Toggle boolean row 0 (`core.fullscreen`: false -> true).
        model.toggle_boolean(0).expect("toggle bool");
        assert_eq!(model.take_updated_rows(), vec![0]);
        assert_eq!(
            model.data(0, ItemField::ValueField as usize, DataRole::DisplayRole),
            ModelVariant::String("true".to_owned())
        );
        assert_eq!(
            model.data(0, ItemField::StateField as usize, DataRole::DisplayRole),
            ModelVariant::String("modified".to_owned())
        );

        // Reset RGB row 1 back to default.
        model.set_item_to_default(1).expect("reset to default");
        assert_eq!(model.take_updated_rows(), vec![1]);
        assert_eq!(
            model.data(1, ItemField::StateField as usize, DataRole::DisplayRole),
            ModelVariant::String("default".to_owned())
        );

        // Submit all values to backend.
        let mut store = InMemoryConfigStore::default();
        model.submit(&mut store).expect("submit");
        assert_eq!(store.ints.get("fullscreen"), Some(&1));
        assert_eq!(store.ints.get("osd_color"), Some(&0xFFFFFF));
        assert_eq!(store.floats.get("x264-crf"), Some(&23.0));
        assert_eq!(
            store.strings.get("x264-secret_key"),
            Some(&Some("hunter2".to_owned()))
        );
    }

    #[test]
    fn empty_string_and_none_match_and_case_insensitive_search() {
        let cfg = ModuleConfig::new(
            CONFIG_ITEM_STRING,
            "snapshot_path",
            Some("Snapshot dir".to_owned()),
            None,
            ModuleValue::String(Some(String::new())),
            ModuleValue::String(None),
        );
        let item = ExpertPrefsTableItem::new(cfg, "core", "Core", true).expect("item");
        assert!(item.matches_default());
        assert!(item.contains("SNAPSHOT", false));
        assert!(!item.contains("SNAPSHOT", true));
    }
}
