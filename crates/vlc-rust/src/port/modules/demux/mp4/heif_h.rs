//! Pure-Rust port of `videolan/vlc` header `modules/demux/mp4/heif.h`
//! (ISO/IEC 23008-12 HEIF still picture demuxer).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/mp4/heif.h`
//! - Copyright (C) 2018 Videolabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Default display duration (in seconds) for still HEIF pictures
/// (`HEIF_DEFAULT_DURATION` from `modules/demux/mp4/heif.h`).
pub const HEIF_DEFAULT_DURATION: f64 = 10.0;

/// Default display duration in VLC ticks (`VLC_TICK_FROM_SEC(HEIF_DEFAULT_DURATION)`).
pub const HEIF_DEFAULT_DURATION_TICK: VlcTick = vlc_tick_from_sec(10);

/// Upstream symbol name of the HEIF demuxer open callback (`OpenHEIF`).
pub const OPEN_HEIF_SYMBOL: &str = "OpenHEIF";

/// Upstream symbol name of the HEIF demuxer close callback (`CloseHEIF`).
pub const CLOSE_HEIF_SYMBOL: &str = "CloseHEIF";

/// Function pointer type mirroring `int OpenHEIF( vlc_object_t * );`.
pub type OpenHeifFn<T> = fn(&mut T) -> VlcResult<()>;

/// Function pointer type mirroring `void CloseHEIF( vlc_object_t * );`.
pub type CloseHeifFn<T> = fn(&mut T);

/// Trait implemented by HEIF demuxer module providers matching `OpenHEIF` and `CloseHEIF`.
pub trait HeifDemuxEntry {
    /// Target VLC object / demuxer state passed to `OpenHEIF` and `CloseHEIF`.
    type Object;

    /// Opens and initializes the HEIF still picture demuxer (`OpenHEIF`).
    fn open_heif(obj: &mut Self::Object) -> VlcResult<()>;

    /// Closes and releases resources held by the HEIF demuxer (`CloseHEIF`).
    fn close_heif(obj: &mut Self::Object);
}

/// Invokes [`HeifDemuxEntry::open_heif`] on `obj`, mirroring `OpenHEIF`.
pub fn open_heif<H: HeifDemuxEntry>(obj: &mut H::Object) -> VlcResult<()> {
    H::open_heif(obj)
}

/// Invokes [`HeifDemuxEntry::close_heif`] on `obj`, mirroring `CloseHEIF`.
pub fn close_heif<H: HeifDemuxEntry>(obj: &mut H::Object) {
    H::close_heif(obj);
}

/// Callback pair binding `OpenHEIF` and `CloseHEIF` entry points for a demuxer object type `T`.
pub struct HeifCallbacks<T> {
    pub open: OpenHeifFn<T>,
    pub close: CloseHeifFn<T>,
}

impl<T> HeifCallbacks<T> {
    /// Creates a new [`HeifCallbacks`] binding `open` (`OpenHEIF`) and `close` (`CloseHEIF`).
    pub const fn new(open: OpenHeifFn<T>, close: CloseHeifFn<T>) -> Self {
        Self { open, close }
    }

    /// Invokes the bound `OpenHEIF` callback on `obj`.
    pub fn open(&self, obj: &mut T) -> VlcResult<()> {
        (self.open)(obj)
    }

    /// Invokes the bound `CloseHEIF` callback on `obj`.
    pub fn close(&self, obj: &mut T) {
        (self.close)(obj);
    }
}

impl<T> Clone for HeifCallbacks<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for HeifCallbacks<T> {}

impl<T> fmt::Debug for HeifCallbacks<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeifCallbacks")
            .field("open_symbol", &OPEN_HEIF_SYMBOL)
            .field("close_symbol", &CLOSE_HEIF_SYMBOL)
            .finish()
    }
}

/// Converts a configured `heif-image-duration` in seconds into [`VlcTick`],
/// falling back to [`HEIF_DEFAULT_DURATION_TICK`] if `seconds` is non-positive or non-finite.
pub fn heif_duration_ticks(seconds: f64) -> VlcTick {
    if !seconds.is_finite() || seconds <= 0.0 {
        return HEIF_DEFAULT_DURATION_TICK;
    }
    let scaled = (seconds * CLOCK_FREQ as f64).round();
    if !scaled.is_finite() || scaled <= 0.0 {
        return HEIF_DEFAULT_DURATION_TICK;
    }
    if scaled >= VlcTick::MAX as f64 {
        VlcTick::MAX
    } else {
        scaled as VlcTick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockHeifDemux {
        valid_brand: bool,
        opened: bool,
        closed: bool,
        image_duration: VlcTick,
    }

    struct MockHeifModule;

    impl HeifDemuxEntry for MockHeifModule {
        type Object = MockHeifDemux;

        fn open_heif(obj: &mut Self::Object) -> VlcResult<()> {
            if !obj.valid_brand {
                return Err(VlcError::Unsupported("not a HEIF brand".to_string()));
            }
            obj.opened = true;
            obj.closed = false;
            obj.image_duration = heif_duration_ticks(HEIF_DEFAULT_DURATION);
            Ok(())
        }

        fn close_heif(obj: &mut Self::Object) {
            obj.opened = false;
            obj.closed = true;
        }
    }

    #[test]
    fn default_duration_constant_and_ticks() {
        assert_eq!(HEIF_DEFAULT_DURATION, 10.0);
        assert_eq!(HEIF_DEFAULT_DURATION_TICK, vlc_tick_from_sec(10));
        assert_eq!(sec_from_vlc_tick(HEIF_DEFAULT_DURATION_TICK), 10);
        assert_eq!(OPEN_HEIF_SYMBOL, "OpenHEIF");
        assert_eq!(CLOSE_HEIF_SYMBOL, "CloseHEIF");
    }

    #[test]
    fn duration_ticks_conversion_and_fallback() {
        assert_eq!(heif_duration_ticks(HEIF_DEFAULT_DURATION), vlc_tick_from_sec(10));
        assert_eq!(heif_duration_ticks(2.5), vlc_tick_from_ms(2_500));
        assert_eq!(heif_duration_ticks(0.0), HEIF_DEFAULT_DURATION_TICK);
        assert_eq!(heif_duration_ticks(-3.0), HEIF_DEFAULT_DURATION_TICK);
        assert_eq!(heif_duration_ticks(f64::NAN), HEIF_DEFAULT_DURATION_TICK);
        assert_eq!(heif_duration_ticks(f64::INFINITY), HEIF_DEFAULT_DURATION_TICK);
        assert_eq!(heif_duration_ticks(1e-9), HEIF_DEFAULT_DURATION_TICK);
    }

    #[test]
    fn heif_demux_entry_open_and_close_lifecycle() {
        let mut invalid = MockHeifDemux::default();
        let err = open_heif::<MockHeifModule>(&mut invalid).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(!invalid.opened);

        let mut demux = MockHeifDemux {
            valid_brand: true,
            ..Default::default()
        };
        open_heif::<MockHeifModule>(&mut demux).unwrap();
        assert!(demux.opened);
        assert!(!demux.closed);
        assert_eq!(demux.image_duration, HEIF_DEFAULT_DURATION_TICK);

        close_heif::<MockHeifModule>(&mut demux);
        assert!(!demux.opened);
        assert!(demux.closed);
    }

    #[test]
    fn heif_callbacks_descriptor_and_debug() {
        let callbacks = HeifCallbacks::<MockHeifDemux>::new(
            MockHeifModule::open_heif,
            MockHeifModule::close_heif,
        );
        let copied = callbacks;
        let dbg = format!("{copied:?}");
        assert!(dbg.contains("OpenHEIF"));
        assert!(dbg.contains("CloseHEIF"));

        let mut demux = MockHeifDemux {
            valid_brand: true,
            ..Default::default()
        };
        copied.open(&mut demux).unwrap();
        assert!(demux.opened);
        copied.close(&mut demux);
        assert!(demux.closed);
    }
}
