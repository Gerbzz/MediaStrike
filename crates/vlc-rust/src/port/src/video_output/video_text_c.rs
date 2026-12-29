//! Pure-Rust port of `videolan/vlc` `src/video_output/video_text.c`.
//!
//! OSD (On-Screen Display) text manipulation and subpicture updater logic.
//!
//! Upstream provenance:
//! - File: `src/video_output/video_text.c`
//! - Copyright (C) 1999-2010 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;
use std::fmt;

/// Subpicture region position alignment flags (`SUBPICTURE_ALIGN_*` in `vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 = SUBPICTURE_ALIGN_LEFT
    | SUBPICTURE_ALIGN_RIGHT
    | SUBPICTURE_ALIGN_TOP
    | SUBPICTURE_ALIGN_BOTTOM;

/// Text region marker flag (`VLC_SUBPIC_TEXT_FLAG_IS_TEXT` in `vlc_subpicture.h`).
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: i32 = 1 << 7;

/// Margin ratio applied to visible display dimensions for OSD text placement.
pub const OSD_TEXT_MARGIN_RATIO: f32 = 0.04;

/// Default alignment used by [`vout_osd_message`] / [`vout_osd_message_fmt`].
pub const OSD_MESSAGE_DEFAULT_ALIGN: i32 = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT;

/// Default duration (1 second) used by [`vout_osd_message`] / [`vout_osd_message_fmt`].
pub const OSD_MESSAGE_DEFAULT_DURATION: VlcTick = vlc_tick_from_sec(1);

/// Minimal video format descriptor (`video_format_t`) for OSD layout calculations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with the given dimensions and a 1:1 sample aspect ratio.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_sar_num: 1,
            i_sar_den: 1,
            ..Self::default()
        }
    }

    /// Mirrors `video_format_IsSimilar`: compares chroma, coded/visible dimensions,
    /// offsets, and sample aspect ratio.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
            && self.i_width == other.i_width
            && self.i_height == other.i_height
            && self.i_x_offset == other.i_x_offset
            && self.i_y_offset == other.i_y_offset
            && self.i_visible_width == other.i_visible_width
            && self.i_visible_height == other.i_visible_height
            && self.i_sar_num.saturating_mul(other.i_sar_den)
                == other.i_sar_num.saturating_mul(self.i_sar_den)
    }
}

/// Subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegment {
    pub text: String,
    pub next: Option<Box<TextSegment>>,
}

impl TextSegment {
    /// Mirrors `text_segment_New`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            next: None,
        }
    }
}

/// Video subtitle / OSD region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub i_alpha: i32,
    pub p_text: Option<TextSegment>,
    pub text_flags: i32,
}

impl Default for SubpictureRegion {
    fn default() -> Self {
        Self::new_text()
    }
}

impl SubpictureRegion {
    /// Mirrors `subpicture_region_NewText`.
    pub fn new_text() -> Self {
        Self {
            fmt: VideoFormat::default(),
            b_absolute: false,
            b_in_window: false,
            i_x: 0,
            i_y: 0,
            i_align: 0,
            i_alpha: 0xff,
            p_text: None,
            text_flags: VLC_SUBPIC_TEXT_FLAG_IS_TEXT,
        }
    }

    /// Mirrors `subpicture_region_IsText`.
    pub fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }
}

/// Private state for the OSD text subpicture updater (`osd_spu_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsdSpuUpdaterSys {
    pub position: i32,
    pub text: String,
}

/// Stream format snapshot passed inside [`SpuUpdaterConfiguration`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterStreamFormat {
    pub video_src: VideoFormat,
    pub video_dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Subpicture updater configuration (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpuUpdaterConfiguration {
    pub current: SpuUpdaterStreamFormat,
    pub previous: Option<SpuUpdaterStreamFormat>,
    pub pts: VlcTick,
}

/// Subpicture (`subpicture_t`) used to display OSD text over a video output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub i_channel: i32,
    pub i_order: i64,
    pub regions: Vec<SubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub i_original_picture_width: u32,
    pub i_original_picture_height: u32,
    pub i_alpha: i32,
    pub updater: Option<OsdSpuUpdaterSys>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Subpicture {
    /// Mirrors `subpicture_New`.
    pub fn new(updater: Option<OsdSpuUpdaterSys>) -> Self {
        Self {
            i_channel: 0,
            i_order: 0,
            regions: Vec::new(),
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            i_original_picture_width: 0,
            i_original_picture_height: 0,
            i_alpha: 0xff,
            updater,
        }
    }

    /// Runs the OSD text updater (`OSDTextUpdate`) if an updater state is attached.
    pub fn update(&mut self, cfg: &SpuUpdaterConfiguration) -> VlcResult<()> {
        osd_text_update(self, cfg)
    }

    /// Releases the attached OSD text updater state (`OSDTextDestroy`).
    pub fn destroy(&mut self) {
        osd_text_destroy(self);
    }
}

/// Video output state (`vout_thread_t`) receiving OSD subpictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutThread {
    /// Mirrors `var_InheritBool(vout, "osd")`.
    pub osd_enabled: bool,
    /// Current clock tick returned by `vlc_tick_now()`.
    pub now_tick: VlcTick,
    /// Subpictures submitted via `vout_PutSubpicture`.
    pub subpictures: Vec<Subpicture>,
}

impl Default for VoutThread {
    fn default() -> Self {
        Self::new(true)
    }
}

impl VoutThread {
    /// Creates a new `VoutThread` with OSD enabled or disabled.
    pub fn new(osd_enabled: bool) -> Self {
        Self {
            osd_enabled,
            now_tick: VLC_TICK_0,
            subpictures: Vec::new(),
        }
    }

    /// Sets the current tick value returned by `vlc_tick_now()`.
    pub fn set_now_tick(&mut self, tick: VlcTick) {
        self.now_tick = tick;
    }

    /// Mirrors `vout_PutSubpicture(vout, subpic)`.
    pub fn put_subpicture(&mut self, subpic: Subpicture) {
        self.subpictures.push(subpic);
    }
}

/// Updates an OSD text subpicture's regions and margins for the current display format.
///
/// Mirrors `OSDTextUpdate` in `src/video_output/video_text.c`.
pub fn osd_text_update(
    subpic: &mut Subpicture,
    cfg: &SpuUpdaterConfiguration,
) -> VlcResult<()> {
    let sys = match subpic.updater.as_ref() {
        Some(sys) => sys.clone(),
        None => {
            return Err(VlcError::InvalidArg(
                "subpicture has no OSD text updater".to_string(),
            ));
        }
    };

    let fmt_dst = &cfg.current.video_dst;
    if let Some(prev) = cfg.previous.as_ref()
        && prev.video_dst.is_similar(fmt_dst)
    {
        return Ok(());
    }

    subpic.regions.clear();

    if fmt_dst.i_sar_den == 0 || fmt_dst.i_sar_num == 0 {
        return Err(VlcError::InvalidArg(
            "video_dst SAR numerator and denominator must be non-zero".to_string(),
        ));
    }

    subpic.i_original_picture_width = cfg.current.display_width;
    subpic.i_original_picture_height = cfg.current.display_height;

    let mut r = SubpictureRegion::new_text();
    r.fmt.i_sar_num = 1;
    r.fmt.i_sar_den = 1;
    r.p_text = Some(TextSegment::new(sys.text));

    let margin_h = (OSD_TEXT_MARGIN_RATIO * fmt_dst.i_visible_width as f32) as i32;
    let margin_v = (OSD_TEXT_MARGIN_RATIO * fmt_dst.i_visible_height as f32) as i32;

    r.text_flags |= sys.position;
    r.b_absolute = false;
    r.b_in_window = true;
    r.i_align = sys.position;

    if (r.i_align & SUBPICTURE_ALIGN_LEFT) != 0 {
        r.i_x = margin_h + fmt_dst.i_x_offset as i32;
    } else if (r.i_align & SUBPICTURE_ALIGN_RIGHT) != 0 {
        r.i_x = margin_h - fmt_dst.i_x_offset as i32;
    } else {
        r.i_x = 0;
    }

    if (r.i_align & SUBPICTURE_ALIGN_TOP) != 0 {
        r.i_y = margin_v + fmt_dst.i_y_offset as i32;
    } else if (r.i_align & SUBPICTURE_ALIGN_BOTTOM) != 0 {
        r.i_y = margin_v - fmt_dst.i_y_offset as i32;
    } else {
        r.i_y = 0;
    }

    subpic.regions.push(r);
    Ok(())
}

/// Releases the OSD text updater state attached to a subpicture.
///
/// Mirrors `OSDTextDestroy` in `src/video_output/video_text.c`.
pub fn osd_text_destroy(subpic: &mut Subpicture) {
    subpic.updater = None;
}

/// Displays an OSD text string on `vout` if OSD is enabled and `duration > 0`.
///
/// Mirrors `vout_OSDText` in `src/video_output/video_text.c`.
pub fn vout_osd_text(
    vout: &mut VoutThread,
    channel: i32,
    position: i32,
    duration: VlcTick,
    text: &str,
) -> VlcResult<()> {
    if (position & !SUBPICTURE_ALIGN_MASK) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid OSD subpicture alignment mask: 0x{position:x}"
        )));
    }

    if !vout.osd_enabled || duration <= 0 {
        return Ok(());
    }

    let updater = OsdSpuUpdaterSys {
        position,
        text: text.to_string(),
    };

    let mut subpic = Subpicture::new(Some(updater));
    subpic.i_channel = channel;
    subpic.i_start = vout.now_tick;
    subpic.i_stop = subpic.i_start.saturating_add(duration);
    subpic.b_ephemer = true;
    subpic.b_fade = true;

    vout.put_subpicture(subpic);
    Ok(())
}

/// Displays a plain OSD message at the default top-right position for 1 second.
///
/// Mirrors the default parameters of `vout_OSDMessageVa` in `src/video_output/video_text.c`.
pub fn vout_osd_message(vout: &mut VoutThread, channel: i32, message: &str) -> VlcResult<()> {
    vout_osd_text(
        vout,
        channel,
        OSD_MESSAGE_DEFAULT_ALIGN,
        OSD_MESSAGE_DEFAULT_DURATION,
        message,
    )
}

/// Formats and displays an OSD message at the default top-right position for 1 second.
///
/// Mirrors `vout_OSDMessageVa` in `src/video_output/video_text.c`.
pub fn vout_osd_message_fmt(
    vout: &mut VoutThread,
    channel: i32,
    args: fmt::Arguments<'_>,
) -> VlcResult<()> {
    let text = fmt::format(args);
    vout_osd_message(vout, channel, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osd_text_creates_ephemeral_fading_subpicture_and_honors_gates() {
        let mut disabled = VoutThread::new(false);
        vout_osd_text(&mut disabled, 1, SUBPICTURE_ALIGN_TOP, vlc_tick_from_sec(2), "Paused")
            .unwrap();
        assert!(disabled.subpictures.is_empty());

        let mut vout = VoutThread::new(true);
        vout.set_now_tick(5_000_000);
        vout_osd_text(&mut vout, 3, SUBPICTURE_ALIGN_TOP, 0, "Ignored").unwrap();
        assert!(vout.subpictures.is_empty());

        let invalid = vout_osd_text(&mut vout, 3, 0x100, vlc_tick_from_sec(1), "Bad");
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));

        vout_osd_text(
            &mut vout,
            3,
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
            vlc_tick_from_sec(2),
            "Volume: 80%",
        )
        .unwrap();

        assert_eq!(vout.subpictures.len(), 1);
        let subpic = &vout.subpictures[0];
        assert_eq!(subpic.i_channel, 3);
        assert_eq!(subpic.i_start, 5_000_000);
        assert_eq!(subpic.i_stop, 7_000_000);
        assert!(subpic.b_ephemer);
        assert!(subpic.b_fade);
        assert_eq!(
            subpic.updater.as_ref().map(|u| u.text.as_str()),
            Some("Volume: 80%")
        );
    }

    #[test]
    fn osd_text_update_computes_margins_offsets_and_skips_similar_format() {
        let mut vout = VoutThread::new(true);
        vout_osd_text(
            &mut vout,
            1,
            SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
            vlc_tick_from_sec(1),
            "Subtitles",
        )
        .unwrap();

        let mut subpic = vout.subpictures.pop().unwrap();
        let mut dst = VideoFormat::new(1920, 1080);
        dst.i_visible_width = 1000;
        dst.i_visible_height = 500;
        dst.i_x_offset = 12;
        dst.i_y_offset = 8;

        let cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterStreamFormat {
                video_src: VideoFormat::new(1920, 1080),
                video_dst: dst.clone(),
                display_width: 1920,
                display_height: 1080,
            },
            previous: None,
            pts: VLC_TICK_0,
        };

        osd_text_update(&mut subpic, &cfg).unwrap();
        assert_eq!(subpic.i_original_picture_width, 1920);
        assert_eq!(subpic.i_original_picture_height, 1080);
        assert_eq!(subpic.regions.len(), 1);

        let r = &subpic.regions[0];
        assert!(r.is_text());
        assert!(!r.b_absolute);
        assert!(r.b_in_window);
        assert_eq!(r.fmt.i_sar_num, 1);
        assert_eq!(r.fmt.i_sar_den, 1);
        // margin_h = 0.04 * 1000 = 40; left => 40 + 12 = 52
        // margin_v = 0.04 * 500  = 20; bottom => 20 - 8 = 12
        assert_eq!(r.i_x, 52);
        assert_eq!(r.i_y, 12);
        assert_eq!(r.p_text.as_ref().map(|t| t.text.as_str()), Some("Subtitles"));

        // Modifying regions then calling with an identical previous video_dst is a no-op.
        subpic.regions[0].i_x = 999;
        let unchanged_cfg = SpuUpdaterConfiguration {
            previous: Some(cfg.current.clone()),
            ..cfg
        };
        osd_text_update(&mut subpic, &unchanged_cfg).unwrap();
        assert_eq!(subpic.regions[0].i_x, 999);
    }

    #[test]
    fn osd_message_and_destroy_behavior() {
        let mut vout = VoutThread::new(true);
        vout.set_now_tick(100);
        vout_osd_message_fmt(&mut vout, 2, format_args!("Speed: {:.1}x", 1.5)).unwrap();

        assert_eq!(vout.subpictures.len(), 1);
        let mut subpic = vout.subpictures.pop().unwrap();
        assert_eq!(subpic.i_stop - subpic.i_start, vlc_tick_from_sec(1));
        assert_eq!(
            subpic.updater.as_ref().map(|u| (u.position, u.text.as_str())),
            Some((SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT, "Speed: 1.5x"))
        );

        let mut bad_dst = VideoFormat::new(640, 480);
        bad_dst.i_sar_num = 0;
        let bad_cfg = SpuUpdaterConfiguration {
            current: SpuUpdaterStreamFormat {
                video_dst: bad_dst,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(
            osd_text_update(&mut subpic, &bad_cfg),
            Err(VlcError::InvalidArg(_))
        ));

        osd_text_destroy(&mut subpic);
        assert!(subpic.updater.is_none());
    }
}
