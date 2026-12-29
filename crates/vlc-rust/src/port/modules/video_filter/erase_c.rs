//! Pure-Rust port of `videolan/vlc` `modules/video_filter/erase.c`.
//!
//! Logo erase video filter: removes rectangular/alpha-masked zones of a
//! planar YUV (`I420`, `YV12`, `I422`) video picture using an alpha mask by
//! performing horizontal linear interpolation across masked spans followed by
//! a 5-tap vertical smoothing blur.
//!
//! Upstream provenance:
//! - Source file: `modules/video_filter/erase.c` (VLC 4.x)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Antoine Cellerier `<dionoea -at- videolan -dot- org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Mutex;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "erase-";

/// Module metadata constants mirroring `vlc_module_begin ()`.
pub const FILTER_SHORTNAME: &str = "Erase";
pub const FILTER_DESCRIPTION: &str = "Erase video filter";
pub const FILTER_HELP: &str = "Remove zones of the video using a picture as mask";
pub const FILTER_SHORTCUT: &str = "erase";

pub const MASK_TEXT: &str = "Image mask";
pub const MASK_LONGTEXT: &str =
    "Image mask. Pixels with an alpha value greater than 50% will be erased.";
pub const POSX_TEXT: &str = "X coordinate";
pub const POSX_LONGTEXT: &str = "X coordinate of the mask.";
pub const POSY_TEXT: &str = "Y coordinate";
pub const POSY_LONGTEXT: &str = "Y coordinate of the mask.";

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["mask", "x", "y"];

/// Alpha threshold (> 50% of 0..=255) above which a pixel is erased.
pub const ALPHA_THRESHOLD: u8 = 127;

/// Planar YUV 4:2:0 (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YVU 4:2:0 (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Planar YUV 4:2:2 (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// Planar YUVA 4:4:4:4 (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Standard plane indices (`Y_PLANE`, `U_PLANE`, `V_PLANE`, `A_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Returns `true` if `chroma` is supported by the erase video filter
/// (`I420`, `YV12`, or `I422`).
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420.0 || chroma.0 == VLC_CODEC_YV12.0 || chroma.0 == VLC_CODEC_I422.0
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a new plane buffer initialized to zero.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(
                "visible_pitch cannot exceed pitch".to_string(),
            ));
        }
        let len = pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Creates a plane from an existing pixel buffer, validating dimensions.
    pub fn from_pixels(
        pixels: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(
                "visible_pitch cannot exceed pitch".to_string(),
            ));
        }
        let required = pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".to_string()))?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: got {} bytes, need at least {}",
                pixels.len(),
                required
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Copies visible pixels from `src` into `self` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Plane) -> VlcResult<()> {
        let lines = self.visible_lines.min(src.visible_lines);
        let row_bytes = self.visible_pitch.min(src.visible_pitch);
        if self.pitch < row_bytes || src.pitch < row_bytes {
            return Err(VlcError::InvalidArg(
                "plane pitch smaller than visible_pitch".to_string(),
            ));
        }
        if lines > 0 {
            let need_dst = (lines - 1)
                .checked_mul(self.pitch)
                .and_then(|v| v.checked_add(row_bytes))
                .ok_or_else(|| VlcError::InvalidArg("destination plane overflow".to_string()))?;
            let need_src = (lines - 1)
                .checked_mul(src.pitch)
                .and_then(|v| v.checked_add(row_bytes))
                .ok_or_else(|| VlcError::InvalidArg("source plane overflow".to_string()))?;
            if self.pixels.len() < need_dst || src.pixels.len() < need_src {
                return Err(VlcError::InvalidArg(
                    "plane buffer smaller than required visible area".to_string(),
                ));
            }
        }
        for y in 0..lines {
            let src_off = y * src.pitch;
            let dst_off = y * self.pitch;
            self.pixels[dst_off..dst_off + row_bytes]
                .copy_from_slice(&src.pixels[src_off..src_off + row_bytes]);
        }
        Ok(())
    }
}

/// Planar video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Wraps existing planes into a `Picture`.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self { chroma, planes }
    }

    /// Allocates a blank planar YUV picture (`I420`, `YV12`, `I422`, or `YUVA`).
    pub fn new_planar(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        let planes = match chroma.0 {
            c if c == VLC_CODEC_I420.0 || c == VLC_CODEC_YV12.0 => {
                let cw = width.div_ceil(2);
                let ch = height.div_ceil(2);
                vec![
                    Plane::new(width, width, height)?,
                    Plane::new(cw, cw, ch)?,
                    Plane::new(cw, cw, ch)?,
                ]
            }
            c if c == VLC_CODEC_I422.0 => {
                let cw = width.div_ceil(2);
                vec![
                    Plane::new(width, width, height)?,
                    Plane::new(cw, cw, height)?,
                    Plane::new(cw, cw, height)?,
                ]
            }
            c if c == VLC_CODEC_YUVA.0 => vec![
                Plane::new(width, width, height)?,
                Plane::new(width, width, height)?,
                Plane::new(width, width, height)?,
                Plane::new(width, width, height)?,
            ],
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported picture chroma ({chroma})"
                )));
            }
        };
        Ok(Self { chroma, planes })
    }

    /// Copies all planes from `src` into `self` (`picture_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Picture) -> VlcResult<()> {
        if self.planes.len() != src.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: dst has {}, src has {}",
                self.planes.len(),
                src.planes.len()
            )));
        }
        for (dst_plane, src_plane) in self.planes.iter_mut().zip(src.planes.iter()) {
            dst_plane.copy_pixels_from(src_plane)?;
        }
        Ok(())
    }
}

/// Alpha mask extracted from a `VLC_CODEC_YUVA` picture (`A_PLANE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EraseMask {
    pub alpha: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl EraseMask {
    /// Builds an `EraseMask` from raw alpha plane bytes.
    pub fn new(
        alpha: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(
                "mask visible_pitch cannot exceed pitch".to_string(),
            ));
        }
        let required = pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("mask byte size overflow".to_string()))?;
        if alpha.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "mask alpha buffer too small: got {} bytes, need at least {}",
                alpha.len(),
                required
            )));
        }
        Ok(Self {
            alpha,
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Extracts the `A_PLANE` from a `VLC_CODEC_YUVA` [`Picture`].
    pub fn from_yuva_picture(pic: &Picture) -> VlcResult<Self> {
        if pic.chroma != VLC_CODEC_YUVA {
            return Err(VlcError::Unsupported(format!(
                "expected YUVA mask picture, got {}",
                pic.chroma
            )));
        }
        let a_plane = pic.planes.get(A_PLANE).ok_or_else(|| {
            VlcError::InvalidArg("YUVA mask picture is missing A_PLANE".to_string())
        })?;
        Self::new(
            a_plane.pixels.clone(),
            a_plane.pitch,
            a_plane.visible_pitch,
            a_plane.visible_lines,
        )
    }
}

/// Abstract image loader mirroring VLC's `image_HandlerCreate` + `image_ReadUrl`.
pub trait MaskLoader {
    fn load_mask(&self, path_or_uri: &str) -> VlcResult<EraseMask>;
}

/// Filter configuration options (`erase-mask`, `erase-x`, `erase-y`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EraseConfig {
    pub mask_path: Option<String>,
    pub x: i32,
    pub y: i32,
}

impl EraseConfig {
    pub fn new(mask_path: impl Into<String>, x: i32, y: i32) -> Self {
        Self {
            mask_path: Some(mask_path.into()),
            x,
            y,
        }
    }
}

/// Internal filter state (`filter_sys_t`) guarded by a mutex.
#[derive(Debug, Clone)]
struct FilterSys {
    i_x: i32,
    i_y: i32,
    mask: Option<EraseMask>,
}

/// Erase video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct EraseFilter {
    chroma: VlcFourcc,
    sys: Mutex<FilterSys>,
}

impl EraseFilter {
    /// Creates an `EraseFilter` matching upstream `Create()`.
    ///
    /// Checks that `chroma` is `I420`, `YV12`, or `I422`, requires a non-empty
    /// `mask_path`, and attempts to load the initial mask if `loader` is given.
    /// Mirroring `Create()`, if loading the mask fails, the filter still
    /// initializes with `mask = None` (copy-through) so a subsequent callback
    /// can supply a valid mask.
    pub fn create(
        chroma: VlcFourcc,
        config: EraseConfig,
        loader: Option<&dyn MaskLoader>,
    ) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }

        let mask_path = config
            .mask_path
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("Missing 'mask' option value.".to_string()))?;

        let mask = match loader {
            Some(l) => l.load_mask(mask_path).ok(),
            None => None,
        };

        Ok(Self {
            chroma,
            sys: Mutex::new(FilterSys {
                i_x: config.x,
                i_y: config.y,
                mask,
            }),
        })
    }

    /// Creates an `EraseFilter` directly from an in-memory [`EraseMask`].
    pub fn with_mask(
        chroma: VlcFourcc,
        x: i32,
        y: i32,
        mask: Option<EraseMask>,
    ) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }
        Ok(Self {
            chroma,
            sys: Mutex::new(FilterSys {
                i_x: x,
                i_y: y,
                mask,
            }),
        })
    }

    /// Returns the configured input chroma.
    pub const fn chroma(&self) -> VlcFourcc {
        self.chroma
    }

    /// Returns the current `(x, y)` mask offset.
    pub fn position(&self) -> VlcResult<(i32, i32)> {
        let sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
        Ok((sys.i_x, sys.i_y))
    }

    /// Returns `true` if a mask is currently active.
    pub fn has_mask(&self) -> VlcResult<bool> {
        let sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
        Ok(sys.mask.is_some())
    }

    /// Replaces the active mask directly.
    pub fn set_mask(&self, mask: Option<EraseMask>) -> VlcResult<()> {
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
        sys.mask = mask;
        Ok(())
    }

    /// Loads a new mask via `loader` (`LoadMask`).
    ///
    /// On error, the previous mask (if any) is preserved, matching upstream
    /// behavior.
    pub fn load_mask(&self, filename: &str, loader: &dyn MaskLoader) -> VlcResult<()> {
        let uri = path_to_uri(filename);
        let new_mask = loader.load_mask(&uri)?;
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
        sys.mask = Some(new_mask);
        Ok(())
    }

    /// Handles dynamic variable updates (`EraseCallback` for `erase-x`,
    /// `erase-y`, and `erase-mask`).
    pub fn erase_callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
        loader: Option<&dyn MaskLoader>,
    ) -> VlcResult<()> {
        match var_name {
            "erase-x" => {
                let VlcValue::Int(x) = new_val else {
                    return Err(VlcError::BadVar);
                };
                let mut sys = self
                    .sys
                    .lock()
                    .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
                sys.i_x = *x as i32;
                Ok(())
            }
            "erase-y" => {
                let VlcValue::Int(y) = new_val else {
                    return Err(VlcError::BadVar);
                };
                let mut sys = self
                    .sys
                    .lock()
                    .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
                sys.i_y = *y as i32;
                Ok(())
            }
            "erase-mask" => {
                let VlcValue::String(path) = new_val else {
                    return Err(VlcError::BadVar);
                };
                let Some(l) = loader else {
                    return Err(VlcError::InvalidArg(
                        "mask loader required to reload erase-mask".to_string(),
                    ));
                };
                let uri = path_to_uri(path);
                let new_mask = l.load_mask(&uri);
                let mut sys = self
                    .sys
                    .lock()
                    .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;
                if let Ok(m) = new_mask {
                    sys.mask = Some(m);
                    Ok(())
                } else {
                    // Upstream keeps old mask on load error and returns VLC_SUCCESS.
                    Ok(())
                }
            }
            _ => Err(VlcError::NoVar),
        }
    }

    /// Processes `in_pic` into `out_pic` (`Filter` + `FilterErase`).
    ///
    /// If no mask is loaded, copies `in_pic` directly to `out_pic`.
    pub fn filter(&self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if in_pic.chroma != self.chroma || out_pic.chroma != self.chroma {
            return Err(VlcError::Unsupported(format!(
                "picture chroma mismatch: expected {}, got in={} out={}",
                self.chroma, in_pic.chroma, out_pic.chroma
            )));
        }

        let sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("erase filter mutex poisoned".to_string()))?;

        match &sys.mask {
            Some(mask) => filter_erase(sys.i_x, sys.i_y, mask, in_pic, out_pic),
            None => out_pic.copy_pixels_from(in_pic),
        }
    }
}

/// Core erase algorithm (`FilterErase` in `erase.c`).
///
/// 1. Copies all planes from `in_pic` to `out_pic`.
/// 2. For each plane, interpolates horizontally across pixels where
///    `mask.alpha[...] > ALPHA_THRESHOLD` (`127`).
/// 3. Applies a 5-tap vertical smoothing blur (`[2, 4, 4, 4, 2] >> 4`) over
///    masked pixels at least 2 lines away from the top and bottom edges.
pub fn filter_erase(
    pos_x: i32,
    pos_y: i32,
    mask: &EraseMask,
    in_pic: &Picture,
    out_pic: &mut Picture,
) -> VlcResult<()> {
    if !is_supported_chroma(in_pic.chroma) {
        return Err(VlcError::Unsupported(format!(
            "Unsupported input chroma ({})",
            in_pic.chroma
        )));
    }
    if in_pic.planes.len() != out_pic.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: in has {}, out has {}",
            in_pic.planes.len(),
            out_pic.planes.len()
        )));
    }

    // Copy original pixel buffer across all planes before erasing.
    out_pic.copy_pixels_from(in_pic)?;

    let i_mask_pitch = mask.pitch;
    let i_mask_visible_pitch = mask.visible_pitch;
    let i_mask_visible_lines = mask.visible_lines;

    for i_plane in 0..in_pic.planes.len() {
        let i_visible_pitch = in_pic.planes[i_plane].visible_pitch;
        let i_visible_lines = in_pic.planes[i_plane].visible_lines;
        let out_plane = &mut out_pic.planes[i_plane];
        let i_pitch = out_plane.pitch;
        let i_2pitch = i_pitch << 1;

        let mut i_x = pos_x as isize;
        let mut i_y = pos_y as isize;

        let mut i_height = i_mask_visible_lines as isize;
        let mut i_width = i_mask_visible_pitch as isize;

        let b_line_factor = i_plane != 0 && in_pic.chroma != VLC_CODEC_I422;

        if i_plane != 0 {
            i_width >>= 1;
            i_x >>= 1;
        }
        if b_line_factor {
            i_height >>= 1;
            i_y >>= 1;
        }

        if i_x < 0 || i_y < 0 {
            continue;
        }

        i_height = (i_visible_lines as isize - i_y).min(i_height);
        i_width = (i_visible_pitch as isize - i_x).min(i_width);

        if i_height <= 0 || i_width <= 0 {
            continue;
        }

        let x_off = i_x as usize;
        let y_off = i_y as usize;
        let out_pixels = &mut out_plane.pixels;

        // Horizontal linear interpolation of masked areas.
        for y in 0..i_height {
            let mask_row = (y as usize) * i_mask_pitch;
            let out_row = (y_off + y as usize) * i_pitch + x_off;

            let mut prev: u8;
            let mut next: u8 = 0;
            let mut prev_x: isize = -1;
            let mut next_x: isize = -2;
            let mut quot: i32 = 0;

            if i_x > 0 {
                // Pixels before current position on the same line exist.
                prev = out_pixels[out_row - 1];
            } else if y > 0 || i_y > 0 {
                // First pixel on a line, but previous line exists above.
                prev = out_pixels[out_row - i_pitch];
            } else {
                // Upper-left corner: dummy value, overwritten if unmasked pixel exists on line 0.
                prev = 0xff;
            }

            for x in 0..i_width {
                let mask_col = if i_plane != 0 {
                    (x as usize) << 1
                } else {
                    x as usize
                };
                if mask.alpha[mask_row + mask_col] > ALPHA_THRESHOLD {
                    if next_x <= prev_x {
                        let mut x0 = x;
                        let mut found = false;
                        while x0 < i_width {
                            let col0 = if i_plane != 0 {
                                (x0 as usize) << 1
                            } else {
                                x0 as usize
                            };
                            if mask.alpha[mask_row + col0] <= ALPHA_THRESHOLD {
                                next_x = x0;
                                next = out_pixels[out_row + x0 as usize];
                                found = true;
                                break;
                            }
                            x0 += 1;
                        }
                        if !found && next_x <= prev_x {
                            if x0 == x {
                                x0 += 1;
                            }
                            if x_off + (x0 as usize) < i_visible_pitch
                                && out_row + (x0 as usize) < out_pixels.len()
                            {
                                next_x = x0;
                                next = out_pixels[out_row + x0 as usize];
                            } else {
                                next_x = x0;
                                next = prev;
                            }
                        }
                        if !(i_x != 0 || y != 0 || i_y != 0) {
                            prev = next;
                        }
                        let denom = (next_x - prev_x) as i32;
                        quot = if denom != 0 {
                            ((next as i32 - prev as i32) << 16) / denom
                        } else {
                            0
                        };
                    }
                    let interp =
                        prev as i32 + (((x as i32 - prev_x as i32) * quot + (1 << 16)) >> 16);
                    out_pixels[out_row + x as usize] = interp.clamp(0, 255) as u8;
                } else {
                    prev = out_pixels[out_row + x as usize];
                    prev_x = x;
                }
            }
        }

        // Vertical blurring (5-tap [2, 4, 4, 4, 2] / 16 kernel).
        let mut blur_height = if b_line_factor {
            (i_mask_visible_lines >> 1) as isize
        } else {
            i_mask_visible_lines as isize
        };
        // Stop at least 2 lines before the picture's end.
        blur_height = (i_visible_lines as isize - i_y - 2).min(blur_height);
        // Start at least 2 lines from the top.
        let y_start = i_y.max(2);

        for (mask_line_idx, y) in (y_start..blur_height).enumerate() {
            let target_line = (i_y + y) as usize;
            if target_line < 2 || target_line + 2 >= i_visible_lines {
                break;
            }
            let mask_row = mask_line_idx * i_mask_pitch;
            if mask_row >= mask.alpha.len() {
                break;
            }
            let out_row = target_line * i_pitch + x_off;

            for x in 0..i_width {
                let mask_col = if i_plane != 0 {
                    (x as usize) << 1
                } else {
                    x as usize
                };
                if mask_row + mask_col < mask.alpha.len()
                    && mask.alpha[mask_row + mask_col] > ALPHA_THRESHOLD
                {
                    let px = out_row + x as usize;
                    let sum = ((out_pixels[px - i_2pitch] as u32) << 1)
                        + ((out_pixels[px - i_pitch] as u32) << 2)
                        + ((out_pixels[px] as u32) << 2)
                        + ((out_pixels[px + i_pitch] as u32) << 2)
                        + ((out_pixels[px + i_2pitch] as u32) << 1);
                    out_pixels[px] = (sum >> 4) as u8;
                }
            }
        }
    }

    Ok(())
}

/// Converts a filesystem path into a `file://` URI if not already a URI
/// (lightweight pure-Rust counterpart to `vlc_path2uri`).
pub fn path_to_uri(path: &str) -> String {
    if path.contains("://") {
        return path.to_string();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StaticLoader {
        mask: Option<EraseMask>,
    }

    impl MaskLoader for StaticLoader {
        fn load_mask(&self, _path_or_uri: &str) -> VlcResult<EraseMask> {
            self.mask
                .clone()
                .ok_or_else(|| VlcError::NotFound("mock mask missing".to_string()))
        }
    }

    #[test]
    fn chroma_support_and_creation_validation() {
        assert!(is_supported_chroma(VLC_CODEC_I420));
        assert!(is_supported_chroma(VLC_CODEC_YV12));
        assert!(is_supported_chroma(VLC_CODEC_I422));
        assert!(!is_supported_chroma(VLC_CODEC_YUVA));

        let err = EraseFilter::create(
            VLC_CODEC_YUVA,
            EraseConfig::new("logo.png", 0, 0),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let err_missing = EraseFilter::create(
            VLC_CODEC_I420,
            EraseConfig {
                mask_path: None,
                x: 0,
                y: 0,
            },
            None,
        )
        .unwrap_err();
        assert!(matches!(err_missing, VlcError::InvalidArg(_)));
    }

    #[test]
    fn horizontal_interpolation_bridges_left_and_right_pixels() {
        // 12x4 I420 frame: mask covers 4x2 at x=4, y=0.
        let mut in_pic = Picture::new_planar(VLC_CODEC_I420, 12, 4).unwrap();
        let y_plane = &mut in_pic.planes[Y_PLANE];
        for row in 0..4 {
            for col in 0..12 {
                // Left of mask (col < 4) = 20, inside = 250 (logo), right (col >= 8) = 120.
                let val = if col < 4 {
                    20
                } else if col < 8 {
                    250
                } else {
                    120
                };
                y_plane.pixels[row * y_plane.pitch + col] = val;
            }
        }

        // Mask 4x2 of 255 (> ALPHA_THRESHOLD).
        let mask = EraseMask::new(vec![255u8; 4 * 2], 4, 4, 2).unwrap();
        let filter = EraseFilter::with_mask(VLC_CODEC_I420, 4, 0, Some(mask)).unwrap();

        let mut out_pic = Picture::new_planar(VLC_CODEC_I420, 12, 4).unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();

        let out_y = &out_pic.planes[Y_PLANE];
        // Unmasked pixels remain untouched.
        assert_eq!(out_y.pixels[3], 20);
        assert_eq!(out_y.pixels[8], 120);
        // Masked span [4..8) is monotonically interpolated from 20 toward 120 (not 250).
        let span = &out_y.pixels[4..8];
        assert!(span.windows(2).all(|w| w[0] < w[1]));
        assert!(span[0] > 20 && span[3] < 120);
    }

    #[test]
    fn vertical_blur_and_copy_fallback_without_mask() {
        let mut in_pic = Picture::new_planar(VLC_CODEC_I422, 8, 8).unwrap();
        // Set row 0..8 on Y plane to distinct values so 5-tap vertical blur changes row 2.
        for row in 0..8 {
            for col in 0..8 {
                in_pic.planes[Y_PLANE].pixels[row * 8 + col] = match row {
                    0 | 4 => 80,
                    1 | 3 => 40,
                    2 => 200, // erased line will be interpolated horizontally from col=0 (=200) -> 200, then blurred vertically!
                    _ => 10,
                };
            }
        }
        // Without mask, Filter copies pixels verbatim.
        let filter = EraseFilter::with_mask(VLC_CODEC_I422, 1, 0, None).unwrap();
        let mut out_pic = Picture::new_planar(VLC_CODEC_I422, 8, 8).unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();
        assert_eq!(out_pic.planes[Y_PLANE].pixels, in_pic.planes[Y_PLANE].pixels);

        // With 4x6 mask at (1, 0), horizontal interpolation with quot=0 adds +1
        // due to upstream's `(1 << 16)` rounding bias (`80->81`, `40->41`, `200->201`),
        // then row 2 at masked column 1 is vertically blurred:
        // (2*81 + 4*41 + 4*201 + 4*41 + 2*81) / 16 = 1456 / 16 = 91.
        let mask = EraseMask::new(vec![255u8; 4 * 6], 4, 4, 6).unwrap();
        filter.set_mask(Some(mask)).unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();
        assert_eq!(out_pic.planes[Y_PLANE].pixels[2 * 8 + 1], 91);
    }

    #[test]
    fn callbacks_update_coordinates_and_preserve_mask_on_error() {
        let initial_mask = EraseMask::new(vec![255u8; 2 * 2], 2, 2, 2).unwrap();
        let ok_loader = StaticLoader {
            mask: Some(initial_mask),
        };
        let fail_loader = StaticLoader { mask: None };

        let filter = EraseFilter::create(
            VLC_CODEC_I420,
            EraseConfig::new("mask.png", 10, 20),
            Some(&ok_loader),
        )
        .unwrap();
        assert!(filter.has_mask().unwrap());
        assert_eq!(filter.position().unwrap(), (10, 20));

        filter
            .erase_callback("erase-x", &VlcValue::Int(10), &VlcValue::Int(42), None)
            .unwrap();
        filter
            .erase_callback("erase-y", &VlcValue::Int(20), &VlcValue::Int(84), None)
            .unwrap();
        assert_eq!(filter.position().unwrap(), (42, 84));

        // Failed reload via callback keeps the existing mask.
        filter
            .erase_callback(
                "erase-mask",
                &VlcValue::String("mask.png".into()),
                &VlcValue::String("missing.png".into()),
                Some(&fail_loader),
            )
            .unwrap();
        assert!(filter.has_mask().unwrap());

        assert_eq!(
            filter
                .erase_callback("erase-unknown", &VlcValue::Void, &VlcValue::Int(1), None)
                .unwrap_err(),
            VlcError::NoVar
        );
    }

    #[test]
    fn corner_and_right_edge_masks_remain_safe_and_in_bounds() {
        // Build mask via YUVA picture extraction.
        let mut yuva = Picture::new_planar(VLC_CODEC_YUVA, 4, 2).unwrap();
        yuva.planes[A_PLANE].pixels.fill(200);
        let mask = EraseMask::from_yuva_picture(&yuva).unwrap();

        // 8x4 YV12 frame: test upper-left corner (0, 0) where col 4 has value 60.
        let mut in_pic = Picture::new_planar(VLC_CODEC_YV12, 8, 4).unwrap();
        for row in 0..4 {
            for col in 0..8 {
                in_pic.planes[Y_PLANE].pixels[row * 8 + col] = if col < 4 { 240 } else { 60 };
            }
        }
        let mut out_pic = Picture::new_planar(VLC_CODEC_YV12, 8, 4).unwrap();
        let filter_ul = EraseFilter::with_mask(VLC_CODEC_YV12, 0, 0, Some(mask.clone())).unwrap();
        filter_ul.filter(&in_pic, &mut out_pic).unwrap();
        // Upper-left corner line 0 picks up next=60 -> prev=60 -> interpolated to 61.
        assert_eq!(out_pic.planes[Y_PLANE].pixels[0], 61);

        // Also test right/bottom edge (x=4, y=2) where mask covers until the frame boundary.
        let filter_br = EraseFilter::with_mask(VLC_CODEC_YV12, 4, 2, Some(mask)).unwrap();
        filter_br.filter(&in_pic, &mut out_pic).unwrap();
        // Row 2, col 3 is 240, so masked right-edge columns [4..8) inherit prev=240 (+1 bias = 241).
        assert_eq!(out_pic.planes[Y_PLANE].pixels[2 * 8 + 7], 241);
    }
}
