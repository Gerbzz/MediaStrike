//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/osd.c`.
//!
//! Upstream source: `modules/lua/libs/osd.c` (GPL-2.0-or-later; headers
//! `include/vlc_vout.h`, `include/vlc_vout_osd.h`, `include/vlc_subpicture.h`
//! are LGPL-2.1-or-later).
//!
//! Copyright (C) 2007-2008 the VideoLAN team (original C implementation by
//! Antoine Cellerier). Ported faithfully to safe pure Rust for MediaStrike.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Default OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD` in `include/vlc_vout.h`).
pub const VOUT_SPU_CHANNEL_OSD: i32 = 0;

/// Invalid SPU channel sentinel (`VOUT_SPU_CHANNEL_INVALID` in `include/vlc_vout.h`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;

/// Horizontal OSD slider SPU channel (`VOUT_SPU_CHANNEL_OSD_HSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: i32 = 1;

/// Vertical OSD slider SPU channel (`VOUT_SPU_CHANNEL_OSD_VSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: i32 = 2;

/// Video fade SPU channel (`VOUT_SPU_CHANNEL_VIDEO_FADE`).
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: i32 = 3;

/// Number of reserved OSD channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
pub const VOUT_SPU_CHANNEL_OSD_COUNT: i32 = 4;

/// Subpicture region alignment flags (`SUBPICTURE_ALIGN_*` in `include/vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_CENTER: u32 = 0;
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: u32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Default OSD message display duration: 1 second (`VLC_TICK_FROM_SEC(1)`).
pub const OSD_DEFAULT_DURATION: VlcTick = vlc_tick_from_sec(1);

/// Default OSD message alignment string (`"top-right"` in `vlclua_osd_message`).
pub const OSD_DEFAULT_POSITION: &str = "top-right";

/// OSD widget types (`enum vlc_osd_widget_type` in `include/vlc_vout_osd.h`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcOsdWidgetType {
    /// Play icon (`OSD_PLAY_ICON = 1`).
    PlayIcon = 1,
    /// Pause icon (`OSD_PAUSE_ICON = 2`).
    PauseIcon = 2,
    /// Speaker/volume icon (`OSD_SPEAKER_ICON = 3`).
    SpeakerIcon = 3,
    /// Muted speaker icon (`OSD_MUTE_ICON = 4`).
    MuteIcon = 4,
    /// Horizontal slider (`OSD_HOR_SLIDER = 5`).
    HorSlider = 5,
    /// Vertical slider (`OSD_VERT_SLIDER = 6`).
    VertSlider = 6,
}

impl VlcOsdWidgetType {
    /// Returns the numeric discriminant matching C `enum vlc_osd_widget_type`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns `true` if this widget is an OSD icon.
    pub const fn is_icon(self) -> bool {
        matches!(
            self,
            Self::PlayIcon | Self::PauseIcon | Self::SpeakerIcon | Self::MuteIcon
        )
    }

    /// Returns `true` if this widget is an OSD slider.
    pub const fn is_slider(self) -> bool {
        matches!(self, Self::HorSlider | Self::VertSlider)
    }
}

/// Ordered list of function names exported in Lua table `vlc.osd` (`vlclua_osd_reg`).
pub const VLCLUA_OSD_REG: &[&str] = &[
    "icon",
    "message",
    "slider",
    "channel_register",
    "channel_clear",
];

/// Parses an OSD icon name as in `vlc_osd_icon_from_string`.
///
/// Recognized names are `"pause"`, `"play"`, `"speaker"`, and `"mute"`.
/// Returns `None` for any unknown name (corresponding to `0` in C).
pub fn vlc_osd_icon_from_string(name: &str) -> Option<VlcOsdWidgetType> {
    match name {
        "pause" => Some(VlcOsdWidgetType::PauseIcon),
        "play" => Some(VlcOsdWidgetType::PlayIcon),
        "speaker" => Some(VlcOsdWidgetType::SpeakerIcon),
        "mute" => Some(VlcOsdWidgetType::MuteIcon),
        _ => None,
    }
}

/// Parses an OSD alignment name into `SUBPICTURE_ALIGN_*` bitflags as in
/// `vlc_osd_position_from_string`.
///
/// Recognized names: `"center"`, `"left"`, `"right"`, `"top"`, `"bottom"`,
/// `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"`.
/// Unrecognized names fall back to `0` (center), matching upstream C behavior.
pub fn vlc_osd_position_from_string(name: &str) -> u32 {
    match name {
        "center" => SUBPICTURE_ALIGN_CENTER,
        "left" => SUBPICTURE_ALIGN_LEFT,
        "right" => SUBPICTURE_ALIGN_RIGHT,
        "top" => SUBPICTURE_ALIGN_TOP,
        "bottom" => SUBPICTURE_ALIGN_BOTTOM,
        "top-left" => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
        "top-right" => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
        "bottom-left" => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
        "bottom-right" => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
        _ => SUBPICTURE_ALIGN_CENTER,
    }
}

/// Parses an OSD slider type name as in `vlc_osd_slider_type_from_string`.
///
/// Recognized names are `"horizontal"` and `"vertical"`.
/// Returns `None` for any unknown name (corresponding to `0` in C).
pub fn vlc_osd_slider_type_from_string(name: &str) -> Option<VlcOsdWidgetType> {
    match name {
        "horizontal" => Some(VlcOsdWidgetType::HorSlider),
        "vertical" => Some(VlcOsdWidgetType::VertSlider),
        _ => None,
    }
}

/// Video output OSD sink trait representing the subset of `vout_thread_t`
/// operations invoked by `modules/lua/libs/osd.c`.
pub trait VoutOsdTarget {
    /// Corresponds to `vout_OSDIcon(p_vout, i_chan, i_icon)`.
    fn osd_icon(&mut self, channel: i32, icon: VlcOsdWidgetType);

    /// Corresponds to `vout_OSDText(p_vout, i_chan, position, duration, psz_message)`.
    fn osd_text(&mut self, channel: i32, position: u32, duration: VlcTick, text: &str);

    /// Corresponds to `vout_OSDSlider(p_vout, i_chan, i_position, i_type)`.
    fn osd_slider(&mut self, channel: i32, position: i32, slider_type: VlcOsdWidgetType);

    /// Corresponds to `vout_RegisterSubpictureChannel(p_vout)`.
    fn register_subpicture_channel(&mut self) -> VlcResult<isize>;

    /// Corresponds to `vout_UnregisterSubpictureChannel(p_vout, i_chan)`.
    fn unregister_subpicture_channel(&mut self, channel: isize) -> VlcResult<()>;
}

/// Recorded OSD action emitted by [`OsdVoutRecorder`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OsdAction {
    Icon {
        channel: i32,
        icon: VlcOsdWidgetType,
    },
    Text {
        channel: i32,
        position: u32,
        duration: VlcTick,
        text: String,
    },
    Slider {
        channel: i32,
        position: i32,
        slider_type: VlcOsdWidgetType,
    },
    ChannelRegistered {
        channel: isize,
    },
    ChannelUnregistered {
        channel: isize,
    },
}

/// In-memory `VoutOsdTarget` implementation tracking registered SPU channels
/// and recorded OSD calls.
#[derive(Debug, Clone)]
pub struct OsdVoutRecorder {
    next_channel: isize,
    active_channels: BTreeSet<isize>,
    actions: Vec<OsdAction>,
}

impl Default for OsdVoutRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl OsdVoutRecorder {
    /// Creates a new recorder whose dynamically registered SPU channels start
    /// after the reserved OSD channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
    pub fn new() -> Self {
        Self {
            next_channel: VOUT_SPU_CHANNEL_OSD_COUNT as isize,
            active_channels: BTreeSet::new(),
            actions: Vec::new(),
        }
    }

    /// Returns all recorded OSD actions in chronological order.
    pub fn actions(&self) -> &[OsdAction] {
        &self.actions
    }

    /// Returns the currently active dynamically registered SPU channels.
    pub fn active_channels(&self) -> &BTreeSet<isize> {
        &self.active_channels
    }
}

impl VoutOsdTarget for OsdVoutRecorder {
    fn osd_icon(&mut self, channel: i32, icon: VlcOsdWidgetType) {
        self.actions.push(OsdAction::Icon { channel, icon });
    }

    fn osd_text(&mut self, channel: i32, position: u32, duration: VlcTick, text: &str) {
        self.actions.push(OsdAction::Text {
            channel,
            position,
            duration,
            text: text.to_owned(),
        });
    }

    fn osd_slider(&mut self, channel: i32, position: i32, slider_type: VlcOsdWidgetType) {
        self.actions.push(OsdAction::Slider {
            channel,
            position,
            slider_type,
        });
    }

    fn register_subpicture_channel(&mut self) -> VlcResult<isize> {
        let channel = self.next_channel;
        self.next_channel = self
            .next_channel
            .checked_add(1)
            .ok_or(VlcError::Generic("SPU channel ID overflow".to_owned()))?;
        self.active_channels.insert(channel);
        self.actions.push(OsdAction::ChannelRegistered { channel });
        Ok(channel)
    }

    fn unregister_subpicture_channel(&mut self, channel: isize) -> VlcResult<()> {
        if channel < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid SPU channel id {channel}"
            )));
        }
        self.active_channels.remove(&channel);
        self.actions
            .push(OsdAction::ChannelUnregistered { channel });
        Ok(())
    }
}

/// Port of `vlclua_osd_icon`: `vlc.osd.icon(name [, channel])`.
///
/// Validates `icon_name` even when no `vout` is present, matching C where
/// `luaL_error` fires before `vlclua_get_vout_internal`. When `vout` is `None`,
/// the call succeeds as a no-op.
pub fn vlclua_osd_icon(
    vout: Option<&mut dyn VoutOsdTarget>,
    icon_name: &str,
    channel: Option<i32>,
) -> VlcResult<()> {
    let icon = vlc_osd_icon_from_string(icon_name)
        .ok_or_else(|| VlcError::InvalidArg(format!("\"{icon_name}\" is not a valid osd icon.")))?;
    let chan = channel.unwrap_or(VOUT_SPU_CHANNEL_OSD);

    if let Some(target) = vout {
        target.osd_icon(chan, icon);
    }
    Ok(())
}

/// Port of `vlclua_osd_message`:
/// `vlc.osd.message(text [, channel [, position [, duration]]])`.
///
/// Defaults match upstream C:
/// - `channel`: `VOUT_SPU_CHANNEL_OSD` (`0`)
/// - `position`: `"top-right"` (`SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT`)
/// - `duration`: `VLC_TICK_FROM_SEC(1)` (`1_000_000` ticks)
///
/// When `vout` is `None`, the call succeeds as a no-op.
pub fn vlclua_osd_message(
    vout: Option<&mut dyn VoutOsdTarget>,
    message: &str,
    channel: Option<i32>,
    position: Option<&str>,
    duration: Option<VlcTick>,
) -> VlcResult<()> {
    let chan = channel.unwrap_or(VOUT_SPU_CHANNEL_OSD);
    let pos_name = position.unwrap_or(OSD_DEFAULT_POSITION);
    let pos_flags = vlc_osd_position_from_string(pos_name);
    let dur = duration.unwrap_or(OSD_DEFAULT_DURATION);

    if let Some(target) = vout {
        target.osd_text(chan, pos_flags, dur, message);
    }
    Ok(())
}

/// Port of `vlclua_osd_slider`: `vlc.osd.slider(position, type [, channel])`.
///
/// Validates `slider_type` even when no `vout` is present, matching C where
/// `luaL_error` fires before `vlclua_get_vout_internal`. When `vout` is `None`,
/// the call succeeds as a no-op.
pub fn vlclua_osd_slider(
    vout: Option<&mut dyn VoutOsdTarget>,
    position: i32,
    slider_type: &str,
    channel: Option<i32>,
) -> VlcResult<()> {
    let kind = vlc_osd_slider_type_from_string(slider_type).ok_or_else(|| {
        VlcError::InvalidArg(format!("\"{slider_type}\" is not a valid slider type."))
    })?;
    let chan = channel.unwrap_or(VOUT_SPU_CHANNEL_OSD);

    if let Some(target) = vout {
        target.osd_slider(chan, position, kind);
    }
    Ok(())
}

/// Port of `vlclua_spu_channel_register`: `vlc.osd.channel_register()`.
///
/// Unlike `icon`/`message`/`slider`, missing `vout` returns an error
/// (`"Unable to find vout."`).
pub fn vlclua_spu_channel_register(vout: Option<&mut dyn VoutOsdTarget>) -> VlcResult<isize> {
    let target = vout.ok_or_else(|| VlcError::NotFound("Unable to find vout.".to_owned()))?;
    target.register_subpicture_channel()
}

/// Port of `vlclua_spu_channel_clear`: `vlc.osd.channel_clear(channel)`.
///
/// Unlike `icon`/`message`/`slider`, missing `vout` returns an error
/// (`"Unable to find vout."`).
pub fn vlclua_spu_channel_clear(
    vout: Option<&mut dyn VoutOsdTarget>,
    channel: isize,
) -> VlcResult<()> {
    let target = vout.ok_or_else(|| VlcError::NotFound("Unable to find vout.".to_owned()))?;
    target.unregister_subpicture_channel(channel)
}

/// Descriptor of the `vlc.osd` Lua submodule registration (`luaopen_osd`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaOsdRegistration {
    /// Table name registered on the parent `vlc` Lua table (`"osd"`).
    pub module_name: &'static str,
    /// Exported Lua function names (`vlclua_osd_reg`).
    pub functions: &'static [&'static str],
}

/// Port of `luaopen_osd`: returns the `osd` submodule registration metadata.
pub const fn luaopen_osd() -> LuaOsdRegistration {
    LuaOsdRegistration {
        module_name: "osd",
        functions: VLCLUA_OSD_REG,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_and_slider_string_parsing() {
        assert_eq!(
            vlc_osd_icon_from_string("pause"),
            Some(VlcOsdWidgetType::PauseIcon)
        );
        assert_eq!(
            vlc_osd_icon_from_string("play"),
            Some(VlcOsdWidgetType::PlayIcon)
        );
        assert_eq!(
            vlc_osd_icon_from_string("speaker"),
            Some(VlcOsdWidgetType::SpeakerIcon)
        );
        assert_eq!(
            vlc_osd_icon_from_string("mute"),
            Some(VlcOsdWidgetType::MuteIcon)
        );
        assert_eq!(vlc_osd_icon_from_string("horizontal"), None);
        assert_eq!(vlc_osd_icon_from_string(""), None);

        assert_eq!(
            vlc_osd_slider_type_from_string("horizontal"),
            Some(VlcOsdWidgetType::HorSlider)
        );
        assert_eq!(
            vlc_osd_slider_type_from_string("vertical"),
            Some(VlcOsdWidgetType::VertSlider)
        );
        assert_eq!(vlc_osd_slider_type_from_string("play"), None);
        assert!(VlcOsdWidgetType::PlayIcon.is_icon());
        assert!(VlcOsdWidgetType::HorSlider.is_slider());
    }

    #[test]
    fn position_string_mapping_matches_subpicture_align_flags() {
        assert_eq!(vlc_osd_position_from_string("center"), 0);
        assert_eq!(vlc_osd_position_from_string("left"), SUBPICTURE_ALIGN_LEFT);
        assert_eq!(
            vlc_osd_position_from_string("right"),
            SUBPICTURE_ALIGN_RIGHT
        );
        assert_eq!(vlc_osd_position_from_string("top"), SUBPICTURE_ALIGN_TOP);
        assert_eq!(
            vlc_osd_position_from_string("bottom"),
            SUBPICTURE_ALIGN_BOTTOM
        );
        assert_eq!(
            vlc_osd_position_from_string("top-left"),
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT
        );
        assert_eq!(
            vlc_osd_position_from_string("top-right"),
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT
        );
        assert_eq!(
            vlc_osd_position_from_string("bottom-left"),
            SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT
        );
        assert_eq!(
            vlc_osd_position_from_string("bottom-right"),
            SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT
        );
        // Unknown position falls back to 0 in upstream C.
        assert_eq!(vlc_osd_position_from_string("invalid"), 0);
    }

    #[test]
    fn osd_icon_message_slider_dispatch_and_validation() {
        let mut recorder = OsdVoutRecorder::new();

        vlclua_osd_icon(Some(&mut recorder), "play", None).expect("valid icon");
        vlclua_osd_message(Some(&mut recorder), "Hello VLC", None, None, None)
            .expect("message with defaults");
        vlclua_osd_slider(Some(&mut recorder), 42, "horizontal", Some(7)).expect("valid slider");

        assert_eq!(
            recorder.actions(),
            &[
                OsdAction::Icon {
                    channel: VOUT_SPU_CHANNEL_OSD,
                    icon: VlcOsdWidgetType::PlayIcon,
                },
                OsdAction::Text {
                    channel: VOUT_SPU_CHANNEL_OSD,
                    position: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
                    duration: vlc_tick_from_sec(1),
                    text: "Hello VLC".to_owned(),
                },
                OsdAction::Slider {
                    channel: 7,
                    position: 42,
                    slider_type: VlcOsdWidgetType::HorSlider,
                },
            ]
        );

        // Missing vout is a no-op for icon/message/slider when args are valid,
        // but invalid icon or slider type still fails.
        assert!(vlclua_osd_icon(None, "pause", None).is_ok());
        assert!(vlclua_osd_message(None, "Ignored", None, Some("bottom-left"), Some(500)).is_ok());
        assert!(vlclua_osd_slider(None, 10, "vertical", None).is_ok());

        let bad_icon = vlclua_osd_icon(None, "bogus", None).unwrap_err();
        assert_eq!(
            bad_icon,
            VlcError::InvalidArg("\"bogus\" is not a valid osd icon.".to_owned())
        );

        let bad_slider = vlclua_osd_slider(None, 10, "diagonal", None).unwrap_err();
        assert_eq!(
            bad_slider,
            VlcError::InvalidArg("\"diagonal\" is not a valid slider type.".to_owned())
        );
    }

    #[test]
    fn spu_channel_register_and_clear_and_luaopen() {
        assert!(matches!(
            vlclua_spu_channel_register(None),
            Err(VlcError::NotFound(msg)) if msg == "Unable to find vout."
        ));
        assert!(matches!(
            vlclua_spu_channel_clear(None, 4),
            Err(VlcError::NotFound(msg)) if msg == "Unable to find vout."
        ));

        let mut recorder = OsdVoutRecorder::new();
        let ch1 = vlclua_spu_channel_register(Some(&mut recorder)).expect("register ch1");
        let ch2 = vlclua_spu_channel_register(Some(&mut recorder)).expect("register ch2");
        assert_eq!(ch1, VOUT_SPU_CHANNEL_OSD_COUNT as isize);
        assert_eq!(ch2, ch1 + 1);
        assert!(recorder.active_channels().contains(&ch1));
        assert!(recorder.active_channels().contains(&ch2));

        vlclua_spu_channel_clear(Some(&mut recorder), ch1).expect("clear ch1");
        assert!(!recorder.active_channels().contains(&ch1));
        assert!(recorder.active_channels().contains(&ch2));

        let reg = luaopen_osd();
        assert_eq!(reg.module_name, "osd");
        assert_eq!(
            reg.functions,
            &[
                "icon",
                "message",
                "slider",
                "channel_register",
                "channel_clear",
            ]
        );
    }
}
