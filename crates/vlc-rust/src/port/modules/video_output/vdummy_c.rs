//! Pure-Rust port of `videolan/vlc` `modules/video_output/vdummy.c`.
//!
//! Original upstream file: `modules/video_output/vdummy.c` ("Dummy video output
//! display method for testing purposes", Copyright (C) 2000-2009 VLC authors and
//! VideoLAN, Samuel Hocevar).
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Module subcategory for video output plugins (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 304;

/// Option name for forcing dummy video output chroma.
pub const CHROMA_OPTION: &str = "dummy-chroma";

/// Short option description (`CHROMA_TEXT`).
pub const CHROMA_TEXT: &str = "Dummy image chroma format";

/// Long option description (`CHROMA_LONGTEXT`).
pub const CHROMA_LONGTEXT: &str = "Force the dummy video output to create images using a specific chroma format instead of trying to improve performances by using the most efficient one.";

/// Primary module short name.
pub const MODULE_SHORTNAME: &str = "Dummy";

/// Primary module description.
pub const MODULE_DESCRIPTION: &str = "Dummy video output";

/// Primary module capability shortcut.
pub const MODULE_SHORTCUT: &str = "dummy";

/// Statistics submodule description.
pub const STATS_MODULE_DESCRIPTION: &str = "Statistics video output";

/// Statistics submodule capability shortcut.
pub const STATS_MODULE_SHORTCUT: &str = "stats";

/// Active display mode registered by `open_dummy` or `open_stats`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutDisplayMode {
    /// No-op dummy video output (`ops_dummy`).
    #[default]
    Dummy,
    /// Latency/timestamp statistics video output (`ops_stats`).
    Stats,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with the given dimensions and chroma fourcc.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Single picture memory plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl Plane {
    /// Creates a plane with the given pixel buffer, stride (`pitch`), and row count (`lines`).
    pub fn new(pixels: Vec<u8>, pitch: usize, lines: usize) -> Self {
        Self {
            pixels,
            pitch,
            lines,
        }
    }
}

/// Decoded video picture passed to display callbacks (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Creates a picture with the given format and planes.
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Opaque hardware/decoder video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub device_type: u32,
}

/// Trait representing `struct vlc_display_operations` callbacks.
pub trait VoutDisplayOps {
    /// Renders or consumes a picture (`display` callback).
    fn display(&self, vd: &mut VoutDisplay, picture: &Picture);
}

/// Dummy display operations (`ops_dummy`).
#[derive(Debug, Copy, Clone, Default)]
pub struct DummyDisplayOps;

impl VoutDisplayOps for DummyDisplayOps {
    fn display(&self, vd: &mut VoutDisplay, picture: &Picture) {
        display_dummy(vd, picture);
    }
}

/// Statistics display operations (`ops_stats`).
#[derive(Debug, Copy, Clone, Default)]
pub struct StatsDisplayOps;

impl VoutDisplayOps for StatsDisplayOps {
    fn display(&self, vd: &mut VoutDisplay, picture: &Picture) {
        display_stat(vd, picture);
    }
}

/// Dummy / stats video output display instance (`vout_display_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplay {
    pub mode: VoutDisplayMode,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<String>,
    pub frames_displayed: u64,
    pub last_stat_offset_ms: Option<i64>,
}

impl VoutDisplay {
    /// Creates a new unconfigured `VoutDisplay`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a VLC variable on this display object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads an inherited string variable (`var_InheritString`).
    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }

    /// Appends a debug log message (`msg_Dbg`).
    pub fn msg_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(message.into());
    }

    /// Dispatches a frame through the active display operation table (`vd->ops->display`).
    pub fn display(&mut self, picture: &Picture) {
        match self.mode {
            VoutDisplayMode::Dummy => DummyDisplayOps.display(self, picture),
            VoutDisplayMode::Stats => StatsDisplayOps.display(self, picture),
        }
    }
}

/// Resolves a codec/chroma fourcc from a string (`vlc_fourcc_GetCodecFromString`).
///
/// Mirrors VLC's fourcc lookup for `EsCategory::Video`: recognizes common video
/// aliases (case-insensitive) and accepts any 4-byte ASCII fourcc directly.
/// Returns `VlcFourcc(0)` if the string does not represent a valid codec.
pub fn vlc_fourcc_get_codec_from_string(category: EsCategory, name: &str) -> VlcFourcc {
    if category != EsCategory::Video && category != EsCategory::Unknown {
        return VlcFourcc(0);
    }

    let trimmed = name.trim();
    if trimmed.is_empty() {
        return VlcFourcc(0);
    }

    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "i420" | "iyuv" => return VlcFourcc::from_bytes(*b"I420"),
        "yv12" => return VlcFourcc::from_bytes(*b"YV12"),
        "nv12" => return VlcFourcc::from_bytes(*b"NV12"),
        "nv21" => return VlcFourcc::from_bytes(*b"NV21"),
        "yuy2" | "yuyv" => return VlcFourcc::from_bytes(*b"YUY2"),
        "uyvy" => return VlcFourcc::from_bytes(*b"UYVY"),
        "rv16" | "rgb16" => return VlcFourcc::from_bytes(*b"RV16"),
        "rv24" | "rgb24" => return VlcFourcc::from_bytes(*b"RV24"),
        "rv32" | "rgb32" => return VlcFourcc::from_bytes(*b"RV32"),
        "rgba" => return VlcFourcc::from_bytes(*b"RGBA"),
        "bgra" => return VlcFourcc::from_bytes(*b"BGRA"),
        "argb" => return VlcFourcc::from_bytes(*b"ARGB"),
        "grey" | "y800" => return VlcFourcc::from_bytes(*b"GREY"),
        _ => {}
    }

    let bytes = trimmed.as_bytes();
    if bytes.len() == 4 && bytes.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    } else {
        VlcFourcc(0)
    }
}

/// Returns a monotonic microsecond VLC tick (`vlc_tick_now`), anchored at `VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    let elapsed_us = start.elapsed().as_micros();
    let clamped = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(clamped)
}

/// Shared initialization helper (`Open` in `vdummy.c`).
///
/// Inspects `"dummy-chroma"` via `var_InheritString`; if it resolves to a valid
/// video fourcc, logs `"forcing chroma 0x<hex> (<fourcc>)"` and updates `fmt.chroma`.
pub fn open_common(vd: &mut VoutDisplay, fmt: &mut VideoFormat) {
    if let Some(chroma) = vd.inherit_string(CHROMA_OPTION).map(str::to_owned) {
        let fcc = vlc_fourcc_get_codec_from_string(EsCategory::Video, &chroma);
        if fcc.0 != 0 {
            vd.msg_dbg(format!("forcing chroma 0x{:08x} ({fcc})", fcc.0));
            fmt.chroma = fcc;
        }
    }
}

/// Dummy display no-op callback (`Display` in `vdummy.c`).
pub fn display_dummy(vd: &mut VoutDisplay, _picture: &Picture) {
    vd.frames_displayed = vd.frames_displayed.saturating_add(1);
}

/// Activates the dummy video output display (`OpenDummy` in `vdummy.c`).
pub fn open_dummy(
    vd: &mut VoutDisplay,
    fmt: &mut VideoFormat,
    _context: Option<&VlcVideoContext>,
) -> VlcResult<()> {
    open_common(vd, fmt);
    vd.mode = VoutDisplayMode::Dummy;
    Ok(())
}

/// Activates the statistics video output display (`OpenStats` in `vdummy.c`).
pub fn open_stats(
    vd: &mut VoutDisplay,
    fmt: &mut VideoFormat,
    _context: Option<&VlcVideoContext>,
) -> VlcResult<()> {
    open_common(vd, fmt);
    vd.mode = VoutDisplayMode::Stats;
    Ok(())
}

/// Statistics display callback (`DisplayStat` in `vdummy.c`).
pub fn display_stat(vd: &mut VoutDisplay, picture: &Picture) {
    display_stat_at(vd, picture, vlc_tick_now());
}

/// Deterministic timestamp-offset computation used by [`display_stat`].
///
/// Reads a native-endian `VlcTick` embedded at the start of plane 0 when the
/// picture dimensions and plane storage are at least `size_of::<VlcTick>()` bytes,
/// then logs `"VOUT got <ms> ms offset"`.
pub fn display_stat_at(vd: &mut VoutDisplay, picture: &Picture, now: VlcTick) {
    vd.frames_displayed = vd.frames_displayed.saturating_add(1);

    let Some(plane) = picture.planes.first() else {
        return;
    };

    let tick_size = size_of::<VlcTick>();
    let pixel_count = (picture.format.width as u64).saturating_mul(picture.format.height as u64);
    let plane_bytes = plane.pitch.saturating_mul(plane.lines);

    if pixel_count >= tick_size as u64
        && plane_bytes >= tick_size
        && plane.pixels.len() >= tick_size
    {
        let mut raw = [0u8; size_of::<VlcTick>()];
        raw.copy_from_slice(&plane.pixels[..tick_size]);
        let date = VlcTick::from_ne_bytes(raw);
        let offset_ms = ms_from_vlc_tick(now.saturating_sub(date));
        vd.last_stat_offset_ms = Some(offset_ms);
        vd.msg_dbg(format!("VOUT got {offset_ms} ms offset"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_dummy_applies_forced_chroma_from_option() {
        let mut vd = VoutDisplay::new();
        vd.set_var(CHROMA_OPTION, VlcValue::String("I420".to_string()));
        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 1920, 1080);

        open_dummy(&mut vd, &mut fmt, None).expect("open_dummy succeeds");

        assert_eq!(vd.mode, VoutDisplayMode::Dummy);
        assert_eq!(fmt.chroma, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(vd.logs.len(), 1);
        assert!(vd.logs[0].contains("forcing chroma"));
        assert!(vd.logs[0].contains("I420"));
    }

    #[test]
    fn open_dummy_ignores_invalid_or_missing_chroma() {
        let mut vd = VoutDisplay::new();
        vd.set_var(CHROMA_OPTION, VlcValue::String("invalid-chroma".to_string()));
        let original = VlcFourcc::from_bytes(*b"RV24");
        let mut fmt = VideoFormat::new(original, 640, 480);

        open_dummy(&mut vd, &mut fmt, None).expect("open_dummy succeeds");

        assert_eq!(fmt.chroma, original);
        assert!(vd.logs.is_empty());

        let pic = Picture::new(fmt, vec![]);
        vd.display(&pic);
        assert_eq!(vd.frames_displayed, 1);
    }

    #[test]
    fn open_stats_and_display_stat_at_computes_ms_offset() {
        let mut vd = VoutDisplay::new();
        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 16, 16);
        open_stats(&mut vd, &mut fmt, None).expect("open_stats succeeds");
        assert_eq!(vd.mode, VoutDisplayMode::Stats);

        let embedded_date: VlcTick = VLC_TICK_0 + vlc_tick_from_ms(1_000);
        let now: VlcTick = embedded_date + vlc_tick_from_ms(42);
        let mut pixels = vec![0u8; 32];
        pixels[..size_of::<VlcTick>()].copy_from_slice(&embedded_date.to_ne_bytes());

        let pic = Picture::new(fmt, vec![Plane::new(pixels, 16, 2)]);
        display_stat_at(&mut vd, &pic, now);

        assert_eq!(vd.frames_displayed, 1);
        assert_eq!(vd.last_stat_offset_ms, Some(42));
        assert_eq!(vd.logs.last().map(String::as_str), Some("VOUT got 42 ms offset"));
    }

    #[test]
    fn display_stat_skips_undersized_picture_or_plane() {
        let mut vd = VoutDisplay::new();
        let mut fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 2, 2);
        open_stats(&mut vd, &mut fmt, None).expect("open_stats succeeds");

        let pic = Picture::new(fmt, vec![Plane::new(vec![1, 2, 3, 4], 2, 2)]);
        display_stat_at(&mut vd, &pic, VLC_TICK_0 + vlc_tick_from_ms(100));

        assert_eq!(vd.frames_displayed, 1);
        assert_eq!(vd.last_stat_offset_ms, None);
        assert!(vd.logs.is_empty());
    }

    #[test]
    fn fourcc_lookup_handles_aliases_and_categories() {
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Video, "rgb32"),
            VlcFourcc::from_bytes(*b"RV32")
        );
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Video, "YUY2"),
            VlcFourcc::from_bytes(*b"YUY2")
        );
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Audio, "I420"),
            VlcFourcc(0)
        );
    }
}
