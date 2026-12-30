//! Pure-Rust port of `videolan/vlc` `modules/video_output/yuv.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/yuv.c`
//! - Copyright (C) 2008, M2X BV (Author: Jean-Paul Saman)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Writes raw YUV or YUV4MPEG2 frames (`I420`, `YV12`, or configured 4CC)
//! to a file, FIFO, device, or generic [`std::io::Write`] sink.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "yuv-";
/// Option key for the output file/device/FIFO path.
pub const OPT_FILE: &str = "yuv-file";
/// Option key for forcing a specific output chroma FourCC.
pub const OPT_CHROMA: &str = "yuv-chroma";
/// Option key for enabling the YUV4MPEG2 stream header.
pub const OPT_YUV4MPEG2: &str = "yuv-yuv4mpeg2";

/// Default output filename when `yuv-file` is not specified.
pub const DEFAULT_YUV_FILE: &str = "stream.yuv";

/// Module option descriptions mirroring upstream `yuv.c`.
pub const YUV_FILE_TEXT: &str = "device, fifo or filename";
pub const YUV_FILE_LONGTEXT: &str = "device, fifo or filename to write yuv frames too.";
pub const CHROMA_TEXT: &str = "Chroma used";
pub const CHROMA_LONGTEXT: &str = "Force use of a specific chroma for output.";
pub const YUV4MPEG2_TEXT: &str = "Add a YUV4MPEG2 header";
pub const YUV4MPEG2_LONGTEXT: &str =
    "The YUV4MPEG2 header is compatible with mplayer yuv video output and requires YV12/I420 fourcc.";

/// Module shortname and description.
pub const MODULE_SHORTNAME: &str = "YUV output";
pub const MODULE_DESCRIPTION: &str = "YUV video output";

/// Planar 4:2:0 YUV (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar 4:2:0 YVU (`YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// Stream header magic tag when `yuv4mpeg2` mode is active.
pub const YUV4MPEG2_HEADER: &str = "YUV4MPEG2";
/// Frame delimiter line written before each frame's planes.
pub const YUV_FRAME_HEADER: &str = "FRAME\n";

/// Video orientation mirroring VLC's `video_orientation_t` (`ORIENT_*`).
///
/// Bit layout matches upstream `vlc_es.h`:
/// - bit 0 (`0x1`): horizontal flip
/// - bit 1 (`0x2`): vertical flip
/// - bit 2 (`0x4`): axes swapped / transposed (`ORIENT_IS_SWAP`)
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    RightTop = 5,
    LeftBottom = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` when width/height and SAR axes are transposed (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Converts an upstream integer `video_orientation_t` value.
    pub const fn from_vlc_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::RightTop),
            6 => Some(Self::LeftBottom),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }
}

/// Video elementary stream format (`video_format_t` subset used by `yuv.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_I420,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            frame_rate: 25,
            frame_rate_base: 1,
            sar: VlcRational::new(1, 1),
            orientation: VideoOrientation::TopLeft,
        }
    }
}

impl VideoFormat {
    /// Mirrors `video_format_ApplyRotation(&fmt, vd->source)` for display output.
    ///
    /// Transposes dimensions, offsets, and SAR if `self.orientation.is_swap()`,
    /// and normalizes the resulting orientation to [`VideoOrientation::TopLeft`].
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        if self.orientation.is_swap() {
            out.width = self.height;
            out.height = self.width;
            out.visible_width = self.visible_height;
            out.visible_height = self.visible_width;
            out.x_offset = self.y_offset;
            out.y_offset = self.x_offset;
            out.sar = VlcRational::new(self.sar.den, self.sar.num);
        }
        out.orientation = VideoOrientation::TopLeft;
        out
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Decoded video frame (`picture_t` subset used by `yuv.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub progressive: bool,
    pub top_field_first: bool,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            planes: Vec::new(),
            progressive: true,
            top_field_first: false,
        }
    }
}

impl Picture {
    /// Returns the raw upstream interlacing tag (`'p'`, `'t'`, or `'b'`) before coercion.
    pub const fn raw_interlace_type(&self) -> char {
        if self.progressive {
            'p'
        } else if self.top_field_first {
            't'
        } else {
            'b'
        }
    }
}

/// Configuration options for the YUV video output module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct YuvConfig {
    pub file: Option<String>,
    pub chroma: Option<String>,
    pub yuv4mpeg2: bool,
}

impl Default for YuvConfig {
    fn default() -> Self {
        Self {
            file: Some(DEFAULT_YUV_FILE.to_string()),
            chroma: None,
            yuv4mpeg2: false,
        }
    }
}

impl YuvConfig {
    /// Extracts configuration from a VLC variable map (`var_Inherit*` equivalent).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(s)) = vars.get(OPT_FILE) {
            cfg.file = if s.is_empty() { None } else { Some(s.clone()) };
        }
        if let Some(VlcValue::String(s)) = vars.get(OPT_CHROMA) {
            cfg.chroma = if s.is_empty() { None } else { Some(s.clone()) };
        }
        if let Some(VlcValue::Bool(b)) = vars.get(OPT_YUV4MPEG2) {
            cfg.yuv4mpeg2 = *b;
        }
        cfg
    }
}

/// Diagnostic log severity matching `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum YuvLogLevel {
    Debug,
    Warn,
    Err,
}

/// Recorded diagnostic message produced by [`YuvDisplay`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct YuvLogEntry {
    pub level: YuvLogLevel,
    pub message: String,
}

/// Resolves a codec FourCC from a string (`vlc_fourcc_GetCodecFromString`).
///
/// Supports `EsCategory::Video` aliases (`I420`, `IYUV`, `YV12`) as well as any
/// exact 4-byte ASCII FourCC string. Returns `None` for empty/null strings or
/// non-video categories.
pub fn codec_from_string(category: EsCategory, fcc: Option<&str>) -> Option<VlcFourcc> {
    if category != EsCategory::Video {
        return None;
    }
    let s = fcc?.trim();
    if s.is_empty() {
        return None;
    }
    if s.eq_ignore_ascii_case("IYUV") || s.eq_ignore_ascii_case("I420") {
        return Some(VLC_CODEC_I420);
    }
    if s.eq_ignore_ascii_case("YV12") {
        return Some(VLC_CODEC_YV12);
    }
    let bytes = s.as_bytes();
    if bytes.len() == 4 {
        Some(VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    } else {
        None
    }
}

/// Validates and resolves the output chroma for `Open()`.
///
/// Defaults to [`VLC_CODEC_I420`] when no chroma is requested. In `yuv4mpeg2`
/// mode, only [`VLC_CODEC_YV12`] and [`VLC_CODEC_I420`] are accepted.
pub fn resolve_chroma(requested: Option<&str>, yuv4mpeg2: bool) -> VlcResult<VlcFourcc> {
    let requested_chroma = codec_from_string(EsCategory::Video, requested);
    let chroma = requested_chroma.unwrap_or(VLC_CODEC_I420);
    if yuv4mpeg2 && chroma != VLC_CODEC_YV12 && chroma != VLC_CODEC_I420 {
        return Err(VlcError::Generic(format!(
            "YUV4MPEG2 mode needs chroma YV12 not {chroma} as requested"
        )));
    }
    Ok(chroma)
}

/// Formats the initial stream header line written on the first frame.
pub fn format_stream_header(
    fmt: &VideoFormat,
    source: &VideoFormat,
    is_yuv4mpeg2: bool,
    frame_type: char,
) -> String {
    let (sar_num, sar_den) = if source.orientation.is_swap() {
        (source.sar.den, source.sar.num)
    } else {
        (source.sar.num, source.sar.den)
    };

    let header = if is_yuv4mpeg2 {
        YUV4MPEG2_HEADER.to_string()
    } else {
        fmt.chroma.to_string()
    };

    format!(
        "{header} W{} H{} F{}:{} I{frame_type} A{sar_num}:{sar_den}\n",
        fmt.visible_width,
        fmt.visible_height,
        fmt.frame_rate,
        fmt.frame_rate_base,
    )
}

/// Pure-Rust representation of `vout_display_t` + `vout_display_sys_t` for `yuv.c`.
pub struct YuvDisplay<W: Write> {
    writer: W,
    is_first: bool,
    is_yuv4mpeg2: bool,
    source: VideoFormat,
    fmt: VideoFormat,
    logs: Vec<YuvLogEntry>,
}

impl YuvDisplay<BufWriter<File>> {
    /// Opens the configured output file/FIFO (`Open` callback).
    pub fn open(config: &YuvConfig, source: &VideoFormat) -> VlcResult<Self> {
        let chroma = resolve_chroma(config.chroma.as_deref(), config.yuv4mpeg2)?;
        let name = config
            .file
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("Empty file name".to_string()))?;

        let file = File::create(Path::new(name))
            .map_err(|e| VlcError::Io(format!("Failed to open {name}: {e}")))?;

        let mut display = Self::init_with_resolved(
            BufWriter::new(file),
            config.yuv4mpeg2,
            chroma,
            source,
        );
        display.push_log(YuvLogLevel::Debug, format!("Writing data to {name}"));
        Ok(display)
    }
}

impl<W: Write> YuvDisplay<W> {
    /// Opens the YUV display module targeting an arbitrary [`Write`] sink.
    pub fn open_with_writer(
        config: &YuvConfig,
        source: &VideoFormat,
        writer: W,
    ) -> VlcResult<Self> {
        let chroma = resolve_chroma(config.chroma.as_deref(), config.yuv4mpeg2)?;
        let name = config
            .file
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("Empty file name".to_string()))?;

        let mut display = Self::init_with_resolved(writer, config.yuv4mpeg2, chroma, source);
        display.push_log(YuvLogLevel::Debug, format!("Writing data to {name}"));
        Ok(display)
    }

    fn init_with_resolved(
        writer: W,
        is_yuv4mpeg2: bool,
        chroma: VlcFourcc,
        source: &VideoFormat,
    ) -> Self {
        let mut fmt = source.apply_rotation();
        fmt.chroma = chroma;

        let logs = vec![YuvLogEntry {
            level: YuvLogLevel::Debug,
            message: format!("Using chroma {chroma}"),
        }];

        Self {
            writer,
            is_first: false,
            is_yuv4mpeg2,
            source: source.clone(),
            fmt,
            logs,
        }
    }

    /// Returns the negotiated output [`VideoFormat`] (`*fmtp` from `Open`).
    pub fn format(&self) -> &VideoFormat {
        &self.fmt
    }

    /// Returns whether the stream header has already been written.
    pub fn header_written(&self) -> bool {
        self.is_first
    }

    /// Returns whether YUV4MPEG2 header mode is enabled.
    pub fn is_yuv4mpeg2(&self) -> bool {
        self.is_yuv4mpeg2
    }

    /// Returns accumulated diagnostic log messages.
    pub fn logs(&self) -> &[YuvLogEntry] {
        &self.logs
    }

    /// Writes a single frame (`Display` callback).
    pub fn display(&mut self, picture: &Picture) -> VlcResult<()> {
        let mut frame_type = picture.raw_interlace_type();
        if frame_type != 'p' {
            self.push_log(
                YuvLogLevel::Warn,
                "Received a non progressive frame, it will be written as progressive.",
            );
            frame_type = 'p';
        }

        if !self.is_first {
            let header_line = format_stream_header(
                &self.fmt,
                &self.source,
                self.is_yuv4mpeg2,
                frame_type,
            );
            self.writer
                .write_all(header_line.as_bytes())
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.is_first = true;
        }

        self.writer
            .write_all(YUV_FRAME_HEADER.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;

        for (plane_idx, plane) in picture.planes.iter().enumerate() {
            let x_offset_bytes = if self.fmt.x_offset == 0 {
                0usize
            } else if self.fmt.visible_height == 0 {
                return Err(VlcError::InvalidArg(
                    "visible_height must be non-zero when x_offset is non-zero".to_string(),
                ));
            } else {
                (self.fmt.x_offset as usize)
                    .checked_mul(plane.visible_pitch)
                    .ok_or_else(|| VlcError::InvalidArg("plane offset overflow".to_string()))?
                    / (self.fmt.visible_height as usize)
            };

            let mut row_offset = x_offset_bytes;
            for y in 0..plane.visible_lines {
                let row_end = row_offset.checked_add(plane.visible_pitch).ok_or_else(|| {
                    VlcError::InvalidArg("plane row end overflow".to_string())
                })?;
                if row_end > plane.pixels.len() {
                    return Err(VlcError::InvalidArg(format!(
                        "plane {plane_idx} row {y} out of bounds: need {row_end} bytes, have {}",
                        plane.pixels.len()
                    )));
                }
                let row = &plane.pixels[row_offset..row_end];
                self.writer
                    .write_all(row)
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                row_offset = row_offset.checked_add(plane.pitch).ok_or_else(|| {
                    VlcError::InvalidArg("plane pitch overflow".to_string())
                })?;
            }
        }

        self.writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(())
    }

    /// Flushes and closes the display output (`Close` callback), returning the inner writer.
    pub fn close(mut self) -> VlcResult<W> {
        self.writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(self.writer)
    }

    fn push_log(&mut self, level: YuvLogLevel, message: impl Into<String>) {
        self.logs.push(YuvLogEntry {
            level,
            message: message.into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_source() -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 4,
            height: 2,
            visible_width: 4,
            visible_height: 2,
            x_offset: 0,
            y_offset: 0,
            frame_rate: 30,
            frame_rate_base: 1,
            sar: VlcRational::new(4, 3),
            orientation: VideoOrientation::TopLeft,
        }
    }

    #[test]
    fn chroma_resolution_and_yuv4mpeg2_validation() {
        assert_eq!(resolve_chroma(None, false).unwrap(), VLC_CODEC_I420);
        assert_eq!(resolve_chroma(Some("YV12"), true).unwrap(), VLC_CODEC_YV12);
        assert_eq!(resolve_chroma(Some("iyuv"), true).unwrap(), VLC_CODEC_I420);
        assert_eq!(
            resolve_chroma(Some("NV12"), false).unwrap(),
            VlcFourcc::from_bytes(*b"NV12")
        );
        assert!(resolve_chroma(Some("NV12"), true).is_err());
        assert_eq!(codec_from_string(EsCategory::Audio, Some("I420")), None);
    }

    #[test]
    fn rotation_swaps_dimensions_and_sar_in_header() {
        let mut src = sample_source();
        src.orientation = VideoOrientation::LeftTop; // bit 2 set => swap
        assert!(src.orientation.is_swap());

        let rotated = src.apply_rotation();
        assert_eq!(rotated.visible_width, 2);
        assert_eq!(rotated.visible_height, 4);
        assert_eq!(rotated.sar, VlcRational::new(3, 4));
        assert_eq!(rotated.orientation, VideoOrientation::TopLeft);

        let header = format_stream_header(&rotated, &src, true, 'p');
        assert_eq!(header, "YUV4MPEG2 W2 H4 F30:1 Ip A3:4\n");
    }

    #[test]
    fn display_writes_raw_header_once_and_strided_planes() {
        let cfg = YuvConfig::default();
        let src = sample_source();
        let mut disp = YuvDisplay::open_with_writer(&cfg, &src, Vec::<u8>::new()).unwrap();

        // 2x2 visible bytes per row with stride (pitch) = 4
        let pic1 = Picture {
            planes: vec![Plane {
                pixels: vec![1, 2, 99, 99, 3, 4, 99, 99],
                lines: 2,
                pitch: 4,
                pixel_pitch: 1,
                visible_lines: 2,
                visible_pitch: 2,
            }],
            progressive: false,
            top_field_first: true,
        };
        disp.display(&pic1).unwrap();
        assert!(disp.header_written());
        assert!(disp
            .logs()
            .iter()
            .any(|l| l.level == YuvLogLevel::Warn && l.message.contains("non progressive")));

        // Second frame must not repeat the stream header.
        let pic2 = Picture {
            planes: vec![Plane {
                pixels: vec![5, 6, 0, 0, 7, 8, 0, 0],
                lines: 2,
                pitch: 4,
                pixel_pitch: 1,
                visible_lines: 2,
                visible_pitch: 2,
            }],
            progressive: true,
            top_field_first: false,
        };
        disp.display(&pic2).unwrap();

        let out = disp.close().unwrap();
        let expected: Vec<u8> = b"I420 W4 H2 F30:1 Ip A4:3\nFRAME\n"
            .iter()
            .copied()
            .chain([1, 2, 3, 4])
            .chain(*b"FRAME\n")
            .chain([5, 6, 7, 8])
            .collect();
        assert_eq!(out, expected);
    }

    #[test]
    fn empty_filename_is_rejected() {
        let mut vars = HashMap::new();
        vars.insert(OPT_FILE.to_string(), VlcValue::String(String::new()));
        let cfg = YuvConfig::from_vars(&vars);
        assert!(cfg.file.is_none());

        let res = YuvDisplay::open_with_writer(&cfg, &sample_source(), Vec::<u8>::new());
        assert!(matches!(res, Err(VlcError::Generic(_))));
    }
}
