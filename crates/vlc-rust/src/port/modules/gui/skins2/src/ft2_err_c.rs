//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_err.c`.
//!
//! Provide a `strerror()`-style lookup function for FreeType 2 error codes.
//!
//! Original C copyright (C) 2009 the VideoLAN team.
//! Authors: JP Dinger <jpd (at) videolan (dot) org>.
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option) any
//! later version (GPL-2.0-or-later / LGPL-2.1-or-later).

use crate::prelude::*;

/// Fallback message returned by [`ft2_strerror`] when an error code is not
/// present in FreeType 2's error definition table.
pub const FT2_UNKNOWN_ERROR: &str = "An error freetype2 neglected to specify";

/// Sparse table of `(error_code, error_string)` entries mirroring FreeType 2's
/// `FT_ERROR_DEFINITIONS_H` (`fterrdef.h`), ordered by numeric error code.
///
/// Mirrors the parallel `ft2_errorindex` and `ft2_errorstrings` tables in
/// upstream `modules/gui/skins2/src/ft2_err.c`.
pub const FT2_ERRORS: [(u16, &str); 95] = [
    // Generic errors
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
    // Glyph / character errors
    (0x10, "invalid glyph index"),
    (0x11, "invalid character code"),
    (0x12, "unsupported glyph image format"),
    (0x13, "cannot render this glyph format"),
    (0x14, "invalid outline"),
    (0x15, "invalid composite glyph"),
    (0x16, "too many hints"),
    (0x17, "invalid pixel size"),
    (0x18, "invalid SVG document"),
    // Handle errors
    (0x20, "invalid object handle"),
    (0x21, "invalid library handle"),
    (0x22, "invalid module handle"),
    (0x23, "invalid face handle"),
    (0x24, "invalid size handle"),
    (0x25, "invalid glyph slot handle"),
    (0x26, "invalid charmap handle"),
    (0x27, "invalid cache manager handle"),
    (0x28, "invalid stream handle"),
    // Driver errors
    (0x30, "too many modules"),
    (0x31, "too many extensions"),
    // Memory errors
    (0x40, "out of memory"),
    (0x41, "unlisted object"),
    // Stream errors
    (0x51, "cannot open stream"),
    (0x52, "invalid stream seek"),
    (0x53, "invalid stream skip"),
    (0x54, "invalid stream read"),
    (0x55, "invalid stream operation"),
    (0x56, "invalid frame operation"),
    (0x57, "nested frame access"),
    (0x58, "invalid frame read"),
    // Raster errors
    (0x60, "raster uninitialized"),
    (0x61, "raster corrupted"),
    (0x62, "raster overflow"),
    (0x63, "negative height while rastering"),
    // Cache errors
    (0x70, "too many registered caches"),
    // TrueType and SFNT errors
    (0x80, "invalid opcode"),
    (0x81, "too few arguments"),
    (0x82, "stack overflow"),
    (0x83, "code overflow"),
    (0x84, "bad argument"),
    (0x85, "division by zero"),
    (0x86, "invalid reference"),
    (0x87, "found DEBUG opcode"),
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
    // CFF, CID, and Type 1 errors
    (0xA0, "opcode syntax error"),
    (0xA1, "argument stack underflow"),
    (0xA2, "ignore"),
    (0xA3, "no Unicode glyph name found"),
    (0xA4, "glyph too big for hinting"),
    // BDF errors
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

/// Number of entries in [`FT2_ERRORS`] (mirrors `ft2_num_errors`).
pub const FT2_NUM_ERRORS: usize = FT2_ERRORS.len();

/// Return the human-readable FreeType 2 error description for `err`, or
/// [`FT2_UNKNOWN_ERROR`] if `err` is not in the sparse error table.
///
/// Mirrors `const char *ft2_strerror(unsigned err)` in
/// `modules/gui/skins2/src/ft2_err.c`.
pub fn ft2_strerror(err: u32) -> &'static str {
    let mut i = 0;
    while i < FT2_NUM_ERRORS {
        if (FT2_ERRORS[i].0 as u32) == err {
            return FT2_ERRORS[i].1;
        }
        i += 1;
    }
    FT2_UNKNOWN_ERROR
}

/// Convert a FreeType 2 error code into an optional [`VlcError`] (`None` for
/// `0` / `FT_Err_Ok`).
pub fn ft2_error_to_vlc(err: u32) -> Option<VlcError> {
    if err == 0 {
        return None;
    }
    let msg = ft2_strerror(err);
    Some(match err {
        0x40 => VlcError::NoMem,
        0x06 | 0x84 => VlcError::InvalidArg(msg.to_string()),
        0x07 => VlcError::Unsupported(msg.to_string()),
        0x01 | 0x51..=0x58 => VlcError::Io(msg.to_string()),
        _ => VlcError::Generic(msg.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_known_error_codes() {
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
    fn test_unknown_and_sparse_gaps() {
        for gap in [0x0D, 0x19, 0x29, 0x42, 0x50, 0x71, 0x9F, 0xBB, u32::MAX] {
            assert_eq!(ft2_strerror(gap), FT2_UNKNOWN_ERROR);
        }
    }

    #[test]
    fn test_table_strictly_sorted_and_nonempty_messages() {
        assert_eq!(FT2_NUM_ERRORS, FT2_ERRORS.len());
        assert!(!FT2_ERRORS.is_empty());
        for pair in FT2_ERRORS.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "error codes must be strictly ascending: {:#x} vs {:#x}",
                pair[0].0,
                pair[1].0
            );
        }
        for &(code, msg) in &FT2_ERRORS {
            assert!(!msg.is_empty(), "empty message for code {code:#x}");
            assert_eq!(ft2_strerror(code as u32), msg);
        }
    }

    #[test]
    fn test_vlc_error_mapping() {
        assert_eq!(ft2_error_to_vlc(0), None);
        assert_eq!(ft2_error_to_vlc(0x40), Some(VlcError::NoMem));
        assert_eq!(
            ft2_error_to_vlc(0x06),
            Some(VlcError::InvalidArg("invalid argument".to_string()))
        );
        assert_eq!(
            ft2_error_to_vlc(0x54),
            Some(VlcError::Io("invalid stream read".to_string()))
        );
        assert_eq!(
            ft2_error_to_vlc(0xDEAD),
            Some(VlcError::Generic(FT2_UNKNOWN_ERROR.to_string()))
        );
    }
}
