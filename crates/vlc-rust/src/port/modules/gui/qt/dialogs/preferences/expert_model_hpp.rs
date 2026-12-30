//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/expert_model.hpp`
//! (with behavioral model semantics from `expert_model.cpp`).
//!
//! Upstream copyright:
//! Copyright (C) 2019-2022 VLC authors and VideoLAN
//! Author: Lyndon Brown <jnqnfe@gmail.com>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Number of columns exposed by `ExpertPrefsTableModel`.
pub const COLUMN_COUNT: usize = 4;

/// Configuration hint / item type constants matching `include/vlc_plugin.h`.
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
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

/// Subcategory constants relevant to expert preferences visibility filtering.
pub const SUBCAT_HIDDEN: i64 = -1;
pub const SUBCAT_UNKNOWN: i64 = 0;

/// Reduce a specific configuration item type to its base class (`CONFIG_CLASS`).
#[inline]
pub const fn config_class(cfg_type: u8) -> u8 {
    cfg_type & !0x1F
}

/// Return `true` if `cfg_type` represents an option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn is_config_item(cfg_type: u8) -> bool {
    (cfg_type & !0x0F) != 0
}

/// Case-sensitivity flag mirroring `Qt::CaseSensitivity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CaseSensitivity {
    CaseSensitive,
    #[default]
    CaseInsensitive,
}

/// Header orientation mirroring `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    row: usize,
    column: usize,
    valid: bool,
}

impl ModelIndex {
    /// Construct a valid index pointing to `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    /// Construct an invalid root index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    pub const fn row(&self) -> usize {
        self.row
    }

    pub const fn column(&self) -> usize {
        self.column
    }
}

/// Columns exposed by `ExpertPrefsTableModel::ItemField`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum ItemField {
    NameField = 0,
    StateField = 1,
    TypeField = 2,
    ValueField = 3,
}

impl ItemField {
    pub const fn from_column(column: usize) -> Option<Self> {
        match column {
            0 => Some(Self::NameField),
            1 => Some(Self::StateField),
            2 => Some(Self::TypeField),
            3 => Some(Self::ValueField),
            _ => None,
        }
    }
}

/// Standard and custom model data roles mirroring `Qt::ItemDataRole` and
/// `ExpertPrefsTableModel::DataRoles`.
pub mod data_roles {
    pub const DISPLAY_ROLE: i32 = 0;
    pub const FONT_ROLE: i32 = 6;
    pub const USER_ROLE: i32 = 0x0100;
    pub const TYPE_CLASS_ROLE: i32 = USER_ROLE;
    pub const COPY_VALUE_ROLE: i32 = USER_ROLE + 1;
}

/// Typed return value mirroring `QVariant` for model queries.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelVariant {
    None,
    String(String),
    Int(i64),
    BoldFont(bool),
}

impl ModelVariant {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Configuration item value mirroring `module_value_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Int(i64),
    Float(f32),
    Str(Option<String>),
}

impl Default for ConfigValue {
    fn default() -> Self {
        Self::Int(0)
    }
}

/// Pure-Rust representation of `module_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_name: String,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,
    pub value: ConfigValue,
    pub orig: ConfigValue,
}

impl ModuleConfig {
    pub fn new(
        i_type: u8,
        psz_name: impl Into<String>,
        psz_text: Option<String>,
        psz_longtext: Option<String>,
        value: ConfigValue,
        orig: ConfigValue,
    ) -> Self {
        Self {
            i_type,
            psz_name: psz_name.into(),
            psz_text,
            psz_longtext,
            value,
            orig,
        }
    }
}

/// Pure-Rust representation of a module and its configuration items (`module_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub object_name: String,
    pub short_name: String,
    pub is_core: bool,
    pub configs: Vec<ModuleConfig>,
}

/// Record emitted by `ExpertPrefsTableModel::submit` for committing local edits.
#[derive(Debug, Clone, PartialEq)]
pub struct SubmittedConfigValue {
    pub name: String,
    pub value: ConfigValue,
}

/// Single entry in the expert preferences table (`ExpertPrefsTableItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertPrefsTableItem {
    /// Name shown in table entry, combining module name and option name.
    name: String,
    /// Displayed value text.
    displayed_value: String,
    /// "Pretty" name for info panel.
    title: String,
    /// Lazy-populated description for info panel.
    description: Option<String>,
    /// Local copy of the corresponding option (`module_config_t`).
    cfg_item: ModuleConfig,
    /// Whether item state matches the default value.
    matches_default: bool,
}

impl ExpertPrefsTableItem {
    /// Construct an expert preferences table item from a module config copy.
    pub fn new(
        config: ModuleConfig,
        mod_name: &str,
        mod_name_pretty: &str,
        is_core: bool,
    ) -> Self {
        let mut option_name = config.psz_name.as_str();
        let mod_name_len = mod_name.len();
        if !is_core
            && option_name.len() > mod_name_len
            && option_name.starts_with(mod_name)
            && option_name.as_bytes().get(mod_name_len) == Some(&b'-')
        {
            option_name = &option_name[mod_name_len + 1..];
        }

        let name = format!("{mod_name}.{option_name}").replace('_', "-");
        let label = config.psz_text.as_deref().unwrap_or("");
        let title = format!("{mod_name_pretty} :: {label}");

        let mut item = Self {
            name,
            displayed_value: String::new(),
            title,
            description: None,
            cfg_item: config,
            matches_default: false,
        };
        item.update_matches_default();
        item.update_value_display_string();
        item
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn displayed_value(&self) -> &str {
        &self.displayed_value
    }

    pub fn get_type(&self) -> u8 {
        self.cfg_item.i_type
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Lazily resolve the info-panel description from `psz_longtext` or `psz_text`.
    pub fn get_description(&mut self) -> &str {
        if self.description.is_none() {
            let text = self
                .cfg_item
                .psz_longtext
                .as_deref()
                .or(self.cfg_item.psz_text.as_deref())
                .unwrap_or("");
            self.description = Some(text.to_string());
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

    /// Recompute `matches_default` by comparing `cfg_item.value` against `cfg_item.orig`.
    pub fn update_matches_default(&mut self) {
        self.matches_default = match config_class(self.get_type()) {
            CONFIG_ITEM_FLOAT => match (&self.cfg_item.value, &self.cfg_item.orig) {
                (ConfigValue::Float(v), ConfigValue::Float(o)) => *v == *o,
                _ => false,
            },
            CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER => {
                match (&self.cfg_item.value, &self.cfg_item.orig) {
                    (ConfigValue::Int(v), ConfigValue::Int(o)) => *v == *o,
                    _ => false,
                }
            }
            CONFIG_ITEM_STRING => {
                let orig = match &self.cfg_item.orig {
                    ConfigValue::Str(s) => s.as_deref().unwrap_or(""),
                    _ => "",
                };
                let curr = match &self.cfg_item.value {
                    ConfigValue::Str(s) => s.as_deref().unwrap_or(""),
                    _ => "",
                };
                orig == curr
            }
            _ => false,
        };
    }

    /// Recompute the cached human-readable display string for `cfg_item.value`.
    pub fn update_value_display_string(&mut self) {
        match config_class(self.get_type()) {
            CONFIG_ITEM_BOOL => {
                // Updated at the model level to reuse cached translation text.
            }
            CONFIG_ITEM_FLOAT => {
                if let ConfigValue::Float(v) = self.cfg_item.value {
                    self.displayed_value = format!("{v}");
                }
            }
            CONFIG_ITEM_INTEGER => {
                if let ConfigValue::Int(v) = self.cfg_item.value {
                    if self.cfg_item.i_type == CONFIG_ITEM_RGB {
                        self.displayed_value = format!("0x{:X}", v as u64);
                    } else {
                        self.displayed_value = format!("{v}");
                    }
                }
            }
            CONFIG_ITEM_STRING => {
                let s = match &self.cfg_item.value {
                    ConfigValue::Str(s) => s.as_deref().unwrap_or(""),
                    _ => "",
                };
                if self.cfg_item.i_type != CONFIG_ITEM_PASSWORD {
                    self.displayed_value = s.to_string();
                } else if !s.is_empty() {
                    self.displayed_value = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}".to_string();
                } else {
                    self.displayed_value.clear();
                }
            }
            _ => {}
        }
    }

    /// Search filter helper checking both the option name and displayed value.
    pub fn contains(&self, text: &str, cs: CaseSensitivity) -> bool {
        match cs {
            CaseSensitivity::CaseSensitive => {
                self.name.contains(text) || self.displayed_value.contains(text)
            }
            CaseSensitivity::CaseInsensitive => {
                let needle = text.to_lowercase();
                self.name.to_lowercase().contains(&needle)
                    || self.displayed_value.to_lowercase().contains(&needle)
            }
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
        let current = match self.cfg_item.value {
            ConfigValue::Int(v) => v,
            _ => return Err(VlcError::BadVar),
        };
        self.cfg_item.value = ConfigValue::Int(if current == 0 { 1 } else { 0 });
        self.update_matches_default();
        Ok(())
    }
}

/// Table list model backing the expert preferences view (`ExpertPrefsTableModel`).
#[derive(Debug, Clone)]
pub struct ExpertPrefsTableModel {
    items: Vec<ExpertPrefsTableItem>,
    updated_rows: Vec<usize>,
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
    /// Construct the model from a slice/list of module descriptors, filtering hidden
    /// subcategories and hotkey items, and inserting entries sorted by option name.
    pub fn new(modules: Vec<ModuleDescriptor>) -> Self {
        let mut model = Self {
            items: Vec::with_capacity(1400),
            updated_rows: Vec::new(),
            state_same_text: "default".to_string(),
            state_different_text: "modified".to_string(),
            true_text: "true".to_string(),
            false_text: "false".to_string(),
            type_boolean_text: "boolean".to_string(),
            type_float_text: "float".to_string(),
            type_integer_text: "integer".to_string(),
            type_color_text: "color".to_string(),
            type_string_text: "string".to_string(),
            type_password_text: "password".to_string(),
            type_module_text: "module".to_string(),
            type_module_list_text: "module-list".to_string(),
            type_file_text: "file".to_string(),
            type_directory_text: "directory".to_string(),
            type_font_text: "font".to_string(),
            type_unknown_text: "unknown".to_string(),
        };

        for module in modules {
            if module.configs.is_empty() {
                continue;
            }
            let mod_name_pretty = if module.is_core {
                "Core"
            } else {
                module.short_name.as_str()
            };

            let mut subcat = SUBCAT_UNKNOWN;
            for cfg_item in module.configs {
                if cfg_item.i_type == CONFIG_SUBCATEGORY {
                    if let ConfigValue::Int(sc) = cfg_item.value {
                        subcat = sc;
                    }
                    continue;
                }
                if subcat == SUBCAT_UNKNOWN || subcat == SUBCAT_HIDDEN {
                    continue;
                }
                if cfg_item.i_type == CONFIG_ITEM_KEY {
                    continue;
                }
                if is_config_item(cfg_item.i_type) {
                    let is_bool = config_class(cfg_item.i_type) == CONFIG_ITEM_BOOL;
                    let is_zero = matches!(cfg_item.value, ConfigValue::Int(0));
                    let mut item = ExpertPrefsTableItem::new(
                        cfg_item,
                        &module.object_name,
                        mod_name_pretty,
                        module.is_core,
                    );
                    if is_bool {
                        item.displayed_value = if is_zero {
                            model.false_text.clone()
                        } else {
                            model.true_text.clone()
                        };
                    }
                    let insert_index = model
                        .items
                        .binary_search_by(|existing| existing.name.cmp(&item.name))
                        .unwrap_or_else(|idx| idx);
                    model.items.insert(insert_index, item);
                }
            }
        }

        model
    }

    pub fn item_at(&self, row: usize) -> Option<&ExpertPrefsTableItem> {
        self.items.get(row)
    }

    pub fn item_at_index(&self, index: &ModelIndex) -> Option<&ExpertPrefsTableItem> {
        if index.is_valid() {
            self.item_at(index.row())
        } else {
            None
        }
    }

    /// Toggle a boolean item at `index`, update its cached text, and record row update.
    pub fn toggle_boolean(&mut self, index: &ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".to_string()));
        }
        let row = index.row();
        let item = self
            .items
            .get_mut(row)
            .ok_or_else(|| VlcError::NotFound(format!("row {row} out of bounds")))?;
        item.toggle_boolean()?;
        let is_zero = matches!(item.cfg_item.value, ConfigValue::Int(0));
        item.displayed_value = if is_zero {
            self.false_text.clone()
        } else {
            self.true_text.clone()
        };
        self.notify_updated_row(row);
        Ok(())
    }

    /// Reset the item at `index` back to its default value and notify observers.
    pub fn set_item_to_default(&mut self, index: &ModelIndex) -> VlcResult<()> {
        if !index.is_valid() {
            return Err(VlcError::InvalidArg("invalid model index".to_string()));
        }
        let row = index.row();
        let item = self
            .items
            .get_mut(row)
            .ok_or_else(|| VlcError::NotFound(format!("row {row} out of bounds")))?;
        item.set_to_default();
        if config_class(item.cfg_item.i_type) == CONFIG_ITEM_BOOL {
            let is_zero = matches!(item.cfg_item.value, ConfigValue::Int(0));
            item.displayed_value = if is_zero {
                self.false_text.clone()
            } else {
                self.true_text.clone()
            };
        }
        self.notify_updated_row(row);
        Ok(())
    }

    /// Record a row update notification (equivalent to `emit dataChanged(...)`).
    pub fn notify_updated_row(&mut self, row: usize) {
        if row < self.items.len() {
            self.updated_rows.push(row);
        }
    }

    /// Drain recorded updated row indices.
    pub fn take_updated_rows(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.updated_rows)
    }

    /// Collect all local option values to be committed to the configuration store.
    pub fn submit(&self) -> Vec<SubmittedConfigValue> {
        self.items
            .iter()
            .filter_map(|item| match config_class(item.get_type()) {
                CONFIG_ITEM_BOOL | CONFIG_ITEM_INTEGER | CONFIG_ITEM_FLOAT | CONFIG_ITEM_STRING => {
                    Some(SubmittedConfigValue {
                        name: item.cfg_item.psz_name.clone(),
                        value: item.cfg_item.value.clone(),
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Header labels matching `ExpertPrefsTableModel::headerData`.
    pub fn header_data(
        &self,
        section: usize,
        orientation: Orientation,
        role: i32,
    ) -> ModelVariant {
        if orientation == Orientation::Horizontal && role == data_roles::DISPLAY_ROLE {
            return match ItemField::from_column(section) {
                Some(ItemField::NameField) => ModelVariant::String("Option".to_string()),
                Some(ItemField::StateField) => ModelVariant::String("Status".to_string()),
                Some(ItemField::TypeField) => ModelVariant::String("Type".to_string()),
                Some(ItemField::ValueField) => ModelVariant::String("Value".to_string()),
                None => ModelVariant::None,
            };
        }
        ModelVariant::None
    }

    pub fn row_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            0
        } else {
            self.items.len()
        }
    }

    pub fn column_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            0
        } else {
            COLUMN_COUNT
        }
    }

    /// Query cell data for `index` and `role` matching `ExpertPrefsTableModel::data`.
    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        let Some(item) = self.item_at_index(index) else {
            return ModelVariant::None;
        };
        match role {
            data_roles::DISPLAY_ROLE => match ItemField::from_column(index.column()) {
                Some(ItemField::NameField) => ModelVariant::String(item.name.clone()),
                Some(ItemField::ValueField) => ModelVariant::String(item.displayed_value.clone()),
                Some(ItemField::StateField) => ModelVariant::String(if item.matches_default {
                    self.state_same_text.clone()
                } else {
                    self.state_different_text.clone()
                }),
                Some(ItemField::TypeField) => ModelVariant::String(match item.cfg_item.i_type {
                    CONFIG_ITEM_BOOL => self.type_boolean_text.clone(),
                    CONFIG_ITEM_FLOAT => self.type_float_text.clone(),
                    CONFIG_ITEM_INTEGER => self.type_integer_text.clone(),
                    CONFIG_ITEM_RGB => self.type_color_text.clone(),
                    CONFIG_ITEM_STRING => self.type_string_text.clone(),
                    CONFIG_ITEM_PASSWORD => self.type_password_text.clone(),
                    CONFIG_ITEM_MODULE_CAT | CONFIG_ITEM_MODULE => self.type_module_text.clone(),
                    CONFIG_ITEM_MODULE_LIST_CAT | CONFIG_ITEM_MODULE_LIST => {
                        self.type_module_list_text.clone()
                    }
                    CONFIG_ITEM_LOADFILE | CONFIG_ITEM_SAVEFILE => self.type_file_text.clone(),
                    CONFIG_ITEM_DIRECTORY => self.type_directory_text.clone(),
                    CONFIG_ITEM_FONT => self.type_font_text.clone(),
                    _ => self.type_unknown_text.clone(),
                }),
                None => ModelVariant::None,
            },
            data_roles::FONT_ROLE => ModelVariant::BoldFont(!item.matches_default),
            data_roles::TYPE_CLASS_ROLE => {
                ModelVariant::Int(i64::from(config_class(item.get_type())))
            }
            data_roles::COPY_VALUE_ROLE => match config_class(item.get_type()) {
                CONFIG_ITEM_BOOL => {
                    let is_zero = matches!(item.cfg_item.value, ConfigValue::Int(0));
                    ModelVariant::String(if is_zero { "false" } else { "true" }.to_string())
                }
                CONFIG_ITEM_FLOAT => match item.cfg_item.value {
                    ConfigValue::Float(v) => ModelVariant::String(format!("{v}")),
                    _ => ModelVariant::None,
                },
                CONFIG_ITEM_INTEGER => match item.cfg_item.value {
                    ConfigValue::Int(v) => {
                        if item.get_type() == CONFIG_ITEM_RGB {
                            ModelVariant::String(format!("#{:x}", v as u64))
                        } else {
                            ModelVariant::String(format!("{v}"))
                        }
                    }
                    _ => ModelVariant::None,
                },
                CONFIG_ITEM_STRING => match &item.cfg_item.value {
                    ConfigValue::Str(Some(s)) => ModelVariant::String(s.clone()),
                    ConfigValue::Str(None) => ModelVariant::String(String::new()),
                    _ => ModelVariant::None,
                },
                _ => ModelVariant::None,
            },
            _ => ModelVariant::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_modules() -> Vec<ModuleDescriptor> {
        vec![ModuleDescriptor {
            object_name: "qt".to_string(),
            short_name: "Qt interface".to_string(),
            is_core: false,
            configs: vec![
                ModuleConfig::new(
                    CONFIG_SUBCATEGORY,
                    "subcat",
                    None,
                    None,
                    ConfigValue::Int(102),
                    ConfigValue::Int(102),
                ),
                ModuleConfig::new(
                    CONFIG_ITEM_BOOL,
                    "qt-fullscreen_mode",
                    Some("Fullscreen".to_string()),
                    Some("Start in fullscreen".to_string()),
                    ConfigValue::Int(0),
                    ConfigValue::Int(0),
                ),
                ModuleConfig::new(
                    CONFIG_ITEM_KEY,
                    "qt-hotkeys",
                    Some("Ignored key".to_string()),
                    None,
                    ConfigValue::Str(Some("Space".to_string())),
                    ConfigValue::Str(Some("Space".to_string())),
                ),
                ModuleConfig::new(
                    CONFIG_ITEM_RGB,
                    "qt-bg_color",
                    Some("Background".to_string()),
                    None,
                    ConfigValue::Int(0x1A2B3C),
                    ConfigValue::Int(0x000000),
                ),
                ModuleConfig::new(
                    CONFIG_ITEM_PASSWORD,
                    "qt-secret",
                    Some("Secret".to_string()),
                    None,
                    ConfigValue::Str(Some("hunter2".to_string())),
                    ConfigValue::Str(None),
                ),
            ],
        }]
    }

    #[test]
    fn filters_and_sorts_items_and_strips_module_prefix() {
        let model = ExpertPrefsTableModel::new(sample_modules());
        // Hotkey item is excluded; 3 items remain sorted alphabetically.
        assert_eq!(model.row_count(&ModelIndex::invalid()), 3);
        assert_eq!(model.column_count(&ModelIndex::invalid()), 4);
        assert_eq!(model.row_count(&ModelIndex::new(0, 0)), 0);

        let first = model.item_at(0).expect("row 0");
        assert_eq!(first.name(), "qt.bg-color");
        assert_eq!(first.displayed_value(), "0x1A2B3C");
        assert!(!first.matches_default());
        assert_eq!(first.get_title(), "Qt interface :: Background");

        let secret = model.item_at(2).expect("row 2");
        assert_eq!(secret.name(), "qt.secret");
        assert_eq!(secret.displayed_value(), "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}");

        assert!(model
            .item_at(1)
            .unwrap()
            .contains("FULLSCREEN", CaseSensitivity::CaseInsensitive));
        assert!(!model
            .item_at(1)
            .unwrap()
            .contains("FULLSCREEN", CaseSensitivity::CaseSensitive));

        // Lazy description resolves longtext when present, falling back to psz_text.
        let mut item = model.item_at(1).unwrap().clone();
        assert_eq!(item.get_description(), "Start in fullscreen");
    }

    #[test]
    fn toggle_boolean_and_reset_to_default_update_state_and_notifications() {
        let mut model = ExpertPrefsTableModel::new(sample_modules());
        let bool_idx = ModelIndex::new(1, 0);

        assert_eq!(
            model.data(&ModelIndex::new(1, ItemField::StateField as usize), data_roles::DISPLAY_ROLE),
            ModelVariant::String("default".to_string())
        );
        assert_eq!(
            model.data(&bool_idx, data_roles::FONT_ROLE),
            ModelVariant::BoldFont(false)
        );

        model.toggle_boolean(&bool_idx).unwrap();
        assert_eq!(
            model.data(&ModelIndex::new(1, ItemField::ValueField as usize), data_roles::DISPLAY_ROLE),
            ModelVariant::String("true".to_string())
        );
        assert_eq!(
            model.data(&ModelIndex::new(1, ItemField::StateField as usize), data_roles::DISPLAY_ROLE),
            ModelVariant::String("modified".to_string())
        );
        assert_eq!(
            model.data(&bool_idx, data_roles::FONT_ROLE),
            ModelVariant::BoldFont(true)
        );

        model.set_item_to_default(&bool_idx).unwrap();
        assert_eq!(
            model.data(&ModelIndex::new(1, ItemField::ValueField as usize), data_roles::DISPLAY_ROLE),
            ModelVariant::String("false".to_string())
        );
        assert_eq!(model.take_updated_rows(), vec![1, 1]);
    }

    #[test]
    fn roles_headers_and_submit_match_contract() {
        let model = ExpertPrefsTableModel::new(sample_modules());
        assert_eq!(
            model.header_data(0, Orientation::Horizontal, data_roles::DISPLAY_ROLE),
            ModelVariant::String("Option".to_string())
        );
        assert_eq!(
            model.header_data(3, Orientation::Horizontal, data_roles::DISPLAY_ROLE),
            ModelVariant::String("Value".to_string())
        );
        assert_eq!(
            model.data(&ModelIndex::new(0, 0), data_roles::COPY_VALUE_ROLE),
            ModelVariant::String("#1a2b3c".to_string())
        );
        assert_eq!(
            model.data(&ModelIndex::new(0, 0), data_roles::TYPE_CLASS_ROLE),
            ModelVariant::Int(i64::from(CONFIG_ITEM_INTEGER))
        );

        let submitted = model.submit();
        assert_eq!(submitted.len(), 3);
        assert_eq!(submitted[0].name, "qt-bg_color");
        assert_eq!(submitted[0].value, ConfigValue::Int(0x1A2B3C));
    }
}
