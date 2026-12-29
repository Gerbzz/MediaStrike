//! Pure-Rust port of `videolan/vlc` `src/misc/subpicture.h` (Private subpicture definitions).
//!
//! Upstream provenance:
//! - File: `src/misc/subpicture.h`
//! - Copyright (C) 2010 Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the private subpicture region cache API (`subpicture_region_cache_*`)
//! along with self-contained pure-Rust representations of `video_format_t`,
//! `picture_t`, and `subpicture_region_t`.

use crate::prelude::*;

/// Minimal pure-Rust representation of VLC's `video_format_t` used by the
/// private subpicture region cache.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct video_format_t {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

impl video_format_t {
    /// Initializes a `video_format_t` with the given chroma FourCC (`video_format_Init`).
    pub fn init(i_chroma: VlcFourcc) -> Self {
        Self {
            i_chroma,
            ..Self::default()
        }
    }

    /// Creates a `video_format_t` with chroma and dimensions.
    pub fn with_dimensions(i_chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_sar_num: 1,
            i_sar_den: 1,
            ..Self::default()
        }
    }

    /// Resets all format fields (`video_format_Clean` + `video_format_Init(..., 0)`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Copies `src` into `self` (`video_format_Copy`).
    pub fn copy_from(&mut self, src: &Self) -> VlcResult<()> {
        *self = src.clone();
        Ok(())
    }
}

/// Minimal pure-Rust representation of VLC's `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct picture_t {
    pub format: video_format_t,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub planes: Vec<Vec<u8>>,
}

impl Default for picture_t {
    fn default() -> Self {
        Self {
            format: video_format_t::default(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            planes: Vec::new(),
        }
    }
}

impl picture_t {
    /// Creates a new `picture_t` with the specified `video_format_t`.
    pub fn new(format: video_format_t) -> Self {
        Self {
            format,
            ..Self::default()
        }
    }

    /// Creates a new `picture_t` with format and raw plane buffers.
    pub fn with_planes(format: video_format_t, planes: Vec<Vec<u8>>) -> Self {
        Self {
            format,
            planes,
            ..Self::default()
        }
    }
}

/// Private cache state embedded per `subpicture_region_t`, replacing C's
/// `container_of(p_region, subpicture_region_private_t, region)` pattern in
/// safe Rust.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct SubpictureRegionCache {
    fmt: video_format_t,
    p_picture: Option<picture_t>,
}

/// Pure-Rust representation of `subpicture_region_t` carrying its private
/// region cache (`fmt`, `p_picture`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct subpicture_region_t {
    pub fmt: video_format_t,
    pub p_picture: Option<picture_t>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub i_alpha: i32,
    pub text_flags: i32,
    pub i_max_width: i32,
    pub i_max_height: i32,
    cache: SubpictureRegionCache,
}

impl Default for subpicture_region_t {
    fn default() -> Self {
        Self {
            fmt: video_format_t::default(),
            p_picture: None,
            b_absolute: false,
            b_in_window: false,
            i_x: i32::MAX,
            i_y: i32::MAX,
            i_align: 0,
            i_alpha: 0xff,
            text_flags: 0,
            i_max_width: 0,
            i_max_height: 0,
            cache: SubpictureRegionCache::default(),
        }
    }
}

impl subpicture_region_t {
    /// Creates a new `subpicture_region_t` with the given format and an empty,
    /// invalidated private cache.
    pub fn new(fmt: video_format_t) -> Self {
        Self {
            fmt,
            ..Self::default()
        }
    }

    /// Idiomatic accessor equivalent to [`subpicture_region_cache_GetPicture`].
    pub fn cache_picture_mut(&mut self) -> Option<&mut picture_t> {
        subpicture_region_cache_GetPicture(self)
    }

    /// Immutable accessor for the cached picture.
    pub fn cache_picture(&self) -> Option<&picture_t> {
        self.cache.p_picture.as_ref()
    }

    /// Idiomatic method equivalent to [`subpicture_region_cache_Invalidate`].
    pub fn cache_invalidate(&mut self) {
        subpicture_region_cache_Invalidate(self);
    }

    /// Idiomatic method equivalent to [`subpicture_region_cache_GetFormat`].
    pub fn cache_format(&self) -> &video_format_t {
        subpicture_region_cache_GetFormat(self)
    }

    /// Idiomatic method equivalent to [`subpicture_region_cache_Assign`].
    pub fn cache_assign(&mut self, p_picture: picture_t) -> VlcResult<()> {
        subpicture_region_cache_Assign(self, p_picture)
    }

    /// Idiomatic method equivalent to [`subpicture_region_cache_IsValid`].
    pub fn cache_is_valid(&self) -> bool {
        subpicture_region_cache_IsValid(self)
    }
}

/// Returns a mutable reference to the cached `picture_t` for `p_region`, if any.
///
/// Upstream signature: `picture_t * subpicture_region_cache_GetPicture( subpicture_region_t * );`
pub fn subpicture_region_cache_GetPicture(p_region: &mut subpicture_region_t) -> Option<&mut picture_t> {
    p_region.cache.p_picture.as_mut()
}

/// Invalidates and releases the cached `picture_t` and resets the cached format.
///
/// Upstream signature: `void subpicture_region_cache_Invalidate( subpicture_region_t * );`
pub fn subpicture_region_cache_Invalidate(p_region: &mut subpicture_region_t) {
    p_region.cache.p_picture = None;
    p_region.cache.fmt.clean();
}

/// Returns the cached `video_format_t` associated with `p_region`.
///
/// Upstream signature: `const video_format_t * subpicture_region_cache_GetFormat( const subpicture_region_t * );`
pub fn subpicture_region_cache_GetFormat(p_region: &subpicture_region_t) -> &video_format_t {
    &p_region.cache.fmt
}

/// Assigns `p_picture` into `p_region`'s private cache and copies its format.
///
/// Upstream signature: `int subpicture_region_cache_Assign( subpicture_region_t *p_region, picture_t * );`
pub fn subpicture_region_cache_Assign(
    p_region: &mut subpicture_region_t,
    p_picture: picture_t,
) -> VlcResult<()> {
    p_region.cache.fmt.copy_from(&p_picture.format)?;
    p_region.cache.p_picture = Some(p_picture);
    Ok(())
}

/// Returns `true` if `p_region`'s cache currently holds a valid format (`i_chroma != 0`).
///
/// Upstream signature: `bool subpicture_region_cache_IsValid(const subpicture_region_t *);`
pub fn subpicture_region_cache_IsValid(p_region: &subpicture_region_t) -> bool {
    p_region.cache.fmt.i_chroma.0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    #[test]
    fn cache_starts_invalid_and_empty() {
        let mut region = subpicture_region_t::default();
        assert_eq!(region.i_alpha, 0xff);
        assert_eq!(region.i_x, i32::MAX);
        assert_eq!(region.i_y, i32::MAX);
        assert!(!subpicture_region_cache_IsValid(&region));
        assert_eq!(subpicture_region_cache_GetFormat(&region).i_chroma, VlcFourcc(0));
        assert!(subpicture_region_cache_GetPicture(&mut region).is_none());
    }

    #[test]
    fn cache_assign_get_and_invalidate_lifecycle() {
        let chroma = VlcFourcc::from_bytes(*b"RGBA");
        let fmt = video_format_t::with_dimensions(chroma, 320, 180);
        let mut pic = picture_t::with_planes(fmt.clone(), vec![vec![0xAB; 16]]);
        pic.date = VLC_TICK_0 + vlc_tick_from_ms(40);

        let mut region = subpicture_region_t::new(video_format_t::default());
        assert!(subpicture_region_cache_Assign(&mut region, pic).is_ok());
        assert!(subpicture_region_cache_IsValid(&region));

        let cached_fmt = subpicture_region_cache_GetFormat(&region);
        assert_eq!(cached_fmt.i_chroma, chroma);
        assert_eq!(cached_fmt.i_width, 320);
        assert_eq!(cached_fmt.i_height, 180);

        let cached_pic = subpicture_region_cache_GetPicture(&mut region).expect("cached picture");
        assert_eq!(cached_pic.date, VLC_TICK_0 + vlc_tick_from_ms(40));
        assert_eq!(cached_pic.planes[0][0], 0xAB);

        subpicture_region_cache_Invalidate(&mut region);
        assert!(!subpicture_region_cache_IsValid(&region));
        assert_eq!(subpicture_region_cache_GetFormat(&region).i_chroma, VlcFourcc(0));
        assert!(subpicture_region_cache_GetPicture(&mut region).is_none());
    }

    #[test]
    fn cache_reassign_replaces_previous_picture_and_zero_chroma_is_invalid() {
        let mut region = subpicture_region_t::default();
        let pic_a = picture_t::new(video_format_t::with_dimensions(
            VlcFourcc::from_bytes(*b"YUVA"),
            100,
            50,
        ));
        let pic_b = picture_t::new(video_format_t::with_dimensions(
            VlcFourcc::from_bytes(*b"BGRA"),
            640,
            360,
        ));

        subpicture_region_cache_Assign(&mut region, pic_a).unwrap();
        assert_eq!(
            subpicture_region_cache_GetFormat(&region).i_chroma,
            VlcFourcc::from_bytes(*b"YUVA")
        );

        subpicture_region_cache_Assign(&mut region, pic_b).unwrap();
        assert!(subpicture_region_cache_IsValid(&region));
        assert_eq!(subpicture_region_cache_GetFormat(&region).i_width, 640);

        // Assigning a picture with chroma 0 leaves IsValid() == false (matching C).
        let zero_chroma_pic = picture_t::new(video_format_t::init(VlcFourcc(0)));
        subpicture_region_cache_Assign(&mut region, zero_chroma_pic).unwrap();
        assert!(!subpicture_region_cache_IsValid(&region));
    }
}
