//! Pure-Rust port of `videolan/vlc` `modules/video_filter/alphamask.c`
//! ("Alpha mask video filter").
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/alphamask.c` (Copyright (C) 2007 VLC authors and VideoLAN)
//! - Author: Antoine Cellerier
//! - License: LGPL-2.1-or-later

use std::sync::Mutex;

use crate::prelude::*;

/// FourCC for planar YUV + Alpha (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Index of the alpha plane within a YUVA `Picture` (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Number of planes in a YUVA picture (`Y`, `U`, `V`, `A`).
pub const YUVA_PLANE_COUNT: usize = 4;

/// Configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "alphamask-";

/// Full option name for the mask path variable (`CFG_PREFIX "mask"`).
pub const MASK_VAR: &str = "alphamask-mask";

/// Module metadata constants mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "Alpha mask video filter";
pub const MODULE_SHORTNAME: &str = "Alpha mask";
pub const ALPHAMASK_HELP: &str = "Use an image's alpha channel as a transparency mask.";
pub const MASK_TEXT: &str = "Transparency mask";
pub const MASK_LONGTEXT: &str = "Alpha blending transparency mask. Uses a png alpha channel.";
pub const MODULE_SHORTCUTS: [&str; 2] = ["alphamask", "mask"];
pub const FILTER_OPTIONS: [&str; 1] = ["mask"];

/// A single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane buffer after validating visible vs. total strides.
    pub fn new(
        visible_pitch: usize,
        visible_lines: usize,
        pitch: usize,
        lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch || visible_lines > lines {
            return Err(VlcError::InvalidArg(format!(
                "visible plane ({visible_pitch}x{visible_lines}) exceeds stride ({pitch}x{lines})"
            )));
        }
        let len = pitch
            .checked_mul(lines)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0; len],
            pitch,
            lines,
            visible_pitch,
            visible_lines,
        })
    }

    /// Wraps an existing pixel buffer in a `Plane`, validating dimensions.
    pub fn from_pixels(
        visible_pitch: usize,
        visible_lines: usize,
        pitch: usize,
        lines: usize,
        pixels: Vec<u8>,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch || visible_lines > lines {
            return Err(VlcError::InvalidArg(format!(
                "visible plane ({visible_pitch}x{visible_lines}) exceeds stride ({pitch}x{lines})"
            )));
        }
        let required = pitch
            .checked_mul(lines)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer too small: got {} bytes, need {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            lines,
            visible_pitch,
            visible_lines,
        })
    }

    /// Copies visible pixel rows from `src` into `self` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Plane) -> VlcResult<()> {
        let copy_bytes = self.visible_pitch.min(src.visible_pitch);
        let copy_lines = self.visible_lines.min(src.visible_lines);
        if copy_bytes == 0 || copy_lines == 0 {
            return Ok(());
        }
        if self.pitch == src.pitch && copy_bytes == self.pitch && copy_lines <= self.lines && copy_lines <= src.lines {
            let total = copy_bytes * copy_lines;
            self.pixels[..total].copy_from_slice(&src.pixels[..total]);
            return Ok(());
        }
        for line in 0..copy_lines {
            let dst_start = line.checked_mul(self.pitch).ok_or(VlcError::NoMem)?;
            let src_start = line.checked_mul(src.pitch).ok_or(VlcError::NoMem)?;
            let dst_end = dst_start + copy_bytes;
            let src_end = src_start + copy_bytes;
            if dst_end > self.pixels.len() || src_end > src.pixels.len() {
                return Err(VlcError::InvalidArg(
                    "plane buffer shorter than expected stride * visible_lines".into(),
                ));
            }
            self.pixels[dst_start..dst_end].copy_from_slice(&src.pixels[src_start..src_end]);
        }
        Ok(())
    }
}

/// Multi-plane video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Creates a `Picture` with the given chroma and planes.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self {
            chroma,
            planes,
            date: VLC_TICK_INVALID,
        }
    }

    /// Allocates a 4-plane `VLC_CODEC_YUVA` picture of `width x height` pixels.
    pub fn new_yuva(width: usize, height: usize) -> VlcResult<Self> {
        let mut planes = Vec::with_capacity(YUVA_PLANE_COUNT);
        for _ in 0..YUVA_PLANE_COUNT {
            planes.push(Plane::new(width, height, width, height)?);
        }
        Ok(Self::new(VLC_CODEC_YUVA, planes))
    }

    /// Returns a reference to plane `index`, if present.
    pub fn plane(&self, index: usize) -> Option<&Plane> {
        self.planes.get(index)
    }

    /// Returns a mutable reference to plane `index`, if present.
    pub fn plane_mut(&mut self, index: usize) -> Option<&mut Plane> {
        self.planes.get_mut(index)
    }
}

/// Trait abstracting `image_HandlerCreate` + `image_ReadUrl` for mask image loading.
pub trait MaskImageLoader {
    /// Reads and converts the image at `url` into `target_chroma` (e.g. `VLC_CODEC_YUVA`).
    fn load_mask_url(&mut self, url: &str, target_chroma: VlcFourcc) -> VlcResult<Picture>;
}

/// Outcome of applying the alpha mask to a frame (`Filter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaskApplyOutcome {
    /// No mask is currently loaded; input picture returned untouched.
    NoMask,
    /// Mask alpha plane copied onto the picture's alpha plane.
    Applied,
    /// Mask and picture alpha plane visible dimensions do not match; mask not applied.
    SizeMismatch {
        mask_visible_pitch: usize,
        mask_visible_lines: usize,
        pic_visible_pitch: usize,
        pic_visible_lines: usize,
    },
}

/// Converts a local filesystem path or URI into a VLC URI (`vlc_path2uri`).
pub fn path_to_uri(path: &str) -> String {
    if let Some(colon_idx) = path.find("://") {
        let scheme = &path[..colon_idx];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return path.to_owned();
        }
    }

    let normalized = path.replace('\\', "/");
    let mut uri = String::from("file://");
    if let Some(unc) = normalized.strip_prefix("//") {
        percent_encode_uri_path(unc, &mut uri);
    } else if normalized.starts_with('/') {
        percent_encode_uri_path(&normalized, &mut uri);
    } else {
        // Windows drive letter (e.g. `C:/path`) gets a leading slash after `file://`.
        let bytes = normalized.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            uri.push('/');
        }
        percent_encode_uri_path(&normalized, &mut uri);
    }
    uri
}

fn percent_encode_uri_path(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/' | b':');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

/// Parses filter chain options (`config_ChainParse` for `"mask"` under `CFG_PREFIX`).
pub fn parse_mask_option<'a, I>(options: I) -> Option<String>
where
    I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
{
    let mut resolved: Option<String> = None;
    for (key, val) in options {
        if key == MASK_VAR || key == "mask" {
            if let VlcValue::String(s) = val {
                resolved = Some(s.clone());
            }
        }
    }
    resolved
}

/// Pure-Rust representation of VLC's `alphamask` video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct AlphaMaskFilter {
    chroma_in: VlcFourcc,
    mask: Mutex<Option<Picture>>,
}

impl AlphaMaskFilter {
    /// Creates and initializes the alpha mask filter (`Create`).
    ///
    /// Returns `VlcError::Unsupported` if `chroma_in != VLC_CODEC_YUVA`.
    /// If an initial `mask_path` is provided and non-empty, attempts to load it
    /// via `loader`; mirroring upstream VLC, a load failure during `Create` leaves
    /// the filter active with no mask loaded rather than failing creation.
    pub fn create(
        chroma_in: VlcFourcc,
        mask_path: Option<&str>,
        mut loader: Option<&mut dyn MaskImageLoader>,
    ) -> VlcResult<Self> {
        if chroma_in != VLC_CODEC_YUVA {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma \"{chroma_in}\". Alphamask can only use \"YUVA\"."
            )));
        }

        let filter = Self {
            chroma_in,
            mask: Mutex::new(None),
        };

        if let Some(path) = mask_path {
            if !path.is_empty() {
                if let Some(ldr) = loader.as_deref_mut() {
                    let _ = filter.load_mask_locked(path, ldr);
                }
            }
        }

        Ok(filter)
    }

    /// Creates the filter from chain configuration options (`config_ChainParse`).
    pub fn create_from_config<'a, I>(
        chroma_in: VlcFourcc,
        options: I,
        loader: Option<&mut dyn MaskImageLoader>,
    ) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mask_opt = parse_mask_option(options);
        Self::create(chroma_in, mask_opt.as_deref(), loader)
    }

    /// Returns the input chroma validated during `create`.
    pub fn chroma_in(&self) -> VlcFourcc {
        self.chroma_in
    }

    /// Returns `true` if a mask picture is currently loaded.
    pub fn has_mask(&self) -> VlcResult<bool> {
        let guard = self
            .mask
            .lock()
            .map_err(|_| VlcError::Generic("alphamask lock poisoned".into()))?;
        Ok(guard.is_some())
    }

    /// Directly installs or clears the mask picture under `mask_lock`.
    pub fn set_mask_picture(&self, mask: Option<Picture>) -> VlcResult<()> {
        if let Some(ref pic) = mask {
            if pic.chroma != VLC_CODEC_YUVA {
                return Err(VlcError::Unsupported(format!(
                    "Mask chroma \"{}\" must be \"YUVA\".",
                    pic.chroma
                )));
            }
            if pic.plane(A_PLANE).is_none() {
                return Err(VlcError::InvalidArg(
                    "Mask picture missing YUVA alpha plane".into(),
                ));
            }
        }
        let mut guard = self
            .mask
            .lock()
            .map_err(|_| VlcError::Generic("alphamask lock poisoned".into()))?;
        *guard = mask;
        Ok(())
    }

    /// Loads a mask from `filename` using `loader` (`LoadMask`).
    ///
    /// Releases any previously loaded mask prior to loading the new one.
    pub fn load_mask(&self, filename: &str, loader: &mut dyn MaskImageLoader) -> VlcResult<()> {
        self.load_mask_locked(filename, loader)
    }

    fn load_mask_locked(
        &self,
        filename: &str,
        loader: &mut dyn MaskImageLoader,
    ) -> VlcResult<()> {
        let mut guard = self
            .mask
            .lock()
            .map_err(|_| VlcError::Generic("alphamask lock poisoned".into()))?;
        // Mirror C: release existing mask before reading the new URL.
        *guard = None;

        let url = path_to_uri(filename);
        let loaded = loader.load_mask_url(&url, VLC_CODEC_YUVA)?;
        if loaded.plane(A_PLANE).is_none() {
            return Err(VlcError::Generic(format!(
                "Error while loading mask ({filename}): missing alpha plane"
            )));
        }
        *guard = Some(loaded);
        Ok(())
    }

    /// Handles dynamic updates to `"alphamask-mask"` (`MaskCallback`).
    pub fn mask_callback(
        &self,
        var_name: &str,
        new_val: &VlcValue,
        loader: Option<&mut dyn MaskImageLoader>,
    ) -> VlcResult<()> {
        if var_name != MASK_VAR {
            return Ok(());
        }

        match new_val {
            VlcValue::String(s) if !s.is_empty() => {
                let ldr = loader.ok_or_else(|| {
                    VlcError::Generic(format!("Error while loading mask ({s}): no image loader"))
                })?;
                self.load_mask_locked(s, ldr).map_err(|e| {
                    VlcError::Generic(format!("Error while loading mask ({s}): {e}"))
                })
            }
            _ => {
                let mut guard = self
                    .mask
                    .lock()
                    .map_err(|_| VlcError::Generic("alphamask lock poisoned".into()))?;
                *guard = None;
                Ok(())
            }
        }
    }

    /// Applies the loaded mask's alpha plane onto `pic` in place (`Filter`).
    pub fn filter_in_place(&self, pic: &mut Picture) -> VlcResult<MaskApplyOutcome> {
        let guard = self
            .mask
            .lock()
            .map_err(|_| VlcError::Generic("alphamask lock poisoned".into()))?;

        let Some(ref mask_pic) = *guard else {
            return Ok(MaskApplyOutcome::NoMask);
        };

        let mask_plane = mask_pic.plane(A_PLANE).ok_or_else(|| {
            VlcError::InvalidArg("Mask picture missing alpha plane".into())
        })?;
        let pic_plane = pic.plane_mut(A_PLANE).ok_or_else(|| {
            VlcError::InvalidArg("Input picture missing alpha plane".into())
        })?;

        if mask_plane.visible_pitch != pic_plane.visible_pitch
            || mask_plane.visible_lines != pic_plane.visible_lines
        {
            return Ok(MaskApplyOutcome::SizeMismatch {
                mask_visible_pitch: mask_plane.visible_pitch,
                mask_visible_lines: mask_plane.visible_lines,
                pic_visible_pitch: pic_plane.visible_pitch,
                pic_visible_lines: pic_plane.visible_lines,
            });
        }

        pic_plane.copy_pixels_from(mask_plane)?;
        Ok(MaskApplyOutcome::Applied)
    }

    /// Filters a `Picture` by value, mirroring `picture_t *Filter(filter_t *, picture_t *)`.
    ///
    /// On size mismatch or absent mask, returns `pic` unmodified (matching C behavior).
    pub fn filter(&self, mut pic: Picture) -> VlcResult<Picture> {
        let _ = self.filter_in_place(&mut pic)?;
        Ok(pic)
    }

    /// Releases resources (`Destroy`).
    pub fn destroy(self) {
        if let Ok(mut guard) = self.mask.lock() {
            *guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockLoader {
        masks: Vec<(String, Picture)>,
        last_requested_url: Option<String>,
    }

    impl MockLoader {
        fn new() -> Self {
            Self {
                masks: Vec::new(),
                last_requested_url: None,
            }
        }
    }

    impl MaskImageLoader for MockLoader {
        fn load_mask_url(&mut self, url: &str, target_chroma: VlcFourcc) -> VlcResult<Picture> {
            self.last_requested_url = Some(url.to_owned());
            assert_eq!(target_chroma, VLC_CODEC_YUVA);
            for (k, pic) in &self.masks {
                if k == url {
                    return Ok(pic.clone());
                }
            }
            Err(VlcError::NotFound(url.to_owned()))
        }
    }

    #[test]
    fn reject_non_yuva_input_chroma() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let err = AlphaMaskFilter::create(i420, None, None).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn filter_copies_alpha_plane_with_different_pitches() {
        let filter = AlphaMaskFilter::create(VLC_CODEC_YUVA, None, None).unwrap();

        // Build a 3x2 YUVA mask where A_PLANE has pitch 4 (1 padding byte per row).
        let mut mask = Picture::new_yuva(3, 2).unwrap();
        let mask_alpha = Plane::from_pixels(
            3,
            2,
            4,
            2,
            vec![
                10, 20, 30, 0xFF, // row 0 + padding
                40, 50, 60, 0xFF, // row 1 + padding
            ],
        )
        .unwrap();
        mask.planes[A_PLANE] = mask_alpha;
        filter.set_mask_picture(Some(mask)).unwrap();

        // Input frame has 3x2 visible pixels, pitch 5, and initial alpha 255.
        let mut frame = Picture::new_yuva(3, 2).unwrap();
        frame.planes[0].pixels.fill(100);
        frame.planes[A_PLANE] = Plane::from_pixels(3, 2, 5, 2, vec![255; 10]).unwrap();

        let out = filter.filter(frame).unwrap();
        // Y plane remains untouched.
        assert_eq!(out.planes[0].pixels, vec![100; 6]);
        // Alpha visible bytes replaced, padding untouched.
        assert_eq!(
            out.planes[A_PLANE].pixels,
            vec![
                10, 20, 30, 255, 255,
                40, 50, 60, 255, 255,
            ]
        );
    }

    #[test]
    fn size_mismatch_leaves_picture_unmodified() {
        let filter = AlphaMaskFilter::create(VLC_CODEC_YUVA, None, None).unwrap();
        let mut mask = Picture::new_yuva(4, 4).unwrap();
        mask.planes[A_PLANE].pixels.fill(0);
        filter.set_mask_picture(Some(mask)).unwrap();

        let mut frame = Picture::new_yuva(2, 2).unwrap();
        frame.planes[A_PLANE].pixels.fill(200);

        let outcome = filter.filter_in_place(&mut frame).unwrap();
        assert_eq!(
            outcome,
            MaskApplyOutcome::SizeMismatch {
                mask_visible_pitch: 4,
                mask_visible_lines: 4,
                pic_visible_pitch: 2,
                pic_visible_lines: 2,
            }
        );
        assert_eq!(frame.planes[A_PLANE].pixels, vec![200; 4]);
    }

    #[test]
    fn mask_callback_loads_updates_and_clears_mask() {
        let mut loader = MockLoader::new();
        let mut mask = Picture::new_yuva(2, 2).unwrap();
        mask.planes[A_PLANE].pixels = vec![1, 2, 3, 4];
        let expected_uri = path_to_uri(r"C:\masks\my mask.png");
        assert_eq!(expected_uri, "file:///C:/masks/my%20mask.png");
        loader.masks.push((expected_uri, mask));

        let filter = AlphaMaskFilter::create(VLC_CODEC_YUVA, None, None).unwrap();
        assert!(!filter.has_mask().unwrap());

        // Set valid mask via callback.
        filter
            .mask_callback(
                MASK_VAR,
                &VlcValue::String(r"C:\masks\my mask.png".into()),
                Some(&mut loader),
            )
            .unwrap();
        assert!(filter.has_mask().unwrap());

        // Invalid path clears the old mask and returns an error.
        let err = filter
            .mask_callback(
                MASK_VAR,
                &VlcValue::String("/nonexistent/mask.png".into()),
                Some(&mut loader),
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!filter.has_mask().unwrap());

        // Re-load then clear with empty string.
        filter
            .mask_callback(
                MASK_VAR,
                &VlcValue::String(r"C:\masks\my mask.png".into()),
                Some(&mut loader),
            )
            .unwrap();
        assert!(filter.has_mask().unwrap());

        filter
            .mask_callback(MASK_VAR, &VlcValue::String(String::new()), None)
            .unwrap();
        assert!(!filter.has_mask().unwrap());
    }
}
