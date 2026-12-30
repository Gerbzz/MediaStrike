//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_bitmap.cpp`
//! (and interface contracts from `modules/gui/skins2/src/generic_bitmap.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003-2004 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (project-wide LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::cell::{OnceCell, RefCell};

use crate::prelude::*;

/// Number of bytes per pixel in skins2 bitmaps (B, G, R, A order).
pub const SKINS_BITMAP_BPP: usize = 4;

/// Severity level for skins2 diagnostic messages (`msg_Warn`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinLogLevel {
    Warn,
    Err,
}

/// Diagnostic message emitted by a skins2 bitmap object.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinLogEntry {
    pub level: SkinLogLevel,
    pub message: String,
}

/// OS-specific graphics surface abstraction (`OSGraphics` in `os_graphics.hpp`).
pub trait OsGraphics {
    /// Width of the graphics surface in pixels.
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels.
    fn height(&self) -> i32;

    /// Render a region of `bitmap` onto this graphics surface.
    ///
    /// Mirrors `OSGraphics::drawBitmap(const GenericBitmap&, int xSrc=0, int ySrc=0,
    /// int xDest=0, int yDest=0, int width=-1, int height=-1, bool blend=false)`.
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );
}

/// Abstract factory for instantiating OS-specific graphics objects (`OSFactory`).
pub trait OsFactory {
    /// Instantiate an `OsGraphics` surface of `width` x `height` pixels.
    fn create_os_graphics(&self, width: i32, height: i32) -> Box<dyn OsGraphics>;
}

/// Generic interface for skins2 bitmaps (`GenericBitmap` in `generic_bitmap.hpp`).
///
/// Each pixel in `data()` is stored in 4 bytes in `B, G, R, A` order.
pub trait GenericBitmap {
    /// Width of the bitmap in pixels (`Box::getWidth`).
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels (`Box::getHeight`).
    fn height(&self) -> i32;

    /// Linear buffer containing image data (`B, G, R, A` per pixel).
    fn data(&self) -> &[u8];

    /// Number of frames in the bitmap (`getNbFrames`).
    fn nb_frames(&self) -> i32;

    /// Number of frames per second for animated bitmaps (`getFrameRate`).
    fn frame_rate(&self) -> i32;

    /// Number of animation loops for animated bitmaps (`getNbLoops`).
    fn nb_loops(&self) -> i32;

    /// Return a lazily created and cached `OsGraphics` copy of this bitmap (`getGraphics`).
    fn graphics(&self, factory: &dyn OsFactory) -> Option<&dyn OsGraphics>;
}

/// Shared base state for `GenericBitmap` implementations.
///
/// Holds animation metadata (`nb_frames`, `frame_rate`, `nb_loops`), the lazily
/// initialized `OsGraphics` cache, and recorded diagnostic messages.
pub struct GenericBitmapBase {
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    graphics: OnceCell<Box<dyn OsGraphics>>,
    logs: RefCell<Vec<SkinLogEntry>>,
}

impl GenericBitmapBase {
    /// Construct base metadata matching `GenericBitmap::GenericBitmap(pIntf, nbFrames, fps, nbLoops)`.
    pub fn new(nb_frames: i32, fps: i32, nb_loops: i32) -> Self {
        Self {
            nb_frames,
            frame_rate: fps,
            nb_loops,
            graphics: OnceCell::new(),
            logs: RefCell::new(Vec::new()),
        }
    }

    pub fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    pub fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    pub fn nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Record a warning diagnostic (`msg_Warn`).
    pub fn warn(&self, message: impl Into<String>) {
        self.logs.borrow_mut().push(SkinLogEntry {
            level: SkinLogLevel::Warn,
            message: message.into(),
        });
    }

    /// Record an error diagnostic (`msg_Err`).
    pub fn err(&self, message: impl Into<String>) {
        self.logs.borrow_mut().push(SkinLogEntry {
            level: SkinLogLevel::Err,
            message: message.into(),
        });
    }

    /// Snapshot all recorded diagnostics.
    pub fn logs(&self) -> Vec<SkinLogEntry> {
        self.logs.borrow().clone()
    }

    /// Clear recorded diagnostics.
    pub fn clear_logs(&self) {
        self.logs.borrow_mut().clear();
    }

    /// Port of `const OSGraphics *GenericBitmap::getGraphics() const`.
    ///
    /// Returns the cached `OsGraphics` if already created; otherwise creates one
    /// via `factory` when `width > 0 && height > 0`, draws `bitmap` onto it at
    /// `(0, 0)`, caches it, and returns a reference.
    pub fn get_graphics(
        &self,
        bitmap: &dyn GenericBitmap,
        factory: &dyn OsFactory,
    ) -> Option<&dyn OsGraphics> {
        if let Some(existing) = self.graphics.get() {
            return Some(existing.as_ref());
        }

        let width = bitmap.width();
        let height = bitmap.height();
        if width > 0 && height > 0 {
            let mut created = factory.create_os_graphics(width, height);
            created.draw_bitmap(bitmap, 0, 0, 0, 0, -1, -1, false);
            let _ = self.graphics.set(created);
            return self.graphics.get().map(|g| g.as_ref());
        }

        self.err("failed to create a graphics, please report");
        None
    }
}

/// Basic in-memory BGRA bitmap implementation (`BitmapImpl` in `generic_bitmap.cpp`).
pub struct BitmapImpl {
    base: GenericBitmapBase,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl BitmapImpl {
    /// Create an empty, zero-initialized bitmap (`nbFrames = 1, fps = 0, nbLoops = 0`).
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        Self::with_animation(width, height, 1, 0, 0)
    }

    /// Port of `BitmapImpl::BitmapImpl(pIntf, width, height, nbFrames, fps, nbLoops)`.
    ///
    /// Validates non-negative dimensions and performs checked `u32` multiplication
    /// (`width * height * 4`), returning `VlcError::NoMem` on overflow or allocation
    /// failure (equivalent to throwing `std::bad_alloc` upstream).
    pub fn with_animation(
        width: i32,
        height: i32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        let w = u32::try_from(width)
            .map_err(|_| VlcError::InvalidArg("bitmap width must be non-negative".into()))?;
        let h = u32::try_from(height)
            .map_err(|_| VlcError::InvalidArg("bitmap height must be non-negative".into()))?;

        let pixels = w.checked_mul(h).ok_or(VlcError::NoMem)?;
        let byte_size = pixels
            .checked_mul(SKINS_BITMAP_BPP as u32)
            .ok_or(VlcError::NoMem)?;
        let alloc_len = usize::try_from(byte_size).map_err(|_| VlcError::NoMem)?;

        let mut data = Vec::new();
        data.try_reserve_exact(alloc_len)
            .map_err(|_| VlcError::NoMem)?;
        data.resize(alloc_len, 0);

        Ok(Self {
            base: GenericBitmapBase::new(nb_frames, fps, nb_loops),
            width,
            height,
            data,
        })
    }

    /// Mutable access to the underlying `B, G, R, A` pixel buffer.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Access recorded diagnostics (`msg_Warn` / `msg_Err`).
    pub fn logs(&self) -> Vec<SkinLogEntry> {
        self.base.logs()
    }

    /// Clear recorded diagnostics.
    pub fn clear_logs(&self) {
        self.base.clear_logs();
    }

    /// Copy a rectangular region from `source` onto this bitmap.
    ///
    /// Port of `BitmapImpl::drawBitmap(rSource, xSrc, ySrc, xDest, yDest, width, height)`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        source: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) -> bool {
        let src_width = source.width();
        let src_height = source.height();

        if width < 0
            || height < 0
            || x_src < 0
            || y_src < 0
            || src_width < 0
            || src_height < 0
            || x_src.checked_add(width).map_or(true, |end| end > src_width)
            || y_src.checked_add(height).map_or(true, |end| end > src_height)
        {
            self.base
                .warn("drawBitmap: source rect too small, ignoring");
            return false;
        }

        if x_dest < 0
            || y_dest < 0
            || x_dest.checked_add(width).map_or(true, |end| end > self.width)
            || y_dest.checked_add(height).map_or(true, |end| end > self.height)
        {
            self.base.warn("drawBitmap: dest rect too small, ignoring");
            return false;
        }

        if width == 0 || height == 0 {
            return true;
        }

        let src_data = source.data();
        let row_bytes = (width as usize) * SKINS_BITMAP_BPP;
        let src_stride = (src_width as usize) * SKINS_BITMAP_BPP;
        let dest_stride = (self.width as usize) * SKINS_BITMAP_BPP;

        let min_src_len = ((y_src + height - 1) as usize)
            .saturating_mul(src_stride)
            .saturating_add(((x_src + width) as usize).saturating_mul(SKINS_BITMAP_BPP));
        if src_data.len() < min_src_len {
            self.base
                .warn("drawBitmap: source rect too small, ignoring");
            return false;
        }

        let min_dest_len = ((y_dest + height - 1) as usize)
            .saturating_mul(dest_stride)
            .saturating_add(((x_dest + width) as usize).saturating_mul(SKINS_BITMAP_BPP));
        if self.data.len() < min_dest_len {
            self.base.warn("drawBitmap: dest rect too small, ignoring");
            return false;
        }

        let mut src_offset = (y_src as usize) * src_stride + (x_src as usize) * SKINS_BITMAP_BPP;
        let mut dest_offset =
            (y_dest as usize) * dest_stride + (x_dest as usize) * SKINS_BITMAP_BPP;

        for _ in 0..height {
            self.data[dest_offset..dest_offset + row_bytes]
                .copy_from_slice(&src_data[src_offset..src_offset + row_bytes]);
            src_offset += src_stride;
            dest_offset += dest_stride;
        }

        true
    }
}

impl GenericBitmap for BitmapImpl {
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
        self.base.nb_frames()
    }

    fn frame_rate(&self) -> i32 {
        self.base.frame_rate()
    }

    fn nb_loops(&self) -> i32 {
        self.base.nb_loops()
    }

    fn graphics(&self, factory: &dyn OsFactory) -> Option<&dyn OsGraphics> {
        self.base.get_graphics(self, factory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockOsGraphics {
        w: i32,
        h: i32,
        draw_count: Rc<Cell<usize>>,
    }

    impl OsGraphics for MockOsGraphics {
        fn width(&self) -> i32 {
            self.w
        }

        fn height(&self) -> i32 {
            self.h
        }

        fn draw_bitmap(
            &mut self,
            bitmap: &dyn GenericBitmap,
            x_src: i32,
            y_src: i32,
            x_dest: i32,
            y_dest: i32,
            width: i32,
            height: i32,
            blend: bool,
        ) {
            assert_eq!((x_src, y_src, x_dest, y_dest, width, height, blend), (0, 0, 0, 0, -1, -1, false));
            assert_eq!(bitmap.width(), self.w);
            assert_eq!(bitmap.height(), self.h);
            self.draw_count.set(self.draw_count.get() + 1);
        }
    }

    struct MockOsFactory {
        created_count: Rc<Cell<usize>>,
        draw_count: Rc<Cell<usize>>,
    }

    impl OsFactory for MockOsFactory {
        fn create_os_graphics(&self, width: i32, height: i32) -> Box<dyn OsGraphics> {
            self.created_count.set(self.created_count.get() + 1);
            Box::new(MockOsGraphics {
                w: width,
                h: height,
                draw_count: Rc::clone(&self.draw_count),
            })
        }
    }

    fn set_pixel(bmp: &mut BitmapImpl, x: i32, y: i32, bgra: [u8; 4]) {
        let w = bmp.width() as usize;
        let idx = (y as usize * w + x as usize) * SKINS_BITMAP_BPP;
        bmp.data_mut()[idx..idx + 4].copy_from_slice(&bgra);
    }

    fn get_pixel(bmp: &BitmapImpl, x: i32, y: i32) -> [u8; 4] {
        let w = bmp.width() as usize;
        let idx = (y as usize * w + x as usize) * SKINS_BITMAP_BPP;
        let d = bmp.data();
        [d[idx], d[idx + 1], d[idx + 2], d[idx + 3]]
    }

    #[test]
    fn allocation_zero_initializes_and_checks_overflow() {
        let bmp = BitmapImpl::with_animation(4, 3, 6, 24, 2).expect("valid 4x3 bitmap");
        assert_eq!(bmp.width(), 4);
        assert_eq!(bmp.height(), 3);
        assert_eq!(bmp.nb_frames(), 6);
        assert_eq!(bmp.frame_rate(), 24);
        assert_eq!(bmp.nb_loops(), 2);
        assert_eq!(bmp.data().len(), 4 * 3 * 4);
        assert!(bmp.data().iter().all(|&b| b == 0));

        assert!(matches!(BitmapImpl::new(-1, 4), Err(VlcError::InvalidArg(_))));
        assert!(matches!(BitmapImpl::new(4, -2), Err(VlcError::InvalidArg(_))));
        assert_eq!(BitmapImpl::new(65_536, 65_536).err(), Some(VlcError::NoMem));
        assert_eq!(BitmapImpl::new(32_768, 32_768).err(), Some(VlcError::NoMem));
    }

    #[test]
    fn draw_bitmap_copies_subrect_accurately() {
        let mut src = BitmapImpl::new(4, 4).expect("src");
        for y in 0..4 {
            for x in 0..4 {
                set_pixel(&mut src, x, y, [x as u8, y as u8, (x + y) as u8, 255]);
            }
        }

        let mut dest = BitmapImpl::new(5, 4).expect("dest");
        assert!(dest.draw_bitmap(&src, 1, 1, 2, 1, 2, 2));

        assert_eq!(get_pixel(&dest, 2, 1), [1, 1, 2, 255]);
        assert_eq!(get_pixel(&dest, 3, 1), [2, 1, 3, 255]);
        assert_eq!(get_pixel(&dest, 2, 2), [1, 2, 3, 255]);
        assert_eq!(get_pixel(&dest, 3, 2), [2, 2, 4, 255]);
        // Untouched neighbor pixel remains zeroed.
        assert_eq!(get_pixel(&dest, 1, 1), [0, 0, 0, 0]);
        assert!(dest.logs().is_empty());
    }

    #[test]
    fn draw_bitmap_rejects_out_of_bounds_and_logs_warnings() {
        let src = BitmapImpl::new(3, 3).expect("src");
        let mut dest = BitmapImpl::new(4, 4).expect("dest");

        assert!(!dest.draw_bitmap(&src, -1, 0, 0, 0, 2, 2));
        assert!(!dest.draw_bitmap(&src, 2, 0, 0, 0, 2, 2));
        assert!(!dest.draw_bitmap(&src, 0, 0, 0, 0, -1, 2));
        assert!(!dest.draw_bitmap(&src, 0, 0, 3, 0, 2, 2));
        assert!(!dest.draw_bitmap(&src, 0, 0, 0, i32::MAX, 2, 2));

        let logs = dest.logs();
        assert_eq!(logs.len(), 5);
        assert_eq!(
            logs[0],
            SkinLogEntry {
                level: SkinLogLevel::Warn,
                message: "drawBitmap: source rect too small, ignoring".into(),
            }
        );
        assert_eq!(
            logs[3],
            SkinLogEntry {
                level: SkinLogLevel::Warn,
                message: "drawBitmap: dest rect too small, ignoring".into(),
            }
        );
    }

    #[test]
    fn get_graphics_caches_surface_and_rejects_zero_dimensions() {
        let created_count = Rc::new(Cell::new(0));
        let draw_count = Rc::new(Cell::new(0));
        let factory = MockOsFactory {
            created_count: Rc::clone(&created_count),
            draw_count: Rc::clone(&draw_count),
        };

        let bmp = BitmapImpl::new(8, 6).expect("8x6 bitmap");
        let g1 = bmp.graphics(&factory).expect("graphics created");
        assert_eq!(g1.width(), 8);
        assert_eq!(g1.height(), 6);
        let g2 = bmp.graphics(&factory).expect("graphics cached");
        assert_eq!(g2.width(), 8);
        assert_eq!(created_count.get(), 1);
        assert_eq!(draw_count.get(), 1);

        let empty = BitmapImpl::new(0, 6).expect("0x6 bitmap");
        assert!(empty.graphics(&factory).is_none());
        assert_eq!(created_count.get(), 1);
        assert_eq!(draw_count.get(), 1);
        assert_eq!(
            empty.logs(),
            vec![SkinLogEntry {
                level: SkinLogLevel::Err,
                message: "failed to create a graphics, please report".into(),
            }]
        );
    }
}
