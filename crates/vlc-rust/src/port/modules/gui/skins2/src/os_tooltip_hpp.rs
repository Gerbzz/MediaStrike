//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_tooltip.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/os_tooltip.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (within the `videolan/vlc` tree, LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Defines the abstract `OSTooltip` interface (`OsTooltip` trait in Rust) for
//! OS-specific skins2 tooltip windows, along with its `SkinObject` base state
//! and `OsGraphics` backing surface descriptor.

use crate::prelude::*;

/// Pure-Rust representation of `SkinObject` from `modules/gui/skins2/src/skin_common.hpp`.
///
/// Associates a skins2 UI object with its owning VLC interface instance (`intf_thread_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SkinObject {
    intf_id: usize,
}

impl SkinObject {
    /// Creates a new `SkinObject` bound to an interface identifier (`pIntf`).
    pub const fn new(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Returns the associated interface identifier (mirrors `SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }
}

/// Pure-Rust surface descriptor mirroring the forward-declared `OSGraphics`
/// passed to `OSTooltip::show(int left, int top, OSGraphics &rText)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsGraphics {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl OsGraphics {
    /// Allocates a transparent (`0x0000_0000`) graphics buffer of `width` x `height`.
    ///
    /// Returns [`VlcError::InvalidArg`] if either dimension is negative or if the
    /// pixel count overflows `usize`.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let len = Self::checked_pixel_len(width, height)?;
        Ok(Self {
            width,
            height,
            pixels: vec![0; len],
        })
    }

    /// Wraps an existing ARGB pixel buffer after validating dimensions and length.
    pub fn with_pixels(width: i32, height: i32, pixels: Vec<u32>) -> VlcResult<Self> {
        let expected = Self::checked_pixel_len(width, height)?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {}x{} ({expected})",
                pixels.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    fn checked_pixel_len(width: i32, height: i32) -> VlcResult<usize> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be non-negative, got {width}x{height}"
            )));
        }
        let w = usize::try_from(width)
            .map_err(|_| VlcError::InvalidArg("width out of range".to_string()))?;
        let h = usize::try_from(height)
            .map_err(|_| VlcError::InvalidArg("height out of range".to_string()))?;
        w.checked_mul(h)
            .ok_or_else(|| VlcError::InvalidArg("graphics buffer size overflow".to_string()))
    }

    /// Returns the surface width in pixels.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the surface height in pixels.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns `(width, height)` in pixels.
    pub const fn dimensions(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Returns the underlying ARGB pixel slice.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// Clears all pixels in the graphics surface to `0` (transparent black).
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }
}

/// Base interface for OS-specific tooltip windows.
///
/// Mirrors `class OSTooltip : public SkinObject` in `os_tooltip.hpp`:
/// - `show(int left, int top, OSGraphics &rText)`
/// - `hide()`
pub trait OsTooltip {
    /// Returns the underlying `SkinObject` interface binding.
    fn skin_object(&self) -> &SkinObject;

    /// Displays the tooltip at screen coordinates `(left, top)` using `text` graphics.
    fn show(&mut self, left: i32, top: i32, text: &OsGraphics);

    /// Hides the tooltip window if currently displayed.
    fn hide(&mut self);
}

/// Safe in-memory tooltip window state implementing [`OsTooltip`].
///
/// Tracks visibility, placement coordinates, and the last rendered tooltip surface
/// without requiring platform GUI handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsTooltipWindow {
    skin: SkinObject,
    visible: bool,
    left: i32,
    top: i32,
    last_width: i32,
    last_height: i32,
    last_pixels: Vec<u32>,
}

impl OsTooltipWindow {
    /// Protected constructor equivalent: `OSTooltip(intf_thread_t *pIntf) : SkinObject(pIntf)`.
    pub fn new(intf_id: usize) -> Self {
        Self {
            skin: SkinObject::new(intf_id),
            visible: false,
            left: 0,
            top: 0,
            last_width: 0,
            last_height: 0,
            last_pixels: Vec::new(),
        }
    }

    /// Returns `true` when the tooltip is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the current `(left, top)` screen coordinates of the tooltip.
    pub const fn position(&self) -> (i32, i32) {
        (self.left, self.top)
    }

    /// Returns the `(width, height)` of the most recently displayed tooltip surface.
    pub const fn surface_dimensions(&self) -> (i32, i32) {
        (self.last_width, self.last_height)
    }

    /// Returns the pixel snapshot of the most recently displayed tooltip surface.
    pub fn surface_pixels(&self) -> &[u32] {
        &self.last_pixels
    }
}

impl OsTooltip for OsTooltipWindow {
    fn skin_object(&self) -> &SkinObject {
        &self.skin
    }

    fn show(&mut self, left: i32, top: i32, text: &OsGraphics) {
        self.left = left;
        self.top = top;
        self.last_width = text.width();
        self.last_height = text.height();
        self.last_pixels.clear();
        self.last_pixels.extend_from_slice(text.pixels());
        self.visible = true;
    }

    fn hide(&mut self) {
        self.visible = false;
    }
}

impl Drop for OsTooltipWindow {
    /// Mirrors `virtual ~OSTooltip()` cleanup on destruction.
    fn drop(&mut self) {
        self.hide();
        self.last_pixels.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_and_hide_transitions_preserve_coordinates_and_pixels() {
        let mut tooltip = OsTooltipWindow::new(42);
        assert_eq!(tooltip.skin_object().intf_id(), 42);
        assert!(!tooltip.is_visible());

        let gfx = OsGraphics::with_pixels(2, 2, vec![0xFF11_2233, 0xFF44_5566, 0xFF77_8899, 0xFFAA_BBCC])
            .expect("valid 2x2 graphics buffer");

        tooltip.show(120, 240, &gfx);
        assert!(tooltip.is_visible());
        assert_eq!(tooltip.position(), (120, 240));
        assert_eq!(tooltip.surface_dimensions(), (2, 2));
        assert_eq!(tooltip.surface_pixels(), gfx.pixels());

        tooltip.hide();
        assert!(!tooltip.is_visible());
        assert_eq!(tooltip.position(), (120, 240));
    }

    #[test]
    fn graphics_validation_rejects_negative_and_mismatched_buffers() {
        assert!(matches!(OsGraphics::new(-1, 10), Err(VlcError::InvalidArg(_))));
        assert!(matches!(OsGraphics::new(10, -2), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            OsGraphics::with_pixels(2, 2, vec![1, 2, 3]),
            Err(VlcError::InvalidArg(_))
        ));

        let mut empty = OsGraphics::new(0, 0).expect("0x0 graphics is valid");
        assert_eq!(empty.dimensions(), (0, 0));
        assert!(empty.pixels().is_empty());
        empty.clear();
    }

    #[test]
    fn trait_dispatch_works_polymorphically() {
        let mut window = OsTooltipWindow::new(7);
        let gfx = OsGraphics::new(3, 1).expect("valid 3x1 graphics");

        {
            let iface: &mut dyn OsTooltip = &mut window;
            assert_eq!(iface.skin_object().intf_id(), 7);
            iface.show(-15, 80, &gfx);
            assert_eq!(gfx.pixels(), &[0, 0, 0]);
        }

        assert!(window.is_visible());
        assert_eq!(window.position(), (-15, 80));

        let iface: &mut dyn OsTooltip = &mut window;
        iface.hide();
        assert!(!window.is_visible());
    }
}
