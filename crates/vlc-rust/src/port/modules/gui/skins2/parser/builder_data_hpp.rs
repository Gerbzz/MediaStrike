//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/builder_data.hpp`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teuliere <ipkiss@via.ecp.fr>
//!
//! Upstream provenance: GPL-2.0-or-later
//! (This program is free software; you can redistribute it and/or modify it under
//! the terms of the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.)
//!
//! Data structures used to store parsed XML elements from VLC skins2 theme
//! descriptions before they are instantiated by the skin builder.

#[allow(unused_imports)]
use crate::prelude::*;

/// Theme-level global configuration element.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Theme {
    pub tooltipfont: String,
    pub magnet: i32,
    pub alpha: u32,
    pub move_alpha: u32,
}

impl Theme {
    /// Creates a new [`Theme`] definition.
    pub fn new(tooltipfont: impl Into<String>, magnet: i32, alpha: u32, move_alpha: u32) -> Self {
        Self {
            tooltipfont: tooltipfont.into(),
            magnet,
            alpha,
            move_alpha,
        }
    }
}

/// Bitmap resource definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bitmap {
    pub id: String,
    pub file_name: String,
    pub alpha_color: u32,
    pub nb_frames: i32,
    pub fps: i32,
    pub nb_loops: i32,
}

impl Bitmap {
    /// Creates a new [`Bitmap`] definition.
    pub fn new(
        id: impl Into<String>,
        file_name: impl Into<String>,
        alpha_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Self {
        Self {
            id: id.into(),
            file_name: file_name.into(),
            alpha_color,
            nb_frames,
            fps,
            nb_loops,
        }
    }
}

/// Sub-bitmap region referencing a parent [`Bitmap`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubBitmap {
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

impl SubBitmap {
    /// Creates a new [`SubBitmap`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        parent: impl Into<String>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Self {
        Self {
            id: id.into(),
            parent: parent.into(),
            x,
            y,
            width,
            height,
            nb_frames,
            fps,
            nb_loops,
        }
    }
}

/// Bitmap font resource definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitmapFont {
    pub id: String,
    pub file: String,
    pub font_type: String,
}

impl BitmapFont {
    /// Creates a new [`BitmapFont`] definition.
    pub fn new(
        id: impl Into<String>,
        file: impl Into<String>,
        font_type: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            file: file.into(),
            font_type: font_type.into(),
        }
    }
}

/// TrueType/scalable font resource definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Font {
    pub id: String,
    pub font_file: String,
    pub size: i32,
}

impl Font {
    /// Creates a new [`Font`] definition.
    pub fn new(id: impl Into<String>, font_file: impl Into<String>, size: i32) -> Self {
        Self {
            id: id.into(),
            font_file: font_file.into(),
            size,
        }
    }
}

/// Popup menu container definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PopupMenu {
    pub id: String,
}

impl PopupMenu {
    /// Creates a new [`PopupMenu`] definition.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Entry inside a [`PopupMenu`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuItem {
    pub label: String,
    pub action: String,
    pub pos: i32,
    pub popup_id: String,
}

impl MenuItem {
    /// Creates a new [`MenuItem`] definition.
    pub fn new(
        label: impl Into<String>,
        action: impl Into<String>,
        pos: i32,
        popup_id: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            action: action.into(),
            pos,
            popup_id: popup_id.into(),
        }
    }
}

/// Separator inside a [`PopupMenu`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuSeparator {
    pub pos: i32,
    pub popup_id: String,
}

impl MenuSeparator {
    /// Creates a new [`MenuSeparator`] definition.
    pub fn new(pos: i32, popup_id: impl Into<String>) -> Self {
        Self {
            pos,
            popup_id: popup_id.into(),
        }
    }
}

/// Top-level skin window definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Window {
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

impl Window {
    /// Creates a new [`Window`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        position: impl Into<String>,
        x_offset: impl Into<String>,
        y_offset: impl Into<String>,
        x_margin: impl Into<String>,
        y_margin: impl Into<String>,
        visible: bool,
        drag_drop: bool,
        play_on_drop: bool,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            position: position.into(),
            x_offset: x_offset.into(),
            y_offset: y_offset.into(),
            x_margin: x_margin.into(),
            y_margin: y_margin.into(),
            visible,
            drag_drop,
            play_on_drop,
        }
    }
}

/// Window layout variant definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub window_id: String,
}

impl Layout {
    /// Creates a new [`Layout`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
        window_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            window_id: window_id.into(),
        }
    }
}

/// Magnetic snapping anchor point belonging to a [`Layout`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Anchor {
    pub x_pos: i32,
    pub y_pos: i32,
    pub left_top: String,
    pub range: i32,
    pub priority: i32,
    pub points: String,
    pub layout_id: String,
}

impl Anchor {
    /// Creates a new [`Anchor`] definition.
    pub fn new(
        x_pos: i32,
        y_pos: i32,
        left_top: impl Into<String>,
        range: i32,
        priority: i32,
        points: impl Into<String>,
        layout_id: impl Into<String>,
    ) -> Self {
        Self {
            x_pos,
            y_pos,
            left_top: left_top.into(),
            range,
            priority,
            points: points.into(),
            layout_id: layout_id.into(),
        }
    }
}

/// Push button control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Button {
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

impl Button {
    /// Creates a new [`Button`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        visible: impl Into<String>,
        up_id: impl Into<String>,
        down_id: impl Into<String>,
        over_id: impl Into<String>,
        action_id: impl Into<String>,
        tooltip: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            visible: visible.into(),
            up_id: up_id.into(),
            down_id: down_id.into(),
            over_id: over_id.into(),
            action_id: action_id.into(),
            tooltip: tooltip.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Two-state checkbox control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Checkbox {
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

impl Checkbox {
    /// Creates a new [`Checkbox`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        visible: impl Into<String>,
        up1_id: impl Into<String>,
        down1_id: impl Into<String>,
        over1_id: impl Into<String>,
        up2_id: impl Into<String>,
        down2_id: impl Into<String>,
        over2_id: impl Into<String>,
        state: impl Into<String>,
        action1: impl Into<String>,
        action2: impl Into<String>,
        tooltip1: impl Into<String>,
        tooltip2: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            visible: visible.into(),
            up1_id: up1_id.into(),
            down1_id: down1_id.into(),
            over1_id: over1_id.into(),
            up2_id: up2_id.into(),
            down2_id: down2_id.into(),
            over2_id: over2_id.into(),
            state: state.into(),
            action1: action1.into(),
            action2: action2.into(),
            tooltip1: tooltip1.into(),
            tooltip2: tooltip2.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Static or interactive image control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Image {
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

impl Image {
    /// Creates a new [`Image`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        visible: impl Into<String>,
        bmp_id: impl Into<String>,
        action_id: impl Into<String>,
        action2_id: impl Into<String>,
        resize: impl Into<String>,
        help: impl Into<String>,
        art: bool,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            width,
            height,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            visible: visible.into(),
            bmp_id: bmp_id.into(),
            action_id: action_id.into(),
            action2_id: action2_id.into(),
            resize: resize.into(),
            help: help.into(),
            art,
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// INI configuration file association.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IniFile {
    pub id: String,
    pub file: String,
}

impl IniFile {
    /// Creates a new [`IniFile`] definition.
    pub fn new(id: impl Into<String>, file: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            file: file.into(),
        }
    }
}

/// Grouping panel container control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Panel {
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

impl Panel {
    /// Creates a new [`Panel`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        width: i32,
        height: i32,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            width,
            height,
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Text label control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text {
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

impl Text {
    /// Creates a new [`Text`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        visible: impl Into<String>,
        font_id: impl Into<String>,
        text: impl Into<String>,
        width: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        color: u32,
        scrolling: impl Into<String>,
        alignment: impl Into<String>,
        focus: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            visible: visible.into(),
            font_id: font_id.into(),
            text: text.into(),
            width,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            color,
            scrolling: scrolling.into(),
            alignment: alignment.into(),
            focus: focus.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Radial (rotary) slider control definition.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RadialSlider {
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

impl RadialSlider {
    /// Creates a new [`RadialSlider`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        visible: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        sequence: impl Into<String>,
        nb_images: i32,
        min_angle: f32,
        max_angle: f32,
        value: impl Into<String>,
        tooltip: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            visible: visible.into(),
            x_pos,
            y_pos,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            sequence: sequence.into(),
            nb_images,
            min_angle,
            max_angle,
            value: value.into(),
            tooltip: tooltip.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Linear/path slider control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Slider {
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

impl Slider {
    /// Creates a new [`Slider`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        visible: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        up_id: impl Into<String>,
        down_id: impl Into<String>,
        over_id: impl Into<String>,
        points: impl Into<String>,
        thickness: i32,
        value: impl Into<String>,
        image_id: impl Into<String>,
        nb_horiz: i32,
        nb_vert: i32,
        pad_horiz: i32,
        pad_vert: i32,
        tooltip: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            visible: visible.into(),
            x_pos,
            y_pos,
            width,
            height,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            up_id: up_id.into(),
            down_id: down_id.into(),
            over_id: over_id.into(),
            points: points.into(),
            thickness,
            value: value.into(),
            image_id: image_id.into(),
            nb_horiz,
            nb_vert,
            pad_horiz,
            pad_vert,
            tooltip: tooltip.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Flat list control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct List {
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

impl List {
    /// Creates a new [`List`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        visible: impl Into<String>,
        width: i32,
        height: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        font_id: impl Into<String>,
        var: impl Into<String>,
        bg_image_id: impl Into<String>,
        fg_color: impl Into<String>,
        play_color: impl Into<String>,
        bg_color1: impl Into<String>,
        bg_color2: impl Into<String>,
        sel_color: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            visible: visible.into(),
            width,
            height,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            font_id: font_id.into(),
            var: var.into(),
            bg_image_id: bg_image_id.into(),
            fg_color: fg_color.into(),
            play_color: play_color.into(),
            bg_color1: bg_color1.into(),
            bg_color2: bg_color2.into(),
            sel_color: sel_color.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Hierarchical tree control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tree {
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

impl Tree {
    /// Creates a new [`Tree`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        visible: impl Into<String>,
        flat: impl Into<String>,
        width: i32,
        height: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        font_id: impl Into<String>,
        var: impl Into<String>,
        bg_image_id: impl Into<String>,
        item_image_id: impl Into<String>,
        open_image_id: impl Into<String>,
        closed_image_id: impl Into<String>,
        fg_color: impl Into<String>,
        play_color: impl Into<String>,
        bg_color1: impl Into<String>,
        bg_color2: impl Into<String>,
        sel_color: impl Into<String>,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            visible: visible.into(),
            flat: flat.into(),
            width,
            height,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            font_id: font_id.into(),
            var: var.into(),
            bg_image_id: bg_image_id.into(),
            item_image_id: item_image_id.into(),
            open_image_id: open_image_id.into(),
            closed_image_id: closed_image_id.into(),
            fg_color: fg_color.into(),
            play_color: play_color.into(),
            bg_color1: bg_color1.into(),
            bg_color2: bg_color2.into(),
            sel_color: sel_color.into(),
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Embedded video viewport control definition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Video {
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

impl Video {
    /// Creates a new [`Video`] definition.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        left_top: impl Into<String>,
        right_bottom: impl Into<String>,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
        visible: impl Into<String>,
        auto_resize: bool,
        help: impl Into<String>,
        layer: i32,
        window_id: impl Into<String>,
        layout_id: impl Into<String>,
        panel_id: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            x_pos,
            y_pos,
            width,
            height,
            left_top: left_top.into(),
            right_bottom: right_bottom.into(),
            x_keep_ratio,
            y_keep_ratio,
            visible: visible.into(),
            auto_resize,
            help: help.into(),
            layer,
            window_id: window_id.into(),
            layout_id: layout_id.into(),
            panel_id: panel_id.into(),
        }
    }
}

/// Structure for mapping data from a skins2 XML file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuilderData {
    pub list_theme: Vec<Theme>,
    pub list_bitmap: Vec<Bitmap>,
    pub list_sub_bitmap: Vec<SubBitmap>,
    pub list_bitmap_font: Vec<BitmapFont>,
    pub list_font: Vec<Font>,
    pub list_popup_menu: Vec<PopupMenu>,
    pub list_menu_item: Vec<MenuItem>,
    pub list_menu_separator: Vec<MenuSeparator>,
    pub list_window: Vec<Window>,
    pub list_layout: Vec<Layout>,
    pub list_anchor: Vec<Anchor>,
    pub list_button: Vec<Button>,
    pub list_checkbox: Vec<Checkbox>,
    pub list_image: Vec<Image>,
    pub list_ini_file: Vec<IniFile>,
    pub list_panel: Vec<Panel>,
    pub list_text: Vec<Text>,
    pub list_radial_slider: Vec<RadialSlider>,
    pub list_slider: Vec<Slider>,
    pub list_list: Vec<List>,
    pub list_tree: Vec<Tree>,
    pub list_video: Vec<Video>,
}

impl BuilderData {
    /// Creates an empty [`BuilderData`] container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the total number of parsed elements across all collections.
    pub fn total_elements(&self) -> usize {
        self.list_theme.len()
            + self.list_bitmap.len()
            + self.list_sub_bitmap.len()
            + self.list_bitmap_font.len()
            + self.list_font.len()
            + self.list_popup_menu.len()
            + self.list_menu_item.len()
            + self.list_menu_separator.len()
            + self.list_window.len()
            + self.list_layout.len()
            + self.list_anchor.len()
            + self.list_button.len()
            + self.list_checkbox.len()
            + self.list_image.len()
            + self.list_ini_file.len()
            + self.list_panel.len()
            + self.list_text.len()
            + self.list_radial_slider.len()
            + self.list_slider.len()
            + self.list_list.len()
            + self.list_tree.len()
            + self.list_video.len()
    }

    /// Returns `true` when every element list in the container is empty.
    pub fn is_empty(&self) -> bool {
        self.total_elements() == 0
    }

    /// Clears all parsed element lists.
    pub fn clear(&mut self) {
        self.list_theme.clear();
        self.list_bitmap.clear();
        self.list_sub_bitmap.clear();
        self.list_bitmap_font.clear();
        self.list_font.clear();
        self.list_popup_menu.clear();
        self.list_menu_item.clear();
        self.list_menu_separator.clear();
        self.list_window.clear();
        self.list_layout.clear();
        self.list_anchor.clear();
        self.list_button.clear();
        self.list_checkbox.clear();
        self.list_image.clear();
        self.list_ini_file.clear();
        self.list_panel.clear();
        self.list_text.clear();
        self.list_radial_slider.clear();
        self.list_slider.clear();
        self.list_list.clear();
        self.list_tree.clear();
        self.list_video.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_data_starts_empty_and_tracks_elements() {
        let mut data = BuilderData::new();
        assert!(data.is_empty());
        assert_eq!(data.total_elements(), 0);

        data.list_theme.push(Theme::new("default", 15, 255, 128));
        data.list_bitmap
            .push(Bitmap::new("main_bmp", "main.png", 0xFF00FF, 4, 10, 0));
        data.list_window.push(Window::new(
            "main_win", 10, 20, "Center", "0", "0", "0", "0", true, true, false,
        ));
        data.list_layout.push(Layout::new(
            "main_layout",
            640,
            480,
            320,
            1920,
            240,
            1080,
            "main_win",
        ));

        assert!(!data.is_empty());
        assert_eq!(data.total_elements(), 4);
        assert_eq!(data.list_theme[0].magnet, 15);
        assert_eq!(data.list_bitmap[0].alpha_color, 0xFF00FF);
        assert!(data.list_window[0].drag_drop);
        assert!(!data.list_window[0].play_on_drop);

        data.clear();
        assert!(data.is_empty());
        assert_eq!(data.total_elements(), 0);
    }

    #[test]
    fn control_definitions_preserve_all_fields() {
        let btn = Button::new(
            "play_btn",
            12,
            34,
            "lefttop",
            "lefttop",
            false,
            true,
            "true",
            "play_up",
            "play_down",
            "play_over",
            "vlc.play()",
            "Play",
            "Start playback",
            1,
            "main_win",
            "main_layout",
            "ctrl_panel",
        );
        assert_eq!(btn.id, "play_btn");
        assert_eq!((btn.x_pos, btn.y_pos), (12, 34));
        assert!(!btn.x_keep_ratio);
        assert!(btn.y_keep_ratio);
        assert_eq!(btn.action_id, "vlc.play()");
        assert_eq!(btn.panel_id, "ctrl_panel");

        let radial = RadialSlider::new(
            "vol_knob",
            "true",
            50,
            60,
            "lefttop",
            "lefttop",
            false,
            false,
            "knob_seq",
            32,
            -2.35,
            2.35,
            "volume",
            "Volume",
            "Adjust volume",
            2,
            "main_win",
            "main_layout",
            "none",
        );
        assert_eq!(radial.nb_images, 32);
        assert!((radial.min_angle + 2.35).abs() < 1e-6);
        assert!((radial.max_angle - 2.35).abs() < 1e-6);
    }

    #[test]
    fn tree_list_slider_and_video_constructors_match_fields() {
        let mut data = BuilderData::default();

        data.list_sub_bitmap
            .push(SubBitmap::new("sub1", "atlas", 0, 16, 32, 32, 2, 15, 1));
        data.list_bitmap_font
            .push(BitmapFont::new("bf1", "font_bmp", "digits"));
        data.list_font.push(Font::new("f1", "sans.ttf", 12));
        data.list_popup_menu.push(PopupMenu::new("ctx_menu"));
        data.list_menu_item
            .push(MenuItem::new("Open", "dialogs.fileSimple()", 0, "ctx_menu"));
        data.list_menu_separator
            .push(MenuSeparator::new(1, "ctx_menu"));
        data.list_anchor
            .push(Anchor::new(0, 0, "lefttop", 10, 5, "(0,0)", "main_layout"));
        data.list_checkbox.push(Checkbox::new(
            "mute_cb", 0, 0, "lefttop", "lefttop", false, false, "true", "u1", "d1", "o1",
            "u2", "d2", "o2", "dvd.isActive", "a1", "a2", "t1", "t2", "help", 0, "w", "l", "p",
        ));
        data.list_image.push(Image::new(
            "cover", 0, 0, 100, 100, "lefttop", "lefttop", false, false, "true", "bmp", "a1",
            "a2", "scale", "art", true, 1, "w", "l", "p",
        ));
        data.list_ini_file.push(IniFile::new("cfg", "skin.ini"));
        data.list_panel.push(Panel::new(
            "pnl", 0, 0, "lefttop", "rightbottom", true, true, 200, 100, 0, "w", "l", "none",
        ));
        data.list_text.push(Text::new(
            "title", 4, 8, "true", "f1", "$N", 180, "lefttop", "rightbottom", false, false,
            0xFFFFFF, "auto", "center", "none", "Title", 3, "w", "l", "p",
        ));
        data.list_slider.push(Slider::new(
            "seek", "true", 0, 90, 200, 12, "leftbottom", "rightbottom", false, false, "up",
            "down", "over", "(0,0),(200,0)", 8, "time", "bg", 1, 1, 0, 0, "Seek", "Seek bar", 2,
            "w", "l", "p",
        ));
        data.list_list.push(List::new(
            "pl_list", 0, 0, "true", 200, 300, "lefttop", "rightbottom", false, false, "f1",
            "playlist", "bg", "#FFFFFF", "#00FF00", "#111111", "#222222", "#333333", "Playlist", 1,
            "w", "l", "p",
        ));
        data.list_tree.push(Tree::new(
            "pl_tree", 0, 0, "true", "false", 200, 300, "lefttop", "rightbottom", false, false,
            "f1", "playlist", "bg", "item", "open", "closed", "#FFFFFF", "#00FF00", "#111111",
            "#222222", "#333333", "Tree", 1, "w", "l", "p",
        ));
        data.list_video.push(Video::new(
            "vout", 0, 0, 640, 360, "lefttop", "rightbottom", false, false, "true", true,
            "Video", 0, "w", "l", "p",
        ));

        assert_eq!(data.total_elements(), 16);
        assert!(data.list_video[0].auto_resize);
        assert_eq!(data.list_tree[0].closed_image_id, "closed");
        assert_eq!(data.list_slider[0].thickness, 8);
    }
}
