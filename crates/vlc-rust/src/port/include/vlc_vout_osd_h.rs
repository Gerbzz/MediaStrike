//! Pure-Rust port of `videolan/vlc` `include/vlc_vout_osd.h` (`vout OSD`).
//!
//! Upstream provenance:
//! - Original file: `include/vlc_vout_osd.h` from `videolan/vlc`
//! - Copyright (C) 1999-2010 VLC authors and VideoLAN, (C) 2004-2005 M2X
//! - Authors: Jean-Paul Saman, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides video-output on-screen display (OSD) widget discriminants, EPG/text/widget
//! dispatch contracts, and a pure-Rust [`VoutOsdQueue`] implementation.

use std::fmt;

use crate::prelude::*;

/// Minimum percentage value for an OSD slider widget (`0..=100`).
pub const OSD_SLIDER_MIN: i32 = 0;

/// Maximum percentage value for an OSD slider widget (`0..=100`).
pub const OSD_SLIDER_MAX: i32 = 100;

/// Default display duration for convenience OSD messages (`1s`, matching `vout_OSDMessageVa`).
pub const OSD_DEFAULT_MESSAGE_DURATION: VlcTick = vlc_tick_from_sec(1);

/// Default display duration for OSD sliders and icons (`1200ms`).
pub const OSD_DEFAULT_WIDGET_DURATION: VlcTick = vlc_tick_from_ms(1200);

/// OSD menu icon and slider widget types (`enum vlc_osd_widget_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcOsdWidgetType {
    /// Play status icon (`OSD_PLAY_ICON = 1`).
    PlayIcon = 1,
    /// Pause status icon (`OSD_PAUSE_ICON = 2`).
    PauseIcon = 2,
    /// Speaker / audio output icon (`OSD_SPEAKER_ICON = 3`).
    SpeakerIcon = 3,
    /// Muted audio icon (`OSD_MUTE_ICON = 4`).
    MuteIcon = 4,
    /// Horizontal progress/volume slider (`OSD_HOR_SLIDER = 5`).
    HorSlider = 5,
    /// Vertical progress/volume slider (`OSD_VERT_SLIDER = 6`).
    VertSlider = 6,
}

/// C-compatible alias for [`VlcOsdWidgetType::PlayIcon`].
pub const OSD_PLAY_ICON: VlcOsdWidgetType = VlcOsdWidgetType::PlayIcon;
/// C-compatible alias for [`VlcOsdWidgetType::PauseIcon`].
pub const OSD_PAUSE_ICON: VlcOsdWidgetType = VlcOsdWidgetType::PauseIcon;
/// C-compatible alias for [`VlcOsdWidgetType::SpeakerIcon`].
pub const OSD_SPEAKER_ICON: VlcOsdWidgetType = VlcOsdWidgetType::SpeakerIcon;
/// C-compatible alias for [`VlcOsdWidgetType::MuteIcon`].
pub const OSD_MUTE_ICON: VlcOsdWidgetType = VlcOsdWidgetType::MuteIcon;
/// C-compatible alias for [`VlcOsdWidgetType::HorSlider`].
pub const OSD_HOR_SLIDER: VlcOsdWidgetType = VlcOsdWidgetType::HorSlider;
/// C-compatible alias for [`VlcOsdWidgetType::VertSlider`].
pub const OSD_VERT_SLIDER: VlcOsdWidgetType = VlcOsdWidgetType::VertSlider;

impl VlcOsdWidgetType {
    /// Returns the raw integer discriminant matching C `enum vlc_osd_widget_type`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer discriminant into [`VlcOsdWidgetType`], if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::PlayIcon),
            2 => Some(Self::PauseIcon),
            3 => Some(Self::SpeakerIcon),
            4 => Some(Self::MuteIcon),
            5 => Some(Self::HorSlider),
            6 => Some(Self::VertSlider),
            _ => None,
        }
    }

    /// Returns `true` if this variant is an icon (`PlayIcon`, `PauseIcon`, `SpeakerIcon`, `MuteIcon`).
    pub const fn is_icon(self) -> bool {
        matches!(
            self,
            Self::PlayIcon | Self::PauseIcon | Self::SpeakerIcon | Self::MuteIcon
        )
    }

    /// Returns `true` if this variant is a slider (`HorSlider`, `VertSlider`).
    pub const fn is_slider(self) -> bool {
        matches!(self, Self::HorSlider | Self::VertSlider)
    }

    /// Returns the canonical upstream C constant name for this widget type.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PlayIcon => "OSD_PLAY_ICON",
            Self::PauseIcon => "OSD_PAUSE_ICON",
            Self::SpeakerIcon => "OSD_SPEAKER_ICON",
            Self::MuteIcon => "OSD_MUTE_ICON",
            Self::HorSlider => "OSD_HOR_SLIDER",
            Self::VertSlider => "OSD_VERT_SLIDER",
        }
    }
}

impl TryFrom<i32> for VlcOsdWidgetType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown vlc_osd_widget_type: {value}")))
    }
}

impl From<VlcOsdWidgetType> for i32 {
    fn from(value: VlcOsdWidgetType) -> Self {
        value.as_i32()
    }
}

impl fmt::Display for VlcOsdWidgetType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Clamps a slider position into the valid `[OSD_SLIDER_MIN, OSD_SLIDER_MAX]` (`0..=100`) range.
pub const fn clamp_slider_position(position: i32) -> i32 {
    if position < OSD_SLIDER_MIN {
        OSD_SLIDER_MIN
    } else if position > OSD_SLIDER_MAX {
        OSD_SLIDER_MAX
    } else {
        position
    }
}

/// Program EPG metadata passed to [`vout_osd_epg`] (`input_item_t` EPG view).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OsdEpgProgram {
    pub program_name: String,
    pub current_title: Option<String>,
    pub current_start: VlcTick,
    pub current_duration: VlcTick,
    pub next_title: Option<String>,
    pub next_start: VlcTick,
    pub next_duration: VlcTick,
    pub meta: VlcMeta,
}

impl OsdEpgProgram {
    /// Creates a new EPG summary for the given program or channel name.
    pub fn new(program_name: impl Into<String>) -> Self {
        Self {
            program_name: program_name.into(),
            ..Self::default()
        }
    }

    /// Returns `true` when no program name or current/next event title is populated.
    pub fn is_empty(&self) -> bool {
        self.program_name.trim().is_empty()
            && self.current_title.as_deref().is_none_or(|s| s.trim().is_empty())
            && self.next_title.as_deref().is_none_or(|s| s.trim().is_empty())
    }
}

/// Payload carried by an [`OsdEntry`] queued on a video output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsdPayload {
    /// EPG program banner (`vout_OSDEpg`).
    Epg(OsdEpgProgram),
    /// Positioned text overlay (`vout_OSDText`).
    Text { position: i32, text: String },
    /// Default-positioned message overlay (`vout_OSDMessage` / `vout_OSDMessageVa`).
    Message { text: String },
    /// Slider widget (`vout_OSDSlider`), with position clamped to `0..=100`.
    Slider {
        position: i32,
        widget_type: VlcOsdWidgetType,
    },
    /// Icon widget (`vout_OSDIcon`).
    Icon { widget_type: VlcOsdWidgetType },
}

/// A single OSD overlay entry with subpicture channel and timing bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsdEntry {
    pub channel: i32,
    pub start: VlcTick,
    pub duration: VlcTick,
    pub payload: OsdPayload,
}

impl OsdEntry {
    /// Returns the exclusive expiration tick (`start + duration`).
    pub const fn stop(&self) -> VlcTick {
        self.start.saturating_add(self.duration)
    }

    /// Returns `true` if this entry is active at timestamp `now`.
    pub const fn is_active_at(&self, now: VlcTick) -> bool {
        self.duration > 0 && now >= self.start && now < self.stop()
    }
}

/// Video output OSD sink contract mirroring the functions declared in `include/vlc_vout_osd.h`.
pub trait VoutOsd {
    /// Shows EPG information about the current program of an input item (`vout_OSDEpg`).
    fn osd_epg(&mut self, input: &OsdEpgProgram) -> VlcResult<()>;

    /// Writes an informative message if OSD is enabled and `duration > 0` (`vout_OSDText`).
    fn osd_text(&mut self, channel: i32, position: i32, duration: VlcTick, text: &str);

    /// Writes an informative message at the default location and duration (`vout_OSDMessageVa`).
    fn osd_message_va(&mut self, channel: i32, args: fmt::Arguments<'_>);

    /// Displays a slider (`OSD_HOR_SLIDER` / `OSD_VERT_SLIDER`) on the video output (`vout_OSDSlider`).
    fn osd_slider(&mut self, channel: i32, position: i32, widget_type: VlcOsdWidgetType);

    /// Displays an icon (`OSD_PLAY_ICON`, `OSD_PAUSE_ICON`, `OSD_SPEAKER_ICON`, `OSD_MUTE_ICON`) (`vout_OSDIcon`).
    fn osd_icon(&mut self, channel: i32, widget_type: VlcOsdWidgetType);
}

/// Pure-Rust in-memory OSD queue implementing [`VoutOsd`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutOsdQueue {
    enabled: bool,
    now: VlcTick,
    entries: Vec<OsdEntry>,
}

impl Default for VoutOsdQueue {
    fn default() -> Self {
        Self::new(true)
    }
}

impl VoutOsdQueue {
    /// Creates an OSD queue starting at `VLC_TICK_0`.
    pub fn new(enabled: bool) -> Self {
        Self::with_clock(enabled, VLC_TICK_0)
    }

    /// Creates an OSD queue with an explicit initial clock tick.
    pub fn with_clock(enabled: bool, now: VlcTick) -> Self {
        Self {
            enabled,
            now,
            entries: Vec::new(),
        }
    }

    /// Returns whether OSD rendering is enabled (`var_InheritBool(vout, "osd")`).
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables OSD rendering.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns the queue's current clock timestamp.
    pub const fn now(&self) -> VlcTick {
        self.now
    }

    /// Updates the queue's current clock timestamp.
    pub fn set_now(&mut self, now: VlcTick) {
        self.now = now;
    }

    /// Returns all recorded OSD entries in emission order.
    pub fn entries(&self) -> &[OsdEntry] {
        &self.entries
    }

    /// Returns all entries currently active at `self.now()`.
    pub fn active_entries(&self) -> Vec<&OsdEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.is_active_at(self.now))
            .collect()
    }

    /// Returns the latest active entry on `channel` at `self.now()`, if any.
    pub fn active_for_channel(&self, channel: i32) -> Option<&OsdEntry> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.channel == channel && entry.is_active_at(self.now))
    }

    /// Removes all entries whose expiration tick is `<= self.now()`.
    pub fn prune_expired(&mut self) {
        let now = self.now;
        self.entries.retain(|entry| entry.is_active_at(now));
    }

    /// Clears all queued OSD entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl VoutOsd for VoutOsdQueue {
    fn osd_epg(&mut self, input: &OsdEpgProgram) -> VlcResult<()> {
        if !self.enabled {
            return Err(VlcError::Generic("OSD is disabled".to_string()));
        }
        if input.is_empty() {
            return Err(VlcError::InvalidArg(
                "EPG program information is empty".to_string(),
            ));
        }

        self.entries.push(OsdEntry {
            channel: 0,
            start: self.now,
            duration: OSD_DEFAULT_MESSAGE_DURATION,
            payload: OsdPayload::Epg(input.clone()),
        });
        Ok(())
    }

    fn osd_text(&mut self, channel: i32, position: i32, duration: VlcTick, text: &str) {
        if !self.enabled || duration <= 0 {
            return;
        }
        self.entries.push(OsdEntry {
            channel,
            start: self.now,
            duration,
            payload: OsdPayload::Text {
                position,
                text: text.to_string(),
            },
        });
    }

    fn osd_message_va(&mut self, channel: i32, args: fmt::Arguments<'_>) {
        if !self.enabled {
            return;
        }
        let text = fmt::format(args);
        self.entries.push(OsdEntry {
            channel,
            start: self.now,
            duration: OSD_DEFAULT_MESSAGE_DURATION,
            payload: OsdPayload::Message { text },
        });
    }

    fn osd_slider(&mut self, channel: i32, position: i32, widget_type: VlcOsdWidgetType) {
        if !self.enabled || !widget_type.is_slider() {
            return;
        }
        self.entries.push(OsdEntry {
            channel,
            start: self.now,
            duration: OSD_DEFAULT_WIDGET_DURATION,
            payload: OsdPayload::Slider {
                position: clamp_slider_position(position),
                widget_type,
            },
        });
    }

    fn osd_icon(&mut self, channel: i32, widget_type: VlcOsdWidgetType) {
        if !self.enabled || !widget_type.is_icon() {
            return;
        }
        self.entries.push(OsdEntry {
            channel,
            start: self.now,
            duration: OSD_DEFAULT_WIDGET_DURATION,
            payload: OsdPayload::Icon { widget_type },
        });
    }
}

/// Shows EPG information about the current program of an input item (`vout_OSDEpg`).
pub fn vout_osd_epg<V: VoutOsd + ?Sized>(vout: &mut V, input: &OsdEpgProgram) -> VlcResult<()> {
    vout.osd_epg(input)
}

/// Writes an informative message if the OSD option is enabled (`vout_OSDText`).
pub fn vout_osd_text<V: VoutOsd + ?Sized>(
    vout: &mut V,
    channel: i32,
    position: i32,
    duration: VlcTick,
    text: &str,
) {
    vout.osd_text(channel, position, duration, text);
}

/// Writes a formatted message at the default location and duration (`vout_OSDMessageVa`).
pub fn vout_osd_message_va<V: VoutOsd + ?Sized>(
    vout: &mut V,
    channel: i32,
    args: fmt::Arguments<'_>,
) {
    vout.osd_message_va(channel, args);
}

/// Convenience wrapper matching `static inline void vout_OSDMessage(...)`.
pub fn vout_osd_message<V: VoutOsd + ?Sized>(
    vout: &mut V,
    channel: i32,
    args: fmt::Arguments<'_>,
) {
    vout_osd_message_va(vout, channel, args);
}

/// Displays a slider (`OSD_HOR_SLIDER` / `OSD_VERT_SLIDER`) on the video output (`vout_OSDSlider`).
pub fn vout_osd_slider<V: VoutOsd + ?Sized>(
    vout: &mut V,
    channel: i32,
    position: i32,
    widget_type: VlcOsdWidgetType,
) {
    vout.osd_slider(channel, position, widget_type);
}

/// Displays an icon (`OSD_PLAY_ICON`, `OSD_PAUSE_ICON`, `OSD_SPEAKER_ICON`, `OSD_MUTE_ICON`) (`vout_OSDIcon`).
pub fn vout_osd_icon<V: VoutOsd + ?Sized>(
    vout: &mut V,
    channel: i32,
    widget_type: VlcOsdWidgetType,
) {
    vout.osd_icon(channel, widget_type);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_type_discriminants_and_classification() {
        assert_eq!(OSD_PLAY_ICON.as_i32(), 1);
        assert_eq!(OSD_PAUSE_ICON.as_i32(), 2);
        assert_eq!(OSD_SPEAKER_ICON.as_i32(), 3);
        assert_eq!(OSD_MUTE_ICON.as_i32(), 4);
        assert_eq!(OSD_HOR_SLIDER.as_i32(), 5);
        assert_eq!(OSD_VERT_SLIDER.as_i32(), 6);

        assert_eq!(VlcOsdWidgetType::try_from(1), Ok(OSD_PLAY_ICON));
        assert_eq!(VlcOsdWidgetType::try_from(6), Ok(OSD_VERT_SLIDER));
        assert!(VlcOsdWidgetType::try_from(0).is_err());
        assert!(VlcOsdWidgetType::try_from(7).is_err());

        assert!(OSD_PLAY_ICON.is_icon());
        assert!(!OSD_PLAY_ICON.is_slider());
        assert!(OSD_HOR_SLIDER.is_slider());
        assert!(!OSD_HOR_SLIDER.is_icon());
        assert_eq!(OSD_MUTE_ICON.to_string(), "OSD_MUTE_ICON");
    }

    #[test]
    fn slider_clamping_and_widget_kind_filtering() {
        let mut osd = VoutOsdQueue::new(true);

        vout_osd_slider(&mut osd, 2, -25, OSD_HOR_SLIDER);
        vout_osd_slider(&mut osd, 2, 180, OSD_VERT_SLIDER);
        // Icon passed to slider and slider passed to icon must be ignored.
        vout_osd_slider(&mut osd, 2, 50, OSD_PLAY_ICON);
        vout_osd_icon(&mut osd, 3, OSD_HOR_SLIDER);
        vout_osd_icon(&mut osd, 3, OSD_PAUSE_ICON);

        assert_eq!(osd.entries().len(), 3);
        assert_eq!(
            osd.entries()[0].payload,
            OsdPayload::Slider {
                position: 0,
                widget_type: OSD_HOR_SLIDER,
            }
        );
        assert_eq!(
            osd.entries()[1].payload,
            OsdPayload::Slider {
                position: 100,
                widget_type: OSD_VERT_SLIDER,
            }
        );
        assert_eq!(
            osd.entries()[2].payload,
            OsdPayload::Icon {
                widget_type: OSD_PAUSE_ICON,
            }
        );
    }

    #[test]
    fn text_and_message_formatting_and_duration_rules() {
        let mut osd = VoutOsdQueue::new(true);

        // Non-positive durations are ignored just like upstream vout_OSDText.
        vout_osd_text(&mut osd, 1, 0, 0, "ignored");
        vout_osd_text(&mut osd, 1, 0, -50, "also ignored");
        vout_osd_text(&mut osd, 1, 6, vlc_tick_from_ms(500), "Subtitle delay: 50ms");
        vout_osd_message(&mut osd, 4, format_args!("Volume: {}%", 75));

        assert_eq!(osd.entries().len(), 2);
        assert_eq!(osd.entries()[0].duration, vlc_tick_from_ms(500));
        assert_eq!(
            osd.entries()[0].payload,
            OsdPayload::Text {
                position: 6,
                text: "Subtitle delay: 50ms".to_string(),
            }
        );
        assert_eq!(osd.entries()[1].duration, CLOCK_FREQ);
        assert_eq!(
            osd.entries()[1].payload,
            OsdPayload::Message {
                text: "Volume: 75%".to_string(),
            }
        );
    }

    #[test]
    fn epg_validation_and_disabled_state() {
        let mut osd = VoutOsdQueue::new(true);
        let empty = OsdEpgProgram::default();
        assert!(vout_osd_epg(&mut osd, &empty).is_err());

        let mut epg = OsdEpgProgram::new("Channel 1");
        epg.current_title = Some("Evening News".to_string());
        assert!(vout_osd_epg(&mut osd, &epg).is_ok());
        assert_eq!(osd.entries().len(), 1);

        osd.set_enabled(false);
        assert!(vout_osd_epg(&mut osd, &epg).is_err());
        vout_osd_message(&mut osd, 1, format_args!("Dropped while disabled"));
        vout_osd_icon(&mut osd, 1, OSD_MUTE_ICON);
        assert_eq!(osd.entries().len(), 1);
    }

    #[test]
    fn clock_expiration_and_channel_lookup() {
        let mut osd = VoutOsdQueue::with_clock(true, VLC_TICK_0);
        vout_osd_text(&mut osd, 5, 0, vlc_tick_from_ms(400), "first");
        osd.set_now(VLC_TICK_0 + vlc_tick_from_ms(200));
        vout_osd_text(&mut osd, 5, 0, vlc_tick_from_ms(600), "second");

        assert_eq!(osd.active_entries().len(), 2);
        let latest = osd.active_for_channel(5).expect("active channel 5 entry");
        assert_eq!(
            latest.payload,
            OsdPayload::Text {
                position: 0,
                text: "second".to_string(),
            }
        );

        osd.set_now(VLC_TICK_0 + vlc_tick_from_ms(500));
        osd.prune_expired();
        assert_eq!(osd.entries().len(), 1);
        assert_eq!(osd.entries()[0].start, VLC_TICK_0 + vlc_tick_from_ms(200));
    }
}
