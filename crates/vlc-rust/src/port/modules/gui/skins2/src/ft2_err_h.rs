//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_err.h`.
//!
//! Original upstream header:
//! - `modules/gui/skins2/src/ft2_err.h`: turn FreeType2 errors into strings
//! - Copyright (C) 2009 the VideoLAN team (Authors: JP Dinger)
//! - License provenance: GPL-2.0-or-later / LGPL-2.1-or-later (upstream VLC)
//!
//! Declares and provides `ft2_strerror`, mapping FreeType2 numeric error codes
//! to their human-readable diagnostic strings without relying on external FFI.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Fallback message returned by `ft2_strerror` when an error code is not listed
/// in the FreeType2 error definitions table (matching upstream `ft2_err.c`).
pub const FT2_UNKNOWN_ERROR_STR: &str = "An error freetype2 neglected to specify";

/// Non-contiguous FreeType2 error code to message table (`FT_NOERRORDEF_` / `FT_ERRORDEF_`).
pub const FT2_ERROR_TABLE: &[(u32, &str)] = &[
    (0x00, "no error"),
    (0x01, "cannot open resource"),
    (0x02, "unknown file format"),
    (0x03, "broken file"),
    (0x04, "invalid FreeType version"),
    (0x05, "module version is too low"),
    (0x06, "invalid argument"),
    (0x07, "unimplemented feature"),
    (0x08, "broken table"),
    (0x09, "broken offset within table"),
    (0x0A, "array allocation size too large"),
    (0x0B, "missing module"),
    (0x0C, "missing property"),
    (0x10, "invalid glyph index"),
    (0x11, "invalid character code"),
    (0x12, "unsupported glyph image format"),
    (0x13, "cannot render this glyph format"),
    (0x14, "invalid outline"),
    (0x15, "invalid composite glyph"),
    (0x16, "too many hints"),
    (0x17, "invalid pixel size"),
    (0x18, "invalid SVG document"),
    (0x20, "invalid object handle"),
    (0x21, "invalid library handle"),
    (0x22, "invalid module handle"),
    (0x23, "invalid face handle"),
    (0x24, "invalid size handle"),
    (0x25, "invalid glyph slot handle"),
    (0x26, "invalid charmap handle"),
    (0x27, "invalid cache manager handle"),
    (0x28, "invalid stream handle"),
    (0x30, "too many modules"),
    (0x31, "too many extensions"),
    (0x40, "out of memory"),
    (0x41, "unlisted object"),
    (0x51, "cannot open stream"),
    (0x52, "invalid stream seek"),
    (0x53, "invalid stream skip"),
    (0x54, "invalid stream read"),
    (0x55, "invalid stream operation"),
    (0x56, "invalid frame operation"),
    (0x57, "nested frame access"),
    (0x58, "invalid frame read"),
    (0x60, "raster uninitialized"),
    (0x61, "raster corrupted"),
    (0x62, "raster overflow"),
    (0x63, "negative height while rastering"),
    (0x70, "too many registered caches"),
    (0x80, "invalid opcode"),
    (0x81, "too few arguments"),
    (0x82, "stack overflow"),
    (0x83, "code overflow"),
    (0x84, "bad argument"),
    (0x85, "division by zero"),
    (0x86, "invalid reference"),
    (0x87, "found debug opcode"),
    (0x88, "found ENDF opcode in execution stream"),
    (0x89, "nested DEFS"),
    (0x8A, "invalid code range"),
    (0x8B, "execution context too long"),
    (0x8C, "too many function definitions"),
    (0x8D, "too many instruction definitions"),
    (0x8E, "SFNT font table missing"),
    (0x8F, "horizontal header (hhea) table missing"),
    (0x90, "locations (loca) table missing"),
    (0x91, "name table missing"),
    (0x92, "character map (cmap) table missing"),
    (0x93, "horizontal metrics (hmtx) table missing"),
    (0x94, "PostScript (post) table missing"),
    (0x95, "invalid horizontal metrics"),
    (0x96, "invalid character map (cmap) format"),
    (0x97, "invalid ppem value"),
    (0x98, "invalid vertical metrics"),
    (0x99, "could not find context"),
    (0x9A, "invalid PostScript (post) table format"),
    (0x9B, "invalid PostScript (post) table"),
    (0x9C, "found FDEF or IDEF opcode in glyf bytecode"),
    (0x9D, "missing bitmap in strike"),
    (0x9E, "SVG hooks have not been set"),
    (0xA0, "opcode syntax error"),
    (0xA1, "argument stack underflow"),
    (0xA2, "ignore"),
    (0xA3, "no Unicode glyph name found"),
    (0xA4, "glyph too big for hinting"),
    (0xB0, "`STARTFONT' field missing"),
    (0xB1, "`FONT' field missing"),
    (0xB2, "`SIZE' field missing"),
    (0xB3, "`FONTBOUNDINGBOX' field missing"),
    (0xB4, "`CHARS' field missing"),
    (0xB5, "`STARTCHAR' field missing"),
    (0xB6, "`ENCODING' field missing"),
    (0xB7, "`BBX' field missing"),
    (0xB8, "`BBX' too big"),
    (0xB9, "Font header corrupted or missing fields"),
    (0xBA, "Font glyphs corrupted or missing fields"),
];

/// Port of `const char *ft2_strerror(unsigned err);` from `ft2_err.h`.
///
/// Looks up `err` in the FreeType2 error definition table and returns the
/// corresponding static error description, or [`FT2_UNKNOWN_ERROR_STR`] if
/// the code is unknown.
pub const fn ft2_strerror(err: u32) -> &'static str {
    let mut i = 0;
    while i < FT2_ERROR_TABLE.len() {
        if FT2_ERROR_TABLE[i].0 == err {
            return FT2_ERROR_TABLE[i].1;
        }
        i += 1;
    }
    FT2_UNKNOWN_ERROR_STR
}

/// Strongly typed wrapper around a FreeType2 numeric error code.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Ft2Error(pub u32);

impl Ft2Error {
    /// Returns `true` when the error code represents FreeType2 success (`0`).
    pub const fn is_ok(self) -> bool {
        self.0 == 0
    }

    /// Returns the static human-readable message for this FreeType2 error code.
    pub const fn message(self) -> &'static str {
        ft2_strerror(self.0)
    }

    /// Converts this FreeType2 error code into a [`VlcError`].
    pub fn into_vlc_error(self) -> VlcError {
        match self.0 {
            0x06 | 0x84 => VlcError::InvalidArg(self.message().to_owned()),
            0x07 => VlcError::Unsupported(self.message().to_owned()),
            0x40 => VlcError::NoMem,
            0x01 | 0x51..=0x58 => VlcError::Io(self.message().to_owned()),
            _ => VlcError::Generic(format!("freetype2 error 0x{:02x}: {}", self.0, self.message())),
        }
    }
}

impl fmt::Display for Ft2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for Ft2Error {}

impl From<Ft2Error> for VlcError {
    fn from(err: Ft2Error) -> Self {
        err.into_vlc_error()
    }
}

/// Converts a FreeType2 status code (`0` = success) into a [`VlcResult`].
pub fn ft2_check(err: u32) -> VlcResult<()> {
    if err == 0 {
        Ok(())
    } else {
        Err(Ft2Error(err).into_vlc_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_error_codes_resolve() {
        assert_eq!(ft2_strerror(0x00), "no error");
        assert_eq!(ft2_strerror(0x01), "cannot open resource");
        assert_eq!(ft2_strerror(0x40), "out of memory");
        assert_eq!(ft2_strerror(0x8E), "SFNT font table missing");
        assert_eq!(
            ft2_strerror(0xBA),
            "Font glyphs corrupted or missing fields"
        );
    }

    #[test]
    fn unknown_and_gap_codes_return_fallback() {
        assert_eq!(ft2_strerror(0x0D), FT2_UNKNOWN_ERROR_STR);
        assert_eq!(ft2_strerror(0x1F), FT2_UNKNOWN_ERROR_STR);
        assert_eq!(ft2_strerror(0xFF), FT2_UNKNOWN_ERROR_STR);
        assert_eq!(ft2_strerror(u32::MAX), FT2_UNKNOWN_ERROR_STR);
    }

    #[test]
    fn error_table_is_sorted_and_non_empty() {
        assert!(!FT2_ERROR_TABLE.is_empty());
        for pair in FT2_ERROR_TABLE.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "error codes must be strictly ascending: 0x{:02x} vs 0x{:02x}",
                pair[0].0,
                pair[1].0
            );
            assert!(!pair[0].1.is_empty());
        }
        assert!(!FT2_ERROR_TABLE.last().expect("non-empty").1.is_empty());
    }

    #[test]
    fn vlc_result_and_display_mapping() {
        assert!(ft2_check(0).is_ok());
        assert_eq!(ft2_check(0x40), Err(VlcError::NoMem));
        assert_eq!(
            ft2_check(0x06),
            Err(VlcError::InvalidArg("invalid argument".to_owned()))
        );
        assert_eq!(
            ft2_check(0x07),
            Err(VlcError::Unsupported("unimplemented feature".to_owned()))
        );
        let err = Ft2Error(0x02);
        assert!(!err.is_ok());
        assert_eq!(err.to_string(), "unknown file format");
        assert!(matches!(VlcError::from(err), VlcError::Generic(_)));
    }
}
