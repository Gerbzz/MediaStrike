//! Pure-Rust port of `videolan/vlc` header `modules/demux/mkv/lzokay.hpp`.
//!
//! Upstream provenance:
//! - Original `lzokay.hpp`: Copyright (c) 2018 Jack Andersen (`SPDX-License-Identifier: MIT`,
//!   <https://github.com/AxioDL/lzokay>)
//! - Integrated into VideoLAN VLC (`modules/demux/mkv/lzokay.hpp`) under VLC's
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing terms.
//!
//! This module ports the public result codes and decompression interface contract
//! declared in `lzokay.hpp` into safe, self-contained Rust.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Result status returned by `lzokay::decompress` (`lzokay::EResult`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum EResult {
    /// Back-reference offset exceeds the already-decoded output window.
    LookbehindOverrun = -4,
    /// Destination buffer is too small for the decompressed output.
    OutputOverrun = -3,
    /// Source buffer ended prematurely before reaching the LZO end-of-stream marker.
    InputOverrun = -2,
    /// Malformed compressed stream or general decompression failure.
    Error = -1,
    /// Decompression succeeded and consumed the entire input buffer.
    #[default]
    Success = 0,
    /// Decompression reached the end-of-stream marker with trailing unconsumed input bytes.
    InputNotConsumed = 1,
}

impl EResult {
    /// Returns the raw signed `i32` discriminant matching C++ `lzokay::EResult`.
    #[inline]
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// Converts a raw `i32` code into an `EResult`, if valid.
    #[inline]
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            -4 => Some(Self::LookbehindOverrun),
            -3 => Some(Self::OutputOverrun),
            -2 => Some(Self::InputOverrun),
            -1 => Some(Self::Error),
            0 => Some(Self::Success),
            1 => Some(Self::InputNotConsumed),
            _ => None,
        }
    }

    /// Returns `true` only when decompression completed cleanly (`EResult::Success`).
    #[inline]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    /// Returns `true` when decompression produced valid output (`Success` or `InputNotConsumed`).
    #[inline]
    pub const fn is_ok(self) -> bool {
        self.code() >= 0
    }

    /// Returns `true` when decompression failed with a negative error code.
    #[inline]
    pub const fn is_error(self) -> bool {
        self.code() < 0
    }

    /// Returns a human-readable diagnostic string for this result code.
    #[inline]
    pub const fn message(self) -> &'static str {
        match self {
            Self::LookbehindOverrun => "lzokay lookbehind overrun",
            Self::OutputOverrun => "lzokay output buffer overrun",
            Self::InputOverrun => "lzokay input buffer overrun",
            Self::Error => "lzokay decompression error",
            Self::Success => "lzokay success",
            Self::InputNotConsumed => "lzokay trailing input not consumed",
        }
    }

    /// Converts this status and produced byte count into a [`VlcResult<usize>`].
    ///
    /// Only [`EResult::Success`] maps to `Ok(out_size)`; all other variants
    /// (including [`EResult::InputNotConsumed`]) map to `Err`.
    #[inline]
    pub fn to_vlc_result(self, out_size: usize) -> VlcResult<usize> {
        if self.is_success() {
            Ok(out_size)
        } else {
            Err(VlcError::from(self))
        }
    }

    /// Converts this status and produced byte count into a [`VlcResult<usize>`],
    /// accepting [`EResult::InputNotConsumed`] as non-fatal.
    #[inline]
    pub fn to_vlc_result_allow_trailing(self, out_size: usize) -> VlcResult<usize> {
        if self.is_ok() {
            Ok(out_size)
        } else {
            Err(VlcError::from(self))
        }
    }
}

impl fmt::Display for EResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message(), self.code())
    }
}

impl std::error::Error for EResult {}

impl From<EResult> for i32 {
    #[inline]
    fn from(value: EResult) -> Self {
        value.code()
    }
}

impl TryFrom<i32> for EResult {
    type Error = VlcError;

    #[inline]
    fn try_from(value: i32) -> Result<Self, VlcError> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown lzokay::EResult code: {value}")))
    }
}

impl From<EResult> for VlcError {
    #[inline]
    fn from(value: EResult) -> Self {
        match value {
            EResult::LookbehindOverrun | EResult::OutputOverrun => {
                Self::InvalidArg(value.message().to_owned())
            }
            EResult::InputOverrun => Self::Eof,
            EResult::Error | EResult::Success | EResult::InputNotConsumed => {
                Self::Generic(value.message().to_owned())
            }
        }
    }
}

/// Safe Rust function pointer signature corresponding to `lzokay::decompress`:
/// `EResult decompress(const uint8_t* src, size_t src_size, uint8_t* dst, size_t dst_size, size_t& out_size)`.
pub type DecompressFn = fn(src: &[u8], dst: &mut [u8], out_size: &mut usize) -> EResult;

/// Outcome of a single decompression call pairing [`EResult`] with bytes written.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecompressOutcome {
    pub status: EResult,
    pub out_size: usize,
}

impl DecompressOutcome {
    /// Creates a new [`DecompressOutcome`].
    #[inline]
    pub const fn new(status: EResult, out_size: usize) -> Self {
        Self { status, out_size }
    }

    /// Converts this outcome into a strict [`VlcResult<usize>`].
    #[inline]
    pub fn into_vlc_result(self) -> VlcResult<usize> {
        self.status.to_vlc_result(self.out_size)
    }
}

/// Trait capturing the `lzokay::decompress` contract declared in `lzokay.hpp`.
pub trait LzokayDecompressor {
    /// Decompresses `src` into `dst`, writing the number of output bytes to `out_size`.
    fn decompress(&self, src: &[u8], dst: &mut [u8], out_size: &mut usize) -> EResult;
}

impl<F> LzokayDecompressor for F
where
    F: Fn(&[u8], &mut [u8], &mut usize) -> EResult,
{
    #[inline]
    fn decompress(&self, src: &[u8], dst: &mut [u8], out_size: &mut usize) -> EResult {
        (self)(src, dst, out_size)
    }
}

/// Invokes a [`LzokayDecompressor`] and returns both status and initialized output byte count.
#[inline]
pub fn invoke_decompress<D: LzokayDecompressor + ?Sized>(
    decoder: &D,
    src: &[u8],
    dst: &mut [u8],
) -> DecompressOutcome {
    let mut out_size = 0usize;
    let status = decoder.decompress(src, dst, &mut out_size);
    DecompressOutcome::new(status, out_size.min(dst.len()))
}

/// Invokes a [`LzokayDecompressor`] and returns a [`VlcResult<usize>`] on strict success.
#[inline]
pub fn decompress_slice<D: LzokayDecompressor + ?Sized>(
    decoder: &D,
    src: &[u8],
    dst: &mut [u8],
) -> VlcResult<usize> {
    invoke_decompress(decoder, src, dst).into_vlc_result()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eresult_discriminants_and_roundtrip() {
        let cases = [
            (EResult::LookbehindOverrun, -4),
            (EResult::OutputOverrun, -3),
            (EResult::InputOverrun, -2),
            (EResult::Error, -1),
            (EResult::Success, 0),
            (EResult::InputNotConsumed, 1),
        ];

        for (variant, expected_code) in cases {
            assert_eq!(variant.code(), expected_code);
            assert_eq!(i32::from(variant), expected_code);
            assert_eq!(EResult::from_code(expected_code), Some(variant));
            assert_eq!(EResult::try_from(expected_code), Ok(variant));
        }

        assert_eq!(EResult::from_code(-5), None);
        assert_eq!(EResult::from_code(2), None);
        assert!(matches!(EResult::try_from(42), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn eresult_classification_and_vlc_mapping() {
        assert_eq!(EResult::default(), EResult::Success);
        assert!(EResult::Success.is_success());
        assert!(EResult::Success.is_ok());
        assert!(!EResult::Success.is_error());

        assert!(!EResult::InputNotConsumed.is_success());
        assert!(EResult::InputNotConsumed.is_ok());
        assert!(!EResult::InputNotConsumed.is_error());

        for err in [
            EResult::LookbehindOverrun,
            EResult::OutputOverrun,
            EResult::InputOverrun,
            EResult::Error,
        ] {
            assert!(!err.is_success());
            assert!(!err.is_ok());
            assert!(err.is_error());
            assert!(err.to_vlc_result(12).is_err());
            assert!(err.to_vlc_result_allow_trailing(12).is_err());
        }

        assert_eq!(EResult::Success.to_vlc_result(16), Ok(16));
        assert!(EResult::InputNotConsumed.to_vlc_result(16).is_err());
        assert_eq!(EResult::InputNotConsumed.to_vlc_result_allow_trailing(16), Ok(16));
        assert_eq!(VlcError::from(EResult::InputOverrun), VlcError::Eof);
    }

    #[test]
    fn eresult_ordering_and_display() {
        assert!(EResult::LookbehindOverrun < EResult::OutputOverrun);
        assert!(EResult::OutputOverrun < EResult::InputOverrun);
        assert!(EResult::InputOverrun < EResult::Error);
        assert!(EResult::Error < EResult::Success);
        assert!(EResult::Success < EResult::InputNotConsumed);

        let formatted = format!("{}", EResult::OutputOverrun);
        assert!(formatted.contains("output buffer overrun"));
        assert!(formatted.contains("-3"));
        let err_ref: &dyn std::error::Error = &EResult::LookbehindOverrun;
        assert!(err_ref.source().is_none());
    }

    #[test]
    fn decompressor_contract_helper_clamps_and_reports() {
        let copy_decoder: DecompressFn = |src, dst, out_size| {
            if src.len() > dst.len() {
                *out_size = dst.len();
                return EResult::OutputOverrun;
            }
            dst[..src.len()].copy_from_slice(src);
            *out_size = src.len();
            EResult::Success
        };

        let mut dst = [0u8; 4];
        let ok = invoke_decompress(&copy_decoder, b"abcd", &mut dst);
        assert_eq!(ok, DecompressOutcome::new(EResult::Success, 4));
        assert_eq!(&dst, b"abcd");
        assert_eq!(decompress_slice(&copy_decoder, b"xy", &mut dst), Ok(2));

        let mut small = [0u8; 2];
        let err = decompress_slice(&copy_decoder, b"abcd", &mut small);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
