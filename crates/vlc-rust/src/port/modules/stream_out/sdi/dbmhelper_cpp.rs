//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/DBMHelper.cpp`
//! (DeckLink SDI Helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/sdi/DBMHelper.cpp` (and `DBMHelper.hpp`)
//! - Copyright © 2014-2016 VideoLAN and VideoLAN Authors, 2018-2019 VideoLabs
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// COM / DeckLink result status code (`HRESULT`).
pub type HResult = i32;

/// DeckLink display mode FourCC identifier (`BMDDisplayMode`).
pub type BmdDisplayMode = u32;

/// DeckLink field dominance FourCC identifier (`BMDFieldDominance`).
pub type BmdFieldDominance = u32;

/// DeckLink frame duration / time value (`BMDTimeValue`).
pub type BmdTimeValue = i64;

/// DeckLink time scale (`BMDTimeScale`).
pub type BmdTimeScale = i64;

/// Standard COM success code (`S_OK`).
pub const S_OK: HResult = 0;

/// Standard COM non-fatal false/end-of-iteration code (`S_FALSE`).
pub const S_FALSE: HResult = 1;

/// Sentinel unknown DeckLink display mode (`bmdModeUnknown`).
pub const BMD_MODE_UNKNOWN: BmdDisplayMode = 0;

/// Standard COM `HRESULT` error constants mapped by [`Helper::error_to_string`].
pub const E_UNEXPECTED: HResult = 0x8000_FFFFu32 as i32;
pub const E_NOTIMPL: HResult = 0x8000_4001u32 as i32;
pub const E_OUTOFMEMORY: HResult = 0x8007_000Eu32 as i32;
pub const E_INVALIDARG: HResult = 0x8007_0057u32 as i32;
pub const E_NOINTERFACE: HResult = 0x8000_4002u32 as i32;
pub const E_POINTER: HResult = 0x8000_4003u32 as i32;
pub const E_HANDLE: HResult = 0x8007_0006u32 as i32;
pub const E_ABORT: HResult = 0x8000_4004u32 as i32;
pub const E_FAIL: HResult = 0x8000_4005u32 as i32;
pub const E_ACCESSDENIED: HResult = 0x8007_0005u32 as i32;

const ERRORS_TO_STRING: &[(HResult, &str)] = &[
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

/// Log severity emitted by [`Helper::match_display_mode`], corresponding to
/// `msg_Info` and `msg_Dbg` in VLC.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Info,
    Debug,
}

/// Sink for `vlc_object_t` diagnostic messages (`msg_Dbg`, `msg_Info`).
pub trait VlcLogger {
    fn log(&mut self, level: LogLevel, message: &str);
}

impl VlcLogger for () {
    fn log(&mut self, _level: LogLevel, _message: &str) {}
}

impl VlcLogger for Vec<(LogLevel, String)> {
    fn log(&mut self, level: LogLevel, message: &str) {
        self.push((level, message.to_owned()));
    }
}

/// Video format fields inspected by [`Helper::match_display_mode`]
/// (from `video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoFormat {
    /// Constructs a [`VideoFormat`] from dimensions and a [`VlcRational`] frame rate.
    pub const fn from_rational(
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        fps: VlcRational,
    ) -> Self {
        Self {
            width,
            height,
            visible_width,
            visible_height,
            frame_rate: fps.num,
            frame_rate_base: fps.den,
        }
    }

    /// Returns the stream frame rate as a [`VlcRational`].
    pub const fn frame_rate_rational(&self) -> VlcRational {
        VlcRational::new(self.frame_rate, self.frame_rate_base)
    }
}

/// Safe abstraction over Blackmagic `IDeckLinkDisplayMode`.
pub trait DeckLinkDisplayMode {
    fn get_display_mode(&self) -> BmdDisplayMode;
    fn get_frame_rate(&self) -> Result<(BmdTimeValue, BmdTimeScale), HResult>;
    fn get_name(&self) -> Result<String, HResult>;
    fn get_field_dominance(&self) -> BmdFieldDominance;
    fn get_width(&self) -> i64;
    fn get_height(&self) -> i64;
}

/// Safe abstraction over Blackmagic `IDeckLinkDisplayModeIterator`.
pub trait DeckLinkDisplayModeIterator {
    type Mode: DeckLinkDisplayMode;

    /// Returns `Ok(Some(mode))` when `S_OK`, `Ok(None)` when enumeration ends
    /// (`S_FALSE`), or `Err(hresult)` on failure.
    fn next(&mut self) -> Result<Option<Self::Mode>, HResult>;
}

/// Safe abstraction over Blackmagic `IDeckLinkOutput`.
pub trait DeckLinkOutput {
    type Mode: DeckLinkDisplayMode;
    type Iterator: DeckLinkDisplayModeIterator<Mode = Self::Mode>;

    fn get_display_mode_iterator(&mut self) -> Result<Self::Iterator, HResult>;
}

/// Concrete display mode descriptor useful for tests and pure-Rust callers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayModeDesc {
    pub display_mode: BmdDisplayMode,
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub frame_duration: BmdTimeValue,
    pub time_scale: BmdTimeScale,
    pub field_dominance: BmdFieldDominance,
}

impl DeckLinkDisplayMode for DisplayModeDesc {
    fn get_display_mode(&self) -> BmdDisplayMode {
        self.display_mode
    }

    fn get_frame_rate(&self) -> Result<(BmdTimeValue, BmdTimeScale), HResult> {
        Ok((self.frame_duration, self.time_scale))
    }

    fn get_name(&self) -> Result<String, HResult> {
        Ok(self.name.clone())
    }

    fn get_field_dominance(&self) -> BmdFieldDominance {
        self.field_dominance
    }

    fn get_width(&self) -> i64 {
        self.width
    }

    fn get_height(&self) -> i64 {
        self.height
    }
}

/// Encodes a 4-byte ASCII tag into a native-endian `BmdDisplayMode` /
/// `BmdFieldDominance` integer, matching C `union { uint32_t id; char str[4]; }`.
pub const fn bmd_fourcc(bytes: [u8; 4]) -> u32 {
    u32::from_ne_bytes(bytes)
}

/// Converts a `BmdDisplayMode` or `BmdFieldDominance` into a [`VlcFourcc`].
pub const fn bmd_mode_to_fourcc(id: u32) -> VlcFourcc {
    VlcFourcc::from_bytes(id.to_ne_bytes())
}

/// Formats a 32-bit DeckLink FourCC (`BMDDisplayMode` / `BMDFieldDominance`)
/// like C's `"%4.4s"` on `union { uint32_t id; char str[4]; }`.
pub fn format_bmd_fourcc(id: u32) -> String {
    let bytes = id.to_ne_bytes();
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(4);
    String::from_utf8_lossy(&bytes[..len]).into_owned()
}

/// Exact pure-Rust port of VLC's `vlc_ureduce` fraction reducer.
///
/// Reduces `nom / den` such that both numerator and denominator fit within `max`
/// (or `u32::MAX` when `max == 0 || max > u32::MAX as u64`), using a continued
/// fraction approximation if exact reduction exceeds `max`.
/// Returns `(reduced_num, reduced_den, is_exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    let mut exact = true;

    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    if gcd != 0 {
        nom /= gcd;
        den /= gcd;
    }

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

    if nom > max || den > max {
        let (mut a0_num, mut a0_den) = (0u64, 1u64);
        let (mut a1_num, mut a1_den) = (1u64, 0u64);
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let Some(prod_n) = x.checked_mul(a1_num) else {
                break;
            };
            let Some(a2n) = prod_n.checked_add(a0_num) else {
                break;
            };
            let Some(prod_d) = x.checked_mul(a1_den) else {
                break;
            };
            let Some(a2d) = prod_d.checked_add(a0_den) else {
                break;
            };

            if a2n > max || a2d > max {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;

            if nom == 0 {
                break;
            }
            std::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Reduces a [`VlcRational`] via [`vlc_ureduce`].
pub fn vlc_ureduce_rational(r: VlcRational, max: u64) -> (VlcRational, bool) {
    let (num, den, exact) = vlc_ureduce(r.num as u64, r.den as u64, max);
    (VlcRational::new(num, den), exact)
}

/// DeckLink SDI helper namespace (`Decklink::Helper` in `DBMHelper.hpp` / `DBMHelper.cpp`).
#[derive(Debug, Copy, Clone, Default)]
pub struct Helper;

impl fmt::Display for Helper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Decklink::Helper")
    }
}

impl Helper {
    /// Selects a DeckLink display mode matching `fmt` (or `forced_mode` if not
    /// [`BMD_MODE_UNKNOWN`]).
    ///
    /// Performs up to 4 passes when `selected` is still `None`:
    /// - Pass 0: full `fmt.width x fmt.height`, exact (`div = 0`), also logs discovered modes.
    /// - Pass 1: `fmt.visible_width x fmt.visible_height`, exact (`div = 0`).
    /// - Pass 2: full `fmt.width x fmt.height`, exact (`div = 0`).
    /// - Pass 3: `fmt.visible_width x fmt.visible_height`, right-shifted by 4 (`div = 4`, `i > 2`).
    pub fn match_display_mode<L, O>(
        logger: &mut L,
        output: &mut O,
        fmt: &VideoFormat,
        forced_mode: BmdDisplayMode,
    ) -> Option<O::Mode>
    where
        L: VlcLogger + ?Sized,
        O: DeckLinkOutput + ?Sized,
    {
        let mut selected: Option<O::Mode> = None;

        for i in 0..4 {
            if selected.is_some() {
                break;
            }

            let width = if i % 2 == 0 {
                fmt.width
            } else {
                fmt.visible_width
            };
            let height = if i % 2 == 0 {
                fmt.height
            } else {
                fmt.visible_height
            };
            let div = if i > 2 { 4 } else { 0 };

            let Ok(mut iterator) = output.get_display_mode_iterator() else {
                continue;
            };

            while let Ok(Some(mode)) = iterator.next() {
                let mode_id = mode.get_display_mode();
                let Ok((frame_duration, time_scale)) = mode.get_frame_rate() else {
                    continue;
                };
                let Ok(mode_name) = mode.get_name() else {
                    continue;
                };

                if i == 0 {
                    let mode_tag = format_bmd_fourcc(mode_id);
                    let field_tag = format_bmd_fourcc(mode.get_field_dominance());
                    let fps = time_scale as f64 / frame_duration as f64;
                    let msg = format!(
                        "Found mode '{mode_tag}': {mode_name} ({}x{}, {field_tag}, {fps:.3} fps, scale {time_scale} dur {frame_duration})",
                        mode.get_width(),
                        mode.get_height(),
                    );
                    logger.log(LogLevel::Debug, &msg);
                }

                if forced_mode != BMD_MODE_UNKNOWN && selected.is_none() {
                    let forced_tag = format_bmd_fourcc(forced_mode);
                    let msg = format!("Forced mode '{forced_tag}'");
                    logger.log(LogLevel::Debug, &msg);
                    if forced_mode == mode_id {
                        selected = Some(mode);
                    }
                    continue;
                }

                if selected.is_none()
                    && forced_mode == BMD_MODE_UNKNOWN
                    && ((width as i64) >> div) == (mode.get_width() >> div)
                    && ((height as i64) >> div) == (mode.get_height() >> div)
                {
                    let (num_deck, den_deck, _) =
                        vlc_ureduce(time_scale as u64, frame_duration as u64, 0);
                    let (num_stream, den_stream, _) =
                        vlc_ureduce(fmt.frame_rate as u64, fmt.frame_rate_base as u64, 0);

                    if num_deck == num_stream && den_deck == den_stream {
                        logger.log(LogLevel::Info, "Matches incoming stream");
                        selected = Some(mode);
                        continue;
                    }
                }
            }
        }

        selected
    }

    /// Maps a COM/DeckLink `HRESULT` code to its human-readable description,
    /// mirroring `Decklink::Helper::ErrorToString(long i_code)`.
    pub fn error_to_string(code: HResult) -> Option<&'static str> {
        for &(return_code, text) in ERRORS_TO_STRING {
            if return_code == code {
                return Some(text);
            }
        }
        None
    }

    /// Converts a COM/DeckLink `HRESULT` into a [`VlcResult`] error using
    /// [`Helper::error_to_string`].
    pub fn hresult_to_vlc_result(code: HResult) -> VlcResult<()> {
        if code >= S_OK {
            return Ok(());
        }
        if let Some(msg) = Self::error_to_string(code) {
            return Err(match code {
                E_OUTOFMEMORY => VlcError::NoMem,
                E_INVALIDARG => VlcError::InvalidArg(msg.to_owned()),
                E_NOTIMPL => VlcError::Unsupported(msg.to_owned()),
                _ => VlcError::Generic(msg.to_owned()),
            });
        }
        Err(VlcError::Generic(format!("HRESULT 0x{:08X}", code as u32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MockMode {
        desc: DisplayModeDesc,
        fail_frame_rate: bool,
        fail_name: bool,
    }

    impl MockMode {
        fn new(
            tag: [u8; 4],
            name: &str,
            width: i64,
            height: i64,
            duration: i64,
            scale: i64,
        ) -> Self {
            Self {
                desc: DisplayModeDesc {
                    display_mode: bmd_fourcc(tag),
                    name: name.to_owned(),
                    width,
                    height,
                    frame_duration: duration,
                    time_scale: scale,
                    field_dominance: bmd_fourcc(*b"prog"),
                },
                fail_frame_rate: false,
                fail_name: false,
            }
        }
    }

    impl DeckLinkDisplayMode for MockMode {
        fn get_display_mode(&self) -> BmdDisplayMode {
            self.desc.get_display_mode()
        }

        fn get_frame_rate(&self) -> Result<(BmdTimeValue, BmdTimeScale), HResult> {
            if self.fail_frame_rate {
                Err(E_FAIL)
            } else {
                self.desc.get_frame_rate()
            }
        }

        fn get_name(&self) -> Result<String, HResult> {
            if self.fail_name {
                Err(E_FAIL)
            } else {
                self.desc.get_name()
            }
        }

        fn get_field_dominance(&self) -> BmdFieldDominance {
            self.desc.get_field_dominance()
        }

        fn get_width(&self) -> i64 {
            self.desc.get_width()
        }

        fn get_height(&self) -> i64 {
            self.desc.get_height()
        }
    }

    struct MockIterator {
        modes: std::vec::IntoIter<MockMode>,
    }

    impl DeckLinkDisplayModeIterator for MockIterator {
        type Mode = MockMode;

        fn next(&mut self) -> Result<Option<Self::Mode>, HResult> {
            Ok(self.modes.next())
        }
    }

    struct MockOutput {
        modes: Vec<MockMode>,
        fail_iterator: bool,
    }

    impl DeckLinkOutput for MockOutput {
        type Mode = MockMode;
        type Iterator = MockIterator;

        fn get_display_mode_iterator(&mut self) -> Result<Self::Iterator, HResult> {
            if self.fail_iterator {
                Err(E_FAIL)
            } else {
                Ok(MockIterator {
                    modes: self.modes.clone().into_iter(),
                })
            }
        }
    }

    #[test]
    fn test_error_to_string() {
        assert_eq!(Helper::error_to_string(E_UNEXPECTED), Some("Unexpected error"));
        assert_eq!(Helper::error_to_string(E_NOTIMPL), Some("Not implemented"));
        assert_eq!(Helper::error_to_string(E_OUTOFMEMORY), Some("Out of memory"));
        assert_eq!(Helper::error_to_string(E_INVALIDARG), Some("Invalid argument"));
        assert_eq!(Helper::error_to_string(E_NOINTERFACE), Some("No interface"));
        assert_eq!(Helper::error_to_string(E_POINTER), Some("Invalid pointer"));
        assert_eq!(Helper::error_to_string(E_HANDLE), Some("Invalid handle"));
        assert_eq!(Helper::error_to_string(E_ABORT), Some("Aborted"));
        assert_eq!(Helper::error_to_string(E_FAIL), Some("Failed"));
        assert_eq!(Helper::error_to_string(E_ACCESSDENIED), Some("Access denied"));
        assert_eq!(Helper::error_to_string(S_OK), None);
        assert_eq!(Helper::error_to_string(0x1234_5678), None);
    }

    #[test]
    fn test_vlc_ureduce_and_rational() {
        assert_eq!(vlc_ureduce(60_000, 2_002, 0), (30_000, 1_001, true));
        assert_eq!(vlc_ureduce(50, 1, 0), (50, 1, true));
        assert_eq!(vlc_ureduce(123, 0, 0), (0, 1, true));

        let (reduced, exact) = vlc_ureduce_rational(VlcRational::new(100, 250), 0);
        assert_eq!(reduced, VlcRational::new(2, 5));
        assert!(exact);

        assert_eq!(vlc_ureduce(355, 113, 10), (3, 1, false));
        let (approx_num, approx_den, approx_exact) = vlc_ureduce(355, 113, 30);
        assert_eq!((approx_num, approx_den, approx_exact), (22, 7, false));
    }

    #[test]
    fn test_match_display_mode_passes() {
        let mut output = MockOutput {
            modes: vec![
                MockMode::new(*b"Hp25", "1080p25", 1920, 1080, 1000, 25_000),
                MockMode::new(*b"Hp59", "1080p59.94", 1920, 1080, 1001, 60_000),
            ],
            fail_iterator: false,
        };

        // Pass 0: exact width/height + reduced rational match (60000/1001 == 120000/2002).
        let fmt_exact = VideoFormat::from_rational(
            1920,
            1080,
            1920,
            1080,
            VlcRational::new(120_000, 2_002),
        );
        let mut logs = Vec::new();
        let matched = Helper::match_display_mode(&mut logs, &mut output, &fmt_exact, BMD_MODE_UNKNOWN);
        assert_eq!(matched.as_ref().map(|m| m.get_display_mode()), Some(bmd_fourcc(*b"Hp59")));
        assert!(logs.iter().any(|(lvl, msg)| *lvl == LogLevel::Debug && msg.contains("Found mode 'Hp25'")));
        assert!(logs.iter().any(|(lvl, msg)| *lvl == LogLevel::Info && msg == "Matches incoming stream"));

        // Pass 1: visible dimensions match (coded 1920x1088, visible 1920x1080).
        let fmt_visible = VideoFormat {
            width: 1920,
            height: 1088,
            visible_width: 1920,
            visible_height: 1080,
            frame_rate: 25,
            frame_rate_base: 1,
        };
        let matched_vis =
            Helper::match_display_mode(&mut (), &mut output, &fmt_visible, BMD_MODE_UNKNOWN);
        assert_eq!(matched_vis.as_ref().map(|m| m.get_display_mode()), Some(bmd_fourcc(*b"Hp25")));

        // Pass 3 (i > 2, div = 4): visible dimensions match when >> 4 (1082 >> 4 == 1080 >> 4 == 67).
        let fmt_div4 = VideoFormat {
            width: 1900,
            height: 1000,
            visible_width: 1922,
            visible_height: 1082,
            frame_rate: 25,
            frame_rate_base: 1,
        };
        let matched_div4 =
            Helper::match_display_mode(&mut (), &mut output, &fmt_div4, BMD_MODE_UNKNOWN);
        assert_eq!(matched_div4.as_ref().map(|m| m.get_display_mode()), Some(bmd_fourcc(*b"Hp25")));
    }

    #[test]
    fn test_match_display_mode_forced_and_failures() {
        let mut skipped_mode = MockMode::new(*b"bad ", "Broken", 1280, 720, 1000, 50_000);
        skipped_mode.fail_frame_rate = true;

        let mut output = MockOutput {
            modes: vec![
                skipped_mode,
                MockMode::new(*b"720p", "720p50", 1280, 720, 1000, 50_000),
            ],
            fail_iterator: false,
        };

        let unrelated_fmt = VideoFormat {
            width: 640,
            height: 480,
            visible_width: 640,
            visible_height: 480,
            frame_rate: 30,
            frame_rate_base: 1,
        };

        let mut logs = Vec::new();
        let forced = Helper::match_display_mode(
            &mut logs,
            &mut output,
            &unrelated_fmt,
            bmd_fourcc(*b"720p"),
        );
        assert_eq!(forced.as_ref().map(|m| m.get_display_mode()), Some(bmd_fourcc(*b"720p")));
        assert!(logs.iter().any(|(lvl, msg)| *lvl == LogLevel::Debug && msg == "Forced mode '720p'"));

        output.fail_iterator = true;
        assert!(Helper::match_display_mode(&mut (), &mut output, &unrelated_fmt, BMD_MODE_UNKNOWN).is_none());
    }
}
