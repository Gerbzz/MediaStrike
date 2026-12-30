//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/covergenerator.hpp`.
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//! Upstream authors: Benjamin Arnaud <bunjee@omega.gg>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version,
//! and compatible with the crate's LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// Default storage subpath for generated Qt covers (`COVERGENERATOR_STORAGE`).
pub const COVERGENERATOR_STORAGE: &str = "/art/qt-covers";

/// Default grid count per axis (`COVERGENERATOR_COUNT`).
pub const COVERGENERATOR_COUNT: i32 = 2;

/// Default fallback placeholder thumbnail URI (`COVERGENERATOR_DEFAULT`).
pub const COVERGENERATOR_DEFAULT: &str = ":/placeholder/noart_albumCover.svg";

/// Sentinel ID for an invalid media-library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Thumbnail arrangement strategy (`CoverGenerator::Split`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Split {
    #[default]
    Divide,
    Duplicate,
}

/// Media library parent category (`enum vlc_ml_parent_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

/// Media library item identifier (`MLItemId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    /// Creates a new `MlItemId` with the given numeric ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id` is not `INVALID_MLITEMID_ID`.
    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `parent_type` is not `VlcMlParentType::Unknown`.
    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CoverSize {
    pub width: i32,
    pub height: i32,
}

impl CoverSize {
    /// Constructs a `CoverSize`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` when either dimension is zero or negative.
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales this size to cover `target_width` x `target_height` while preserving aspect ratio
    /// (`Qt::KeepAspectRatioByExpanding`).
    pub fn scaled_expanding(&self, target_width: i32, target_height: i32) -> Self {
        if self.is_empty() || target_width <= 0 || target_height <= 0 {
            return Self::default();
        }
        let scale_w = target_width as f64 / self.width as f64;
        let scale_h = target_height as f64 / self.height as f64;
        let scale = scale_w.max(scale_h);
        Self {
            width: (self.width as f64 * scale).round().max(1.0) as i32,
            height: (self.height as f64 * scale).round().max(1.0) as i32,
        }
    }
}

/// 2D integer rectangle mirroring `QRect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CoverRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CoverRect {
    /// Constructs a `CoverRect`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Planned thumbnail tile placement within the generated cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverTile {
    pub source: String,
    pub rect: CoverRect,
}

/// Resolved grid dimensions and tile placements for a cover generation pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGridLayout {
    pub count_x: i32,
    pub count_y: i32,
    pub thumbnails: Vec<String>,
    pub tiles: Vec<CoverTile>,
}

/// In-memory RGBA8888 image buffer mirroring `QImage` (`Format_RGB32` / ARGB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverImage {
    pub width: i32,
    pub height: i32,
    /// Row-major `[R, G, B, A]` pixels.
    pub pixels: Vec<[u8; 4]>,
}

impl CoverImage {
    /// Creates an image filled with `fill` color. Empty/negative dimensions produce a 0x0 image.
    pub fn filled(width: i32, height: i32, fill: [u8; 4]) -> Self {
        if width <= 0 || height <= 0 {
            return Self {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            };
        }
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![fill; len],
        }
    }

    /// Creates a white-filled image matching `QImage(size, Format_RGB32); image.fill(Qt::white);`.
    pub fn new_white(size: CoverSize) -> Self {
        Self::filled(size.width, size.height, [255, 255, 255, 255])
    }

    /// Returns the image dimensions as a `CoverSize`.
    pub const fn size(&self) -> CoverSize {
        CoverSize::new(self.width, self.height)
    }

    /// Returns `true` when the image has zero pixels.
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Reads a pixel with bounds clamping, returning `None` if the image is empty.
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if self.is_empty() {
            return None;
        }
        let cx = x.clamp(0, self.width - 1) as usize;
        let cy = y.clamp(0, self.height - 1) as usize;
        self.pixels.get(cy * self.width as usize + cx).copied()
    }

    /// Writes a pixel if `(x, y)` is inside the image bounds.
    pub fn set_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if let Some(slot) = self.pixels.get_mut(idx) {
            *slot = rgba;
        }
    }

    /// Scales this image to `target` using nearest-neighbor or bilinear (`smooth`) resampling.
    pub fn scaled(&self, target: CoverSize, smooth: bool) -> Self {
        if self.is_empty() || target.is_empty() {
            return Self::filled(0, 0, [0, 0, 0, 0]);
        }
        let mut out = Self::filled(target.width, target.height, [0, 0, 0, 255]);
        for dy in 0..target.height {
            for dx in 0..target.width {
                let pixel = if smooth {
                    let fx = ((dx as f64 + 0.5) * self.width as f64 / target.width as f64) - 0.5;
                    let fy = ((dy as f64 + 0.5) * self.height as f64 / target.height as f64) - 0.5;
                    let x0 = fx.floor() as i32;
                    let y0 = fy.floor() as i32;
                    let tx = fx - x0 as f64;
                    let ty = fy - y0 as f64;

                    let p00 = self.get_pixel(x0, y0).unwrap_or([0, 0, 0, 255]);
                    let p10 = self.get_pixel(x0 + 1, y0).unwrap_or(p00);
                    let p01 = self.get_pixel(x0, y0 + 1).unwrap_or(p00);
                    let p11 = self.get_pixel(x0 + 1, y0 + 1).unwrap_or(p00);

                    let mut blended = [0u8; 4];
                    for ch in 0..4 {
                        let top = p00[ch] as f64 * (1.0 - tx) + p10[ch] as f64 * tx;
                        let bot = p01[ch] as f64 * (1.0 - tx) + p11[ch] as f64 * tx;
                        blended[ch] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
                    }
                    blended
                } else {
                    let sx = ((dx as i64 * self.width as i64) / target.width as i64) as i32;
                    let sy = ((dy as i64 * self.height as i64) / target.height as i64) as i32;
                    self.get_pixel(sx, sy).unwrap_or([0, 0, 0, 255])
                };
                out.set_pixel(dx, dy, pixel);
            }
        }
        out
    }

    /// Blits `source_rect` from `src` into `target_rect` of `self`.
    pub fn draw_subimage(&mut self, target: CoverRect, src: &CoverImage, source_rect: CoverRect) {
        if self.is_empty() || src.is_empty() || target.width <= 0 || target.height <= 0 {
            return;
        }
        let copy_w = target.width.min(source_rect.width).max(0);
        let copy_h = target.height.min(source_rect.height).max(0);
        for dy in 0..copy_h {
            for dx in 0..copy_w {
                if let Some(px) = src.get_pixel(source_rect.x + dx, source_rect.y + dy) {
                    self.set_pixel(target.x + dx, target.y + dy, px);
                }
            }
        }
    }
}

/// Composite album/playlist cover generator (`CoverGenerator`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGenerator {
    m_id: MlItemId,
    m_size: CoverSize,
    m_count_x: i32,
    m_count_y: i32,
    m_split: Split,
    m_smooth: bool,
    m_blur: i32,
    m_default: String,
}

impl Default for CoverGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverGenerator {
    /// Creates a `CoverGenerator` with upstream VLC defaults (`2x2`, `Split::Divide`, blur `0`).
    pub fn new() -> Self {
        Self {
            m_id: MlItemId::default(),
            m_size: CoverSize::default(),
            m_count_x: COVERGENERATOR_COUNT,
            m_count_y: COVERGENERATOR_COUNT,
            m_split: Split::Divide,
            m_smooth: false,
            m_blur: 0,
            m_default: COVERGENERATOR_DEFAULT.to_string(),
        }
    }

    /// Returns the associated media library item ID (`getId()`).
    pub const fn get_id(&self) -> MlItemId {
        self.m_id
    }

    /// Sets the associated media library item ID.
    pub fn set_id(&mut self, id: MlItemId) {
        self.m_id = id;
    }

    /// Sets the output cover dimensions (`setSize`).
    pub fn set_size(&mut self, size: CoverSize) {
        self.m_size = size;
    }

    /// Returns the configured output cover dimensions.
    pub const fn size(&self) -> CoverSize {
        self.m_size
    }

    /// Sets the horizontal thumbnail column count (`setCountX`).
    pub fn set_count_x(&mut self, x: i32) {
        self.m_count_x = x;
    }

    /// Returns the horizontal thumbnail column count.
    pub const fn count_x(&self) -> i32 {
        self.m_count_x
    }

    /// Sets the vertical thumbnail row count (`setCountY`).
    pub fn set_count_y(&mut self, y: i32) {
        self.m_count_y = y;
    }

    /// Returns the vertical thumbnail row count.
    pub const fn count_y(&self) -> i32 {
        self.m_count_y
    }

    /// Sets whether thumbnails are divided or duplicated to fill the grid (`setSplit`).
    pub fn set_split(&mut self, split: Split) {
        self.m_split = split;
    }

    /// Returns the configured split strategy.
    pub const fn split(&self) -> Split {
        self.m_split
    }

    /// Enables or disables smooth thumbnail scaling (`setSmooth`, disabled by default).
    pub fn set_smooth(&mut self, enabled: bool) {
        self.m_smooth = enabled;
    }

    /// Returns whether smooth thumbnail scaling is enabled.
    pub const fn is_smooth(&self) -> bool {
        self.m_smooth
    }

    /// Sets the blur radius (`setBlur`, `8` looks good, `<= 0` disables blur).
    pub fn set_blur(&mut self, radius: i32) {
        self.m_blur = radius;
    }

    /// Returns the configured blur radius.
    pub const fn blur_radius(&self) -> i32 {
        self.m_blur
    }

    /// Sets the placeholder thumbnail path/URI (`setDefaultThumbnail`).
    pub fn set_default_thumbnail(&mut self, file_name: impl Into<String>) {
        self.m_default = file_name.into();
    }

    /// Returns the placeholder thumbnail path/URI.
    pub fn default_thumbnail(&self) -> &str {
        &self.m_default
    }

    /// Returns `m_countX * m_countY` (`requiredNoOfThumbnails`).
    pub const fn required_no_of_thumbnails(&self) -> i32 {
        self.m_count_x.saturating_mul(self.m_count_y)
    }

    /// Resolves the thumbnail list, grid counts, and per-tile rectangles for `execute`.
    pub fn resolve_layout(&self, mut thumbnails: Vec<String>) -> CoverGridLayout {
        let count_x_cfg = self.m_count_x.max(1);
        let count_y_cfg = self.m_count_y.max(1);
        let total_slots = count_x_cfg.saturating_mul(count_y_cfg) as usize;

        let (count_x, count_y) = if thumbnails.is_empty() {
            if self.m_split == Split::Duplicate {
                while thumbnails.len() < total_slots {
                    thumbnails.push(self.m_default.clone());
                }
                (count_x_cfg, count_y_cfg)
            } else {
                thumbnails.push(self.m_default.clone());
                (1, 1)
            }
        } else if self.m_split == Split::Duplicate {
            let mut index = 0usize;
            while thumbnails.len() < total_slots {
                let next = thumbnails[index].clone();
                thumbnails.push(next);
                index += 1;
            }
            (count_x_cfg, count_y_cfg)
        } else {
            let rows = ((thumbnails.len() as f64) / (count_x_cfg as f64)).ceil() as i32;
            (count_x_cfg, rows.max(1))
        };

        let tiles = self.compute_tiles(&thumbnails, count_x, count_y);
        CoverGridLayout {
            count_x,
            count_y,
            thumbnails,
            tiles,
        }
    }

    /// Validates configuration and generates the composite cover image (`VlcResult` wrapper).
    pub fn try_execute(
        &self,
        thumbnails: Vec<String>,
        sources: &HashMap<String, CoverImage>,
    ) -> VlcResult<CoverImage> {
        if self.m_count_x <= 0 || self.m_count_y <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid cover grid dimensions: {}x{}",
                self.m_count_x, self.m_count_y
            )));
        }
        if self.m_size.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "invalid cover image size: {}x{}",
                self.m_size.width, self.m_size.height
            )));
        }
        Ok(self.execute_with_sources(thumbnails, sources))
    }

    /// Generates a composite cover image using an empty in-memory source map (`execute`).
    pub fn execute(&self, thumbnails: Vec<String>) -> CoverImage {
        self.execute_with_sources(thumbnails, &HashMap::new())
    }

    /// Generates a composite cover image, reading thumbnail bitmaps from `sources`.
    pub fn execute_with_sources(
        &self,
        thumbnails: Vec<String>,
        sources: &HashMap<String, CoverImage>,
    ) -> CoverImage {
        let layout = self.resolve_layout(thumbnails);
        let mut image = CoverImage::new_white(self.m_size);
        self.draw(&mut image, &layout.thumbnails, layout.count_x, layout.count_y, sources);

        if self.m_blur > 0 {
            self.blur(&mut image);
        }

        image
    }

    /// Computes the output cover filename from the configured item ID and prefix (`fileName`).
    pub fn file_name(&self) -> String {
        let prefix = self.get_prefix(self.m_id.parent_type);
        format!("{COVERGENERATOR_STORAGE}/{prefix}_{}.jpg", self.m_id.id)
    }

    /// Maps `VlcMlParentType` to the cover filename prefix (`getPrefix`).
    pub const fn get_prefix(&self, parent_type: VlcMlParentType) -> &'static str {
        match parent_type {
            VlcMlParentType::Genre => "genre",
            VlcMlParentType::Group => "group",
            VlcMlParentType::Folder => "folder",
            VlcMlParentType::Playlist => "playlist",
            _ => "unknown",
        }
    }

    fn compute_tiles(&self, file_names: &[String], count_x: i32, count_y: i32) -> Vec<CoverTile> {
        let count = file_names.len() as i32;
        if count <= 0 || count_x <= 0 || count_y <= 0 {
            return Vec::new();
        }

        let width = (self.m_size.width as f64 / count_x as f64).ceil() as i32;
        let height = (self.m_size.height as f64 / count_y as f64).ceil() as i32;
        let mut tiles = Vec::with_capacity(file_names.len());

        for y in 0..count_y {
            for x in 0..count_x {
                let index = count_x * y + x;
                if index == count {
                    return tiles;
                }

                // Handles the wider thumbnail case (e.g. for a 2x1 grid).
                let rect = if index == count - 1 && x != count_x - 1 {
                    CoverRect::new(width * x, height * y, width * count_x - x, height)
                } else {
                    CoverRect::new(width * x, height * y, width, height)
                };

                let file_name = &file_names[index as usize];
                let source = if file_name.is_empty() {
                    self.m_default.clone()
                } else {
                    file_name.clone()
                };
                tiles.push(CoverTile { source, rect });
            }
        }

        tiles
    }

    fn draw(
        &self,
        image: &mut CoverImage,
        file_names: &[String],
        count_x: i32,
        count_y: i32,
        sources: &HashMap<String, CoverImage>,
    ) {
        for tile in self.compute_tiles(file_names, count_x, count_y) {
            self.draw_image(image, &tile.source, tile.rect, sources);
        }
    }

    fn draw_image(
        &self,
        canvas: &mut CoverImage,
        file_name: &str,
        target: CoverRect,
        sources: &HashMap<String, CoverImage>,
    ) {
        let Some(src) = sources.get(file_name) else {
            if file_name != self.m_default {
                self.draw_image(canvas, &self.m_default, target, sources);
            }
            return;
        };

        if src.is_empty() {
            return;
        }

        let scaled_size = src.size().scaled_expanding(target.width, target.height);
        let scaled = if scaled_size.is_empty() {
            src.clone()
        } else {
            src.scaled(scaled_size, self.m_smooth)
        };

        let crop_x = ((scaled.width - target.width) as f64 / 2.0).ceil() as i32;
        let crop_y = ((scaled.height - target.height) as f64 / 2.0).ceil() as i32;
        let source_rect = CoverRect::new(crop_x, crop_y, target.width, target.height);

        canvas.draw_subimage(target, &scaled, source_rect);
    }

    /// Applies a multi-pass separable box blur approximating `qt_blurImage` when `m_blur > 0`.
    fn blur(&self, image: &mut CoverImage) {
        if self.m_blur <= 0 || image.is_empty() {
            return;
        }

        let radius = ((2.5 * (self.m_blur as f64 + 1.0)).round() as i32).max(1);
        let w = image.width;
        let h = image.height;
        let mut scratch = vec![[0u8; 4]; image.pixels.len()];

        // Three separable box-blur passes approximate a Gaussian kernel.
        for _pass in 0..3 {
            let kernel_len = (radius * 2 + 1) as u32;

            // Horizontal pass: image.pixels -> scratch
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u32; 4];
                    for dx in -radius..=radius {
                        let px = image.get_pixel(x + dx, y).unwrap_or([0, 0, 0, 255]);
                        for ch in 0..4 {
                            sum[ch] += px[ch] as u32;
                        }
                    }
                    let idx = (y as usize) * (w as usize) + (x as usize);
                    scratch[idx] = [
                        (sum[0] / kernel_len) as u8,
                        (sum[1] / kernel_len) as u8,
                        (sum[2] / kernel_len) as u8,
                        (sum[3] / kernel_len) as u8,
                    ];
                }
            }

            // Vertical pass: scratch -> image.pixels
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u32; 4];
                    for dy in -radius..=radius {
                        let sy = (y + dy).clamp(0, h - 1) as usize;
                        let px = scratch[sy * (w as usize) + (x as usize)];
                        for ch in 0..4 {
                            sum[ch] += px[ch] as u32;
                        }
                    }
                    let idx = (y as usize) * (w as usize) + (x as usize);
                    image.pixels[idx] = [
                        (sum[0] / kernel_len) as u8,
                        (sum[1] / kernel_len) as u8,
                        (sum[2] / kernel_len) as u8,
                        (sum[3] / kernel_len) as u8,
                    ];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_prefix_mapping() {
        let gen_cfg = CoverGenerator::new();
        assert_eq!(gen_cfg.count_x(), 2);
        assert_eq!(gen_cfg.count_y(), 2);
        assert_eq!(gen_cfg.required_no_of_thumbnails(), 4);
        assert_eq!(gen_cfg.split(), Split::Divide);
        assert!(!gen_cfg.is_smooth());
        assert_eq!(gen_cfg.blur_radius(), 0);
        assert_eq!(gen_cfg.default_thumbnail(), COVERGENERATOR_DEFAULT);
        assert!(!gen_cfg.get_id().is_valid());
        assert!(!gen_cfg.get_id().has_parent());

        assert_eq!(gen_cfg.get_prefix(VlcMlParentType::Genre), "genre");
        assert_eq!(gen_cfg.get_prefix(VlcMlParentType::Group), "group");
        assert_eq!(gen_cfg.get_prefix(VlcMlParentType::Folder), "folder");
        assert_eq!(gen_cfg.get_prefix(VlcMlParentType::Playlist), "playlist");
        assert_eq!(gen_cfg.get_prefix(VlcMlParentType::Album), "unknown");
    }

    #[test]
    fn layout_divide_and_duplicate_modes() {
        let mut gen_cfg = CoverGenerator::new();
        gen_cfg.set_size(CoverSize::new(100, 100));

        // Empty with Divide yields single 1x1 default tile.
        let empty_div = gen_cfg.resolve_layout(Vec::new());
        assert_eq!((empty_div.count_x, empty_div.count_y), (1, 1));
        assert_eq!(empty_div.tiles.len(), 1);
        assert_eq!(empty_div.tiles[0].source, COVERGENERATOR_DEFAULT);
        assert_eq!(empty_div.tiles[0].rect, CoverRect::new(0, 0, 100, 100));

        // 3 thumbnails with Divide yields 2x2 grid where the 3rd tile spans wider width.
        let three_div = gen_cfg.resolve_layout(vec![
            "a.png".to_string(),
            "b.png".to_string(),
            String::new(),
        ]);
        assert_eq!((three_div.count_x, three_div.count_y), (2, 2));
        assert_eq!(three_div.tiles.len(), 3);
        assert_eq!(three_div.tiles[2].source, COVERGENERATOR_DEFAULT);
        assert_eq!(three_div.tiles[2].rect, CoverRect::new(0, 50, 100, 50));

        // Duplicate mode repeats thumbnails up to required_no_of_thumbnails() = 4.
        gen_cfg.set_split(Split::Duplicate);
        let two_dup = gen_cfg.resolve_layout(vec!["a.png".to_string(), "b.png".to_string()]);
        assert_eq!((two_dup.count_x, two_dup.count_y), (2, 2));
        assert_eq!(
            two_dup.thumbnails,
            vec!["a.png", "b.png", "a.png", "b.png"]
        );
        assert_eq!(two_dup.tiles.len(), 4);
    }

    #[test]
    fn execute_composites_and_blurs_images() {
        let mut gen_cfg = CoverGenerator::new();
        gen_cfg.set_size(CoverSize::new(8, 8));
        gen_cfg.set_smooth(true);

        let mut sources = HashMap::new();
        sources.insert(
            "left.png".to_string(),
            CoverImage::filled(4, 8, [200, 20, 20, 255]),
        );
        sources.insert(
            "right.png".to_string(),
            CoverImage::filled(4, 8, [20, 20, 200, 255]),
        );

        let sharp = gen_cfg.try_execute(
            vec!["left.png".to_string(), "right.png".to_string()],
            &sources,
        ).expect("valid cover configuration");
        assert_eq!(sharp.get_pixel(1, 2), Some([200, 20, 20, 255]));
        assert_eq!(sharp.get_pixel(6, 2), Some([20, 20, 200, 255]));

        gen_cfg.set_blur(1);
        let blurred = gen_cfg.execute_with_sources(
            vec!["left.png".to_string(), "right.png".to_string()],
            &sources,
        );
        let boundary_px = blurred.get_pixel(3, 4).unwrap();
        assert!(boundary_px[0] < 200 && boundary_px[2] > 20);
    }

    #[test]
    fn try_execute_rejects_invalid_dimensions() {
        let mut gen_cfg = CoverGenerator::new();
        assert!(matches!(
            gen_cfg.try_execute(Vec::new(), &HashMap::new()),
            Err(VlcError::InvalidArg(_))
        ));

        gen_cfg.set_size(CoverSize::new(64, 64));
        gen_cfg.set_count_x(0);
        assert!(matches!(
            gen_cfg.try_execute(Vec::new(), &HashMap::new()),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
