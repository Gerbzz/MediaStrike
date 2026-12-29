//! Pure-Rust port of `videolan/vlc` `src/player/osd.c` (Player OSD implementation).
//!
//! Upstream source: `src/player/osd.c` (~352 LOC)
//! Copyright © 2018-2019 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Invalid subpicture channel identifier (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;
/// Primary OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD`).
pub const VOUT_SPU_CHANNEL_OSD: usize = 0;
/// Horizontal slider OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD_HSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: usize = 1;
/// Vertical slider OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD_VSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: usize = 2;
/// Video fade subpicture channel (`VOUT_SPU_CHANNEL_VIDEO_FADE`).
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: usize = 3;
/// Number of reserved OSD subpicture channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
pub const VOUT_SPU_CHANNEL_OSD_COUNT: usize = 4;

/// Maximum formatted length (including sign and NUL in C) for `vlc_tick_to_str` (`MSTRTIME_MAX_SIZE`).
pub const MSTRTIME_MAX_SIZE: usize = 22;

/// VLC variable type / action constants matching `include/vlc_variables.h`.
pub const VLC_VAR_VOID: i32 = 0x0010;
pub const VLC_VAR_BOOL: i32 = 0x0020;
pub const VLC_VAR_INTEGER: i32 = 0x0030;
pub const VLC_VAR_STRING: i32 = 0x0040;
pub const VLC_VAR_FLOAT: i32 = 0x0050;
pub const VLC_VAR_GETCHOICES: i32 = 0x0024;
pub const VLC_SUCCESS: i32 = 0;

/// OSD widget types (`enum vlc_osd_widget_type` from `include/vlc_vout_osd.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcOsdWidgetType {
    PlayIcon = 1,
    PauseIcon = 2,
    SpeakerIcon = 3,
    MuteIcon = 4,
    HorSlider = 5,
    VertSlider = 6,
}

/// Elementary stream track identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub str_id: String,
    pub cat: EsCategory,
}

impl VlcEsId {
    pub fn new(str_id: impl Into<String>, cat: EsCategory) -> Self {
        Self {
            str_id: str_id.into(),
            cat,
        }
    }

    pub fn cat(&self) -> EsCategory {
        self.cat
    }

    pub fn str_id(&self) -> &str {
        &self.str_id
    }
}

/// Return the ES category of an identifier (`vlc_es_id_GetCat`).
pub fn vlc_es_id_GetCat(id: &VlcEsId) -> EsCategory {
    id.cat()
}

/// Return the unique string identifier of an ES track (`vlc_es_id_GetStrId`).
pub fn vlc_es_id_GetStrId(id: &VlcEsId) -> &str {
    id.str_id()
}

/// Player track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrack {
    pub id: VlcEsId,
    pub name: String,
}

impl VlcPlayerTrack {
    pub fn new(id: VlcEsId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Active player input state (`struct vlc_player_input`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerInput {
    pub length: VlcTick,
}

impl Default for VlcPlayerInput {
    fn default() -> Self {
        Self {
            length: VLC_TICK_INVALID,
        }
    }
}

impl VlcPlayerInput {
    pub fn new(length: VlcTick) -> Self {
        Self { length }
    }
}

/// Variable choice entry returned for `VLC_VAR_GETCHOICES`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVarChoice {
    pub value: VlcValue,
    pub text: String,
}

impl VlcVarChoice {
    pub fn new(value: VlcValue, text: impl Into<String>) -> Self {
        Self {
            value,
            text: text.into(),
        }
    }
}

/// Recorded OSD operation emitted on a `VoutThread`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcOsdEvent {
    FlushSubpictureChannel {
        channel: usize,
    },
    Message {
        channel: usize,
        text: String,
    },
    Icon {
        channel: usize,
        widget: VlcOsdWidgetType,
    },
    Slider {
        channel: usize,
        position: i32,
        widget: VlcOsdWidgetType,
    },
}

/// Video output thread abstraction (`vout_thread_t`) supporting OSD rendering and variables.
#[derive(Debug, Clone, Default)]
pub struct VoutThread {
    pub vars: HashMap<String, VlcValue>,
    pub choices: HashMap<String, Vec<VlcVarChoice>>,
    pub events: Vec<VlcOsdEvent>,
}

impl VoutThread {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn flush_subpicture_channel(&mut self, channel: usize) {
        self.events
            .push(VlcOsdEvent::FlushSubpictureChannel { channel });
    }

    pub fn osd_message(&mut self, channel: usize, text: impl Into<String>) {
        self.events.push(VlcOsdEvent::Message {
            channel,
            text: text.into(),
        });
    }

    pub fn osd_icon(&mut self, channel: usize, widget: VlcOsdWidgetType) {
        self.events.push(VlcOsdEvent::Icon { channel, widget });
    }

    pub fn osd_slider(&mut self, channel: usize, position: i32, widget: VlcOsdWidgetType) {
        self.events.push(VlcOsdEvent::Slider {
            channel,
            position,
            widget,
        });
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn var_get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    pub fn var_get_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn add_choice(&mut self, varname: impl Into<String>, value: VlcValue, text: impl Into<String>) {
        self.choices
            .entry(varname.into())
            .or_default()
            .push(VlcVarChoice::new(value, text));
    }

    pub fn get_choices(&self, varname: &str) -> &[VlcVarChoice] {
        self.choices.get(varname).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn events(&self) -> &[VlcOsdEvent] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    pub fn last_message(&self) -> Option<&str> {
        self.events.iter().rev().find_map(|ev| match ev {
            VlcOsdEvent::Message { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }
}

/// Player context (`vlc_player_t`) holding vouts, tracks, and playback output state.
#[derive(Debug, Clone)]
pub struct VlcPlayer {
    pub vouts: Vec<VoutThread>,
    pub tracks: Vec<VlcPlayerTrack>,
    pub vout_fullscreen: bool,
    pub aout_muted: bool,
    pub aout_volume: f32,
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self {
            vouts: Vec::new(),
            tracks: Vec::new(),
            vout_fullscreen: false,
            aout_muted: false,
            aout_volume: 1.0,
        }
    }
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_vout(&mut self, vout: VoutThread) {
        self.vouts.push(vout);
    }

    pub fn add_track(&mut self, track: VlcPlayerTrack) {
        self.tracks.push(track);
    }

    pub fn get_track(&self, id: &VlcEsId) -> Option<&VlcPlayerTrack> {
        self.tracks.iter().find(|t| &t.id == id)
    }

    pub fn vout_is_fullscreen(&self) -> bool {
        self.vout_fullscreen
    }

    pub fn aout_is_muted(&self) -> bool {
        self.aout_muted
    }

    pub fn aout_get_volume(&self) -> f32 {
        self.aout_volume
    }
}

/// Map an elementary stream category to its human-readable label (`es_format_category_to_string`).
pub fn es_format_category_to_string(cat: EsCategory) -> Option<&'static str> {
    match cat {
        EsCategory::Video => Some("Video"),
        EsCategory::Audio => Some("Audio"),
        EsCategory::Spu => Some("Subtitle"),
        EsCategory::Unknown | EsCategory::Data => None,
    }
}

/// Format a `VlcTick` duration as `h:mm:ss` or `mm:ss` (`vlc_tick_to_str`).
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let total_seconds = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
    let secs = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let mins = total_minutes % 60;
    let hours = total_minutes / 60;

    if hours > 0 {
        format!("{sign}{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{sign}{mins:02}:{secs:02}")
    }
}

/// Hold all active vouts and flush OSD subpicture channels (`vlc_player_osd_HoldAll`).
///
/// Mirrors upstream `src/player/osd.c` lines 39–44 (including the duplicate
/// `VOUT_SPU_CHANNEL_OSD_HSLIDER` flush present in upstream).
fn vlc_player_osd_HoldAll(player: &mut VlcPlayer) -> &mut [VoutThread] {
    for vout in &mut player.vouts {
        vout.flush_subpicture_channel(VOUT_SPU_CHANNEL_OSD);
        vout.flush_subpicture_channel(VOUT_SPU_CHANNEL_OSD_HSLIDER);
        vout.flush_subpicture_channel(VOUT_SPU_CHANNEL_OSD_HSLIDER);
    }
    &mut player.vouts
}

/// Release held vouts (`vlc_player_osd_ReleaseAll`).
fn vlc_player_osd_ReleaseAll(_player: &mut VlcPlayer) {}

/// Broadcast an OSD message on `VOUT_SPU_CHANNEL_OSD` to all `vouts` (`vouts_osd_Message`).
fn vouts_osd_Message(vouts: &mut [VoutThread], msg: &str) {
    for vout in vouts {
        vout.osd_message(VOUT_SPU_CHANNEL_OSD, msg);
    }
}

/// Broadcast an OSD icon on `VOUT_SPU_CHANNEL_OSD` to all `vouts` (`vouts_osd_Icon`).
fn vouts_osd_Icon(vouts: &mut [VoutThread], widget: VlcOsdWidgetType) {
    for vout in vouts {
        vout.osd_icon(VOUT_SPU_CHANNEL_OSD, widget);
    }
}

/// Broadcast an OSD slider on the appropriate horizontal/vertical channel (`vouts_osd_Slider`).
fn vouts_osd_Slider(vouts: &mut [VoutThread], position: i32, widget: VlcOsdWidgetType) {
    let channel = if widget == VlcOsdWidgetType::HorSlider {
        VOUT_SPU_CHANNEL_OSD_HSLIDER
    } else {
        VOUT_SPU_CHANNEL_OSD_VSLIDER
    };
    for vout in vouts {
        vout.osd_slider(channel, position, widget);
    }
}

/// Display an OSD text message across all active player vouts (`vlc_player_osd_Message`).
pub fn vlc_player_osd_Message(player: &mut VlcPlayer, msg: &str) {
    let vouts = vlc_player_osd_HoldAll(player);
    vouts_osd_Message(vouts, msg);
    vlc_player_osd_ReleaseAll(player);
}

/// Display an OSD icon across all active player vouts (`vlc_player_osd_Icon`).
pub fn vlc_player_osd_Icon(player: &mut VlcPlayer, widget: VlcOsdWidgetType) {
    let vouts = vlc_player_osd_HoldAll(player);
    vouts_osd_Icon(vouts, widget);
    vlc_player_osd_ReleaseAll(player);
}

/// Display playback position / elapsed time and fullscreen seek slider (`vlc_player_osd_Position`).
pub fn vlc_player_osd_Position(
    player: &mut VlcPlayer,
    input: &VlcPlayerInput,
    mut time: VlcTick,
    mut position: f64,
) {
    if input.length != VLC_TICK_INVALID {
        if time == VLC_TICK_INVALID {
            time = (position * (input.length as f64)) as VlcTick;
        } else {
            position = (time as f64) / (input.length as f64);
        }
    }

    let is_fullscreen = player.vout_is_fullscreen();
    let vouts = vlc_player_osd_HoldAll(player);

    if time != VLC_TICK_INVALID {
        let time_text = vlc_tick_to_str(time);
        if input.length != VLC_TICK_INVALID {
            let len_text = vlc_tick_to_str(input.length);
            vouts_osd_Message(vouts, &format!("{time_text} / {len_text}"));
        } else {
            vouts_osd_Message(vouts, &time_text);
        }
    }

    if is_fullscreen {
        vouts_osd_Slider(vouts, (position * 100.0) as i32, VlcOsdWidgetType::HorSlider);
    }

    vlc_player_osd_ReleaseAll(player);
}

/// Display audio volume / mute OSD feedback (`vlc_player_osd_Volume`).
pub fn vlc_player_osd_Volume(player: &mut VlcPlayer, mute_action: bool) {
    let mute = player.aout_is_muted();
    let volume = (player.aout_get_volume() * 100.0_f32).round() as i32;
    let is_fullscreen = player.vout_is_fullscreen();

    let vouts = vlc_player_osd_HoldAll(player);

    if mute_action && mute {
        vouts_osd_Icon(vouts, VlcOsdWidgetType::MuteIcon);
    } else {
        if is_fullscreen {
            vouts_osd_Slider(vouts, volume, VlcOsdWidgetType::VertSlider);
        }
        vouts_osd_Message(vouts, &format!("Volume: {volume}%"));
    }

    vlc_player_osd_ReleaseAll(player);
}

/// Display OSD message for single track selection/deselection (`vlc_player_osd_Track`).
pub fn vlc_player_osd_Track(player: &mut VlcPlayer, id: &VlcEsId, select: bool) {
    let cat = vlc_es_id_GetCat(id);
    let track_name = if select {
        let Some(track) = player.get_track(id) else {
            return;
        };
        track.name.clone()
    } else {
        "N/A".to_string()
    };

    let Some(cat_name) = es_format_category_to_string(cat) else {
        return;
    };
    vlc_player_osd_Message(player, &format!("{cat_name} track: {track_name}"));
}

/// Display OSD message summarizing multiple selected tracks (`vlc_player_osd_Tracks`).
pub fn vlc_player_osd_Tracks(
    player: &mut VlcPlayer,
    selected: &[&VlcEsId],
    unselect: Option<&VlcEsId>,
) {
    if selected.is_empty() {
        return;
    }

    let cat = vlc_es_id_GetCat(selected[0]);
    let Some(cat_name) = es_format_category_to_string(cat) else {
        return;
    };

    let mut tracks_count = 0usize;
    let mut stream = String::new();

    for &id in selected {
        if let Some(unsel) = unselect {
            if vlc_es_id_GetStrId(id) == vlc_es_id_GetStrId(unsel) {
                continue;
            }
        }

        let Some(track) = player.get_track(id) else {
            continue;
        };

        if tracks_count > 0 {
            stream.push_str(", ");
        }
        stream.push_str(&track.name);
        tracks_count += 1;
    }

    if tracks_count == 0 {
        vlc_player_osd_Message(player, &format!("{cat_name} track: N/A"));
    } else if tracks_count == 1 {
        vlc_player_osd_Message(player, &format!("{cat_name} track: {stream}"));
    } else {
        vlc_player_osd_Message(player, &format!("{cat_name} tracks: {stream}"));
    }
}

/// Display OSD message for program service selection (`vlc_player_osd_Program`).
pub fn vlc_player_osd_Program(player: &mut VlcPlayer, name: &str) {
    vlc_player_osd_Message(player, &format!("Program Service ID: {name}"));
}

/// Look up `varval` in a vout variable's choice list and print `osdfmt` if found (`vout_osd_PrintVariableText`).
fn vout_osd_PrintVariableText(
    vout: &mut VoutThread,
    varname: &str,
    vartype: i32,
    varval: &VlcValue,
    osdfmt: &str,
) -> bool {
    let is_var_string = vartype == VLC_VAR_STRING;
    let mut matched_text: Option<String> = None;

    for choice in vout.get_choices(varname) {
        let matched = if is_var_string {
            matches!((&choice.value, varval), (VlcValue::String(a), VlcValue::String(b)) if a == b)
        } else {
            matches!((&choice.value, varval), (VlcValue::Float(a), VlcValue::Float(b)) if *a == *b)
        };
        if matched {
            matched_text = Some(choice.text.clone());
            break;
        }
    }

    if let Some(text) = matched_text {
        let msg = if osdfmt.contains("%s") {
            osdfmt.replacen("%s", &text, 1)
        } else {
            format!("{osdfmt}{text}")
        };
        vouts_osd_Message(std::slice::from_mut(vout), &msg);
        true
    } else {
        false
    }
}

/// Variable change callback rendering vout OSD notices (`vlc_player_vout_OSDCallback`).
pub fn vlc_player_vout_OSDCallback(
    vout: &mut VoutThread,
    var: &str,
    oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<()> {
    match var {
        "aspect-ratio" => {
            vout_osd_PrintVariableText(vout, var, VLC_VAR_STRING, newval, "Aspect ratio: %s");
        }
        "autoscale" => {
            if let VlcValue::Bool(scaled) = *newval {
                let msg = if scaled {
                    "Scaled to screen"
                } else {
                    "Original size"
                };
                vouts_osd_Message(std::slice::from_mut(vout), msg);
            }
        }
        "crop" => {
            vout_osd_PrintVariableText(vout, var, VLC_VAR_STRING, newval, "Crop: %s");
        }
        "crop-bottom" => {
            if let VlcValue::Int(px) = *newval {
                vouts_osd_Message(std::slice::from_mut(vout), &format!("Bottom crop: {px} px"));
            }
        }
        "crop-top" => {
            if let VlcValue::Int(px) = *newval {
                vouts_osd_Message(std::slice::from_mut(vout), &format!("Top crop: {px} px"));
            }
        }
        "crop-left" => {
            if let VlcValue::Int(px) = *newval {
                vouts_osd_Message(std::slice::from_mut(vout), &format!("Left crop: {px} px"));
            }
        }
        "crop-right" => {
            if let VlcValue::Int(px) = *newval {
                vouts_osd_Message(std::slice::from_mut(vout), &format!("Right crop: {px} px"));
            }
        }
        "deinterlace" | "deinterlace-mode" => {
            let varmode = var == "deinterlace-mode";
            let on = if !varmode {
                match *newval {
                    VlcValue::Int(v) => v,
                    _ => 0,
                }
            } else {
                vout.var_get_integer("deinterlace")
            };
            let mode = if varmode {
                match newval {
                    VlcValue::String(s) => s.clone(),
                    _ => String::new(),
                }
            } else {
                vout.var_get_string("deinterlace-mode").unwrap_or_default()
            };
            let state = if on == 1 { "On" } else { "Off" };
            vouts_osd_Message(
                std::slice::from_mut(vout),
                &format!("Deinterlace {state} ({mode})"),
            );
        }
        "sub-margin" => {
            if let (VlcValue::Int(old_i), VlcValue::Int(new_i)) = (oldval, newval) {
                if new_i != old_i {
                    vouts_osd_Message(
                        std::slice::from_mut(vout),
                        &format!("Subtitle position {new_i} px"),
                    );
                }
            }
        }
        "secondary-sub-margin" => {
            if let (VlcValue::Int(old_i), VlcValue::Int(new_i)) = (oldval, newval) {
                if new_i != old_i {
                    vouts_osd_Message(
                        std::slice::from_mut(vout),
                        &format!("Secondary subtitle position {new_i} px"),
                    );
                }
            }
        }
        "sub-text-scale" => {
            if let VlcValue::Int(scale) = *newval {
                vouts_osd_Message(
                    std::slice::from_mut(vout),
                    &format!("Subtitle text scale {scale}%"),
                );
            }
        }
        "zoom" => {
            if let VlcValue::Float(zoom) = *newval {
                if zoom == 1.0_f32 {
                    vouts_osd_Message(std::slice::from_mut(vout), "Zooming reset");
                } else {
                    let found = vout_osd_PrintVariableText(
                        vout,
                        var,
                        VLC_VAR_FLOAT,
                        newval,
                        "Zoom mode: %s",
                    );
                    if !found {
                        vouts_osd_Message(
                            std::slice::from_mut(vout),
                            &format!("Zoom: x{zoom:.2}"),
                        );
                    }
                }
            }
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_tick_formatting() {
        assert_eq!(VOUT_SPU_CHANNEL_INVALID, -1);
        assert_eq!(VOUT_SPU_CHANNEL_OSD, 0);
        assert_eq!(VOUT_SPU_CHANNEL_OSD_HSLIDER, 1);
        assert_eq!(VOUT_SPU_CHANNEL_OSD_VSLIDER, 2);
        assert_eq!(VOUT_SPU_CHANNEL_OSD_COUNT, 4);
        assert_eq!(MSTRTIME_MAX_SIZE, 22);

        assert_eq!(es_format_category_to_string(EsCategory::Video), Some("Video"));
        assert_eq!(es_format_category_to_string(EsCategory::Audio), Some("Audio"));
        assert_eq!(es_format_category_to_string(EsCategory::Spu), Some("Subtitle"));
        assert_eq!(es_format_category_to_string(EsCategory::Data), None);

        assert_eq!(vlc_tick_to_str(0), "00:00");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(65)), "01:05");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(3665)), "1:01:05");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_sec(12)), "-00:12");
    }

    #[test]
    fn osd_position_and_fullscreen_slider() {
        let mut player = VlcPlayer::new();
        player.vout_fullscreen = true;
        player.add_vout(VoutThread::new());

        let input = VlcPlayerInput::new(vlc_tick_from_sec(200));
        vlc_player_osd_Position(&mut player, &input, VLC_TICK_INVALID, 0.25);

        let events = player.vouts[0].events();
        assert_eq!(
            events,
            &[
                VlcOsdEvent::FlushSubpictureChannel {
                    channel: VOUT_SPU_CHANNEL_OSD
                },
                VlcOsdEvent::FlushSubpictureChannel {
                    channel: VOUT_SPU_CHANNEL_OSD_HSLIDER
                },
                VlcOsdEvent::FlushSubpictureChannel {
                    channel: VOUT_SPU_CHANNEL_OSD_HSLIDER
                },
                VlcOsdEvent::Message {
                    channel: VOUT_SPU_CHANNEL_OSD,
                    text: "00:50 / 03:20".to_string(),
                },
                VlcOsdEvent::Slider {
                    channel: VOUT_SPU_CHANNEL_OSD_HSLIDER,
                    position: 25,
                    widget: VlcOsdWidgetType::HorSlider,
                },
            ]
        );

        player.vouts[0].clear_events();
        player.vout_fullscreen = false;
        let unknown_len = VlcPlayerInput::new(VLC_TICK_INVALID);
        vlc_player_osd_Position(&mut player, &unknown_len, vlc_tick_from_sec(75), 0.0);
        assert_eq!(player.vouts[0].last_message(), Some("01:15"));
        assert!(!player.vouts[0]
            .events()
            .iter()
            .any(|e| matches!(e, VlcOsdEvent::Slider { .. })));
    }

    #[test]
    fn osd_volume_mute_and_slider() {
        let mut player = VlcPlayer::new();
        player.vout_fullscreen = true;
        player.aout_muted = true;
        player.aout_volume = 0.754;
        player.add_vout(VoutThread::new());

        vlc_player_osd_Volume(&mut player, true);
        assert!(player.vouts[0].events().contains(&VlcOsdEvent::Icon {
            channel: VOUT_SPU_CHANNEL_OSD,
            widget: VlcOsdWidgetType::MuteIcon,
        }));

        player.vouts[0].clear_events();
        player.aout_muted = false;
        vlc_player_osd_Volume(&mut player, false);
        assert!(player.vouts[0].events().contains(&VlcOsdEvent::Slider {
            channel: VOUT_SPU_CHANNEL_OSD_VSLIDER,
            position: 75,
            widget: VlcOsdWidgetType::VertSlider,
        }));
        assert_eq!(player.vouts[0].last_message(), Some("Volume: 75%"));
    }

    #[test]
    fn osd_track_and_tracks_selection() {
        let mut player = VlcPlayer::new();
        player.add_vout(VoutThread::new());

        let spu1 = VlcEsId::new("spu-1", EsCategory::Spu);
        let spu2 = VlcEsId::new("spu-2", EsCategory::Spu);
        player.add_track(VlcPlayerTrack::new(spu1.clone(), "English"));
        player.add_track(VlcPlayerTrack::new(spu2.clone(), "French"));

        vlc_player_osd_Track(&mut player, &spu1, true);
        assert_eq!(player.vouts[0].last_message(), Some("Subtitle track: English"));

        vlc_player_osd_Track(&mut player, &spu1, false);
        assert_eq!(player.vouts[0].last_message(), Some("Subtitle track: N/A"));

        vlc_player_osd_Tracks(&mut player, &[&spu1, &spu2], None);
        assert_eq!(
            player.vouts[0].last_message(),
            Some("Subtitle tracks: English, French")
        );

        vlc_player_osd_Tracks(&mut player, &[&spu1, &spu2], Some(&spu1));
        assert_eq!(player.vouts[0].last_message(), Some("Subtitle track: French"));

        vlc_player_osd_Tracks(&mut player, &[&spu1], Some(&spu1));
        assert_eq!(player.vouts[0].last_message(), Some("Subtitle track: N/A"));
    }

    #[test]
    fn vout_osd_callback_variables() {
        let mut vout = VoutThread::new();
        vout.add_choice(
            "aspect-ratio",
            VlcValue::String("16:9".to_string()),
            "16:9",
        );
        vout.add_choice("zoom", VlcValue::Float(0.5), "1:2 Half");
        vout.set_var("deinterlace", VlcValue::Int(1));
        vout.set_var("deinterlace-mode", VlcValue::String("yadif".to_string()));

        vlc_player_vout_OSDCallback(
            &mut vout,
            "aspect-ratio",
            &VlcValue::Void,
            &VlcValue::String("16:9".to_string()),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Aspect ratio: 16:9"));

        vlc_player_vout_OSDCallback(
            &mut vout,
            "autoscale",
            &VlcValue::Void,
            &VlcValue::Bool(true),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Scaled to screen"));

        vlc_player_vout_OSDCallback(
            &mut vout,
            "deinterlace",
            &VlcValue::Int(0),
            &VlcValue::Int(1),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Deinterlace On (yadif)"));

        vout.clear_events();
        vlc_player_vout_OSDCallback(
            &mut vout,
            "sub-margin",
            &VlcValue::Int(10),
            &VlcValue::Int(10),
        )
        .unwrap();
        assert!(vout.events().is_empty());

        vlc_player_vout_OSDCallback(
            &mut vout,
            "zoom",
            &VlcValue::Float(0.5),
            &VlcValue::Float(1.0),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Zooming reset"));

        vlc_player_vout_OSDCallback(
            &mut vout,
            "zoom",
            &VlcValue::Float(1.0),
            &VlcValue::Float(0.5),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Zoom mode: 1:2 Half"));

        vlc_player_vout_OSDCallback(
            &mut vout,
            "zoom",
            &VlcValue::Float(1.0),
            &VlcValue::Float(1.5),
        )
        .unwrap();
        assert_eq!(vout.last_message(), Some("Zoom: x1.50"));
    }
}
