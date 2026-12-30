//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_font.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/generic_font.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel `max_width` value meaning no truncation is applied
/// (mirrors the C++ default argument `int maxWidth = -1` in `GenericFont::drawString`).
pub const UNBOUNDED_WIDTH: i32 = -1;

/// Ellipsis appended when rendering text truncated to `max_width`.
pub const TRUNCATION_ELLIPSIS: &str = "...";

/// Pure-Rust representation of the `SkinObject` base state (`skin_common.hpp`)
/// inherited by `GenericFont`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinObject {
    intf_id: usize,
}

impl SkinObject {
    /// Construct a `SkinObject` bound to an opaque interface identifier (`pIntf`).
    pub const fn new(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }
}

/// Pure-Rust Unicode code-point string mirroring skins2 `UString` passed to
/// `GenericFont::drawString(const UString &rString, ...)`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct UString {
    codepoints: Vec<u32>,
}

impl UString {
    /// Create an empty `UString`.
    pub const fn new() -> Self {
        Self {
            codepoints: Vec::new(),
        }
    }

    /// Create a `UString` from a UTF-8 string slice.
    pub fn from_utf8(s: &str) -> Self {
        Self {
            codepoints: s.chars().map(|c| c as u32).collect(),
        }
    }

    /// Create a `UString` from a slice of Unicode scalar/code-point values.
    pub fn from_codepoints(codepoints: &[u32]) -> Self {
        Self {
            codepoints: codepoints.to_vec(),
        }
    }

    /// Return the underlying code-point slice (`u_str()`).
    pub fn as_codepoints(&self) -> &[u32] {
        &self.codepoints
    }

    /// Return the number of code points (`length()` / `size()`).
    pub fn len(&self) -> usize {
        self.codepoints.len()
    }

    /// Return `true` if the string is empty.
    pub fn is_empty(&self) -> bool {
        self.codepoints.is_empty()
    }

    /// Convert code points back to a UTF-8 `String`, substituting `U+FFFD` for
    /// any invalid Unicode scalar values.
    pub fn to_string_lossy(&self) -> String {
        self.codepoints
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }
}

impl From<&str> for UString {
    fn from(s: &str) -> Self {
        Self::from_utf8(s)
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}

/// Interface for bitmaps produced by [`GenericFont::draw_string`].
///
/// Pixel buffers are linear arrays with 4 bytes per pixel in `B, G, R, A` order.
pub trait GenericBitmap {
    /// Width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Linear pixel buffer in `B, G, R, A` byte order.
    fn data(&self) -> &[u8];

    /// Number of frames in the bitmap.
    fn nb_frames(&self) -> i32 {
        1
    }

    /// Frame rate (frames per second) for animated bitmaps.
    fn frame_rate(&self) -> i32 {
        0
    }

    /// Number of loops for animated bitmaps.
    fn nb_loops(&self) -> i32 {
        0
    }
}

/// Owned BGRA bitmap buffer implementing [`GenericBitmap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Allocate a zero-initialized BGRA bitmap of `width` by `height` pixels.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let expected_len = Self::checked_byte_len(width, height)?;
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data: vec![0; expected_len],
        })
    }

    /// Wrap an existing BGRA pixel buffer, validating dimensions and byte length.
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        let expected_len = Self::checked_byte_len(width, height)?;
        if data.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "BGRA buffer length {} does not match {}x{}x4 ({})",
                data.len(),
                width,
                height,
                expected_len
            )));
        }
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data,
        })
    }

    /// Mutable access to the underlying `B, G, R, A` pixel buffer.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    fn checked_byte_len(width: i32, height: i32) -> VlcResult<usize> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative bitmap dimensions: {width}x{height}"
            )));
        }
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(VlcError::NoMem)
    }
}

impl GenericBitmap for BitmapBuffer {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> &[u8] {
        &self.data
    }

    fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    fn nb_loops(&self) -> i32 {
        self.nb_loops
    }
}

/// Base trait for fonts (`class GenericFont: public SkinObject`).
pub trait GenericFont {
    /// Initialize the font (`virtual bool init() = 0`).
    fn init(&mut self) -> bool;

    /// Render a string on a newly allocated bitmap (`drawString`).
    ///
    /// If `max_width != UNBOUNDED_WIDTH` (`-1`), the text is truncated with
    /// [`TRUNCATION_ELLIPSIS`] (`"..."`). Ownership of the returned bitmap is
    /// transferred to the caller (`"The Bitmap is _not_ owned by this object"`).
    fn draw_string(
        &self,
        text: &UString,
        color: u32,
        max_width: i32,
    ) -> Option<Box<dyn GenericBitmap>>;

    /// Convenience wrapper mirroring the C++ default parameter `maxWidth = -1`.
    fn draw_string_unbounded(
        &self,
        text: &UString,
        color: u32,
    ) -> Option<Box<dyn GenericBitmap>> {
        self.draw_string(text, color, UNBOUNDED_WIDTH)
    }

    /// Get the font size (`virtual int getSize() const = 0`).
    fn get_size(&self) -> i32;
}

/// Reference-counted font handle (`typedef CountedPtr<GenericFont> GenericFontPtr`).
pub type GenericFontPtr = Arc<dyn GenericFont>;

/// Truncate `text` with `"..."` when `max_width != UNBOUNDED_WIDTH` and
/// `measure_width(text)` exceeds `max_width`.
pub fn truncate_with_ellipsis<F>(
    text: &UString,
    max_width: i32,
    mut measure_width: F,
) -> UString
where
    F: FnMut(&[u32]) -> i32,
{
    if max_width == UNBOUNDED_WIDTH || max_width < 0 {
        return text.clone();
    }

    let cps = text.as_codepoints();
    if measure_width(cps) <= max_width {
        return text.clone();
    }

    let ellipsis: [u32; 3] = ['.' as u32, '.' as u32, '.' as u32];
    let mut candidate = Vec::with_capacity(cps.len() + ellipsis.len());

    let mut lo = 0usize;
    let mut hi = cps.len();
    let mut best = None;
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        candidate.clear();
        candidate.extend_from_slice(&cps[..mid]);
        candidate.extend_from_slice(&ellipsis);
        if measure_width(&candidate) <= max_width {
            best = Some(mid);
            lo = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            hi = mid - 1;
        }
    }

    match best {
        Some(prefix_len) => {
            candidate.clear();
            candidate.extend_from_slice(&cps[..prefix_len]);
            candidate.extend_from_slice(&ellipsis);
            UString::from_codepoints(&candidate)
        }
        None => UString::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedTestFont {
        base: SkinObject,
        size: i32,
        glyph_width: i32,
        initialized: bool,
    }

    impl FixedTestFont {
        fn new(intf_id: usize, size: i32, glyph_width: i32) -> Self {
            Self {
                base: SkinObject::new(intf_id),
                size,
                glyph_width,
                initialized: false,
            }
        }
    }

    impl GenericFont for FixedTestFont {
        fn init(&mut self) -> bool {
            self.initialized = self.size > 0 && self.glyph_width > 0;
            self.initialized
        }

        fn draw_string(
            &self,
            text: &UString,
            color: u32,
            max_width: i32,
        ) -> Option<Box<dyn GenericBitmap>> {
            if !self.initialized {
                return None;
            }
            let rendered = truncate_with_ellipsis(text, max_width, |cps| {
                (cps.len() as i32).saturating_mul(self.glyph_width)
            });
            let width = (rendered.len() as i32).saturating_mul(self.glyph_width);
            let height = self.size;
            let mut buf = BitmapBuffer::new(width, height).ok()?;
            let bgra = [
                (color & 0xFF) as u8,
                ((color >> 8) & 0xFF) as u8,
                ((color >> 16) & 0xFF) as u8,
                ((color >> 24) & 0xFF) as u8,
            ];
            for px in buf.data_mut().chunks_exact_mut(4) {
                px.copy_from_slice(&bgra);
            }
            Some(Box::new(buf))
        }

        fn get_size(&self) -> i32 {
            self.size
        }
    }

    #[test]
    fn font_init_and_unbounded_draw() {
        let mut font = FixedTestFont::new(42, 12, 8);
        assert_eq!(font.base.intf_id(), 42);
        assert!(font.draw_string_unbounded(&UString::from("Hi"), 0xFF11_2233).is_none());

        assert!(font.init());
        assert_eq!(font.get_size(), 12);

        let bmp = font
            .draw_string_unbounded(&UString::from("Hi"), 0xFF11_2233)
            .expect("initialized font should render");
        assert_eq!(bmp.width(), 16);
        assert_eq!(bmp.height(), 12);
        assert_eq!(bmp.data().len(), 16 * 12 * 4);
        assert_eq!(&bmp.data()[0..4], &[0x33, 0x22, 0x11, 0xFF]);
    }

    #[test]
    fn truncate_with_ellipsis_respects_max_width() {
        let text = UString::from("MediaStrike");
        let measure = |cps: &[u32]| (cps.len() as i32) * 10;

        assert_eq!(
            truncate_with_ellipsis(&text, UNBOUNDED_WIDTH, measure).to_string(),
            "MediaStrike"
        );
        assert_eq!(
            truncate_with_ellipsis(&text, 110, measure).to_string(),
            "MediaStrike"
        );
        assert_eq!(
            truncate_with_ellipsis(&text, 80, measure).to_string(),
            "Media..."
        );
        assert_eq!(
            truncate_with_ellipsis(&text, 30, measure).to_string(),
            "..."
        );
        assert!(truncate_with_ellipsis(&text, 20, measure).is_empty());
    }

    #[test]
    fn generic_font_ptr_shares_ownership_and_validates_bitmap() {
        let mut font = FixedTestFont::new(1, 14, 6);
        assert!(font.init());
        let ptr: GenericFontPtr = Arc::new(font);
        let ptr2 = Arc::clone(&ptr);
        assert_eq!(ptr2.get_size(), 14);
        assert_eq!(Arc::strong_count(&ptr), 2);

        assert!(matches!(
            BitmapBuffer::new(-1, 10),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            BitmapBuffer::from_bgra(2, 2, vec![0; 4]),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
