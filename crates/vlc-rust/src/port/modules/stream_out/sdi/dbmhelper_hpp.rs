//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/DBMHelper.hpp`.
//!
//! DeckLink SDI display-mode matching and HRESULT error formatting helpers.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/DBMHelper.hpp` (VideoLAN / VideoLabs, 2014-2019)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// DeckLink frame duration value (`BMDTimeValue`).
pub type BmdTimeValue = i64;
/// Upstream C++ alias for [`BmdTimeValue`].
pub type BMDTimeValue = BmdTimeValue;

/// DeckLink timescale value (`BMDTimeScale`).
pub type BmdTimeScale = i64;
/// Upstream C++ alias for [`BmdTimeScale`].
pub type BMDTimeScale = BmdTimeScale;

/// DeckLink HRESULT return code (`HRESULT` / `long`).
pub type HResult = i32;

/// Standard COM / DeckLink status and error codes referenced by `DBMHelper`.
pub const S_OK: HResult = 0;
pub const E_UNEXPECTED: HResult = 0x8000_FFFF_u32 as i32;
pub const E_NOTIMPL: HResult = 0x8000_4001_u32 as i32;
pub const E_OUTOFMEMORY: HResult = 0x8007_000E_u32 as i32;
pub const E_INVALIDARG: HResult = 0x8007_0057_u32 as i32;
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
pub const E_POINTER: HResult = 0x8000_4003_u32 as i32;
pub const E_HANDLE: HResult = 0x8007_0006_u32 as i32;
pub const E_ABORT: HResult = 0x8000_4004_u32 as i32;
pub const E_FAIL: HResult = 0x8000_4005_u32 as i32;
pub const E_ACCESSDENIED: HResult = 0x8007_0005_u32 as i32;

/// DeckLink display mode identifier (`BMDDisplayMode`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct BmdDisplayMode(pub u32);

/// Upstream C++ alias for [`BmdDisplayMode`].
pub type BMDDisplayMode = BmdDisplayMode;

/// Sentinel indicating no forced/known DeckLink display mode (`bmdModeUnknown`).
pub const BMD_MODE_UNKNOWN: BmdDisplayMode = BmdDisplayMode(0);

/// Upstream C++ constant alias for [`BMD_MODE_UNKNOWN`].
#[allow(non_upper_case_globals)]
pub const bmdModeUnknown: BmdDisplayMode = BMD_MODE_UNKNOWN;

impl BmdDisplayMode {
    /// Constructs a display mode ID from a 4-byte ASCII FourCC tag.
    pub const fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    /// Returns the 4-byte representation of this display mode ID.
    pub const fn to_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

impl fmt::Debug for BmdDisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BmdDisplayMode(0x{:08x} / \"{}\")", self.0, self)
    }
}

impl fmt::Display for BmdDisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.to_bytes() {
            let ch = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            };
            write!(f, "{ch}")?;
        }
        Ok(())
    }
}

/// DeckLink field dominance identifier (`BMDFieldDominance`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct BmdFieldDominance(pub u32);

/// Upstream C++ alias for [`BmdFieldDominance`].
pub type BMDFieldDominance = BmdFieldDominance;

impl BmdFieldDominance {
    /// Constructs a field dominance ID from a 4-byte tag.
    pub const fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    /// Returns the 4-byte representation of this field dominance ID.
    pub const fn to_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

impl fmt::Debug for BmdFieldDominance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BmdFieldDominance(0x{:08x})", self.0)
    }
}

impl fmt::Display for BmdFieldDominance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.to_bytes() {
            let ch = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            };
            write!(f, "{ch}")?;
        }
        Ok(())
    }
}

/// Minimal `vlc_object_t` diagnostic sink passed to [`Helper::match_display_mode`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    /// Captured informational and debug messages emitted during mode matching.
    pub logs: Vec<String>,
}

impl VlcObject {
    /// Creates an empty diagnostic object context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a diagnostic line.
    pub fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// Subset of `video_format_t` inspected by `Decklink::Helper::MatchDisplayMode`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

impl VideoFormat {
    /// Returns the video frame rate as a [`VlcRational`].
    pub const fn frame_rate_rational(&self) -> VlcRational {
        VlcRational::new(self.frame_rate, self.frame_rate_base)
    }
}

/// Pure-Rust representation of `IDeckLinkDisplayMode`.
pub trait IDeckLinkDisplayMode {
    /// Returns the DeckLink mode identifier (`GetDisplayMode`).
    fn get_display_mode(&self) -> BmdDisplayMode;

    /// Returns the raster width in pixels (`GetWidth`).
    fn get_width(&self) -> i64;

    /// Returns the raster height in pixels (`GetHeight`).
    fn get_height(&self) -> i64;

    /// Returns `(frame_duration, timescale)` (`GetFrameRate`).
    fn get_frame_rate(&self) -> VlcResult<(BmdTimeValue, BmdTimeScale)>;

    /// Returns the human-readable mode name (`GetName`).
    fn get_name(&self) -> VlcResult<String>;

    /// Returns the field dominance tag (`GetFieldDominance`).
    fn get_field_dominance(&self) -> BmdFieldDominance;
}

/// Pure-Rust representation of `IDeckLinkOutput`.
pub trait IDeckLinkOutput {
    /// Concrete display mode type yielded by this output device.
    type DisplayMode: IDeckLinkDisplayMode + Clone;

    /// Enumerates all supported display modes (`GetDisplayModeIterator`).
    fn get_display_modes(&self) -> VlcResult<Vec<Self::DisplayMode>>;
}

/// Concrete display mode descriptor implementing [`IDeckLinkDisplayMode`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DeckLinkDisplayModeInfo {
    pub mode: BmdDisplayMode,
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub frame_duration: BmdTimeValue,
    pub timescale: BmdTimeScale,
    pub field_dominance: BmdFieldDominance,
}

impl IDeckLinkDisplayMode for DeckLinkDisplayModeInfo {
    fn get_display_mode(&self) -> BmdDisplayMode {
        self.mode
    }

    fn get_width(&self) -> i64 {
        self.width
    }

    fn get_height(&self) -> i64 {
        self.height
    }

    fn get_frame_rate(&self) -> VlcResult<(BmdTimeValue, BmdTimeScale)> {
        if self.frame_duration <= 0 || self.timescale <= 0 {
            return Err(VlcError::InvalidArg(
                "display mode frame duration and timescale must be positive".to_owned(),
            ));
        }
        Ok((self.frame_duration, self.timescale))
    }

    fn get_name(&self) -> VlcResult<String> {
        Ok(self.name.clone())
    }

    fn get_field_dominance(&self) -> BmdFieldDominance {
        self.field_dominance
    }
}

/// Reduces a rational `(num, den)` by its greatest common divisor (`vlc_ureduce` with `max = 0`).
const fn reduce_ratio(num: u64, den: u64) -> (u64, u64) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    (num / a, den / a)
}

/// DeckLink SDI helper namespace (`Decklink::Helper`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Helper;

impl Helper {
    /// Matches a DeckLink output display mode against `fmt` or an optional `forced_mode`.
    ///
    /// Mirrors `Decklink::Helper::MatchDisplayMode`:
    /// 1. When `forced_mode != bmdModeUnknown`, selects the first mode whose ID equals `forced_mode`.
    /// 2. Otherwise performs up to 4 passes alternating between coded (`width`, `height`) and
    ///    visible (`visible_width`, `visible_height`) dimensions, relaxing alignment on the final
    ///    pass (`>> 4`), and verifies exact reduced frame rate equality against `fmt`.
    pub fn match_display_mode<O: IDeckLinkOutput>(
        mut obj: Option<&mut VlcObject>,
        output: &O,
        fmt: &VideoFormat,
        forced_mode: BmdDisplayMode,
    ) -> Option<O::DisplayMode> {
        let mut selected: Option<O::DisplayMode> = None;

        for pass in 0..4 {
            if selected.is_some() {
                break;
            }

            let target_width = i64::from(if pass % 2 == 0 {
                fmt.width
            } else {
                fmt.visible_width
            });
            let target_height = i64::from(if pass % 2 == 0 {
                fmt.height
            } else {
                fmt.visible_height
            });
            let shift = if pass > 2 { 4_u32 } else { 0_u32 };

            let Ok(modes) = output.get_display_modes() else {
                continue;
            };

            for mode in modes {
                let mode_id = mode.get_display_mode();
                let Ok((frame_duration, timescale)) = mode.get_frame_rate() else {
                    continue;
                };
                let Ok(mode_name) = mode.get_name() else {
                    continue;
                };

                if pass == 0 {
                    if let Some(ref mut logger) = obj {
                        let fps = if frame_duration != 0 {
                            timescale as f64 / frame_duration as f64
                        } else {
                            0.0
                        };
                        logger.log(format!(
                            "Found mode '{mode_id}': {mode_name} ({}x{}, {}, {fps:.3} fps, scale {timescale} dur {frame_duration})",
                            mode.get_width(),
                            mode.get_height(),
                            mode.get_field_dominance(),
                        ));
                    }
                }

                if forced_mode != BMD_MODE_UNKNOWN {
                    if selected.is_none() {
                        if let Some(ref mut logger) = obj {
                            logger.log(format!("Forced mode '{forced_mode}'"));
                        }
                        if forced_mode == mode_id {
                            selected = Some(mode);
                            break;
                        }
                    }
                    continue;
                }

                if selected.is_none()
                    && (target_width >> shift) == (mode.get_width() >> shift)
                    && (target_height >> shift) == (mode.get_height() >> shift)
                    && timescale > 0
                    && frame_duration > 0
                    && fmt.frame_rate > 0
                    && fmt.frame_rate_base > 0
                {
                    let (num_deck, den_deck) =
                        reduce_ratio(timescale as u64, frame_duration as u64);
                    let (num_stream, den_stream) = reduce_ratio(
                        u64::from(fmt.frame_rate),
                        u64::from(fmt.frame_rate_base),
                    );

                    if num_deck == num_stream && den_deck == den_stream {
                        if let Some(ref mut logger) = obj {
                            logger.log("Matches incoming stream");
                        }
                        selected = Some(mode);
                        break;
                    }
                }
            }
        }

        selected
    }

    /// Upstream C++ method alias for [`Helper::match_display_mode`].
    #[allow(non_snake_case)]
    pub fn MatchDisplayMode<O: IDeckLinkOutput>(
        obj: Option<&mut VlcObject>,
        output: &O,
        fmt: &VideoFormat,
        forced_mode: BmdDisplayMode,
    ) -> Option<O::DisplayMode> {
        Self::match_display_mode(obj, output, fmt, forced_mode)
    }

    /// Maps a DeckLink / COM `HRESULT` code to a static human-readable message.
    ///
    /// Returns `None` for unrecognized error codes, matching upstream `NULL`.
    pub const fn error_to_string(code: i64) -> Option<&'static str> {
        const TABLE: &[(HResult, &str)] = &[
            (E_UNEXPECTED, "Unexpected error"),
            (E_NOTIMPL, "Not implemented"),
            (E_OUTOFMEMORY, "Out of memory"),
            (E_INVALIDARG, "Invalid argument"),
            (E_NOINTERFACE, "No interface"),
            (E_POINTER, "Invalid pointer"),
            (E_HANDLE, "Invalid handle"),
            (E_ABORT, "Aborted"),
            (E_FAIL, "Failed"),
            (E_ACCESSDENIED, "Access denied"),
        ];

        let mut i = 0;
        while i < TABLE.len() {
            if TABLE[i].0 as i64 == code {
                return Some(TABLE[i].1);
            }
            i += 1;
        }
        None
    }

    /// Upstream C++ method alias for [`Helper::error_to_string`].
    #[allow(non_snake_case)]
    pub const fn ErrorToString(code: i64) -> Option<&'static str> {
        Self::error_to_string(code)
    }
}

/// Upstream C++ namespace mirror (`Decklink::Helper`).
#[allow(non_snake_case)]
pub mod Decklink {
    pub use super::{
        BMDDisplayMode, BMDFieldDominance, BMDTimeScale, BMDTimeValue, Helper,
        IDeckLinkDisplayMode, IDeckLinkOutput, bmdModeUnknown,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MockOutput {
        modes: Vec<DeckLinkDisplayModeInfo>,
    }

    impl IDeckLinkOutput for MockOutput {
        type DisplayMode = DeckLinkDisplayModeInfo;

        fn get_display_modes(&self) -> VlcResult<Vec<Self::DisplayMode>> {
            Ok(self.modes.clone())
        }
    }

    fn sample_output() -> MockOutput {
        MockOutput {
            modes: vec![
                DeckLinkDisplayModeInfo {
                    mode: BmdDisplayMode::from_bytes(*b"hp59"),
                    name: "1080p59.94".to_owned(),
                    width: 1920,
                    height: 1080,
                    frame_duration: 1001,
                    timescale: 60_000,
                    field_dominance: BmdFieldDominance::from_bytes(*b"prog"),
                },
                DeckLinkDisplayModeInfo {
                    mode: BmdDisplayMode::from_bytes(*b"hp30"),
                    name: "1080p30".to_owned(),
                    width: 1920,
                    height: 1080,
                    frame_duration: 1000,
                    timescale: 30_000,
                    field_dominance: BmdFieldDominance::from_bytes(*b"prog"),
                },
            ],
        }
    }

    #[test]
    fn error_to_string_maps_known_and_unknown_codes() {
        assert_eq!(Helper::error_to_string(i64::from(E_FAIL)), Some("Failed"));
        assert_eq!(
            Helper::ErrorToString(i64::from(E_INVALIDARG)),
            Some("Invalid argument")
        );
        assert_eq!(
            Helper::error_to_string(i64::from(E_ACCESSDENIED)),
            Some("Access denied")
        );
        assert_eq!(Helper::error_to_string(i64::from(S_OK)), None);
        assert_eq!(Helper::error_to_string(12345), None);
    }

    #[test]
    fn match_display_mode_matches_visible_dimensions_and_reduced_fps() {
        let output = sample_output();
        let mut obj = VlcObject::new();
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"UYVY"),
            width: 1920,
            height: 1088, // coded height padded; visible height matches 1080 on pass 1
            visible_width: 1920,
            visible_height: 1080,
            frame_rate: 60_000,
            frame_rate_base: 1001,
        };

        let matched = Helper::match_display_mode(Some(&mut obj), &output, &fmt, bmdModeUnknown)
            .expect("expected 1080p59.94 mode match");
        assert_eq!(matched.mode, BmdDisplayMode::from_bytes(*b"hp59"));
        assert!(obj.logs.iter().any(|l| l == "Matches incoming stream"));
    }

    #[test]
    fn match_display_mode_honors_forced_mode_and_fallback_alignment() {
        let output = sample_output();
        let forced = BmdDisplayMode::from_bytes(*b"hp30");
        let fmt_mismatch = VideoFormat {
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
            frame_rate: 25,
            frame_rate_base: 1,
            ..VideoFormat::default()
        };

        let forced_match = Helper::MatchDisplayMode(None, &output, &fmt_mismatch, forced)
            .expect("forced mode should override dimension/fps mismatch");
        assert_eq!(forced_match.mode, forced);

        let fmt_aligned = VideoFormat {
            width: 1920,
            height: 1088,
            visible_width: 1920,
            visible_height: 1084, // matches 1080 only on pass 3 (>> 4)
            frame_rate: 30,
            frame_rate_base: 1,
            ..VideoFormat::default()
        };
        let aligned_match =
            Helper::match_display_mode(None, &output, &fmt_aligned, BMD_MODE_UNKNOWN)
                .expect("pass 3 >>4 tolerance should match 1080p30");
        assert_eq!(aligned_match.mode, forced);
    }

    #[test]
    fn unknown_mode_constant_and_fourcc_formatting() {
        assert_eq!(bmdModeUnknown, BMD_MODE_UNKNOWN);
        assert_eq!(bmdModeUnknown.0, 0);
        let mode = BmdDisplayMode::from_bytes(*b"ntsc");
        assert_eq!(mode.to_string(), "ntsc");
    }
}
