//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/skin_parser.cpp`.
//!
//! Copyright (C) 2004 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//!
//! Upstream provenance: GPL-2.0-or-later (`modules/gui/skins2/parser/skin_parser.cpp`,
//! `skin_parser.hpp`, `builder_data.hpp`, `xmlparser.hpp`).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::{Component, Path, PathBuf};

use crate::prelude::*;

/// Current Skins2 DTD version expected on `<Theme version="...">`.
pub const SKINS_DTD_VERSION: &str = "2.0";

/// Maximum `<Include>` recursion depth allowed by `SkinParser`.
pub const MAX_INCLUDE_DEPTH: u32 = 4;

/// Position flags mirroring `SkinParser::POS_*`.
pub const POS_UNDEF: u32 = 0;
pub const POS_CENTER: u32 = 1;
pub const POS_LEFT: u32 = 2;
pub const POS_RIGHT: u32 = 4;
pub const POS_TOP: u32 = 8;
pub const POS_BOTTOM: u32 = 16;

/// Attribute map passed to `SkinParser::handle_begin_element`.
pub type AttrList = BTreeMap<String, String>;

/// Severity level for parser diagnostics (`msg_Err`, `msg_Warn`, `msg_Info`, `msg_Dbg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

/// Recorded diagnostic message emitted during skin parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserLog {
    pub level: LogLevel,
    pub message: String,
}

/// Screen geometry and directory separator configuration (abstracting `OSFactory`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenContext {
    pub screen_width: i32,
    pub screen_height: i32,
    pub dir_separator: String,
}

impl Default for ScreenContext {
    fn default() -> Self {
        Self {
            screen_width: 1920,
            screen_height: 1080,
            dir_separator: std::path::MAIN_SEPARATOR.to_string(),
        }
    }
}

/// Data structures populated by `SkinParser`, mirroring `BuilderData` (`builder_data.hpp`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuilderData {
    pub list_theme: Vec<ThemeData>,
    pub list_bitmap: Vec<BitmapData>,
    pub list_sub_bitmap: Vec<SubBitmapData>,
    pub list_bitmap_font: Vec<BitmapFontData>,
    pub list_font: Vec<FontData>,
    pub list_popup_menu: Vec<PopupMenuData>,
    pub list_menu_item: Vec<MenuItemData>,
    pub list_menu_separator: Vec<MenuSeparatorData>,
    pub list_window: Vec<WindowData>,
    pub list_layout: Vec<LayoutData>,
    pub list_anchor: Vec<AnchorData>,
    pub list_button: Vec<ButtonData>,
    pub list_checkbox: Vec<CheckboxData>,
    pub list_image: Vec<ImageData>,
    pub list_ini_file: Vec<IniFileData>,
    pub list_panel: Vec<PanelData>,
    pub list_text: Vec<TextData>,
    pub list_radial_slider: Vec<RadialSliderData>,
    pub list_slider: Vec<SliderData>,
    pub list_list: Vec<ListData>,
    pub list_tree: Vec<TreeData>,
    pub list_video: Vec<VideoData>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeData {
    pub tooltipfont: String,
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapData {
    pub id: String,
    pub file_name: String,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapFontData {
    pub id: String,
    pub file: String,
    pub font_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontData {
    pub id: String,
    pub font_file: String,
    pub size: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupMenuData {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemData {
    pub label: String,
    pub action: String,
    pub pos: i32,
    pub popup_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSeparatorData {
    pub pos: i32,
    pub popup_id: String,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniFileData {
    pub id: String,
    pub file: String,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListData {
    pub id: String,
    pub x_pos: i32,
    pub y_pos: i32,
    pub visible: String,
    pub width: i32,
    pub height: i32,
    pub left_top: String,
    pub right_bottom: String,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub font_id: String,
    pub var: String,
    pub bg_image_id: String,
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

/// Parser for the VLC Skins2 XML DTD (`SkinParser`).
#[derive(Debug, Clone)]
pub struct SkinParser {
    path: String,
    data: BuilderData,
    screen: ScreenContext,
    errors: bool,
    cur_bitmap_id: String,
    cur_window_id: String,
    cur_layout_id: String,
    cur_popup_id: String,
    cur_tree_id: String,
    popup_pos_list: Vec<i32>,
    x_offset: i32,
    y_offset: i32,
    x_offset_list: Vec<i32>,
    y_offset_list: Vec<i32>,
    panel_stack: Vec<String>,
    cur_layer: i32,
    id_set: BTreeSet<String>,
    instance_count: u32,
    next_reserved_id: usize,
    include_sources: BTreeMap<String, String>,
    logs: Vec<ParserLog>,
}

impl SkinParser {
    /// Creates a new `SkinParser` rooted at `theme_path`.
    pub fn new(theme_path: impl Into<String>) -> Self {
        Self::with_context(theme_path, ScreenContext::default(), 0)
    }

    /// Creates a `SkinParser` with explicit screen geometry and recursion depth.
    pub fn with_context(
        theme_path: impl Into<String>,
        screen: ScreenContext,
        instance_count: u32,
    ) -> Self {
        let mut id_set = BTreeSet::new();
        id_set.insert("none".to_string());

        Self {
            path: theme_path.into(),
            data: BuilderData::default(),
            screen,
            errors: false,
            cur_bitmap_id: String::new(),
            cur_window_id: String::new(),
            cur_layout_id: String::new(),
            cur_popup_id: String::new(),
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
            next_reserved_id: 1,
            include_sources: BTreeMap::new(),
            logs: Vec::new(),
        }
    }

    /// Registers an in-memory XML payload for `<Include file="..."/>` resolution.
    pub fn register_include(&mut self, relative_file: impl Into<String>, xml_content: impl Into<String>) {
        self.include_sources
            .insert(relative_file.into(), xml_content.into());
    }

    /// Returns a reference to the parsed `BuilderData`.
    pub fn data(&self) -> &BuilderData {
        &self.data
    }

    /// Consumes the parser and returns the parsed `BuilderData`.
    pub fn into_data(self) -> BuilderData {
        self.data
    }

    /// Returns `true` if any validation or parse error was recorded.
    pub fn has_errors(&self) -> bool {
        self.errors
    }

    /// Returns collected diagnostic log messages.
    pub fn logs(&self) -> &[ParserLog] {
        &self.logs
    }

    /// Parses a skin XML string using an embedded self-contained XML event driver.
    pub fn parse_xml_str(&mut self, xml: &str) -> VlcResult<()> {
        let bytes = xml.as_bytes();
        let mut i = 0usize;
        let len = bytes.len();

        while i < len {
            if let Some(rel) = xml[i..].find('<') {
                i += rel;
            } else {
                break;
            }

            if xml[i..].starts_with("<!--") {
                if let Some(end) = xml[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                } else {
                    self.log_err("unterminated XML comment");
                    self.errors = true;
                    return Err(VlcError::InvalidArg("unterminated XML comment".into()));
                }
            }

            if xml[i..].starts_with("<?") {
                if let Some(end) = xml[i + 2..].find("?>") {
                    i += 2 + end + 2;
                    continue;
                } else {
                    self.log_err("unterminated XML processing instruction");
                    self.errors = true;
                    return Err(VlcError::InvalidArg(
                        "unterminated XML processing instruction".into(),
                    ));
                }
            }

            if xml[i..].starts_with("<!") {
                i = skip_doctype_or_cdata(xml, i).map_err(|e| {
                    self.log_err(&e.to_string());
                    self.errors = true;
                    e
                })?;
                continue;
            }

            if xml[i..].starts_with("</") {
                let close_start = i + 2;
                let Some(rel_gt) = xml[close_start..].find('>') else {
                    self.log_err("unterminated closing XML tag");
                    self.errors = true;
                    return Err(VlcError::InvalidArg("unterminated closing XML tag".into()));
                };
                let tag_name = xml[close_start..close_start + rel_gt].trim();
                self.handle_end_element(tag_name);
                i = close_start + rel_gt + 1;
                continue;
            }

            let (tag_name, mut attrs, self_closing, next_idx) =
                parse_start_tag(xml, i).map_err(|e| {
                    self.log_err(&e.to_string());
                    self.errors = true;
                    e
                })?;
            self.handle_begin_element(&tag_name, &mut attrs);
            if self_closing {
                self.handle_end_element(&tag_name);
            }
            i = next_idx;
        }

        if self.errors {
            Err(VlcError::Generic("skin XML validation failed".into()))
        } else {
            Ok(())
        }
    }

    /// Reads and parses a skin XML file from disk.
    pub fn parse_file(&mut self, file_path: &Path) -> VlcResult<()> {
        let xml = std::fs::read_to_string(file_path)
            .map_err(|e| VlcError::Io(format!("failed to read {}: {e}", file_path.display())))?;
        self.parse_xml_str(&xml)
    }

    /// Handles an XML start element, faithfully mirroring `SkinParser::handleBeginElement`.
    pub fn handle_begin_element(&mut self, name: &str, attr: &mut AttrList) {
        if name == "Include" {
            if self.instance_count >= MAX_INCLUDE_DEPTH {
                self.errors = true;
                return;
            }
            if self.missing_attr(attr, name, "file") {
                return;
            }
            let rel_file = attr["file"].clone();
            let full_path = join_with_separator(&self.path, &rel_file, &self.screen.dir_separator);

            if !self.is_allowed_include(&rel_file, &full_path) {
                self.log_err(&format!(
                    "bad theme: Include escapes theme directory: {rel_file}"
                ));
                self.errors = true;
                return;
            }

            self.log_dbg(&format!("opening included XML file: {full_path}"));

            let included_xml = if let Some(src) = self.include_sources.get(&rel_file).cloned() {
                Some(src)
            } else {
                std::fs::read_to_string(&full_path).ok()
            };

            if let Some(xml_text) = included_xml {
                let mut sub = SkinParser::with_context(
                    self.path.clone(),
                    self.screen.clone(),
                    self.instance_count + 1,
                );
                sub.data = std::mem::take(&mut self.data);
                sub.next_reserved_id = self.next_reserved_id;
                sub.include_sources = self.include_sources.clone();
                let _ = sub.parse_xml_str(&xml_text);
                self.data = sub.data;
                self.next_reserved_id = sub.next_reserved_id;
                if sub.errors {
                    self.errors = true;
                }
                self.logs.extend(sub.logs);
            } else {
                self.log_err(&format!("unable to open included XML file: {full_path}"));
                self.errors = true;
            }
        } else if name == "IniFile" {
            if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                return;
            }
            let id = self.unique_id(&attr["id"].clone());
            self.data.list_ini_file.push(IniFileData {
                id,
                file: attr["file"].clone(),
            });
        } else if name == "Anchor" {
            if self.missing_attr(attr, name, "priority") {
                return;
            }
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "points", "(0,0)");
            default_attr(attr, "range", "10");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            self.data.list_anchor.push(AnchorData {
                x_pos: x + self.x_offset,
                y_pos: y + self.y_offset,
                left_top: attr["lefttop"].clone(),
                range: atoi_c(&attr["range"]),
                priority: atoi_c(&attr["priority"]),
                points: attr["points"].clone(),
                layout_id: self.cur_layout_id.clone(),
            });
        } else if name == "Bitmap" {
            if self.missing_attr(attr, name, "id")
                || self.missing_attr(attr, name, "file")
                || self.missing_attr(attr, name, "alphacolor")
            {
                return;
            }
            default_attr(attr, "nbframes", "1");
            default_attr(attr, "fps", "4");
            default_attr(attr, "loop", "0");

            self.cur_bitmap_id = self.unique_id(&attr["id"].clone());
            self.data.list_bitmap.push(BitmapData {
                id: self.cur_bitmap_id.clone(),
                file_name: attr["file"].clone(),
                alpha_color: Self::convert_color(&attr["alphacolor"]),
                nb_frames: atoi_c(&attr["nbframes"]),
                fps: atoi_c(&attr["fps"]),
                nb_loops: atoi_c(&attr["loop"]),
            });
        } else if name == "SubBitmap" {
            if self.missing_attr(attr, name, "id")
                || self.missing_attr(attr, name, "x")
                || self.missing_attr(attr, name, "y")
                || self.missing_attr(attr, name, "width")
                || self.missing_attr(attr, name, "height")
            {
                return;
            }
            default_attr(attr, "nbframes", "1");
            default_attr(attr, "fps", "4");
            default_attr(attr, "loop", "0");

            let id = self.unique_id(&attr["id"].clone());
            self.data.list_sub_bitmap.push(SubBitmapData {
                id,
                parent: self.cur_bitmap_id.clone(),
                x: atoi_c(&attr["x"]),
                y: atoi_c(&attr["y"]),
                width: atoi_c(&attr["width"]),
                height: atoi_c(&attr["height"]),
                nb_frames: atoi_c(&attr["nbframes"]),
                fps: atoi_c(&attr["fps"]),
                nb_loops: atoi_c(&attr["loop"]),
            });
        } else if name == "BitmapFont" {
            if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                return;
            }
            default_attr(attr, "type", "digits");

            let id = self.unique_id(&attr["id"].clone());
            self.data.list_bitmap_font.push(BitmapFontData {
                id,
                file: attr["file"].clone(),
                font_type: attr["type"].clone(),
            });
        } else if name == "PopupMenu" {
            if self.missing_attr(attr, name, "id") {
                return;
            }
            self.popup_pos_list.push(0);
            self.cur_popup_id = self.unique_id(&attr["id"].clone());
            self.data.list_popup_menu.push(PopupMenuData {
                id: self.cur_popup_id.clone(),
            });
        } else if name == "MenuItem" && !self.popup_pos_list.is_empty() {
            if self.missing_attr(attr, name, "label") {
                return;
            }
            default_attr(attr, "action", "none");

            let pos = *self.popup_pos_list.last().unwrap_or(&0);
            self.data.list_menu_item.push(MenuItemData {
                label: attr["label"].clone(),
                action: attr["action"].clone(),
                pos,
                popup_id: self.cur_popup_id.clone(),
            });
            if let Some(last) = self.popup_pos_list.last_mut() {
                *last += 1;
            }
        } else if name == "MenuSeparator" && !self.popup_pos_list.is_empty() {
            let pos = *self.popup_pos_list.last().unwrap_or(&0);
            self.data.list_menu_separator.push(MenuSeparatorData {
                pos,
                popup_id: self.cur_popup_id.clone(),
            });
            if let Some(last) = self.popup_pos_list.last_mut() {
                *last += 1;
            }
        } else if name == "Button" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "up") {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "down", "none");
            default_attr(attr, "over", "none");
            default_attr(attr, "action", "none");
            default_attr(attr, "tooltiptext", "");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_button.push(ButtonData {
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
        } else if name == "Checkbox" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "up1")
                || self.missing_attr(attr, name, "up2")
                || self.missing_attr(attr, name, "state")
            {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "down1", "none");
            default_attr(attr, "over1", "none");
            default_attr(attr, "down2", "none");
            default_attr(attr, "over2", "none");
            default_attr(attr, "action1", "none");
            default_attr(attr, "action2", "none");
            default_attr(attr, "tooltiptext1", "");
            default_attr(attr, "tooltiptext2", "");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_checkbox.push(CheckboxData {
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
        } else if name == "Font" {
            if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "file") {
                return;
            }
            default_attr(attr, "size", "12");

            let id = self.unique_id(&attr["id"].clone());
            self.data.list_font.push(FontData {
                id,
                font_file: attr["file"].clone(),
                size: atoi_c(&attr["size"]),
            });
        } else if name == "Group" {
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");

            let dx = atoi_c(&attr["x"]);
            let dy = atoi_c(&attr["y"]);
            self.x_offset += dx;
            self.y_offset += dy;
            self.x_offset_list.push(dx);
            self.y_offset_list.push(dy);
        } else if name == "Image" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "image") {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "width", "-1");
            default_attr(attr, "height", "-1");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "action", "none");
            default_attr(attr, "action2", "none");
            default_attr(attr, "resize", "mosaic");
            default_attr(attr, "help", "");
            default_attr(attr, "art", "false");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_image.push(ImageData {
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
        } else if name == "Layout" {
            if self.missing_attr(attr, name, "width") || self.missing_attr(attr, name, "height") {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "minwidth", "-1");
            default_attr(attr, "maxwidth", "-1");
            default_attr(attr, "minheight", "-1");
            default_attr(attr, "maxheight", "-1");

            let (ref_width, ref_height) = self.get_ref_dimensions(true);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);

            self.cur_layout_id = self.unique_id(&attr["id"].clone());
            let layout = LayoutData {
                id: self.cur_layout_id.clone(),
                width,
                height,
                min_width: Self::get_dimension(&attr["minwidth"], ref_width),
                max_width: Self::get_dimension(&attr["maxwidth"], ref_width),
                min_height: Self::get_dimension(&attr["minheight"], ref_height),
                max_height: Self::get_dimension(&attr["maxheight"], ref_height),
                window_id: self.cur_window_id.clone(),
            };
            self.update_window_pos(width, height);
            self.data.list_layout.push(layout);
            self.cur_layer = 0;
        } else if name == "Panel" && !self.panel_stack.is_empty() {
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            if self.missing_attr(attr, name, "width") || self.missing_attr(attr, name, "height") {
                return;
            }
            default_attr(attr, "position", "-1");
            default_attr(attr, "xoffset", "0");
            default_attr(attr, "yoffset", "0");
            default_attr(attr, "xmargin", "0");
            default_attr(attr, "ymargin", "0");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let mut x = Self::get_dimension(&attr["x"], ref_width);
            let mut y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);
            self.convert_position(
                &attr["position"],
                &attr["xoffset"],
                &attr["yoffset"],
                &attr["xmargin"],
                &attr["ymargin"],
                width,
                height,
                ref_width,
                ref_height,
                &mut x,
                &mut y,
            );

            let panel_id = self.unique_id("none");
            let parent_panel_id = self.current_panel_id();
            self.data.list_panel.push(PanelData {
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
        } else if (name == "Playlist" || name == "Playtree") && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "id") || self.missing_attr(attr, name, "font") {
                return;
            }
            default_attr(attr, "visible", "true");
            default_attr(
                attr,
                "flat",
                if name == "Playlist" { "true" } else { "false" },
            );
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "width", "0");
            default_attr(attr, "height", "0");
            default_attr(attr, "position", "-1");
            default_attr(attr, "xoffset", "0");
            default_attr(attr, "yoffset", "0");
            default_attr(attr, "xmargin", "0");
            default_attr(attr, "ymargin", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "bgimage", "none");
            default_attr(attr, "itemimage", "none");
            default_attr(attr, "openimage", "none");
            default_attr(attr, "closedimage", "none");
            default_attr(attr, "fgcolor", "#000000");
            default_attr(attr, "playcolor", "#FF0000");
            default_attr(attr, "bgcolor1", "#FFFFFF");
            default_attr(attr, "bgcolor2", "#FFFFFF");
            default_attr(attr, "selcolor", "#0000FF");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let mut x = Self::get_dimension(&attr["x"], ref_width);
            let mut y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);
            self.convert_position(
                &attr["position"],
                &attr["xoffset"],
                &attr["yoffset"],
                &attr["xmargin"],
                &attr["ymargin"],
                width,
                height,
                ref_width,
                ref_height,
                &mut x,
                &mut y,
            );

            self.cur_tree_id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_tree.push(TreeData {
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
        } else if name == "RadialSlider" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "sequence") || self.missing_attr(attr, name, "nbimages")
            {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "minangle", "0");
            default_attr(attr, "maxangle", "360");
            default_attr(attr, "value", "none");
            default_attr(attr, "tooltiptext", "");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_radial_slider.push(RadialSliderData {
                id,
                visible: attr["visible"].clone(),
                x_pos: x + self.x_offset,
                y_pos: y + self.y_offset,
                left_top: attr["lefttop"].clone(),
                right_bottom: attr["rightbottom"].clone(),
                x_keep_ratio: Self::convert_boolean(&attr["xkeepratio"]),
                y_keep_ratio: Self::convert_boolean(&attr["ykeepratio"]),
                sequence: attr["sequence"].clone(),
                nb_images: atoi_c(&attr["nbimages"]),
                min_angle: (atof_c(&attr["minangle"]) * PI / 180.0) as f32,
                max_angle: (atof_c(&attr["maxangle"]) * PI / 180.0) as f32,
                value: attr["value"].clone(),
                tooltip: attr["tooltiptext"].clone(),
                help: attr["help"].clone(),
                layer: self.cur_layer,
                window_id: self.cur_window_id.clone(),
                layout_id: self.cur_layout_id.clone(),
                panel_id,
            });
            self.cur_layer += 1;
        } else if name == "Slider" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "up") || self.missing_attr(attr, name, "points") {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "width", "-1");
            default_attr(attr, "height", "-1");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "down", "none");
            default_attr(attr, "over", "none");
            default_attr(attr, "thickness", "10");
            default_attr(attr, "value", "none");
            default_attr(attr, "tooltiptext", "");
            default_attr(attr, "help", "");

            let new_value = if !self.cur_tree_id.is_empty() {
                "playtree.slider".to_string()
            } else {
                attr["value"].clone()
            };

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_slider.push(SliderData {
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
                thickness: atoi_c(&attr["thickness"]),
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
        } else if name == "SliderBackground" && !self.data.list_slider.is_empty() {
            if self.missing_attr(attr, name, "image") {
                return;
            }
            default_attr(attr, "nbhoriz", "1");
            default_attr(attr, "nbvert", "1");
            default_attr(attr, "padhoriz", "0");
            default_attr(attr, "padvert", "0");

            if let Some(slider) = self.data.list_slider.last_mut() {
                slider.image_id = attr["image"].clone();
                slider.nb_horiz = atoi_c(&attr["nbhoriz"]);
                slider.nb_vert = atoi_c(&attr["nbvert"]);
                slider.pad_horiz = atoi_c(&attr["padhoriz"]);
                slider.pad_vert = atoi_c(&attr["padvert"]);
            }
        } else if name == "Text" && !self.panel_stack.is_empty() {
            if self.missing_attr(attr, name, "font") {
                return;
            }
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "text", "");
            default_attr(attr, "color", "#000000");
            default_attr(attr, "scrolling", "auto");
            default_attr(attr, "alignment", "left");
            default_attr(attr, "focus", "true");
            default_attr(attr, "width", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_text.push(TextData {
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
        } else if name == "Theme" {
            if self.missing_attr(attr, name, "version") {
                return;
            }
            default_attr(attr, "tooltipfont", "defaultfont");
            default_attr(attr, "magnet", "15");
            default_attr(attr, "alpha", "255");
            default_attr(attr, "movealpha", "255");

            if attr["version"] != SKINS_DTD_VERSION {
                self.log_err(&format!(
                    "bad theme version : {} (you need version {SKINS_DTD_VERSION})",
                    attr["version"]
                ));
                self.errors = true;
                return;
            }
            let alpha = self.convert_in_range(&attr["alpha"], 1, 255, "alpha") as u32;
            let move_alpha = self.convert_in_range(&attr["movealpha"], 1, 255, "movealpha") as u32;
            self.data.list_theme.push(ThemeData {
                tooltipfont: attr["tooltipfont"].clone(),
                magnet: atoi_c(&attr["magnet"]),
                alpha,
                move_alpha,
            });
        } else if name == "ThemeInfo" {
            default_attr(attr, "name", "");
            default_attr(attr, "author", "");
            default_attr(attr, "email", "");
            default_attr(attr, "website", "");
            self.log_info(&format!(
                "skin: {}  author: {}",
                attr["name"], attr["author"]
            ));
        } else if name == "Video" && !self.panel_stack.is_empty() {
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "width", "0");
            default_attr(attr, "height", "0");
            default_attr(attr, "position", "-1");
            default_attr(attr, "xoffset", "0");
            default_attr(attr, "yoffset", "0");
            default_attr(attr, "xmargin", "0");
            default_attr(attr, "ymargin", "0");
            default_attr(attr, "lefttop", "lefttop");
            default_attr(attr, "rightbottom", "lefttop");
            default_attr(attr, "xkeepratio", "false");
            default_attr(attr, "ykeepratio", "false");
            default_attr(attr, "autoresize", "true");
            default_attr(attr, "help", "");

            let (ref_width, ref_height) = self.get_ref_dimensions(false);
            let mut x = Self::get_dimension(&attr["x"], ref_width);
            let mut y = Self::get_dimension(&attr["y"], ref_height);
            let width = Self::get_dimension(&attr["width"], ref_width);
            let height = Self::get_dimension(&attr["height"], ref_height);
            self.convert_position(
                &attr["position"],
                &attr["xoffset"],
                &attr["yoffset"],
                &attr["xmargin"],
                &attr["ymargin"],
                width,
                height,
                ref_width,
                ref_height,
                &mut x,
                &mut y,
            );

            let id = self.unique_id(&attr["id"].clone());
            let panel_id = self.current_panel_id();
            self.data.list_video.push(VideoData {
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
        } else if name == "Window" {
            default_attr(attr, "id", "none");
            default_attr(attr, "visible", "true");
            default_attr(attr, "x", "0");
            default_attr(attr, "y", "0");
            default_attr(attr, "position", "-1");
            default_attr(attr, "xoffset", "0");
            default_attr(attr, "yoffset", "0");
            default_attr(attr, "xmargin", "0");
            default_attr(attr, "ymargin", "0");
            default_attr(attr, "dragdrop", "true");
            default_attr(attr, "playondrop", "true");

            self.cur_window_id = self.unique_id(&attr["id"].clone());
            let (ref_width, ref_height) = self.get_ref_dimensions(true);
            let x = Self::get_dimension(&attr["x"], ref_width);
            let y = Self::get_dimension(&attr["y"], ref_height);
            self.data.list_window.push(WindowData {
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
    }

    /// Handles an XML end element, faithfully mirroring `SkinParser::handleEndElement`.
    pub fn handle_end_element(&mut self, name: &str) {
        if name == "Group" && !self.x_offset_list.is_empty() && !self.y_offset_list.is_empty() {
            if let (Some(dx), Some(dy)) = (self.x_offset_list.pop(), self.y_offset_list.pop()) {
                self.x_offset -= dx;
                self.y_offset -= dy;
            }
        } else if name == "Playtree" || name == "Playlist" {
            self.cur_tree_id.clear();
        } else if name == "Popup" && !self.popup_pos_list.is_empty() {
            self.cur_popup_id.clear();
            self.popup_pos_list.pop();
        } else if name == "Panel" && !self.panel_stack.is_empty() {
            self.panel_stack.pop();
        }
    }

    /// Mirrors `SkinParser::convertBoolean`.
    pub fn convert_boolean(value: &str) -> bool {
        value == "true"
    }

    /// Mirrors `SkinParser::convertColor` (`#RRGGBB` -> `0x00RRGGBB`).
    pub fn convert_color(transcolor: &str) -> u32 {
        let Some(hex) = transcolor.strip_prefix('#') else {
            return 0;
        };
        if hex.len() < 6 {
            return 0;
        }
        let r = u32::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u32::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u32::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        (r << 16) | (g << 8) | b
    }

    /// Mirrors `SkinParser::convertInRange`: parses integer and clamps to `[min_value, max_value]`.
    pub fn convert_in_range(
        &mut self,
        value: &str,
        min_value: i32,
        max_value: i32,
        attribute: &str,
    ) -> i32 {
        let int_value = atoi_c(value);
        if int_value < min_value {
            self.log_warn(&format!(
                "value of \"{attribute}\" attribute ({int_value}) is out of the expected range [{min_value}, {max_value}], using {min_value} instead"
            ));
            min_value
        } else if int_value > max_value {
            self.log_warn(&format!(
                "value of \"{attribute}\" attribute ({int_value}) is out of the expected range [{min_value}, {max_value}], using {max_value} instead"
            ));
            max_value
        } else {
            int_value
        }
    }

    /// Mirrors `SkinParser::generateId`: produces `_ReservedId_<n>`.
    pub fn generate_id(&mut self) -> String {
        let id = format!("_ReservedId_{}", self.next_reserved_id);
        self.next_reserved_id += 1;
        id
    }

    /// Mirrors `SkinParser::uniqueId`: returns `id` if unused, else generates a reserved ID.
    pub fn unique_id(&mut self, id: &str) -> String {
        let new_id = if self.id_set.contains(id) {
            if id != "none" {
                self.log_warn(&format!("non-unique id: {id}"));
            }
            self.generate_id()
        } else {
            id.to_string()
        };
        self.id_set.insert(new_id.clone());
        new_id
    }

    /// Mirrors `SkinParser::getDimension`: handles `%`, `px`, and integer strings.
    pub fn get_dimension(value: &str, ref_dimension: i32) -> i32 {
        if let Some(pos) = value.find('%') {
            let val = atoi_c(&value[..pos]);
            return val * ref_dimension / 100;
        }
        if let Some(pos) = value.find("px") {
            return atoi_c(&value[..pos]);
        }
        atoi_c(value)
    }

    /// Mirrors `SkinParser::getPosition`.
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
            _ => {
                self.log_err(&format!("unknown value '{position}' for position"));
                POS_UNDEF
            }
        }
    }

    /// Mirrors `SkinParser::convertPosition`.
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
        p_x: &mut i32,
        p_y: &mut i32,
    ) {
        let pos = self.get_position(position);
        if pos != POS_UNDEF {
            let i_x_offset = Self::get_dimension(x_offset, ref_width);
            let i_y_offset = Self::get_dimension(y_offset, ref_height);
            let i_x_margin = Self::get_dimension(x_margin, ref_width);
            let i_y_margin = Self::get_dimension(y_margin, ref_height);

            if (pos & POS_LEFT) != 0 {
                *p_x = i_x_margin;
            } else if (pos & POS_RIGHT) != 0 {
                *p_x = ref_width - width - i_x_margin;
            } else {
                *p_x = (ref_width - width) / 2;
            }

            if (pos & POS_TOP) != 0 {
                *p_y = i_y_margin;
            } else if (pos & POS_BOTTOM) != 0 {
                *p_y = ref_height - height - i_y_margin;
            } else {
                *p_y = (ref_height - height) / 2;
            }

            *p_x += i_x_offset;
            *p_y += i_y_offset;
        } else {
            let i_x_offset = Self::get_dimension(x_offset, width);
            let i_y_offset = Self::get_dimension(y_offset, height);

            *p_x += i_x_offset;
            *p_y += i_y_offset;
        }
    }

    fn current_panel_id(&self) -> String {
        self.panel_stack
            .last()
            .cloned()
            .unwrap_or_else(|| "none".to_string())
    }

    fn missing_attr(&mut self, attr: &AttrList, element_name: &str, key: &str) -> bool {
        if !attr.contains_key(key) {
            self.log_err(&format!(
                "bad theme (element: {element_name}, missing attribute: {key})"
            ));
            self.errors = true;
            true
        } else {
            false
        }
    }

    fn get_ref_dimensions(&mut self, to_screen: bool) -> (i32, i32) {
        if to_screen {
            return (self.screen.screen_width, self.screen.screen_height);
        }

        let panel_id = self.current_panel_id();
        if panel_id != "none" {
            if let Some(panel) = self.data.list_panel.iter().find(|p| p.id == panel_id) {
                return (panel.width, panel.height);
            }
        } else if let Some(layout) = self.data.list_layout.last() {
            return (layout.width, layout.height);
        }

        self.log_err("failure to retrieve parent panel or layout");
        (0, 0)
    }

    fn update_window_pos(&mut self, width: i32, height: i32) {
        let Some(mut win) = self.data.list_window.pop() else {
            return;
        };
        let (ref_width, ref_height) = self.get_ref_dimensions(true);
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
        self.data.list_window.push(win);
    }

    fn is_allowed_include(&self, rel_file: &str, full_path: &str) -> bool {
        if self.include_sources.contains_key(rel_file) {
            return is_lexical_sub_path(Path::new(&self.path), Path::new(full_path));
        }
        is_sub_path(Path::new(&self.path), Path::new(full_path))
    }

    fn log_err(&mut self, message: &str) {
        self.logs.push(ParserLog {
            level: LogLevel::Error,
            message: message.to_string(),
        });
    }

    fn log_warn(&mut self, message: &str) {
        self.logs.push(ParserLog {
            level: LogLevel::Warn,
            message: message.to_string(),
        });
    }

    fn log_info(&mut self, message: &str) {
        self.logs.push(ParserLog {
            level: LogLevel::Info,
            message: message.to_string(),
        });
    }

    fn log_dbg(&mut self, message: &str) {
        self.logs.push(ParserLog {
            level: LogLevel::Debug,
            message: message.to_string(),
        });
    }
}

/// Checks if `path` resolves inside `base` (equivalent to `isSubPath` with `realpath`).
pub fn is_sub_path(base: &Path, path: &Path) -> bool {
    let Ok(base_real) = std::fs::canonicalize(base) else {
        return false;
    };
    let Ok(path_real) = std::fs::canonicalize(path) else {
        return false;
    };
    path_real.starts_with(&base_real) && path_real != base_real
}

/// Lexical subpath check for virtual/in-memory include paths without filesystem access.
pub fn is_lexical_sub_path(base: &Path, path: &Path) -> bool {
    let norm_base = normalize_lexical(base);
    let norm_path = normalize_lexical(path);
    norm_path.starts_with(&norm_base) && norm_path != norm_base
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn join_with_separator(base: &str, rel: &str, sep: &str) -> String {
    if base.is_empty() {
        return rel.to_string();
    }
    if base.ends_with(sep) {
        format!("{base}{rel}")
    } else {
        format!("{base}{sep}{rel}")
    }
}

fn default_attr(attr: &mut AttrList, key: &str, default_val: &str) {
    if !attr.contains_key(key) {
        attr.insert(key.to_string(), default_val.to_string());
    }
}

/// C `atoi`-compatible integer prefix parser.
fn atoi_c(s: &str) -> i32 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }
    let mut chars = trimmed.char_indices();
    let mut end = 0usize;
    if let Some((_, first)) = chars.next() {
        if first == '+' || first == '-' || first.is_ascii_digit() {
            end = first.len_utf8();
        } else {
            return 0;
        }
    }
    for (idx, ch) in chars {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i32>().unwrap_or(0)
}

/// C `atof`-compatible floating-point prefix parser.
fn atof_c(s: &str) -> f64 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0.0;
    }
    let bytes = trimmed.as_bytes();
    let mut idx = 0usize;
    if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
        idx += 1;
    }
    let mut has_digits = false;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        has_digits = true;
        idx += 1;
    }
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            has_digits = true;
            idx += 1;
        }
    }
    if !has_digits {
        return 0.0;
    }
    if idx < bytes.len() && (bytes[idx] == b'e' || bytes[idx] == b'E') {
        let exp_start = idx;
        idx += 1;
        if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
            idx += 1;
        }
        let exp_digits_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == exp_digits_start {
            idx = exp_start;
        }
    }
    trimmed[..idx].parse::<f64>().unwrap_or(0.0)
}

fn skip_doctype_or_cdata(xml: &str, start: usize) -> VlcResult<usize> {
    if xml[start..].starts_with("<![CDATA[") {
        let Some(end) = xml[start + 9..].find("]]>") else {
            return Err(VlcError::InvalidArg("unterminated CDATA section".into()));
        };
        return Ok(start + 9 + end + 3);
    }

    let bytes = xml.as_bytes();
    let mut i = start + 2;
    let mut in_quote: Option<u8> = None;
    let mut bracket_depth = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == q {
                in_quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            in_quote = Some(b);
        } else if b == b'[' {
            bracket_depth += 1;
        } else if b == b']' && bracket_depth > 0 {
            bracket_depth -= 1;
        } else if b == b'>' && bracket_depth == 0 {
            return Ok(i + 1);
        }
        i += 1;
    }
    Err(VlcError::InvalidArg("unterminated <! ...> declaration".into()))
}

fn parse_start_tag(xml: &str, start: usize) -> VlcResult<(String, AttrList, bool, usize)> {
    let bytes = xml.as_bytes();
    let mut i = start + 1;
    let len = bytes.len();

    while i < len && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let name_start = i;
    while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
        i += 1;
    }
    let tag_name = xml[name_start..i].to_string();
    if tag_name.is_empty() {
        return Err(VlcError::InvalidArg("empty XML tag name".into()));
    }

    let mut attrs = AttrList::new();
    let mut self_closing = false;

    loop {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            return Err(VlcError::InvalidArg(format!(
                "unterminated start tag <{tag_name}>"
            )));
        }
        if bytes[i] == b'>' {
            i += 1;
            break;
        }
        if bytes[i] == b'/' {
            if i + 1 < len && bytes[i + 1] == b'>' {
                self_closing = true;
                i += 2;
                break;
            }
            return Err(VlcError::InvalidArg(format!(
                "unexpected '/' inside tag <{tag_name}>"
            )));
        }

        let attr_name_start = i;
        while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'>' {
            i += 1;
        }
        let attr_name = xml[attr_name_start..i].to_string();
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            return Err(VlcError::InvalidArg(format!(
                "expected '=' after attribute {attr_name} in <{tag_name}>"
            )));
        }
        i += 1;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return Err(VlcError::InvalidArg(format!(
                "expected quoted value for attribute {attr_name} in <{tag_name}>"
            )));
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < len && bytes[i] != quote {
            i += 1;
        }
        if i >= len {
            return Err(VlcError::InvalidArg(format!(
                "unterminated attribute value for {attr_name} in <{tag_name}>"
            )));
        }
        let raw_val = &xml[val_start..i];
        i += 1;
        attrs.insert(attr_name, decode_xml_entities(raw_val));
    }

    Ok((tag_name, attrs, self_closing, i))
}

fn decode_xml_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_boolean_dimension_and_range_helpers() {
        assert_eq!(SkinParser::convert_color("#FF8020"), 0x00FF_8020);
        assert_eq!(SkinParser::convert_color("#1a2b3c"), 0x001A_2B3C);
        assert_eq!(SkinParser::convert_color("invalid"), 0);

        assert!(SkinParser::convert_boolean("true"));
        assert!(!SkinParser::convert_boolean("false"));
        assert!(!SkinParser::convert_boolean("1"));

        assert_eq!(SkinParser::get_dimension("50%", 400), 200);
        assert_eq!(SkinParser::get_dimension("42px", 400), 42);
        assert_eq!(SkinParser::get_dimension("-1", 400), -1);

        let mut parser = SkinParser::new("/theme");
        assert_eq!(parser.convert_in_range("0", 1, 255, "alpha"), 1);
        assert_eq!(parser.convert_in_range("300", 1, 255, "movealpha"), 255);
        assert_eq!(parser.convert_in_range("128", 1, 255, "alpha"), 128);
        assert_eq!(parser.logs().len(), 2);
    }

    #[test]
    fn test_theme_window_layout_panel_and_controls() {
        let xml = r#"<?xml version="1.0"?>
        <!DOCTYPE Theme PUBLIC "-//VideoLAN//DTD VLC Skins V2.0//EN" "skin.dtd">
        <Theme version="2.0" alpha="300">
            <ThemeInfo name="TestSkin" author="Tester"/>
            <Window id="main" position="Center" xoffset="10" yoffset="-5">
                <Layout id="normal" width="50%" height="200">
                    <Group x="5" y="10">
                        <Button id="play" up="play_up" x="20" y="50%"/>
                        <Panel width="100" height="80" position="SouthEast" xmargin="10" ymargin="10">
                            <Slider up="knob" points="(0,0),(100,0)" value="time">
                                <SliderBackground image="track" nbhoriz="2" padhoriz="4"/>
                            </Slider>
                            <RadialSlider sequence="vol" nbimages="12" minangle="0" maxangle="180"/>
                        </Panel>
                    </Group>
                    <Playtree id="tree1" font="f1">
                        <Slider up="tknob" points="(0,0),(0,50)" value="ignored"/>
                    </Playtree>
                </Layout>
            </Window>
        </Theme>"#;

        let ctx = ScreenContext {
            screen_width: 1000,
            screen_height: 800,
            dir_separator: "/".to_string(),
        };
        let mut parser = SkinParser::with_context("/themes/sample", ctx, 0);
        parser.parse_xml_str(xml).expect("valid skin XML");

        let data = parser.data();
        assert_eq!(data.list_theme.len(), 1);
        assert_eq!(data.list_theme[0].alpha, 255);

        assert_eq!(data.list_layout.len(), 1);
        assert_eq!(data.list_layout[0].width, 500);
        assert_eq!(data.list_layout[0].height, 200);

        // Window centered inside 1000x800 for 500x200 layout => (250 + 10, 300 - 5)
        assert_eq!(data.list_window[0].x_pos, 260);
        assert_eq!(data.list_window[0].y_pos, 295);

        // Button inside Group(5,10) with layout ref 500x200
        assert_eq!(data.list_button[0].x_pos, 25);
        assert_eq!(data.list_button[0].y_pos, 110);
        assert_eq!(data.list_button[0].layer, 0);

        // Panel at SouthEast with margin 10 inside 500x200 + Group(5,10) => (395, 120)
        assert_eq!(data.list_panel[0].x_pos, 395);
        assert_eq!(data.list_panel[0].y_pos, 120);

        // Slider inside Panel inherits SliderBackground and uses panel layer
        assert_eq!(data.list_slider[0].image_id, "track");
        assert_eq!(data.list_slider[0].nb_horiz, 2);
        assert_eq!(data.list_slider[0].pad_horiz, 4);

        // RadialSlider angle conversion (180 deg -> PI rad)
        assert!((data.list_radial_slider[0].max_angle - PI as f32).abs() < 1e-5);

        // Slider inside Playtree gets forced value "playtree.slider"
        assert_eq!(data.list_slider[1].value, "playtree.slider");
    }

    #[test]
    fn test_include_traversal_and_version_validation() {
        let mut parser = SkinParser::new("/themes/my_skin");
        parser.register_include("../escape.xml", r#"<Theme version="2.0"/>"#);
        let escape_xml = r#"<Theme version="2.0"><Include file="../escape.xml"/></Theme>"#;
        assert!(parser.parse_xml_str(escape_xml).is_err());
        assert!(parser.has_errors());

        let mut bad_ver = SkinParser::new("/themes/my_skin");
        assert!(bad_ver.parse_xml_str(r#"<Theme version="1.0"/>"#).is_err());
        assert!(bad_ver.has_errors());
    }

    #[test]
    fn test_unique_id_and_include_nesting() {
        let mut parser = SkinParser::with_context(
            "/themes/my_skin",
            ScreenContext {
                screen_width: 800,
                screen_height: 600,
                dir_separator: "/".to_string(),
            },
            0,
        );
        parser.register_include(
            "sub/fonts.xml",
            r#"<Font id="mainfont" file="a.ttf" size="14"/><Font id="mainfont" file="b.ttf"/>"#,
        );
        let xml = r#"<Theme version="2.0"><Include file="sub/fonts.xml"/></Theme>"#;
        parser.parse_xml_str(xml).expect("valid include");
        let fonts = &parser.data().list_font;
        assert_eq!(fonts.len(), 2);
        assert_eq!(fonts[0].id, "mainfont");
        assert_eq!(fonts[1].id, "_ReservedId_1");
    }
}
