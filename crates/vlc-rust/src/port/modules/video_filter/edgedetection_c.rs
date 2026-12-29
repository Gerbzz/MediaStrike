//! Pure-Rust port of `videolan/vlc` `modules/video_filter/edgedetection.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/edgedetection.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Authors: Odd-Arild Kristensen <oddarildkristensen@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the VLC edge detection video filter, which runs an internal
//! video filter chain (`adjust{saturation=0}` followed by
//! `gaussianblur{deviation=1}`) and applies a 3x3 Sobel operator across the
//! luma (`Y_PLANE`) pixels, clamping combined gradient magnitude to `WHITE` (`255`).

use crate::prelude::*;

/// Module description (`EDGE_DETECTION_DESCRIPTION`).
pub const EDGE_DETECTION_DESCRIPTION: &str = "Edge detection video filter";
/// Module short name (`EDGE_DETECTION_TEXT`).
pub const EDGE_DETECTION_TEXT: &str = "Edge detection";
/// Module help text (`EDGE_DETECTION_LONGTEXT`).
pub const EDGE_DETECTION_LONGTEXT: &str =
    "Detects edges in the frame and highlights them in white.";
/// Module subcategory identifier (`SUBCAT_VIDEO_VFILTER`).
pub const EDGE_DETECTION_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// Filter chain spec used to convert frames to black-and-white (`adjust{saturation=0}`).
pub const CHAIN_ADJUST_FILTER: &str = "adjust{saturation=0}";
/// Filter chain spec used to smooth noise before Sobel (`gaussianblur{deviation=1}`).
pub const CHAIN_GAUSSIAN_BLUR_FILTER: &str = "gaussianblur{deviation=1}";

/// Maximum edge intensity value (`WHITE`).
pub const WHITE: u8 = 255;

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;

/// Sobel kernel for X axis (`pi_kernel_x`).
pub const KERNEL_X: [[i8; 3]; 3] = [
    [-1, 0, 1],
    [-2, 0, 2],
    [-1, 0, 1],
];

/// Sobel kernel for Y axis (`pi_kernel_y`).
pub const KERNEL_Y: [[i8; 3]; 3] = [
    [-1, -2, -1],
    [0, 0, 0],
    [1, 2, 1],
];

/// Descriptor mirroring the `vlc_module_begin () ... vlc_module_end ()` metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeFilterModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub help: &'static str,
    pub subcategory: &'static str,
}

impl EdgeFilterModuleDescriptor {
    pub const DEFAULT: Self = Self {
        description: EDGE_DETECTION_DESCRIPTION,
        shortname: EDGE_DETECTION_TEXT,
        help: EDGE_DETECTION_LONGTEXT,
        subcategory: EDGE_DETECTION_SUBCATEGORY,
    };
}

/// Minimal video format descriptor (`es_format_t` / `video_format_t` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `pitch * visible_lines` bytes.
    pub fn new(pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        let len = pitch
            .checked_mul(visible_lines)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            visible_lines,
            visible_pitch: pitch,
        })
    }

    /// Wraps an existing pixel buffer, validating its length against `pitch * visible_lines`.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let required = pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_string()))?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: got {} bytes, need at least {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            visible_lines,
            visible_pitch,
        })
    }
}

/// Video picture (`picture_t`) carrying format metadata and image planes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
    pub length: VlcTick,
}

impl Picture {
    /// Allocates a single-Y-plane picture from format and explicit dimensions
    /// (`picture_NewFromFormat` / `filter_NewPicture`).
    pub fn new_from_format(
        format: VideoFormat,
        pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        let y_plane = Plane::new(pitch, visible_lines)?;
        Ok(Self {
            format,
            planes: vec![y_plane],
            pts: VLC_TICK_INVALID,
            length: 0,
        })
    }

    /// Constructs a picture from pre-built planes.
    pub fn from_planes(format: VideoFormat, planes: Vec<Plane>) -> VlcResult<Self> {
        if planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "picture must contain at least one plane".to_string(),
            ));
        }
        Ok(Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
            length: 0,
        })
    }

    /// Returns an immutable reference to `Y_PLANE`.
    pub fn y_plane(&self) -> Option<&Plane> {
        self.planes.get(Y_PLANE)
    }

    /// Returns a mutable reference to `Y_PLANE`.
    pub fn y_plane_mut(&mut self) -> Option<&mut Plane> {
        self.planes.get_mut(Y_PLANE)
    }
}

/// Boxed callback representing an upstream video filter chain processor.
pub type ChainProcessor = Box<dyn FnMut(Picture) -> VlcResult<Picture> + Send>;

/// Pure-Rust representation of VLC's `filter_chain_t` owned by the edge detector.
pub struct FilterChain {
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    stages: Vec<String>,
    flushed_count: u64,
    processor: Option<ChainProcessor>,
}

impl std::fmt::Debug for FilterChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilterChain")
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("stages", &self.stages)
            .field("flushed_count", &self.flushed_count)
            .field("has_processor", &self.processor.is_some())
            .finish()
    }
}

impl FilterChain {
    /// Creates a new video filter chain (`filter_chain_NewVideo`).
    pub fn new_video(fmt_in: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out: fmt_in,
            stages: Vec::new(),
            flushed_count: 0,
            processor: None,
        }
    }

    /// Creates a new video filter chain with a custom stage processor callback.
    pub fn with_processor(fmt_in: VideoFormat, processor: ChainProcessor) -> Self {
        Self {
            fmt_in,
            fmt_out: fmt_in,
            stages: Vec::new(),
            flushed_count: 0,
            processor: Some(processor),
        }
    }

    /// Clears and resets the chain formats (`filter_chain_Reset`).
    pub fn reset(&mut self, fmt_in: VideoFormat, fmt_out: VideoFormat) {
        self.fmt_in = fmt_in;
        self.fmt_out = fmt_out;
        self.stages.clear();
    }

    /// Appends a filter specification string (`filter_chain_AppendFromString`).
    pub fn append_from_string(&mut self, filter_spec: &str) -> VlcResult<()> {
        let trimmed = filter_spec.trim();
        if trimmed.is_empty() {
            return Err(VlcError::Generic(
                "Could not append filter to filter chain".to_string(),
            ));
        }
        self.stages.push(trimmed.to_string());
        Ok(())
    }

    /// Returns the configured filter stage strings in execution order.
    pub fn stages(&self) -> &[String] {
        &self.stages
    }

    /// Returns the number of times the chain has been flushed.
    pub fn flushed_count(&self) -> u64 {
        self.flushed_count
    }

    /// Flushes the chain (`filter_chain_VideoFlush`).
    pub fn video_flush(&mut self) {
        self.flushed_count = self.flushed_count.saturating_add(1);
    }

    /// Runs a picture through the filter chain (`filter_chain_VideoFilter`).
    ///
    /// When no external processor callback is installed, returns the input
    /// picture unchanged so downstream Sobel processing operates directly on
    /// its luma plane.
    pub fn video_filter(&mut self, pic: Picture) -> VlcResult<Picture> {
        if let Some(processor) = self.processor.as_mut() {
            processor(pic)
        } else {
            Ok(pic)
        }
    }
}

/// Edge detection video filter state (`filter_t` + `filter_chain_t *p_sys`).
#[derive(Debug)]
pub struct EdgeDetectionFilter {
    fmt_in: VideoFormat,
    chain: Option<FilterChain>,
    is_open: bool,
}

impl EdgeDetectionFilter {
    /// Opens the edge detection filter (`Open`).
    ///
    /// Allocates the internal video filter chain, resets it to `fmt_in`, and
    /// appends `adjust{saturation=0}` followed by `gaussianblur{deviation=1}`.
    pub fn open(fmt_in: VideoFormat) -> VlcResult<Self> {
        Self::open_with_chain(fmt_in, FilterChain::new_video(fmt_in))
    }

    /// Opens the edge detection filter using a caller-supplied [`FilterChain`].
    pub fn open_with_chain(fmt_in: VideoFormat, mut chain: FilterChain) -> VlcResult<Self> {
        chain.reset(fmt_in, fmt_in);
        chain.append_from_string(CHAIN_ADJUST_FILTER)?;
        chain.append_from_string(CHAIN_GAUSSIAN_BLUR_FILTER)?;
        Ok(Self {
            fmt_in,
            chain: Some(chain),
            is_open: true,
        })
    }

    /// Returns the static VLC module descriptor.
    pub const fn descriptor() -> EdgeFilterModuleDescriptor {
        EdgeFilterModuleDescriptor::DEFAULT
    }

    /// Returns `true` if the filter is open and holds an active filter chain.
    pub fn is_open(&self) -> bool {
        self.is_open && self.chain.is_some()
    }

    /// Returns the input format configured at `open`.
    pub fn format_in(&self) -> VideoFormat {
        self.fmt_in
    }

    /// Returns a reference to the internal filter chain while open.
    pub fn chain(&self) -> Option<&FilterChain> {
        self.chain.as_ref()
    }

    /// Allocates a new output frame matching `fmt_in` (`new_frame` -> `filter_NewPicture`).
    pub fn new_frame(&self) -> VlcResult<Picture> {
        if !self.is_open {
            return Err(VlcError::Generic("Edge detection filter is closed".to_string()));
        }
        Picture::new_from_format(
            self.fmt_in,
            self.fmt_in.width as usize,
            self.fmt_in.height as usize,
        )
    }

    /// Flushes the internal filter chain (`Flush`).
    pub fn flush(&mut self) {
        if let Some(chain) = self.chain.as_mut() {
            chain.video_flush();
        }
    }

    /// Closes the filter and releases its internal filter chain (`Close`).
    pub fn close(&mut self) {
        self.chain = None;
        self.is_open = false;
    }

    /// Filters a picture through the internal chain and applies the Sobel edge
    /// operator to every pixel in `Y_PLANE` (`Filter`).
    pub fn filter(&mut self, pic: Picture) -> VlcResult<Picture> {
        if !self.is_open {
            return Err(VlcError::Generic("Edge detection filter is closed".to_string()));
        }
        let chain = self
            .chain
            .as_mut()
            .ok_or_else(|| VlcError::Generic("Missing internal filter chain".to_string()))?;

        let out_format = pic.format;
        let out_pts = pic.pts;
        let out_length = pic.length;

        let filtered_frame = chain.video_filter(pic)?;
        let y_in = filtered_frame
            .y_plane()
            .ok_or_else(|| VlcError::InvalidArg("filtered frame missing Y_PLANE".to_string()))?;

        let lines = y_in.visible_lines;
        let pitch = y_in.pitch;

        let mut out_frame = Picture::new_from_format(out_format, pitch, lines)?;
        out_frame.pts = out_pts;
        out_frame.length = out_length;

        let y_out = out_frame
            .y_plane_mut()
            .ok_or(VlcError::NoMem)?;
        y_out.visible_pitch = y_in.visible_pitch;

        apply_sobel_plane(&y_in.pixels, &mut y_out.pixels, pitch, lines)?;

        Ok(out_frame)
    }
}

/// Applies the 3x3 Sobel operator to a single `(col, line)` coordinate (`sobel`).
///
/// Mirrors `edgedetection.c`'s border replication:
/// - `col == 0` replicates column `0` when `ix == 0`
/// - `col == pitch - 1` replicates column `pitch - 1` when `ix == 2`
/// - `line == 0` replicates row `0` when `iy == 0`
/// - `line == lines - 1` replicates row `lines - 1` when `iy == 2`
///
/// Returns `min(|Gx| + |Gy|, WHITE)` where `WHITE = 255`.
/// Returns `0` if `pitch == 0`, `lines == 0`, `col >= pitch`, or `line >= lines`.
pub fn sobel(pixels: &[u8], pitch: usize, lines: usize, col: usize, line: usize) -> u8 {
    if pitch == 0 || lines == 0 || col >= pitch || line >= lines {
        return 0;
    }

    let mut x_val: i32 = 0;
    let mut y_val: i32 = 0;

    for ix in 0..3usize {
        // Check if we are at the first or last pixel on the scanline.
        let col_offset = if ix == 0 && col == 0 {
            0
        } else if ix == 2 && col == pitch - 1 {
            pitch - 1
        } else {
            col + ix - 1
        };

        for iy in 0..3usize {
            // Check if we are at the top or bottom scanline.
            let line_offset = if iy == 0 && line == 0 {
                0
            } else if iy == 2 && line == lines - 1 {
                pitch * (lines - 1)
            } else {
                pitch * (line + iy - 1)
            };

            let px = pixels.get(line_offset + col_offset).copied().unwrap_or(0) as i32;
            x_val += (KERNEL_X[ix][iy] as i32) * px;
            y_val += (KERNEL_Y[ix][iy] as i32) * px;
        }
    }

    let ret = x_val.abs() + y_val.abs();
    if ret > WHITE as i32 {
        WHITE
    } else {
        ret as u8
    }
}

/// Runs [`sobel`] across all `lines * pitch` pixels of a luma plane.
pub fn apply_sobel_plane(
    src: &[u8],
    dst: &mut [u8],
    pitch: usize,
    lines: usize,
) -> VlcResult<()> {
    let required = pitch
        .checked_mul(lines)
        .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_string()))?;
    if src.len() < required || dst.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "plane buffer too small for {pitch}x{lines} (need {required}, got src={}, dst={})",
            src.len(),
            dst.len()
        )));
    }

    for line in 0..lines {
        let row_base = pitch * line;
        for col in 0..pitch {
            dst[row_base + col] = sobel(src, pitch, lines, col, line);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_flush_close_and_descriptor() {
        let desc = EdgeDetectionFilter::descriptor();
        assert_eq!(desc.description, "Edge detection video filter");
        assert_eq!(desc.shortname, "Edge detection");
        assert_eq!(desc.subcategory, "SUBCAT_VIDEO_VFILTER");

        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 16, 12);
        let mut filter = EdgeDetectionFilter::open(fmt).expect("open should succeed");
        assert!(filter.is_open());
        assert_eq!(filter.format_in(), fmt);

        let chain = filter.chain().expect("chain present while open");
        assert_eq!(
            chain.stages(),
            &[CHAIN_ADJUST_FILTER.to_string(), CHAIN_GAUSSIAN_BLUR_FILTER.to_string()]
        );
        assert_eq!(chain.flushed_count(), 0);

        filter.flush();
        assert_eq!(filter.chain().unwrap().flushed_count(), 1);

        let frame = filter.new_frame().expect("new_frame succeeds while open");
        assert_eq!(frame.y_plane().unwrap().pixels.len(), 16 * 12);

        filter.close();
        assert!(!filter.is_open());
        assert!(filter.new_frame().is_err());
    }

    #[test]
    fn sobel_constant_image_has_zero_edges() {
        let pitch = 5;
        let lines = 5;
        let pixels = vec![128u8; pitch * lines];
        for line in 0..lines {
            for col in 0..pitch {
                assert_eq!(sobel(&pixels, pitch, lines, col, line), 0);
            }
        }
    }

    #[test]
    fn sobel_step_edge_and_clamp_to_white() {
        // 4x4 frame with a sharp vertical step from 0 (cols 0..2) to 255 (cols 2..4).
        let pitch = 4;
        let lines = 4;
        let mut pixels = vec![0u8; pitch * lines];
        for line in 0..lines {
            for col in 2..pitch {
                pixels[line * pitch + col] = 255;
            }
        }

        // At col=1, line=1:
        // Left neighbors (col 0) = 0, center (col 1) = 0, right neighbors (col 2) = 255.
        // With C's KERNEL_X/KERNEL_Y indexing, |Gx| + |Gy| exceeds 255 and clamps to WHITE.
        assert_eq!(sobel(&pixels, pitch, lines, 1, 1), WHITE);
        // Far left col=0 has all 0 neighbors.
        assert_eq!(sobel(&pixels, pitch, lines, 0, 1), 0);
        // Far right col=3 has all 255 neighbors (replicated border).
        assert_eq!(sobel(&pixels, pitch, lines, 3, 2), 0);
    }

    #[test]
    fn sobel_1x1_and_out_of_bounds_are_safe() {
        let single = [200u8];
        assert_eq!(sobel(&single, 1, 1, 0, 0), 0);
        assert_eq!(sobel(&single, 1, 1, 1, 0), 0);
        assert_eq!(sobel(&[], 0, 0, 0, 0), 0);
    }

    #[test]
    fn filter_processes_picture_and_preserves_timestamps() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 4, 4);
        let mut filter = EdgeDetectionFilter::open(fmt).unwrap();

        let mut src_pixels = vec![0u8; 16];
        // Place a single bright pixel at (col=2, line=2)
        src_pixels[2 * 4 + 2] = 40;
        let y_plane = Plane::from_pixels(src_pixels, 4, 4, 4).unwrap();
        let mut pic = Picture::from_planes(fmt, vec![y_plane]).unwrap();
        pic.pts = vlc_tick_from_ms(42);
        pic.length = vlc_tick_from_ms(16);

        let out = filter.filter(pic).expect("filter should succeed");
        assert_eq!(out.pts, vlc_tick_from_ms(42));
        assert_eq!(out.length, vlc_tick_from_ms(16));

        let out_y = out.y_plane().unwrap();
        // Center of symmetric impulse has zero gradient; neighbors detect edge.
        assert_eq!(out_y.pixels[2 * 4 + 2], 0);
        assert!(out_y.pixels[2 * 4 + 1] > 0);
        assert!(out_y.pixels[1 * 4 + 2] > 0);
    }
}
