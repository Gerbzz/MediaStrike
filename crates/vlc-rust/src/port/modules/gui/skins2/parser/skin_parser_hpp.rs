//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/skin_parser.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/parser/skin_parser.hpp` (Copyright (C) 2004 the VideoLAN team,
//!   author: Cyril Deguet)
//! - License: GPL-2.0-or-later

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use crate::prelude::*;

/// Current VLC Skins2 DTD version expected by `SkinParser`.
pub const SKINS_DTD_VERSION: &str = "2.0";

/// Maximum `<Include>` recursion depth enforced by `SkinParser`.
pub const MAX_INCLUDE_DEPTH: u32 = 4;

/// Bitmask constants for window/control anchor positioning (`SkinParser` anonymous enum).
pub const POS_UNDEF: u32 = 0;
pub const POS_CENTER: u32 = 1;
pub const POS_LEFT: u32 = 2;
pub const POS_RIGHT: u32 = 4;
pub const POS_TOP: u32 = 8;
pub const POS_BOTTOM: u32 = 16;

/// Attribute map passed to XML element callbacks (`XMLParser::AttrList_t`).
pub type AttrList = BTreeMap<String, String>;

/// Theme metadata parsed from `<Theme>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeData {
    pub tooltip_font: String,
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
}

/// Bitmap resource parsed from `<Bitmap>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapData {
    pub id: String,
    pub file_name: String,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

/// Sub-bitmap region parsed from `<SubBitmap>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBitmapData {
    pub id: String,
    pub parent: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

/// Bitmap font parsed from `<BitmapFont>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapFontData {
    pub id: String,
    pub file: String,
    pub font_type: String,
}

/// TrueType/FreeType font parsed from `<Font>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontData {
    pub id: String,
    pub font_file: String,
    pub size: i32,
}

/// Popup menu container parsed from `<PopupMenu>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupMenuData {
    pub id: String,
}

/// Popup menu entry parsed from `<MenuItem>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemData {
    pub label: String,
    pub action: String,
    pub pos: i32,
    pub popup_id: String,
}

/// Popup menu separator parsed from `<MenuSeparator>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSeparatorData {
    pub pos: i32,
    pub popup_id: String,
}

/// Skin window definition parsed from `<Window>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub position: String,
    pub x_offset: String,
    pub y_offset: String,
    pub x_margin: String,
    pub y_margin: String,
    pub visible: bool,
    pub drag_drop: bool,
    pub play_on_drop: bool,
}

/// Window layout parsed from `<Layout>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutData {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub window_id: String,
}

/// Magnetic anchor parsed from `<Anchor>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorData {
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub range: i32,
    pub priority: i32,
    pub points: String,
    pub layout_id: String,
}

/// Button control parsed from `<Button>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub visible: String,
    pub up_id: String,
    pub down_id: String,
    pub over_id: String,
    pub action_id: String,
    pub tooltip: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Two-state checkbox control parsed from `<Checkbox>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub visible: String,
    pub up1_id: String,
    pub down1_id: String,
    pub over1_id: String,
    pub up2_id: String,
    pub down2_id: String,
    pub over2_id: String,
    pub state: String,
    pub action1: String,
    pub action2: String,
    pub tooltip1: String,
    pub tooltip2: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Static/clickable image control parsed from `<Image>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub width: i32,
    pub height: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub visible: String,
    pub bmp_id: String,
    pub action_id: String,
    pub action2_id: String,
    pub resize: String,
    pub help: String,
    pub art: bool,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// INI configuration file entry parsed from `<IniFile>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniFileData {
    pub id: String,
    pub file: String,
}

/// Panel container parsed from `<Panel>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub width: i32,
    pub height: i32,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Text label control parsed from `<Text>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub visible: String,
    pub font_id: String,
    pub text: String,
    pub width: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub color: u32,
    pub scrolling: String,
    pub alignment: String,
    pub focus: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Radial slider control parsed from `<RadialSlider>`.
#[derive(Debug, Clone, PartialEq)]
pub struct RadialSliderData {
    pub id: String,
    pub visible: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub sequence: String,
    pub nb_images: i32,
    pub min_angle: f32,
    pub max_angle: f32,
    pub value: String,
    pub tooltip: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Linear/bezier slider control parsed from `<Slider>` and `<SliderBackground>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderData {
    pub id: String,
    pub visible: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub width: i32,
    pub height: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub up_id: String,
    pub down_id: String,
    pub over_id: String,
    pub points: String,
    pub thickness: i32,
    pub value: String,
    pub image_id: String,
    pub nb_horiz: i32,
    pub nb_vert: i32,
    pub pad_horiz: i32,
    pub pad_vert: i32,
    pub tooltip: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Playlist / Playtree control parsed from `<Playlist>` or `<Playtree>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub visible: String,
    pub flat: String,
    pub width: i32,
    pub height: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub font_id: String,
    pub var: String,
    pub bg_image_id: String,
    pub item_image_id: String,
    pub open_image_id: String,
    pub closed_image_id: String,
    pub fg_color: String,
    pub play_color: String,
    pub bg_color1: String,
    pub bg_color2: String,
    pub sel_color: String,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Video display control parsed from `<Video>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub width: i32,
    pub height: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub visible: String,
    pub auto_resize: bool,
    pub help: String,
    pub layer: i32,
    pub window_id: String,
    pub layout_id: String,
    pub panel_id: String,
}

/// Structure for mapping parsed skin elements from the XML (`BuilderData` in `builder_data.hpp`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuilderData {
    pub themes: Vec<ThemeData>,
    pub bitmaps: Vec<BitmapData>,
    pub sub_bitmaps: Vec<SubBitmapData>,
    pub bitmap_fonts: Vec<BitmapFontData>,
    pub fonts: Vec<FontData>,
    pub popup_menus: Vec<PopupMenuData>,
    pub menu_items: Vec<MenuItemData>,
    pub menu_separators: Vec<MenuSeparatorData>,
    pub windows: Vec<WindowData>,
    pub layouts: Vec<LayoutData>,
    pub anchors: Vec<AnchorData>,
    pub buttons: Vec<ButtonData>,
    pub checkboxes: Vec<CheckboxData>,
    pub images: Vec<ImageData>,
    pub ini_files: Vec<IniFileData>,
    pub panels: Vec<PanelData>,
    pub texts: Vec<TextData>,
    pub radial_sliders: Vec<RadialSliderData>,
    pub sliders: Vec<SliderData>,
    pub trees: Vec<TreeData>,
    pub videos: Vec<VideoData>,
}

/// Parser for the VLC skin DTD (`SkinParser` in `skin_parser.hpp`).
#[derive(Debug, Clone)]
pub struct SkinParser {
    /// Name of the XML file being parsed.
    file_name: String,
    /// Path of the theme (`m_path`).
    path: String,
    /// Container for mapping data from the XML (`m_pData`).
    data: BuilderData,
    /// Indicates whether this parser allocated its own `BuilderData` (`m_ownData`).
    own_data: bool,
    /// Validation error flag inherited from `XMLParser` (`m_errors`).
    errors: bool,
    /// Screen dimensions used when resolving screen-relative window/layout coordinates.
    screen_width: i32,
    screen_height: i32,
    /// Current IDs.
    cur_bitmap_id: String,
    cur_window_id: String,
    cur_layout_id: String,
    cur_popup_id: String,
    cur_list_id: String,
    cur_tree_id: String,
    /// Current position of menu items in the popups (`m_popupPosList`).
    popup_pos_list: Vec<i32>,
    /// Current offset of the controls (`m_xOffset`, `m_yOffset`).
    x_offset: i32,
    y_offset: i32,
    x_offset_list: Vec<i32>,
    y_offset_list: Vec<i32>,
    /// Stack of panel IDs (`m_panelStack`).
    panel_stack: Vec<String>,
    /// Layer of the current control in the layout (`m_curLayer`).
    cur_layer: i32,
    /// Set of used IDs (`m_idSet`).
    id_set: BTreeSet<String>,
    /// Recursive include depth control (`m_instanceCount`).
    instance_count: u32,
    /// Counter for `_ReservedId_<n>` generation.
    next_generated_id: u32,
    /// Diagnostic messages emitted during parsing.
    diagnostics: Vec<String>,
}

impl SkinParser {
    pub const POS_UNDEF: u32 = POS_UNDEF;
    pub const POS_CENTER: u32 = POS_CENTER;
    pub const POS_LEFT: u32 = POS_LEFT;
    pub const POS_RIGHT: u32 = POS_RIGHT;
    pub const POS_TOP: u32 = POS_TOP;
    pub const POS_BOTTOM: u32 = POS_BOTTOM;

    /// Creates a new `SkinParser` (`SkinParser::SkinParser`).
    pub fn new(
        file_name: impl Into<String>,
        path: impl Into<String>,
        data: Option<BuilderData>,
        instance_count: u32,
    ) -> Self {
        let own_data = data.is_none();
        let mut id_set = BTreeSet::new();
        // Reserve "none" so no control accidentally claims it.
        id_set.insert("none".to_string());

        Self {
            file_name: file_name.into(),
            path: path.into(),
            data: data.unwrap_or_default(),
            own_data,
            errors: false,
            screen_width: 0,
            screen_height: 0,
            cur_bitmap_id: String::new(),
            cur_window_id: String::new(),
            cur_layout_id: String::new(),
            cur_popup_id: String::new(),
            cur_list_id: String::new(),
            cur_tree_id: String::new(),
            popup_pos_list: Vec::new(),
            x_offset: 0,
            y_offset: 0,
            x_offset_list: Vec::new(),
            y_offset_list: Vec::new(),
            panel_stack: vec!["none".to_string()],
            cur_layer: 0,
            id_set,
            instance_count,
            next_generated_id: 1,
            diagnostics: Vec::new(),
        }
    }

    /// Configures screen dimensions used for screen-relative dimension lookups.
    pub fn set_screen_dimensions(&mut self, width: i32, height: i32) {
        self.screen_width = width;
        self.screen_height = height;
    }

    /// Returns a reference to the accumulated `BuilderData` (`SkinParser::getData`).
    pub fn get_data(&self) -> &BuilderData {
        &self.data
    }

    /// Returns a mutable reference to the accumulated `BuilderData`.
    pub fn get_data_mut(&mut self) -> &mut BuilderData {
        &mut self.data
    }

    /// Consumes the parser and returns the accumulated `BuilderData`.
    pub fn into_data(self) -> BuilderData {
        self.data
    }

    /// Returns the XML file name passed to the constructor.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Returns the theme directory path (`m_path`).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns whether this parser owns its `BuilderData` (`m_ownData`).
    pub fn owns_data(&self) -> bool {
        self.own_data
    }

    /// Returns whether any validation/DTD errors were recorded (`m_errors`).
    pub fn has_errors(&self) -> bool {
        self.errors
    }

    /// Returns `Ok(())` when no parser errors occurred, or a `VlcError` otherwise.
    pub fn status(&self) -> VlcResult<()> {
        if self.errors {
            let reason = self
                .diagnostics
                .last()
                .cloned()
                .unwrap_or_else(|| "skin parsing failed".to_string());
            Err(VlcError::Generic(reason))
        } else {
            Ok(())
        }
    }

    /// Returns recorded warning/error diagnostics.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Parses a `#RRGGBB` hex color string into `0x00RRGGBB` (`SkinParser::convertColor`).
    pub fn convert_color(transcolor: &str) -> u32 {
        let Some(hex) = transcolor.strip_prefix('#') else {
            return 0;
        };
        let bytes = hex.as_bytes();
        let (r, next) = parse_hex_pair(bytes);
        let (g, next) = parse_hex_pair(next);
        let (b, _) = parse_hex_pair(next);
        (r << 16) | (g << 8) | b
    }

    /// Converts `"true"` to `true`, any other string to `false` (`SkinParser::convertBoolean`).
    pub fn convert_boolean(value: &str) -> bool {
        value == "true"
    }

    /// Parses an integer and clamps it to `[min_value, max_value]` (`SkinParser::convertInRange`).
    pub fn convert_in_range(
        &mut self,
        value: &str,
        min_value: i32,
        max_value: i32,
        attribute: &str,
    ) -> i32 {
        let int_value = parse_c_int(value);
        if int_value < min_value {
            self.diagnostics.push(format!(
                "value of \"{attribute}\" attribute ({int_value}) is out of the expected range [{min_value}, {max_value}], using {min_value} instead"
            ));
            min_value
        } else if int_value > max_value {
            self.diagnostics.push(format!(
                "value of \"{attribute}\" attribute ({int_value}) is out of the expected range [{min_value}, {max_value}], using {max_value} instead"
            ));
            max_value
        } else {
            int_value
        }
    }

    /// Generates a new reserved ID (`SkinParser::generateId`).
    pub fn generate_id(&mut self) -> String {
        let id_num = self.next_generated_id;
        self.next_generated_id = self.next_generated_id.saturating_add(1);
        format!("_ReservedId_{id_num}")
    }

    /// Ensures `id` is unique within this parser, generating a replacement if needed (`SkinParser::uniqueId`).
    pub fn unique_id(&mut self, id: &str) -> String {
        let new_id = if self.id_set.contains(id) {
            if id != "none" {
                self.diagnostics.push(format!("non-unique id: {id}"));
            }
            self.generate_id()
        } else {
            id.to_string()
        };
        self.id_set.insert(new_id.clone());
        new_id
    }

    /// Resolves the reference dimensions from either the screen or the active panel/layout (`SkinParser::getRefDimensions`).
    pub fn get_ref_dimensions(&self, to_screen: bool) -> Option<(i32, i32)> {
        if to_screen {
            return Some((self.screen_width, self.screen_height));
        }

        let panel_id = self
            .panel_stack
            .last()
            .map(String::as_str)
            .unwrap_or("none");
        if panel_id != "none" {
            for panel in &self.data.panels {
                if panel.id == panel_id {
                    return Some((panel.width, panel.height));
                }
            }
        } else if let Some(layout) = self.data.layouts.last() {
            return Some((layout.width, layout.height));
        }

        None
    }

    /// Parses a pixel or percentage dimension against `ref_dimension` (`SkinParser::getDimension`).
    pub fn get_dimension(value: &str, ref_dimension: i32) -> i32 {
        if let Some(pct_idx) = value.find('%') {
            let val = parse_c_int(&value[..pct_idx]);
            return val.saturating_mul(ref_dimension) / 100;
        }
        if let Some(px_idx) = value.find("px") {
            return parse_c_int(&value[..px_idx]);
        }
        parse_c_int(value)
    }

    /// Converts a compass/named position string into `POS_*` bitflags (`SkinParser::getPosition`).
    pub fn get_position(&mut self, position: &str) -> u32 {
        match position {
            "-1" => POS_UNDEF,
            "Center" => POS_CENTER,
            "North" => POS_TOP,
            "South" => POS_BOTTOM,
            "West" => POS_LEFT,
            "East" => POS_RIGHT,
            "NorthWest" => POS_TOP | POS_LEFT,
            "NorthEast" => POS_TOP | POS_RIGHT,
            "SouthWest" => POS_BOTTOM | POS_LEFT,
            "SouthEast" => POS_BOTTOM | POS_RIGHT,
            other => {
                self.diagnostics
                    .push(format!("unknown value '{other}' for position"));
                POS_UNDEF
            }
        }
    }

    /// Computes final `(x, y)` coordinates from relative `position`, offsets, and margins (`SkinParser::convertPosition`).
    #[allow(clippy::too_many_arguments)]
    pub fn convert_position(
        &mut self,
        position: &str,
        x_offset: &str,
        y_offset: &str,
        x_margin: &str,
        y_margin: &str,
        width: i32,
        height: i32,
        ref_width: i32,
        ref_height: i32,
        x: &mut i32,
        y: &mut i32,
    ) {
        let pos_flags = self.get_position(position);
        if pos_flags != POS_UNDEF {
            let i_x_offset = Self::get_dimension(x_offset, ref_width);
            let i_y_offset = Self::get_dimension(y_offset, ref_height);
            let i_x_margin = Self::get_dimension(x_margin, ref_width);
            let i_y_margin = Self::get_dimension(y_margin, ref_height);

            if pos_flags & POS_LEFT != 0 {
                *x = i_x_margin;
            } else if pos_flags & POS_RIGHT != 0 {
                *x = ref_width - width - i_x_margin;
            } else {
                *x = (ref_width - width) / 2;
            }

            if pos_flags & POS_TOP != 0 {
                *y = i_y_margin;
            } else if pos_flags & POS_BOTTOM != 0 {
                *y = ref_height - height - i_y_margin;
            } else {
                *y = (ref_height - height) / 2;
            }

            *x += i_x_offset;
            *y += i_y_offset;
        } else {
            let i_x_offset = Self::get_dimension(x_offset, width);
            let i_y_offset = Self::get_dimension(y_offset, height);
            *x += i_x_offset;
            *y += i_y_offset;
        }
    }

    /// Updates the most recently added window's position using the layout dimensions (`SkinParser::updateWindowPos`).
    pub fn update_window_pos(&mut self, width: i32, height: i32) {
        let Some(mut win) = self.data.windows.pop() else {
            return;
        };
        let (ref_width, ref_height) = self.get_ref_dimensions(true).unwrap_or((0, 0));
        self.convert_position(
            &win.position,
            &win.x_offset,
            &win.y_offset,
            &win.x_margin,
            &win.y_margin,
            width,
            height,
            ref_width,
            ref_height,
            &mut win.x_pos,
            &mut win.y_pos,
        );
        self.data.windows.push(win);
    }

    /// Inserts `default_val` for `key` into `attr` if absent (`SkinParser::DefaultAttr`).
    pub fn default_attr(attr: &mut AttrList, key: &str, default_val: &str) {
        if !attr.contains_key(key) {
            attr.insert(key.to_string(), default_val.to_string());
        }
    }

    /// Checks whether `attr_name` is missing on `element_name`; sets `errors = true` if missing (`SkinParser::MissingAttr`).
    pub fn missing_attr(&mut self, attr: &AttrList, element_name: &str, attr_name: &str) -> bool {
        if !attr.contains_key(attr_name) {
            self.diagnostics.push(format!(
                "bad theme (element: {element_name}, missing attribute: {attr_name})"
            ));
            self.errors = true;
            true
        } else {
            false
        }
    }

    /// Handles an XML start element (`SkinParser::handleBeginElement`).
    pub fn handle_begin_element(&mut self, name: &str, attr: &mut AttrList) {
        match name {
            "Include" => {
                if self.instance_count >= MAX_INCLUDE_DEPTH {
                    self.diagnostics
                        .push("bad theme: Include recursion depth exceeded".to_string());
                    self.errors = true;
                    return;
                }
                if self.missing_attr(attr, name, "file") {
                    return;
                }
                let file = attr["file"].clone();
                if file.starts_with('/')
                    || file.starts_with('\\')
                    || file.split(['/', '\\']).any(|seg| seg == "..")
                {
                    self.diagnostics.push(format!(
                        "bad theme: Include escapes theme directory: {file}"
                    ));
                    self.errors = true;
                }
            }
            "IniFile" => {
                if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                    return;
                }
                let id = self.unique_id(&attr["id"]);
                self.data.ini_files.push(IniFileData {
                    id,
                    file: attr["file"].clone(),
                });
            }
            "Anchor" => {
                if self.missing_attr(attr, name, "priority") {
                    return;
                }
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "points", "(0,0)");
                Self::default_attr(attr, "range", "10");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                self.data.anchors.push(AnchorData {
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    left_top: attr["lefttop"].clone(),
                    range: parse_c_int(&attr["range"]),
                    priority: parse_c_int(&attr["priority"]),
                    points: attr["points"].clone(),
                    layout_id: self.cur_layout_id.clone(),
                });
            }
            "Bitmap" => {
                if self.missing_attr(attr, name, "id")
                    || self.missing_attr(attr, name, "file")
                    || self.missing_attr(attr, name, "alphacolor")
                {
                    return;
                }
                Self::default_attr(attr, "nbframes", "1");
                Self::default_attr(attr, "fps", "4");
                Self::default_attr(attr, "loop", "0");

                self.cur_bitmap_id = self.unique_id(&attr["id"]);
                self.data.bitmaps.push(BitmapData {
                    id: self.cur_bitmap_id.clone(),
                    file_name: attr["file"].clone(),
                    alpha_color: Self::convert_color(&attr["alphacolor"]),
                    nb_frames: parse_c_int(&attr["nbframes"]),
                    fps: parse_c_int(&attr["fps"]),
                    nb_loops: parse_c_int(&attr["loop"]),
                });
            }
            "SubBitmap" => {
                if self.missing_attr(attr, name, "id")
                    || self.missing_attr(attr, name, "x")
                    || self.missing_attr(attr, name, "y")
                    || self.missing_attr(attr, name, "width")
                    || self.missing_attr(attr, name, "height")
                {
                    return;
                }
                Self::default_attr(attr, "nbframes", "1");
                Self::default_attr(attr, "fps", "4");
                Self::default_attr(attr, "loop", "0");

                let id = self.unique_id(&attr["id"]);
                self.data.sub_bitmaps.push(SubBitmapData {
                    id,
                    parent: self.cur_bitmap_id.clone(),
                    x: parse_c_int(&attr["x"]),
                    y: parse_c_int(&attr["y"]),
                    width: parse_c_int(&attr["width"]),
                    height: parse_c_int(&attr["height"]),
                    nb_frames: parse_c_int(&attr["nbframes"]),
                    fps: parse_c_int(&attr["fps"]),
                    nb_loops: parse_c_int(&attr["loop"]),
                });
            }
            "BitmapFont" => {
                if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                    return;
                }
                Self::default_attr(attr, "type", "digits");

                let id = self.unique_id(&attr["id"]);
                self.data.bitmap_fonts.push(BitmapFontData {
                    id,
                    file: attr["file"].clone(),
                    font_type: attr["type"].clone(),
                });
            }
            "PopupMenu" => {
                if self.missing_attr(attr, name, "id") {
                    return;
                }
                self.popup_pos_list.push(0);
                self.cur_popup_id = self.unique_id(&attr["id"]);
                self.data.popup_menus.push(PopupMenuData {
                    id: self.cur_popup_id.clone(),
                });
            }
            "MenuItem" if !self.popup_pos_list.is_empty() => {
                if self.missing_attr(attr, name, "label") {
                    return;
                }
                Self::default_attr(attr, "action", "none");
                let pos = *self.popup_pos_list.last().unwrap_or(&0);
                self.data.menu_items.push(MenuItemData {
                    label: attr["label"].clone(),
                    action: attr["action"].clone(),
                    pos,
                    popup_id: self.cur_popup_id.clone(),
                });
                if let Some(last) = self.popup_pos_list.last_mut() {
                    *last += 1;
                }
            }
            "MenuSeparator" if !self.popup_pos_list.is_empty() => {
                let pos = *self.popup_pos_list.last().unwrap_or(&0);
                self.data.menu_separators.push(MenuSeparatorData {
                    pos,
                    popup_id: self.cur_popup_id.clone(),
                });
                if let Some(last) = self.popup_pos_list.last_mut() {
                    *last += 1;
                }
            }
            "Button" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "up") {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "down", "none");
                Self::default_attr(attr, "over", "none");
                Self::default_attr(attr, "action", "none");
                Self::default_attr(attr, "tooltiptext", "");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.buttons.push(ButtonData {
                    id,
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    visible: attr["visible"].clone(),
                    up_id: attr["up"].clone(),
                    down_id: attr["down"].clone(),
                    over_id: attr["over"].clone(),
                    action_id: attr["action"].clone(),
                    tooltip: attr["tooltiptext"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Checkbox" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "up1")
                    || self.missing_attr(attr, name, "up2")
                    || self.missing_attr(attr, name, "state")
                {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "down1", "none");
                Self::default_attr(attr, "over1", "none");
                Self::default_attr(attr, "down2", "none");
                Self::default_attr(attr, "over2", "none");
                Self::default_attr(attr, "action1", "none");
                Self::default_attr(attr, "action2", "none");
                Self::default_attr(attr, "tooltiptext1", "");
                Self::default_attr(attr, "tooltiptext2", "");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.checkboxes.push(CheckboxData {
                    id,
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    visible: attr["visible"].clone(),
                    up1_id: attr["up1"].clone(),
                    down1_id: attr["down1"].clone(),
                    over1_id: attr["over1"].clone(),
                    up2_id: attr["up2"].clone(),
                    down2_id: attr["down2"].clone(),
                    over2_id: attr["over2"].clone(),
                    state: attr["state"].clone(),
                    action1: attr["action1"].clone(),
                    action2: attr["action2"].clone(),
                    tooltip1: attr["tooltiptext1"].clone(),
                    tooltip2: attr["tooltiptext2"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Font" => {
                if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                    return;
                }
                Self::default_attr(attr, "size", "12");
                let id = self.unique_id(&attr["id"]);
                self.data.fonts.push(FontData {
                    id,
                    font_file: attr["file"].clone(),
                    size: parse_c_int(&attr["size"]),
                });
            }
            "Group" => {
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                let dx = parse_c_int(&attr["x"]);
                let dy = parse_c_int(&attr["y"]);
                self.x_offset += dx;
                self.y_offset += dy;
                self.x_offset_list.push(dx);
                self.y_offset_list.push(dy);
            }
            "Image" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "image") {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "width", "-1");
                Self::default_attr(attr, "height", "-1");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "action", "none");
                Self::default_attr(attr, "action2", "none");
                Self::default_attr(attr, "resize", "mosaic");
                Self::default_attr(attr, "help", "");
                Self::default_attr(attr, "art", "false");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.images.push(ImageData {
                    id,
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    width,
                    height,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    visible: attr["visible"].clone(),
                    bmp_id: attr["image"].clone(),
                    action_id: attr["action"].clone(),
                    action2_id: attr["action2"].clone(),
                    resize: attr["resize"].clone(),
                    help: attr["help"].clone(),
                    art: Self::convert_boolean(&attr["art"]),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Layout" => {
                if self.missing_attr(attr, name, "width") || self.missing_attr(attr, name, "height") {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "minwidth", "-1");
                Self::default_attr(attr, "maxwidth", "-1");
                Self::default_attr(attr, "minheight", "-1");
                Self::default_attr(attr, "maxheight", "-1");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(true);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);

                self.cur_layout_id = self.unique_id(&attr["id"]);
                let layout = LayoutData {
                    id: self.cur_layout_id.clone(),
                    width,
                    height,
                    min_width: Self::get_dimension(&attr["minwidth"], ref_w),
                    max_width: Self::get_dimension(&attr["maxwidth"], ref_w),
                    min_height: Self::get_dimension(&attr["minheight"], ref_h),
                    max_height: Self::get_dimension(&attr["maxheight"], ref_h),
                    window_id: self.cur_window_id.clone(),
                };
                self.update_window_pos(width, height);
                self.data.layouts.push(layout);
                self.cur_layer = 0;
            }
            "Panel" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "width") || self.missing_attr(attr, name, "height") {
                    return;
                }
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "position", "-1");
                Self::default_attr(attr, "xoffset", "0");
                Self::default_attr(attr, "yoffset", "0");
                Self::default_attr(attr, "xmargin", "0");
                Self::default_attr(attr, "ymargin", "0");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let mut x = Self::get_dimension(&attr["x"], ref_w);
                let mut y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);
                self.convert_position(
                    &attr["position"],
                    &attr["xoffset"],
                    &attr["yoffset"],
                    &attr["xmargin"],
                    &attr["ymargin"],
                    width,
                    height,
                    ref_w,
                    ref_h,
                    &mut x,
                    &mut y,
                );

                let panel_id = self.unique_id("none");
                let parent_panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.panels.push(PanelData {
                    id: panel_id.clone(),
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    width,
                    height,
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id: parent_panel_id,
                });
                self.cur_layer += 1;
                self.panel_stack.push(panel_id);
            }
            "Playlist" | "Playtree" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "font") {
                    return;
                }
                let default_flat = if name == "Playlist" { "true" } else { "false" };
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "flat", default_flat);
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "width", "0");
                Self::default_attr(attr, "height", "0");
                Self::default_attr(attr, "position", "-1");
                Self::default_attr(attr, "xoffset", "0");
                Self::default_attr(attr, "yoffset", "0");
                Self::default_attr(attr, "xmargin", "0");
                Self::default_attr(attr, "ymargin", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "bgimage", "none");
                Self::default_attr(attr, "itemimage", "none");
                Self::default_attr(attr, "openimage", "none");
                Self::default_attr(attr, "closedimage", "none");
                Self::default_attr(attr, "fgcolor", "#000000");
                Self::default_attr(attr, "playcolor", "#FF0000");
                Self::default_attr(attr, "bgcolor1", "#FFFFFF");
                Self::default_attr(attr, "bgcolor2", "#FFFFFF");
                Self::default_attr(attr, "selcolor", "#0000FF");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let mut x = Self::get_dimension(&attr["x"], ref_w);
                let mut y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);
                self.convert_position(
                    &attr["position"],
                    &attr["xoffset"],
                    &attr["yoffset"],
                    &attr["xmargin"],
                    &attr["ymargin"],
                    width,
                    height,
                    ref_w,
                    ref_h,
                    &mut x,
                    &mut y,
                );

                self.cur_tree_id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.trees.push(TreeData {
                    id: self.cur_tree_id.clone(),
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    visible: attr["visible"].clone(),
                    flat: attr["flat"].clone(),
                    width,
                    height,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    font_id: attr["font"].clone(),
                    var: "playtree".to_string(),
                    bg_image_id: attr["bgimage"].clone(),
                    item_image_id: attr["itemimage"].clone(),
                    open_image_id: attr["openimage"].clone(),
                    closed_image_id: attr["closedimage"].clone(),
                    fg_color: attr["fgcolor"].clone(),
                    play_color: attr["playcolor"].clone(),
                    bg_color1: attr["bgcolor1"].clone(),
                    bg_color2: attr["bgcolor2"].clone(),
                    sel_color: attr["selcolor"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "RadialSlider" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "sequence")
                    || self.missing_attr(attr, name, "nbimages")
                {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "minangle", "0");
                Self::default_attr(attr, "maxangle", "360");
                Self::default_attr(attr, "value", "none");
                Self::default_attr(attr, "tooltiptext", "");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.radial_sliders.push(RadialSliderData {
                    id,
                    visible: attr["visible"].clone(),
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    sequence: attr["sequence"].clone(),
                    nb_images: parse_c_int(&attr["nbimages"]),
                    min_angle: (parse_c_f64(&attr["minangle"]) * PI / 180.0) as f32,
                    max_angle: (parse_c_f64(&attr["maxangle"]) * PI / 180.0) as f32,
                    value: attr["value"].clone(),
                    tooltip: attr["tooltiptext"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Slider" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "up") || self.missing_attr(attr, name, "points") {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "width", "-1");
                Self::default_attr(attr, "height", "-1");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "down", "none");
                Self::default_attr(attr, "over", "none");
                Self::default_attr(attr, "thickness", "10");
                Self::default_attr(attr, "value", "none");
                Self::default_attr(attr, "tooltiptext", "");
                Self::default_attr(attr, "help", "");

                let new_value = if !self.cur_tree_id.is_empty() {
                    "playtree.slider".to_string()
                } else {
                    attr["value"].clone()
                };

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.sliders.push(SliderData {
                    id,
                    visible: attr["visible"].clone(),
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    width,
                    height,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    up_id: attr["up"].clone(),
                    down_id: attr["down"].clone(),
                    over_id: attr["over"].clone(),
                    points: attr["points"].clone(),
                    thickness: parse_c_int(&attr["thickness"]),
                    value: new_value,
                    image_id: "none".to_string(),
                    nb_horiz: 0,
                    nb_vert: 0,
                    pad_horiz: 0,
                    pad_vert: 0,
                    tooltip: attr["tooltiptext"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "SliderBackground" if !self.data.sliders.is_empty() => {
                if self.missing_attr(attr, name, "image") {
                    return;
                }
                Self::default_attr(attr, "nbhoriz", "1");
                Self::default_attr(attr, "nbvert", "1");
                Self::default_attr(attr, "padhoriz", "0");
                Self::default_attr(attr, "padvert", "0");

                if let Some(slider) = self.data.sliders.last_mut() {
                    slider.image_id = attr["image"].clone();
                    slider.nb_horiz = parse_c_int(&attr["nbhoriz"]);
                    slider.nb_vert = parse_c_int(&attr["nbvert"]);
                    slider.pad_horiz = parse_c_int(&attr["padhoriz"]);
                    slider.pad_vert = parse_c_int(&attr["padvert"]);
                }
            }
            "Text" if !self.panel_stack.is_empty() => {
                if self.missing_attr(attr, name, "font") {
                    return;
                }
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "text", "");
                Self::default_attr(attr, "color", "#000000");
                Self::default_attr(attr, "scrolling", "auto");
                Self::default_attr(attr, "alignment", "left");
                Self::default_attr(attr, "focus", "true");
                Self::default_attr(attr, "width", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.texts.push(TextData {
                    id,
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    visible: attr["visible"].clone(),
                    font_id: attr["font"].clone(),
                    text: attr["text"].clone(),
                    width,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    color: Self::convert_color(&attr["color"]),
                    scrolling: attr["scrolling"].clone(),
                    alignment: attr["alignment"].clone(),
                    focus: attr["focus"].clone(),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Theme" => {
                if self.missing_attr(attr, name, "version") {
                    return;
                }
                Self::default_attr(attr, "tooltipfont", "defaultfont");
                Self::default_attr(attr, "magnet", "15");
                Self::default_attr(attr, "alpha", "255");
                Self::default_attr(attr, "movealpha", "255");

                if attr["version"] != SKINS_DTD_VERSION {
                    self.diagnostics.push(format!(
                        "bad theme version : {} (you need version {SKINS_DTD_VERSION})",
                        attr["version"]
                    ));
                    self.errors = true;
                    return;
                }

                let alpha = self.convert_in_range(&attr["alpha"], 1, 255, "alpha") as u32;
                let move_alpha =
                    self.convert_in_range(&attr["movealpha"], 1, 255, "movealpha") as u32;
                self.data.themes.push(ThemeData {
                    tooltip_font: attr["tooltipfont"].clone(),
                    magnet: parse_c_int(&attr["magnet"]),
                    alpha,
                    move_alpha,
                });
            }
            "ThemeInfo" => {
                Self::default_attr(attr, "name", "");
                Self::default_attr(attr, "author", "");
                Self::default_attr(attr, "email", "");
                Self::default_attr(attr, "website", "");
                self.diagnostics.push(format!(
                    "skin: {}  author: {}",
                    attr["name"], attr["author"]
                ));
            }
            "Video" if !self.panel_stack.is_empty() => {
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "width", "0");
                Self::default_attr(attr, "height", "0");
                Self::default_attr(attr, "position", "-1");
                Self::default_attr(attr, "xoffset", "0");
                Self::default_attr(attr, "yoffset", "0");
                Self::default_attr(attr, "xmargin", "0");
                Self::default_attr(attr, "ymargin", "0");
                Self::default_attr(attr, "lefttop", "lefttop");
                Self::default_attr(attr, "rightbottom", "lefttop");
                Self::default_attr(attr, "xkeepratio", "false");
                Self::default_attr(attr, "ykeepratio", "false");
                Self::default_attr(attr, "autoresize", "true");
                Self::default_attr(attr, "help", "");

                let (ref_w, ref_h) = self.resolve_ref_or_record_error(false);
                let mut x = Self::get_dimension(&attr["x"], ref_w);
                let mut y = Self::get_dimension(&attr["y"], ref_h);
                let width = Self::get_dimension(&attr["width"], ref_w);
                let height = Self::get_dimension(&attr["height"], ref_h);
                self.convert_position(
                    &attr["position"],
                    &attr["xoffset"],
                    &attr["yoffset"],
                    &attr["xmargin"],
                    &attr["ymargin"],
                    width,
                    height,
                    ref_w,
                    ref_h,
                    &mut x,
                    &mut y,
                );

                let id = self.unique_id(&attr["id"]);
                let panel_id = self.panel_stack.last().cloned().unwrap_or_default();
                self.data.videos.push(VideoData {
                    id,
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    width,
                    height,
                    left_top: attr["lefttop"].clone(),
                    right_bottom: attr["rightbottom"].clone(),
                    x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                    y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                    visible: attr["visible"].clone(),
                    auto_resize: Self::convert_boolean(&attr["autoresize"]),
                    help: attr["help"].clone(),
                    layer: self.cur_layer,
                    window_id: self.cur_window_id.clone(),
                    layout_id: self.cur_layout_id.clone(),
                    panel_id,
                });
                self.cur_layer += 1;
            }
            "Window" => {
                Self::default_attr(attr, "id", "none");
                Self::default_attr(attr, "visible", "true");
                Self::default_attr(attr, "x", "0");
                Self::default_attr(attr, "y", "0");
                Self::default_attr(attr, "position", "-1");
                Self::default_attr(attr, "xoffset", "0");
                Self::default_attr(attr, "yoffset", "0");
                Self::default_attr(attr, "xmargin", "0");
                Self::default_attr(attr, "ymargin", "0");
                Self::default_attr(attr, "dragdrop", "true");
                Self::default_attr(attr, "playondrop", "true");

                self.cur_window_id = self.unique_id(&attr["id"]);
                let (ref_w, ref_h) = self.resolve_ref_or_record_error(true);
                let x = Self::get_dimension(&attr["x"], ref_w);
                let y = Self::get_dimension(&attr["y"], ref_h);
                self.data.windows.push(WindowData {
                    id: self.cur_window_id.clone(),
                    x_pos: x + self.x_offset,
                    y_pos: y + self.y_offset,
                    position: attr["position"].clone(),
                    x_offset: attr["xoffset"].clone(),
                    y_offset: attr["yoffset"].clone(),
                    x_margin: attr["xmargin"].clone(),
                    y_margin: attr["ymargin"].clone(),
                    visible: Self::convert_boolean(&attr["visible"]),
                    drag_drop: Self::convert_boolean(&attr["dragdrop"]),
                    play_on_drop: Self::convert_boolean(&attr["playondrop"]),
                });
            }
            _ => {}
        }
    }

    /// Handles an XML end element (`SkinParser::handleEndElement`).
    pub fn handle_end_element(&mut self, name: &str) {
        match name {
            "Group" if !self.x_offset_list.is_empty() && !self.y_offset_list.is_empty() => {
                if let (Some(dx), Some(dy)) =
                    (self.x_offset_list.pop(), self.y_offset_list.pop())
                {
                    self.x_offset -= dx;
                    self.y_offset -= dy;
                }
            }
            "Playtree" | "Playlist" => {
                self.cur_tree_id.clear();
            }
            "Popup" | "PopupMenu" if !self.popup_pos_list.is_empty() => {
                self.cur_popup_id.clear();
                self.popup_pos_list.pop();
            }
            "Panel" if !self.panel_stack.is_empty() => {
                self.panel_stack.pop();
            }
            _ => {}
        }
    }

    /// Returns the active list ID (`m_curListId`).
    pub fn cur_list_id(&self) -> &str {
        &self.cur_list_id
    }

    fn resolve_ref_or_record_error(&mut self, to_screen: bool) -> (i32, i32) {
        match self.get_ref_dimensions(to_screen) {
            Some(dims) => dims,
            None => {
                self.diagnostics
                    .push("failure to retrieve parent panel or layout".to_string());
                (0, 0)
            }
        }
    }
}

fn parse_hex_pair(bytes: &[u8]) -> (u32, &[u8]) {
    let mut val = 0u32;
    let mut count = 0usize;
    for &b in bytes.iter().take(2) {
        if let Some(digit) = (b as char).to_digit(16) {
            val = (val << 4) | digit;
            count += 1;
        } else {
            break;
        }
    }
    (val, &bytes[count..])
}

fn parse_c_int(s: &str) -> i32 {
    let s = s.trim_start();
    let mut chars = s.chars().peekable();
    let mut sign = 1i64;
    if let Some(&c) = chars.peek() {
        if c == '-' {
            sign = -1;
            chars.next();
        } else if c == '+' {
            chars.next();
        }
    }
    let mut acc = 0i64;
    for c in chars {
        if let Some(d) = c.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(d as i64);
        } else {
            break;
        }
    }
    (sign * acc).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn parse_c_f64(s: &str) -> f64 {
    let s = s.trim_start();
    let mut end = 0usize;
    let mut seen_dot = false;
    let mut seen_digit = false;
    for (idx, ch) in s.char_indices() {
        if idx == 0 && (ch == '-' || ch == '+') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            seen_digit = true;
            end = idx + ch.len_utf8();
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if !seen_digit {
        return 0.0;
    }
    s[..end].parse::<f64>().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> AttrList {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn color_boolean_and_range_conversions() {
        assert_eq!(SkinParser::convert_color("#1A2b3C"), 0x001A_2B3C);
        assert_eq!(SkinParser::convert_color("invalid"), 0);
        assert!(SkinParser::convert_boolean("true"));
        assert!(!SkinParser::convert_boolean("false"));
        assert!(!SkinParser::convert_boolean("1"));

        let mut parser = SkinParser::new("theme.xml", "/theme", None, 0);
        assert_eq!(parser.convert_in_range("0", 1, 255, "alpha"), 1);
        assert_eq!(parser.convert_in_range("300", 1, 255, "movealpha"), 255);
        assert_eq!(parser.convert_in_range("128", 1, 255, "alpha"), 128);
        assert_eq!(parser.diagnostics().len(), 2);
    }

    #[test]
    fn dimensions_and_relative_positioning() {
        assert_eq!(SkinParser::get_dimension("50%", 800), 400);
        assert_eq!(SkinParser::get_dimension("120px", 800), 120);
        assert_eq!(SkinParser::get_dimension("42", 800), 42);

        let mut parser = SkinParser::new("theme.xml", "/theme", None, 0);
        assert_eq!(parser.get_position("-1"), POS_UNDEF);
        assert_eq!(parser.get_position("Center"), POS_CENTER);
        assert_eq!(parser.get_position("NorthWest"), POS_TOP | POS_LEFT);
        assert_eq!(parser.get_position("SouthEast"), POS_BOTTOM | POS_RIGHT);

        let mut x = 10;
        let mut y = 20;
        parser.convert_position(
            "SouthEast",
            "-5",
            "10px",
            "10%",
            "20",
            200,
            100,
            1000,
            600,
            &mut x,
            &mut y,
        );
        // x = 1000 - 200 - 100 + (-5) = 695; y = 600 - 100 - 20 + 10 = 490
        assert_eq!((x, y), (695, 490));

        // Undefined position applies offsets relative to element dimensions.
        let mut ux = 15;
        let mut uy = 25;
        parser.convert_position(
            "-1",
            "50%",
            "-10%",
            "0",
            "0",
            200,
            100,
            1000,
            600,
            &mut ux,
            &mut uy,
        );
        assert_eq!((ux, uy), (115, 15));
    }

    #[test]
    fn unique_id_generation_and_reservation() {
        let mut parser = SkinParser::new("theme.xml", "/theme", None, 0);
        assert_eq!(parser.unique_id("none"), "_ReservedId_1");
        assert_eq!(parser.unique_id("play_btn"), "play_btn");
        assert_eq!(parser.unique_id("play_btn"), "_ReservedId_2");
        assert_eq!(parser.diagnostics().len(), 1);
    }

    #[test]
    fn element_lifecycle_groups_panels_and_validation() {
        let mut parser = SkinParser::new("theme.xml", "/theme", None, 0);
        parser.set_screen_dimensions(1920, 1080);

        parser.handle_begin_element("Theme", &mut attrs(&[("version", SKINS_DTD_VERSION)]));
        assert!(!parser.has_errors());
        assert_eq!(parser.get_data().themes.len(), 1);
        assert_eq!(parser.get_data().themes[0].alpha, 255);

        parser.handle_begin_element(
            "Window",
            &mut attrs(&[("id", "main"), ("position", "Center")]),
        );
        parser.handle_begin_element(
            "Layout",
            &mut attrs(&[("id", "default"), ("width", "400"), ("height", "200")]),
        );
        assert_eq!(parser.get_data().windows[0].x_pos, (1920 - 400) / 2);
        assert_eq!(parser.get_data().windows[0].y_pos, (1080 - 200) / 2);

        parser.handle_begin_element("Group", &mut attrs(&[("x", "10"), ("y", "20")]));
        parser.handle_begin_element(
            "Button",
            &mut attrs(&[("up", "bmp_up"), ("x", "50%"), ("y", "5")]),
        );
        assert_eq!(parser.get_data().buttons[0].x_pos, 200 + 10);
        assert_eq!(parser.get_data().buttons[0].y_pos, 5 + 20);
        parser.handle_end_element("Group");

        parser.handle_begin_element("Text", &mut attrs(&[("font", "fnt"), ("color", "#010203")]));
        assert_eq!(parser.get_data().texts[0].x_pos, 0);
        assert_eq!(parser.get_data().texts[0].color, 0x0001_0203);
        assert!(parser.status().is_ok());

        // Exceeding include depth flags an error.
        let mut deep_parser = SkinParser::new("inc.xml", "/theme", None, MAX_INCLUDE_DEPTH);
        deep_parser.handle_begin_element("Include", &mut attrs(&[("file", "sub.xml")]));
        assert!(deep_parser.has_errors());
        assert!(deep_parser.status().is_err());
    }
}
