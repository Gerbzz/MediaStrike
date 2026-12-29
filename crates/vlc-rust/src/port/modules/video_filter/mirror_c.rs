//! Pure-Rust port of `videolan/vlc` `modules/video_filter/mirror.c` (~584 LOC).
//!
//! Splits video into two mirrored halves along either the vertical or horizontal
//! axis (`mirror-split` and `mirror-direction` options).
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/mirror.c` (Copyright (C) 2009 VLC authors and VideoLAN,
//!   author: Branko Kokanovic).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Configuration prefix for mirror filter variables (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "mirror-";

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["split", "direction"];

/// Option short description for `mirror-split` (`ORIENTATION_TEXT`).
pub const ORIENTATION_TEXT: &str = "Mirror orientation";

/// Option long description for `mirror-split` (`ORIENTATION_LONGTEXT`).
pub const ORIENTATION_LONGTEXT: &str =
    "Defines orientation of the mirror splitting. Can be vertical or horizontal.";

/// Integer values for `mirror-split` (`pi_orientation_values`).
pub const ORIENTATION_VALUES: [i32; 2] = [0, 1];

/// Human-readable labels for `mirror-split` (`ppsz_orientation_descriptions`).
pub const ORIENTATION_DESCRIPTIONS: [&str; 2] = ["Vertical", "Horizontal"];

/// Option short description for `mirror-direction` (`DIRECTION_TEXT`).
pub const DIRECTION_TEXT: &str = "Direction";

/// Option long description for `mirror-direction` (`DIRECTION_LONGTEXT`).
pub const DIRECTION_LONGTEXT: &str = "Direction of the mirroring.";

/// Integer values for `mirror-direction` (`pi_direction_values`).
pub const DIRECTION_VALUES: [i32; 2] = [0, 1];

/// Human-readable labels for `mirror-direction` (`ppsz_direction_descriptions`).
pub const DIRECTION_DESCRIPTIONS: [&str; 2] = [
    "Left to right/Top to bottom",
    "Right to left/Bottom to top",
];

// FourCC chroma constants from `include/vlc_fourcc.h` used by `mirror.c` and `filter_picture.h`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

/// Mirror splitting orientation (`mirror-split`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum MirrorOrientation {
    #[default]
    Vertical = 0,
    Horizontal = 1,
}

impl MirrorOrientation {
    /// Converts a raw integer config value to `MirrorOrientation` (`0` -> Vertical, non-zero -> Horizontal).
    pub const fn from_raw(val: i32) -> Self {
        if val == 0 {
            Self::Vertical
        } else {
            Self::Horizontal
        }
    }

    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Mirroring direction (`mirror-direction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum MirrorDirection {
    /// Copy left half to right half (vertical split) or top half to bottom half (horizontal split).
    #[default]
    LeftToRightOrTopToBottom = 0,
    /// Copy right half to left half (vertical split) or bottom half to top half (horizontal split).
    RightToLeftOrBottomToTop = 1,
}

impl MirrorDirection {
    /// Converts a raw integer config value to `MirrorDirection` (`0` -> L-to-R/T-to-B, non-zero -> R-to-L/B-to-T).
    pub const fn from_raw(val: i32) -> Self {
        if val == 0 {
            Self::LeftToRightOrTopToBottom
        } else {
            Self::RightToLeftOrBottomToTop
        }
    }

    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Classification of pixel layouts handled by `VerticalMirror`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MirrorChromaKind {
    /// Planar YUV with 1 byte per sample (`CASE_PLANAR_YUV_SQUARE`).
    PlanarYuvSquare,
    /// Packed YUV 4:2:2 (`CASE_PACKED_YUV_422`).
    /// Note: in upstream `mirror.c`, `UYVY` is accepted in `Create` and mirrored horizontally,
    /// while `VerticalMirror` leaves `UYVY` as a no-op (`active_vertical = false`).
    PackedYuv422 { y_is_odd: bool, active_vertical: bool },
    /// Packed 24-bit RGB/BGR (`RGB24`, `BGR24`).
    Rgb24,
    /// Packed 32-bit RGB/RGBA (`CASE_PACKED_RGB32`).
    Rgb32,
}

/// Classifies a `VlcFourcc` if supported by the mirror filter.
pub const fn classify_chroma(chroma: VlcFourcc) -> Option<MirrorChromaKind> {
    match chroma {
        VLC_CODEC_I420
        | VLC_CODEC_YV12
        | VLC_CODEC_I411
        | VLC_CODEC_I410
        | VLC_CODEC_I444
        | VLC_CODEC_YUVA => Some(MirrorChromaKind::PlanarYuvSquare),

        VLC_CODEC_YUYV | VLC_CODEC_YVYU => Some(MirrorChromaKind::PackedYuv422 {
            y_is_odd: true,
            active_vertical: true,
        }),
        VLC_CODEC_UYVY => Some(MirrorChromaKind::PackedYuv422 {
            y_is_odd: false,
            active_vertical: false,
        }),

        VLC_CODEC_RGB24 | VLC_CODEC_BGR24 => Some(MirrorChromaKind::Rgb24),

        VLC_CODEC_RGBX
        | VLC_CODEC_XRGB
        | VLC_CODEC_BGRX
        | VLC_CODEC_XBGR
        | VLC_CODEC_RGBA
        | VLC_CODEC_ARGB
        | VLC_CODEC_BGRA
        | VLC_CODEC_ABGR => Some(MirrorChromaKind::Rgb32),

        _ => None,
    }
}

/// Returns `true` if `chroma` is supported by the mirror filter.
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    classify_chroma(chroma).is_some()
}

/// Minimal `video_format_t` representation for filter setup and chroma matching.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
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

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a tightly packed plane (`pitch == visible_pitch`, `lines == visible_lines`).
    pub fn new_packed(visible_pitch: usize, visible_lines: usize, pixels: Vec<u8>) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            lines: visible_lines,
            pitch: visible_pitch,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Creates a plane with explicit stride (`pitch`) and line count (`lines`).
    pub fn with_stride(
        pitch: usize,
        lines: usize,
        visible_pitch: usize,
        visible_lines: usize,
        pixels: Vec<u8>,
    ) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Validates pitch, visible dimensions, and backing buffer length.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({}) exceeds pitch ({})",
                self.visible_pitch, self.pitch
            )));
        }
        if self.visible_lines > self.lines {
            return Err(VlcError::InvalidArg(format!(
                "visible_lines ({}) exceeds lines ({})",
                self.visible_lines, self.lines
            )));
        }
        if self.visible_lines > 0 && self.visible_pitch > 0 {
            let required = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .and_then(|v| v.checked_add(self.visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".to_string()))?;
            if self.pixels.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small: {} < {}",
                    self.pixels.len(),
                    required
                )));
            }
        }
        Ok(())
    }
}

/// Multi-plane video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> VlcResult<Self> {
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
        })
    }

    /// Allocates a zeroed destination picture matching `src` geometry and chroma.
    pub fn allocate_like(src: &Self) -> Self {
        let planes = src
            .planes
            .iter()
            .map(|p| Plane {
                pixels: vec![0u8; p.pixels.len()],
                lines: p.lines,
                pitch: p.pitch,
                visible_lines: p.visible_lines,
                visible_pitch: p.visible_pitch,
            })
            .collect();
        Self {
            format: src.format.clone(),
            planes,
            pts: src.pts,
        }
    }
}

/// Thread-safe runtime state (`filter_sys_t`) for the Mirror video filter.
#[derive(Debug)]
pub struct MirrorFilterSys {
    i_split: AtomicI32,
    i_direction: AtomicI32,
}

impl Default for MirrorFilterSys {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl MirrorFilterSys {
    pub fn new(split: i32, direction: i32) -> Self {
        Self {
            i_split: AtomicI32::new(split),
            i_direction: AtomicI32::new(direction),
        }
    }

    pub fn split(&self) -> MirrorOrientation {
        MirrorOrientation::from_raw(self.i_split.load(Ordering::Relaxed))
    }

    pub fn direction(&self) -> MirrorDirection {
        MirrorDirection::from_raw(self.i_direction.load(Ordering::Relaxed))
    }

    pub fn set_split(&self, split: i32) {
        self.i_split.store(split, Ordering::Relaxed);
    }

    pub fn set_direction(&self, direction: i32) {
        self.i_direction.store(direction, Ordering::Relaxed);
    }
}

/// Mirror video filter instance (`Create` / `Destroy` / `Filter` / `FilterCallback`).
#[derive(Debug)]
pub struct MirrorFilter {
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    sys: MirrorFilterSys,
}

impl MirrorFilter {
    /// Initializes and validates the Mirror filter (`Create` in `mirror.c`).
    pub fn create(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        split: i32,
        direction: i32,
    ) -> VlcResult<Self> {
        if !is_supported_chroma(fmt_in.chroma) {
            return Err(VlcError::Generic(format!(
                "Unsupported input chroma ({})",
                fmt_in.chroma
            )));
        }

        if !fmt_in.is_same_chroma(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: MirrorFilterSys::new(split, direction),
        })
    }

    pub fn input_format(&self) -> &VideoFormat {
        &self.fmt_in
    }

    pub fn output_format(&self) -> &VideoFormat {
        &self.fmt_out
    }

    pub fn sys(&self) -> &MirrorFilterSys {
        &self.sys
    }

    /// Dynamic variable update callback (`FilterCallback` in `mirror.c`).
    pub fn filter_callback(
        &self,
        var_name: &str,
        _old_val: VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        let VlcValue::Int(val) = new_val else {
            return Err(VlcError::BadVar);
        };
        let clamped = val.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        if var_name == "mirror-split" {
            self.sys.set_split(clamped);
        } else {
            self.sys.set_direction(clamped);
        }
        Ok(())
    }

    /// Applies the mirror filter from `pic` into `out_pic` (`Filter` in `mirror.c`).
    pub fn filter(&self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if !pic.format.is_same_chroma(&self.fmt_in) {
            return Err(VlcError::InvalidArg(format!(
                "picture chroma {} does not match filter input {}",
                pic.format.chroma, self.fmt_in.chroma
            )));
        }
        if !pic.format.is_same_chroma(&out_pic.format) {
            return Err(VlcError::InvalidArg(
                "input and output picture chromas don't match".to_string(),
            ));
        }
        if pic.planes.len() != out_pic.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: {} vs {}",
                pic.planes.len(),
                out_pic.planes.len()
            )));
        }

        let vertical_split = self.sys.i_split.load(Ordering::Relaxed) == 0;
        let left_to_right = self.sys.i_direction.load(Ordering::Relaxed) == 0;

        for plane_idx in 0..pic.planes.len() {
            if vertical_split {
                vertical_mirror(pic, out_pic, plane_idx, left_to_right)?;
            } else {
                horizontal_mirror(pic, out_pic, plane_idx, left_to_right)?;
            }
        }

        Ok(())
    }

    /// Allocates an output picture and applies the mirror filter.
    pub fn filter_new(&self, pic: &Picture) -> VlcResult<Picture> {
        let mut out_pic = Picture::allocate_like(pic);
        self.filter(pic, &mut out_pic)?;
        Ok(out_pic)
    }
}

fn validate_plane_pair(in_plane: &Plane, out_plane: &Plane) -> VlcResult<()> {
    in_plane.validate()?;
    out_plane.validate()?;
    if out_plane.visible_lines < in_plane.visible_lines {
        return Err(VlcError::InvalidArg(format!(
            "output visible_lines ({}) < input visible_lines ({})",
            out_plane.visible_lines, in_plane.visible_lines
        )));
    }
    if out_plane.visible_pitch < in_plane.visible_pitch {
        return Err(VlcError::InvalidArg(format!(
            "output visible_pitch ({}) < input visible_pitch ({})",
            out_plane.visible_pitch, in_plane.visible_pitch
        )));
    }
    Ok(())
}

/// Dispatches vertical mirroring by chroma (`VerticalMirror` in `mirror.c`).
pub fn vertical_mirror(
    pic: &Picture,
    out_pic: &mut Picture,
    plane_idx: usize,
    left_to_right: bool,
) -> VlcResult<()> {
    let in_plane = pic
        .planes
        .get(plane_idx)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid input plane index {plane_idx}")))?;
    let out_plane = out_pic
        .planes
        .get_mut(plane_idx)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid output plane index {plane_idx}")))?;

    let kind = classify_chroma(pic.format.chroma).ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported chroma for VerticalMirror: {}",
            pic.format.chroma
        ))
    })?;

    match kind {
        MirrorChromaKind::PlanarYuvSquare => {
            planar_vertical_mirror(in_plane, out_plane, left_to_right)
        }
        MirrorChromaKind::PackedYuv422 {
            y_is_odd,
            active_vertical,
        } => {
            if active_vertical {
                yuv422_vertical_mirror(in_plane, out_plane, left_to_right, y_is_odd)
            } else {
                // Preserves `case VLC_CODEC_UYVY: break;` in upstream `VerticalMirror`.
                validate_plane_pair(in_plane, out_plane)
            }
        }
        MirrorChromaKind::Rgb24 => rv24_vertical_mirror(in_plane, out_plane, left_to_right),
        MirrorChromaKind::Rgb32 => rv32_vertical_mirror(in_plane, out_plane, left_to_right),
    }
}

/// Mirrors a planar image vertically byte-by-byte (`PlanarVerticalMirror` in `mirror.c`).
pub fn planar_vertical_mirror(
    in_plane: &Plane,
    out_plane: &mut Plane,
    left_to_right: bool,
) -> VlcResult<()> {
    validate_plane_pair(in_plane, out_plane)?;
    let vis_lines = in_plane.visible_lines;
    let vis_pitch = in_plane.visible_pitch;
    if vis_lines == 0 || vis_pitch == 0 {
        return Ok(());
    }

    let half = vis_pitch / 2;
    for line in 0..vis_lines {
        let in_start = line * in_plane.pitch;
        let out_start = line * out_plane.pitch;
        let in_line = &in_plane.pixels[in_start..in_start + vis_pitch];
        let out_line = &mut out_plane.pixels[out_start..out_start + vis_pitch];

        for x in 0..vis_pitch {
            let mirror_x = vis_pitch - 1 - x;
            out_line[x] = if x < half {
                if left_to_right {
                    in_line[x]
                } else {
                    in_line[mirror_x]
                }
            } else if left_to_right {
                in_line[mirror_x]
            } else {
                in_line[x]
            };
        }
    }

    Ok(())
}

/// Mirrors two consecutive YUV 4:2:2 pixels (4 bytes) (`YUV422Mirror2Pixels` in `mirror.c`).
///
/// When `y_is_odd` is `true` (e.g. `YUYV`, `YVYU`), Y components sit at byte offsets 0 and 2
/// and Cb/Cr sit at offsets 1 and 3. Otherwise (e.g. `UYVY`), Y components sit at offsets 1 and 3.
pub fn yuv422_mirror_2_pixels(dst: &mut [u8], src: &[u8], y_is_odd: bool) {
    debug_assert!(dst.len() >= 4 && src.len() >= 4);
    if y_is_odd {
        // Swap Y components
        dst[0] = src[2];
        dst[2] = src[0];
        // Copy Cb and Cr components
        dst[1] = src[1];
        dst[3] = src[3];
    } else {
        // Swap Y components
        dst[1] = src[3];
        dst[3] = src[1];
        // Swap Cb and Cr components
        dst[0] = src[2];
        dst[2] = src[0];
    }
}

/// Mirrors a packed YUV 4:2:2 image vertically in 4-byte (2-pixel) chunks
/// (`YUV422VerticalMirror` in `mirror.c`).
pub fn yuv422_vertical_mirror(
    in_plane: &Plane,
    out_plane: &mut Plane,
    left_to_right: bool,
    y_is_odd: bool,
) -> VlcResult<()> {
    validate_plane_pair(in_plane, out_plane)?;
    let vis_lines = in_plane.visible_lines;
    let vis_pitch = in_plane.visible_pitch;
    let usable_bytes = (vis_pitch / 4) * 4;
    if vis_lines == 0 || usable_bytes == 0 {
        return Ok(());
    }

    let half_bytes = usable_bytes / 2;
    for line in 0..vis_lines {
        let in_start = line * in_plane.pitch;
        let out_start = line * out_plane.pitch;
        let in_line = &in_plane.pixels[in_start..in_start + usable_bytes];
        let out_line = &mut out_plane.pixels[out_start..out_start + usable_bytes];

        let mut x = 0;
        while x < usable_bytes {
            let mirror_x = usable_bytes - 4 - x;
            let copy_direct = if x < half_bytes {
                left_to_right
            } else {
                !left_to_right
            };

            if copy_direct {
                out_line[x..x + 4].copy_from_slice(&in_line[x..x + 4]);
            } else {
                yuv422_mirror_2_pixels(
                    &mut out_line[x..x + 4],
                    &in_line[mirror_x..mirror_x + 4],
                    y_is_odd,
                );
            }
            x += 4;
        }
    }

    Ok(())
}

/// Mirrors a packed 24-bit RGB/BGR image vertically in 3-byte pixel chunks
/// (`RV24VerticalMirror` in `mirror.c`).
pub fn rv24_vertical_mirror(
    in_plane: &Plane,
    out_plane: &mut Plane,
    left_to_right: bool,
) -> VlcResult<()> {
    validate_plane_pair(in_plane, out_plane)?;
    let vis_lines = in_plane.visible_lines;
    let vis_pitch = in_plane.visible_pitch;
    let usable_bytes = (vis_pitch / 3) * 3;
    if vis_lines == 0 || usable_bytes == 0 {
        return Ok(());
    }

    let half_bytes = usable_bytes / 2;
    for line in 0..vis_lines {
        let in_start = line * in_plane.pitch;
        let out_start = line * out_plane.pitch;
        let in_line = &in_plane.pixels[in_start..in_start + usable_bytes];
        let out_line = &mut out_plane.pixels[out_start..out_start + usable_bytes];

        let mut x = 0;
        while x < usable_bytes {
            let mirror_x = usable_bytes - 3 - x;
            let src_x = if x < half_bytes {
                if left_to_right { x } else { mirror_x }
            } else if left_to_right {
                mirror_x
            } else {
                x
            };
            out_line[x..x + 3].copy_from_slice(&in_line[src_x..src_x + 3]);
            x += 3;
        }
    }

    Ok(())
}

/// Mirrors a packed 32-bit RGB/RGBA image vertically in 4-byte pixel chunks
/// (`RV32VerticalMirror` in `mirror.c`).
pub fn rv32_vertical_mirror(
    in_plane: &Plane,
    out_plane: &mut Plane,
    left_to_right: bool,
) -> VlcResult<()> {
    validate_plane_pair(in_plane, out_plane)?;
    let vis_lines = in_plane.visible_lines;
    let vis_pitch = in_plane.visible_pitch;
    let usable_bytes = (vis_pitch / 4) * 4;
    if vis_lines == 0 || usable_bytes == 0 {
        return Ok(());
    }

    let half_bytes = usable_bytes / 2;
    for line in 0..vis_lines {
        let in_start = line * in_plane.pitch;
        let out_start = line * out_plane.pitch;
        let in_line = &in_plane.pixels[in_start..in_start + usable_bytes];
        let out_line = &mut out_plane.pixels[out_start..out_start + usable_bytes];

        let mut x = 0;
        while x < usable_bytes {
            let mirror_x = usable_bytes - 4 - x;
            let src_x = if x < half_bytes {
                if left_to_right { x } else { mirror_x }
            } else if left_to_right {
                mirror_x
            } else {
                x
            };
            out_line[x..x + 4].copy_from_slice(&in_line[src_x..src_x + 4]);
            x += 4;
        }
    }

    Ok(())
}

/// Mirrors an image plane horizontally line-by-line (`HorizontalMirror` in `mirror.c`).
///
/// Works identically for planar, packed YUV 4:2:2, RV24, and RV32 formats.
pub fn horizontal_mirror(
    pic: &Picture,
    out_pic: &mut Picture,
    plane_idx: usize,
    top_to_bottom: bool,
) -> VlcResult<()> {
    let in_plane = pic
        .planes
        .get(plane_idx)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid input plane index {plane_idx}")))?;
    let out_plane = out_pic
        .planes
        .get_mut(plane_idx)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid output plane index {plane_idx}")))?;
    validate_plane_pair(in_plane, out_plane)?;

    let max_lines = in_plane.visible_lines;
    let vis_pitch = in_plane.visible_pitch;
    if max_lines == 0 || vis_pitch == 0 {
        return Ok(());
    }

    let half_lines = max_lines / 2;
    for curr_line in 0..max_lines {
        let src_line = if curr_line < half_lines {
            if top_to_bottom {
                curr_line
            } else {
                max_lines - curr_line - 1
            }
        } else if top_to_bottom {
            max_lines - curr_line - 1
        } else {
            curr_line
        };

        let in_start = src_line * in_plane.pitch;
        let out_start = curr_line * out_plane.pitch;
        out_plane.pixels[out_start..out_start + vis_pitch]
            .copy_from_slice(&in_plane.pixels[in_start..in_start + vis_pitch]);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_validates_chroma_and_mismatch() {
        let i420 = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let rgba = VideoFormat::new(VLC_CODEC_RGBA, 4, 4);
        let unknown = VideoFormat::new(VlcFourcc::from_bytes(*b"UNKN"), 4, 4);

        assert!(MirrorFilter::create(i420.clone(), i420.clone(), 0, 0).is_ok());
        assert!(MirrorFilter::create(unknown.clone(), unknown, 0, 0).is_err());
        assert!(MirrorFilter::create(i420, rgba, 0, 0).is_err());
    }

    #[test]
    fn planar_vertical_mirror_both_directions_with_stride() {
        // 4 visible bytes per line, pitch = 6 (2 bytes trailing padding), 2 lines.
        let src_pixels = vec![
            1, 2, 3, 4, 99, 99,
            5, 6, 7, 8, 99, 99,
        ];
        let fmt = VideoFormat::new(VLC_CODEC_I420, 4, 2);
        let pic = Picture::new(
            fmt.clone(),
            vec![Plane::with_stride(6, 2, 4, 2, src_pixels).unwrap()],
        )
        .unwrap();

        let filter = MirrorFilter::create(fmt.clone(), fmt, 0, 0).unwrap();
        let out_lr = filter.filter_new(&pic).unwrap();
        assert_eq!(&out_lr.planes[0].pixels[0..4], &[1, 2, 2, 1]);
        assert_eq!(&out_lr.planes[0].pixels[6..10], &[5, 6, 6, 5]);

        filter
            .filter_callback("mirror-direction", VlcValue::Int(0), VlcValue::Int(1))
            .unwrap();
        let out_rl = filter.filter_new(&pic).unwrap();
        assert_eq!(&out_rl.planes[0].pixels[0..4], &[4, 3, 3, 4]);
        assert_eq!(&out_rl.planes[0].pixels[6..10], &[8, 7, 7, 8]);
    }

    #[test]
    fn horizontal_mirror_both_directions() {
        let fmt = VideoFormat::new(VLC_CODEC_I444, 2, 4);
        let src = vec![
            10, 11,
            20, 21,
            30, 31,
            40, 41,
        ];
        let pic = Picture::new(fmt.clone(), vec![Plane::new_packed(2, 4, src).unwrap()]).unwrap();
        let filter = MirrorFilter::create(fmt.clone(), fmt, 1, 0).unwrap();

        let out_tb = filter.filter_new(&pic).unwrap();
        assert_eq!(out_tb.planes[0].pixels, vec![10, 11, 20, 21, 20, 21, 10, 11]);

        filter
            .filter_callback("mirror-direction", VlcValue::Int(0), VlcValue::Int(1))
            .unwrap();
        let out_bt = filter.filter_new(&pic).unwrap();
        assert_eq!(out_bt.planes[0].pixels, vec![40, 41, 30, 31, 30, 31, 40, 41]);
    }

    #[test]
    fn yuv422_vertical_mirror_swaps_y_and_preserves_chroma() {
        let fmt = VideoFormat::new(VLC_CODEC_YUYV, 4, 1);
        // 4 pixels = 8 bytes: (Y0, U0, Y1, V0) (Y2, U2, Y3, V2)
        let src = vec![10, 100, 20, 200, 30, 110, 40, 210];
        let pic = Picture::new(fmt.clone(), vec![Plane::new_packed(8, 1, src).unwrap()]).unwrap();
        let filter = MirrorFilter::create(fmt.clone(), fmt, 0, 0).unwrap();

        let out_lr = filter.filter_new(&pic).unwrap();
        assert_eq!(
            out_lr.planes[0].pixels,
            vec![10, 100, 20, 200, 20, 100, 10, 200]
        );

        filter
            .filter_callback("mirror-direction", VlcValue::Int(0), VlcValue::Int(1))
            .unwrap();
        let out_rl = filter.filter_new(&pic).unwrap();
        assert_eq!(
            out_rl.planes[0].pixels,
            vec![40, 110, 30, 210, 30, 110, 40, 210]
        );
    }

    #[test]
    fn rv24_and_rv32_vertical_mirror_preserve_pixel_channel_order() {
        let fmt24 = VideoFormat::new(VLC_CODEC_RGB24, 4, 1);
        let src24 = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let pic24 = Picture::new(
            fmt24.clone(),
            vec![Plane::new_packed(12, 1, src24).unwrap()],
        )
        .unwrap();
        let f24 = MirrorFilter::create(fmt24.clone(), fmt24, 0, 0).unwrap();
        let out24 = f24.filter_new(&pic24).unwrap();
        assert_eq!(
            out24.planes[0].pixels,
            vec![1, 2, 3, 4, 5, 6, 4, 5, 6, 1, 2, 3]
        );

        let fmt32 = VideoFormat::new(VLC_CODEC_RGBA, 4, 1);
        let src32 = vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
        ];
        let pic32 = Picture::new(
            fmt32.clone(),
            vec![Plane::new_packed(16, 1, src32).unwrap()],
        )
        .unwrap();
        let f32 = MirrorFilter::create(fmt32.clone(), fmt32, 0, 1).unwrap();
        let out32 = f32.filter_new(&pic32).unwrap();
        assert_eq!(
            out32.planes[0].pixels,
            vec![13, 14, 15, 16, 9, 10, 11, 12, 9, 10, 11, 12, 13, 14, 15, 16]
        );
    }
}
