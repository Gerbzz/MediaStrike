//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/picture.h`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2021 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! as published by the Free Software Foundation; either version 2.1 of the
//! License, or (at your option) any later version.

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL enum type (`GLenum`).
pub type GlEnum = u32;

/// OpenGL size type (`GLsizei`).
pub type GlSizei = i32;

/// Standard OpenGL 2D texture target (`GL_TEXTURE_2D`).
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;

/// OpenGL rectangle texture target (`GL_TEXTURE_RECTANGLE`).
pub const GL_TEXTURE_RECTANGLE: GlEnum = 0x84F5;

/// OpenGL ES external OES texture target (`GL_TEXTURE_EXTERNAL_OES`).
pub const GL_TEXTURE_EXTERNAL_OES: GlEnum = 0x8D65;

/// Picture orientation (`enum video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Video color primaries (`enum video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

/// Video transfer functions (`enum video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video color space (`enum video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video color range (`enum video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// Video chroma sample location (`enum video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// Video multiview mode (`enum video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

/// Video projection mode (`enum video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Self-contained representation of `video_format_t` used by `struct vlc_gl_format`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    /// Picture chroma fourcc (`i_chroma`).
    pub chroma: VlcFourcc,
    /// Picture width in pixels (`i_width`).
    pub width: u32,
    /// Picture height in pixels (`i_height`).
    pub height: u32,
    /// Horizontal offset of visible area (`i_x_offset`).
    pub x_offset: u32,
    /// Vertical offset of visible area (`i_y_offset`).
    pub y_offset: u32,
    /// Width of visible area (`i_visible_width`).
    pub visible_width: u32,
    /// Height of visible area (`i_visible_height`).
    pub visible_height: u32,
    /// Sample/pixel aspect ratio (`i_sar_num` / `i_sar_den`).
    pub sar: VlcRational,
    /// Frame rate (`i_frame_rate` / `i_frame_rate_base`).
    pub frame_rate: VlcRational,
    /// Picture orientation (`orientation`).
    pub orientation: VideoOrientation,
    /// Color primaries (`primaries`).
    pub primaries: VideoColorPrimaries,
    /// Transfer function (`transfer`).
    pub transfer: VideoTransferFunc,
    /// YCbCr color space (`space`).
    pub space: VideoColorSpace,
    /// Color range (`color_range`).
    pub color_range: VideoColorRange,
    /// Chroma sample location (`chroma_location`).
    pub chroma_location: VideoChromaLocation,
    /// Multiview stereoscopic mode (`multiview_mode`).
    pub multiview_mode: VideoMultiviewMode,
    /// Multiview right-eye-first flag (`b_multiview_right_eye_first`).
    pub multiview_right_eye_first: bool,
    /// Projection mode (`projection_mode`).
    pub projection_mode: VideoProjectionMode,
    /// Cubemap face padding in pixels (`i_cubemap_padding`).
    pub cubemap_padding: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            orientation: VideoOrientation::default(),
            primaries: VideoColorPrimaries::default(),
            transfer: VideoTransferFunc::default(),
            space: VideoColorSpace::default(),
            color_range: VideoColorRange::default(),
            chroma_location: VideoChromaLocation::default(),
            multiview_mode: VideoMultiviewMode::default(),
            multiview_right_eye_first: false,
            projection_mode: VideoProjectionMode::default(),
            cubemap_padding: 0,
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma fourcc (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }
}

/// Format of an OpenGL picture (`struct vlc_gl_format`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGlFormat {
    /// Underlying VLC video format (`fmt`).
    pub fmt: VideoFormat,
    /// OpenGL texture target (`tex_target`).
    pub tex_target: GlEnum,
    /// Number of plane textures (`tex_count`).
    pub tex_count: u32,
    /// Texture widths per plane (`tex_widths[PICTURE_PLANE_MAX]`).
    pub tex_widths: [GlSizei; PICTURE_PLANE_MAX],
    /// Texture heights per plane (`tex_heights[PICTURE_PLANE_MAX]`).
    pub tex_heights: [GlSizei; PICTURE_PLANE_MAX],
    /// OpenGL pixel/internal formats per plane (`formats[PICTURE_PLANE_MAX]`).
    pub formats: [u32; PICTURE_PLANE_MAX],
    /// Whether textures use half-precision floating point (`half_float`).
    pub half_float: bool,
}

impl VlcGlFormat {
    /// Creates a new `VlcGlFormat` for a given `VideoFormat` and OpenGL texture target.
    pub fn new(fmt: VideoFormat, tex_target: GlEnum) -> Self {
        Self {
            fmt,
            tex_target,
            ..Self::default()
        }
    }

    /// Configures plane `index` dimensions and OpenGL format.
    pub fn set_plane(
        &mut self,
        index: usize,
        width: GlSizei,
        height: GlSizei,
        format: u32,
    ) -> VlcResult<()> {
        if index >= PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "plane index {index} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative OpenGL texture dimensions ({width}x{height})"
            )));
        }
        self.tex_widths[index] = width;
        self.tex_heights[index] = height;
        self.formats[index] = format;
        if index + 1 > self.tex_count as usize {
            self.tex_count = (index + 1) as u32;
        }
        Ok(())
    }

    /// Returns the `(width, height)` of active plane `index`.
    pub fn plane_dimensions(&self, index: usize) -> VlcResult<(GlSizei, GlSizei)> {
        let count = self.tex_count as usize;
        if count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {count} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }
        if index >= count {
            return Err(VlcError::InvalidArg(format!(
                "plane index {index} out of bounds for tex_count {count}"
            )));
        }
        Ok((self.tex_widths[index], self.tex_heights[index]))
    }

    /// Validates that `tex_count` is within `PICTURE_PLANE_MAX` and all active planes
    /// have positive dimensions.
    pub fn validate(&self) -> VlcResult<()> {
        let count = self.tex_count as usize;
        if count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {count} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }
        for i in 0..count {
            if self.tex_widths[i] <= 0 || self.tex_heights[i] <= 0 {
                return Err(VlcError::InvalidArg(format!(
                    "plane {i} has non-positive dimensions {}x{}",
                    self.tex_widths[i], self.tex_heights[i]
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(PICTURE_PLANE_MAX, 5);
        assert_eq!(GL_TEXTURE_2D, 0x0DE1);
        assert_eq!(GL_TEXTURE_RECTANGLE, 0x84F5);
        assert_eq!(GL_TEXTURE_EXTERNAL_OES, 0x8D65);

        let gl_fmt = VlcGlFormat::default();
        assert_eq!(gl_fmt.tex_count, 0);
        assert_eq!(gl_fmt.tex_widths, [0; PICTURE_PLANE_MAX]);
        assert_eq!(gl_fmt.tex_heights, [0; PICTURE_PLANE_MAX]);
        assert_eq!(gl_fmt.formats, [0; PICTURE_PLANE_MAX]);
        assert!(!gl_fmt.half_float);
        assert_eq!(gl_fmt.validate(), Ok(()));
    }

    #[test]
    fn configure_yuv_planes_and_validate() {
        let mut vid = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        vid.width = 1920;
        vid.height = 1080;
        vid.visible_width = 1920;
        vid.visible_height = 1080;

        let mut gl_fmt = VlcGlFormat::new(vid, GL_TEXTURE_2D);
        gl_fmt.set_plane(0, 1920, 1080, 0x1903).unwrap();
        gl_fmt.set_plane(1, 960, 540, 0x1903).unwrap();
        gl_fmt.set_plane(2, 960, 540, 0x1903).unwrap();
        gl_fmt.half_float = true;

        assert_eq!(gl_fmt.tex_count, 3);
        assert_eq!(gl_fmt.plane_dimensions(0), Ok((1920, 1080)));
        assert_eq!(gl_fmt.plane_dimensions(1), Ok((960, 540)));
        assert_eq!(gl_fmt.plane_dimensions(2), Ok((960, 540)));
        assert!(gl_fmt.half_float);
        assert_eq!(gl_fmt.validate(), Ok(()));
    }

    #[test]
    fn rejects_invalid_plane_index_and_dimensions() {
        let mut gl_fmt = VlcGlFormat::new(VideoFormat::default(), GL_TEXTURE_RECTANGLE);

        assert!(gl_fmt.set_plane(PICTURE_PLANE_MAX, 64, 64, 0x8058).is_err());
        assert!(gl_fmt.set_plane(0, -1, 64, 0x8058).is_err());
        assert!(gl_fmt.plane_dimensions(0).is_err());

        gl_fmt.set_plane(0, 0, 64, 0x8058).unwrap();
        assert!(gl_fmt.validate().is_err());

        gl_fmt.tex_count = (PICTURE_PLANE_MAX + 1) as u32;
        assert!(gl_fmt.validate().is_err());
        assert!(gl_fmt.plane_dimensions(0).is_err());
    }
}
