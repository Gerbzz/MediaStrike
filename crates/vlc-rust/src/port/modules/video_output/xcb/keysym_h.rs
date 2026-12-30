//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/keysym.h`.
//!
//! Legacy X11 KeySym to Unicode (UCS / UTF-32) mapping table for XCB keyboard
//! translation, sorted in strictly ascending order by X11 KeySym.
//!
//! Upstream provenance: `videolan/vlc` (`modules/video_output/xcb/keysym.h`),
//! licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Single mapping entry between a legacy X11 KeySym and its Unicode code point.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct KeysymMapping {
    /// X11 KeySym (`uint32_t x11` in `vlc_xkb_convert_keysym`).
    pub x11: u32,
    /// Corresponding Unicode code point (`uint32_t vlc` in `vlc_xkb_convert_keysym`).
    pub vlc: u32,
}

impl KeysymMapping {
    /// Constructs a new KeySym-to-Unicode mapping entry.
    pub const fn new(x11: u32, vlc: u32) -> Self {
        Self { x11, vlc }
    }

    /// Converts the target Unicode code point into a Rust `char`, if valid.
    pub const fn unicode_char(self) -> Option<char> {
        char::from_u32(self.vlc)
    }
}

/// Sorted table of legacy X11 KeySym values outside the direct Latin-1 and
/// `0x0100_0000 | ucs` Unicode ranges, mapped to Unicode code points.
///
/// Entries are ordered from the smallest to the largest X11 KeySym so binary
/// search (`lookup_legacy_keysym`) operates in `O(log n)` time.
pub const LEGACY_KEYSYM_MAP: &[KeysymMapping] = &[
    // XK_Aogonek             : LATIN CAPITAL LETTER A WITH OGONEK
    KeysymMapping { x11: 0x0000_01a1, vlc: 0x0104 },
    // XK_breve               : BREVE
    KeysymMapping { x11: 0x0000_01a2, vlc: 0x02d8 },
    // XK_Lstroke             : LATIN CAPITAL LETTER L WITH STROKE
    KeysymMapping { x11: 0x0000_01a3, vlc: 0x0141 },
    // XK_Lcaron              : LATIN CAPITAL LETTER L WITH CARON
    KeysymMapping { x11: 0x0000_01a5, vlc: 0x013d },
    // XK_Sacute              : LATIN CAPITAL LETTER S WITH ACUTE
    KeysymMapping { x11: 0x0000_01a6, vlc: 0x015a },
    // XK_Scaron              : LATIN CAPITAL LETTER S WITH CARON
    KeysymMapping { x11: 0x0000_01a9, vlc: 0x0160 },
    // XK_Scedilla            : LATIN CAPITAL LETTER S WITH CEDILLA
    KeysymMapping { x11: 0x0000_01aa, vlc: 0x015e },
    // XK_Tcaron              : LATIN CAPITAL LETTER T WITH CARON
    KeysymMapping { x11: 0x0000_01ab, vlc: 0x0164 },
    // XK_Zacute              : LATIN CAPITAL LETTER Z WITH ACUTE
    KeysymMapping { x11: 0x0000_01ac, vlc: 0x0179 },
    // XK_Zcaron              : LATIN CAPITAL LETTER Z WITH CARON
    KeysymMapping { x11: 0x0000_01ae, vlc: 0x017d },
    // XK_Zabovedot           : LATIN CAPITAL LETTER Z WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_01af, vlc: 0x017b },
    // XK_aogonek             : LATIN SMALL LETTER A WITH OGONEK
    KeysymMapping { x11: 0x0000_01b1, vlc: 0x0105 },
    // XK_ogonek              : OGONEK
    KeysymMapping { x11: 0x0000_01b2, vlc: 0x02db },
    // XK_lstroke             : LATIN SMALL LETTER L WITH STROKE
    KeysymMapping { x11: 0x0000_01b3, vlc: 0x0142 },
    // XK_lcaron              : LATIN SMALL LETTER L WITH CARON
    KeysymMapping { x11: 0x0000_01b5, vlc: 0x013e },
    // XK_sacute              : LATIN SMALL LETTER S WITH ACUTE
    KeysymMapping { x11: 0x0000_01b6, vlc: 0x015b },
    // XK_caron               : CARON
    KeysymMapping { x11: 0x0000_01b7, vlc: 0x02c7 },
    // XK_scaron              : LATIN SMALL LETTER S WITH CARON
    KeysymMapping { x11: 0x0000_01b9, vlc: 0x0161 },
    // XK_scedilla            : LATIN SMALL LETTER S WITH CEDILLA
    KeysymMapping { x11: 0x0000_01ba, vlc: 0x015f },
    // XK_tcaron              : LATIN SMALL LETTER T WITH CARON
    KeysymMapping { x11: 0x0000_01bb, vlc: 0x0165 },
    // XK_zacute              : LATIN SMALL LETTER Z WITH ACUTE
    KeysymMapping { x11: 0x0000_01bc, vlc: 0x017a },
    // XK_doubleacute         : DOUBLE ACUTE ACCENT
    KeysymMapping { x11: 0x0000_01bd, vlc: 0x02dd },
    // XK_zcaron              : LATIN SMALL LETTER Z WITH CARON
    KeysymMapping { x11: 0x0000_01be, vlc: 0x017e },
    // XK_zabovedot           : LATIN SMALL LETTER Z WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_01bf, vlc: 0x017c },
    // XK_Racute              : LATIN CAPITAL LETTER R WITH ACUTE
    KeysymMapping { x11: 0x0000_01c0, vlc: 0x0154 },
    // XK_Abreve              : LATIN CAPITAL LETTER A WITH BREVE
    KeysymMapping { x11: 0x0000_01c3, vlc: 0x0102 },
    // XK_Lacute              : LATIN CAPITAL LETTER L WITH ACUTE
    KeysymMapping { x11: 0x0000_01c5, vlc: 0x0139 },
    // XK_Cacute              : LATIN CAPITAL LETTER C WITH ACUTE
    KeysymMapping { x11: 0x0000_01c6, vlc: 0x0106 },
    // XK_Ccaron              : LATIN CAPITAL LETTER C WITH CARON
    KeysymMapping { x11: 0x0000_01c8, vlc: 0x010c },
    // XK_Eogonek             : LATIN CAPITAL LETTER E WITH OGONEK
    KeysymMapping { x11: 0x0000_01ca, vlc: 0x0118 },
    // XK_Ecaron              : LATIN CAPITAL LETTER E WITH CARON
    KeysymMapping { x11: 0x0000_01cc, vlc: 0x011a },
    // XK_Dcaron              : LATIN CAPITAL LETTER D WITH CARON
    KeysymMapping { x11: 0x0000_01cf, vlc: 0x010e },
    // XK_Dstroke             : LATIN CAPITAL LETTER D WITH STROKE
    KeysymMapping { x11: 0x0000_01d0, vlc: 0x0110 },
    // XK_Nacute              : LATIN CAPITAL LETTER N WITH ACUTE
    KeysymMapping { x11: 0x0000_01d1, vlc: 0x0143 },
    // XK_Ncaron              : LATIN CAPITAL LETTER N WITH CARON
    KeysymMapping { x11: 0x0000_01d2, vlc: 0x0147 },
    // XK_Odoubleacute        : LATIN CAPITAL LETTER O WITH DOUBLE ACUTE
    KeysymMapping { x11: 0x0000_01d5, vlc: 0x0150 },
    // XK_Rcaron              : LATIN CAPITAL LETTER R WITH CARON
    KeysymMapping { x11: 0x0000_01d8, vlc: 0x0158 },
    // XK_Uring               : LATIN CAPITAL LETTER U WITH RING ABOVE
    KeysymMapping { x11: 0x0000_01d9, vlc: 0x016e },
    // XK_Udoubleacute        : LATIN CAPITAL LETTER U WITH DOUBLE ACUTE
    KeysymMapping { x11: 0x0000_01db, vlc: 0x0170 },
    // XK_Tcedilla            : LATIN CAPITAL LETTER T WITH CEDILLA
    KeysymMapping { x11: 0x0000_01de, vlc: 0x0162 },
    // XK_racute              : LATIN SMALL LETTER R WITH ACUTE
    KeysymMapping { x11: 0x0000_01e0, vlc: 0x0155 },
    // XK_abreve              : LATIN SMALL LETTER A WITH BREVE
    KeysymMapping { x11: 0x0000_01e3, vlc: 0x0103 },
    // XK_lacute              : LATIN SMALL LETTER L WITH ACUTE
    KeysymMapping { x11: 0x0000_01e5, vlc: 0x013a },
    // XK_cacute              : LATIN SMALL LETTER C WITH ACUTE
    KeysymMapping { x11: 0x0000_01e6, vlc: 0x0107 },
    // XK_ccaron              : LATIN SMALL LETTER C WITH CARON
    KeysymMapping { x11: 0x0000_01e8, vlc: 0x010d },
    // XK_eogonek             : LATIN SMALL LETTER E WITH OGONEK
    KeysymMapping { x11: 0x0000_01ea, vlc: 0x0119 },
    // XK_ecaron              : LATIN SMALL LETTER E WITH CARON
    KeysymMapping { x11: 0x0000_01ec, vlc: 0x011b },
    // XK_dcaron              : LATIN SMALL LETTER D WITH CARON
    KeysymMapping { x11: 0x0000_01ef, vlc: 0x010f },
    // XK_dstroke             : LATIN SMALL LETTER D WITH STROKE
    KeysymMapping { x11: 0x0000_01f0, vlc: 0x0111 },
    // XK_nacute              : LATIN SMALL LETTER N WITH ACUTE
    KeysymMapping { x11: 0x0000_01f1, vlc: 0x0144 },
    // XK_ncaron              : LATIN SMALL LETTER N WITH CARON
    KeysymMapping { x11: 0x0000_01f2, vlc: 0x0148 },
    // XK_odoubleacute        : LATIN SMALL LETTER O WITH DOUBLE ACUTE
    KeysymMapping { x11: 0x0000_01f5, vlc: 0x0151 },
    // XK_rcaron              : LATIN SMALL LETTER R WITH CARON
    KeysymMapping { x11: 0x0000_01f8, vlc: 0x0159 },
    // XK_uring               : LATIN SMALL LETTER U WITH RING ABOVE
    KeysymMapping { x11: 0x0000_01f9, vlc: 0x016f },
    // XK_udoubleacute        : LATIN SMALL LETTER U WITH DOUBLE ACUTE
    KeysymMapping { x11: 0x0000_01fb, vlc: 0x0171 },
    // XK_tcedilla            : LATIN SMALL LETTER T WITH CEDILLA
    KeysymMapping { x11: 0x0000_01fe, vlc: 0x0163 },
    // XK_abovedot            : DOT ABOVE
    KeysymMapping { x11: 0x0000_01ff, vlc: 0x02d9 },
    // XK_Hstroke             : LATIN CAPITAL LETTER H WITH STROKE
    KeysymMapping { x11: 0x0000_02a1, vlc: 0x0126 },
    // XK_Hcircumflex         : LATIN CAPITAL LETTER H WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02a6, vlc: 0x0124 },
    // XK_Iabovedot           : LATIN CAPITAL LETTER I WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_02a9, vlc: 0x0130 },
    // XK_Gbreve              : LATIN CAPITAL LETTER G WITH BREVE
    KeysymMapping { x11: 0x0000_02ab, vlc: 0x011e },
    // XK_Jcircumflex         : LATIN CAPITAL LETTER J WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02ac, vlc: 0x0134 },
    // XK_hstroke             : LATIN SMALL LETTER H WITH STROKE
    KeysymMapping { x11: 0x0000_02b1, vlc: 0x0127 },
    // XK_hcircumflex         : LATIN SMALL LETTER H WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02b6, vlc: 0x0125 },
    // XK_idotless            : LATIN SMALL LETTER DOTLESS I
    KeysymMapping { x11: 0x0000_02b9, vlc: 0x0131 },
    // XK_gbreve              : LATIN SMALL LETTER G WITH BREVE
    KeysymMapping { x11: 0x0000_02bb, vlc: 0x011f },
    // XK_jcircumflex         : LATIN SMALL LETTER J WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02bc, vlc: 0x0135 },
    // XK_Cabovedot           : LATIN CAPITAL LETTER C WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_02c5, vlc: 0x010a },
    // XK_Ccircumflex         : LATIN CAPITAL LETTER C WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02c6, vlc: 0x0108 },
    // XK_Gabovedot           : LATIN CAPITAL LETTER G WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_02d5, vlc: 0x0120 },
    // XK_Gcircumflex         : LATIN CAPITAL LETTER G WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02d8, vlc: 0x011c },
    // XK_Ubreve              : LATIN CAPITAL LETTER U WITH BREVE
    KeysymMapping { x11: 0x0000_02dd, vlc: 0x016c },
    // XK_Scircumflex         : LATIN CAPITAL LETTER S WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02de, vlc: 0x015c },
    // XK_cabovedot           : LATIN SMALL LETTER C WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_02e5, vlc: 0x010b },
    // XK_ccircumflex         : LATIN SMALL LETTER C WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02e6, vlc: 0x0109 },
    // XK_gabovedot           : LATIN SMALL LETTER G WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_02f5, vlc: 0x0121 },
    // XK_gcircumflex         : LATIN SMALL LETTER G WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02f8, vlc: 0x011d },
    // XK_ubreve              : LATIN SMALL LETTER U WITH BREVE
    KeysymMapping { x11: 0x0000_02fd, vlc: 0x016d },
    // XK_scircumflex         : LATIN SMALL LETTER S WITH CIRCUMFLEX
    KeysymMapping { x11: 0x0000_02fe, vlc: 0x015d },
    // XK_kra                 : LATIN SMALL LETTER KRA
    KeysymMapping { x11: 0x0000_03a2, vlc: 0x0138 },
    // XK_Rcedilla            : LATIN CAPITAL LETTER R WITH CEDILLA
    KeysymMapping { x11: 0x0000_03a3, vlc: 0x0156 },
    // XK_Itilde              : LATIN CAPITAL LETTER I WITH TILDE
    KeysymMapping { x11: 0x0000_03a5, vlc: 0x0128 },
    // XK_Lcedilla            : LATIN CAPITAL LETTER L WITH CEDILLA
    KeysymMapping { x11: 0x0000_03a6, vlc: 0x013b },
    // XK_Emacron             : LATIN CAPITAL LETTER E WITH MACRON
    KeysymMapping { x11: 0x0000_03aa, vlc: 0x0112 },
    // XK_Gcedilla            : LATIN CAPITAL LETTER G WITH CEDILLA
    KeysymMapping { x11: 0x0000_03ab, vlc: 0x0122 },
    // XK_Tslash              : LATIN CAPITAL LETTER T WITH STROKE
    KeysymMapping { x11: 0x0000_03ac, vlc: 0x0166 },
    // XK_rcedilla            : LATIN SMALL LETTER R WITH CEDILLA
    KeysymMapping { x11: 0x0000_03b3, vlc: 0x0157 },
    // XK_itilde              : LATIN SMALL LETTER I WITH TILDE
    KeysymMapping { x11: 0x0000_03b5, vlc: 0x0129 },
    // XK_lcedilla            : LATIN SMALL LETTER L WITH CEDILLA
    KeysymMapping { x11: 0x0000_03b6, vlc: 0x013c },
    // XK_emacron             : LATIN SMALL LETTER E WITH MACRON
    KeysymMapping { x11: 0x0000_03ba, vlc: 0x0113 },
    // XK_gcedilla            : LATIN SMALL LETTER G WITH CEDILLA
    KeysymMapping { x11: 0x0000_03bb, vlc: 0x0123 },
    // XK_tslash              : LATIN SMALL LETTER T WITH STROKE
    KeysymMapping { x11: 0x0000_03bc, vlc: 0x0167 },
    // XK_ENG                 : LATIN CAPITAL LETTER ENG
    KeysymMapping { x11: 0x0000_03bd, vlc: 0x014a },
    // XK_eng                 : LATIN SMALL LETTER ENG
    KeysymMapping { x11: 0x0000_03bf, vlc: 0x014b },
    // XK_Amacron             : LATIN CAPITAL LETTER A WITH MACRON
    KeysymMapping { x11: 0x0000_03c0, vlc: 0x0100 },
    // XK_Iogonek             : LATIN CAPITAL LETTER I WITH OGONEK
    KeysymMapping { x11: 0x0000_03c7, vlc: 0x012e },
    // XK_Eabovedot           : LATIN CAPITAL LETTER E WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_03cc, vlc: 0x0116 },
    // XK_Imacron             : LATIN CAPITAL LETTER I WITH MACRON
    KeysymMapping { x11: 0x0000_03cf, vlc: 0x012a },
    // XK_Ncedilla            : LATIN CAPITAL LETTER N WITH CEDILLA
    KeysymMapping { x11: 0x0000_03d1, vlc: 0x0145 },
    // XK_Omacron             : LATIN CAPITAL LETTER O WITH MACRON
    KeysymMapping { x11: 0x0000_03d2, vlc: 0x014c },
    // XK_Kcedilla            : LATIN CAPITAL LETTER K WITH CEDILLA
    KeysymMapping { x11: 0x0000_03d3, vlc: 0x0136 },
    // XK_Uogonek             : LATIN CAPITAL LETTER U WITH OGONEK
    KeysymMapping { x11: 0x0000_03d9, vlc: 0x0172 },
    // XK_Utilde              : LATIN CAPITAL LETTER U WITH TILDE
    KeysymMapping { x11: 0x0000_03dd, vlc: 0x0168 },
    // XK_Umacron             : LATIN CAPITAL LETTER U WITH MACRON
    KeysymMapping { x11: 0x0000_03de, vlc: 0x016a },
    // XK_amacron             : LATIN SMALL LETTER A WITH MACRON
    KeysymMapping { x11: 0x0000_03e0, vlc: 0x0101 },
    // XK_iogonek             : LATIN SMALL LETTER I WITH OGONEK
    KeysymMapping { x11: 0x0000_03e7, vlc: 0x012f },
    // XK_eabovedot           : LATIN SMALL LETTER E WITH DOT ABOVE
    KeysymMapping { x11: 0x0000_03ec, vlc: 0x0117 },
    // XK_imacron             : LATIN SMALL LETTER I WITH MACRON
    KeysymMapping { x11: 0x0000_03ef, vlc: 0x012b },
    // XK_ncedilla            : LATIN SMALL LETTER N WITH CEDILLA
    KeysymMapping { x11: 0x0000_03f1, vlc: 0x0146 },
    // XK_omacron             : LATIN SMALL LETTER O WITH MACRON
    KeysymMapping { x11: 0x0000_03f2, vlc: 0x014d },
    // XK_kcedilla            : LATIN SMALL LETTER K WITH CEDILLA
    KeysymMapping { x11: 0x0000_03f3, vlc: 0x0137 },
    // XK_uogonek             : LATIN SMALL LETTER U WITH OGONEK
    KeysymMapping { x11: 0x0000_03f9, vlc: 0x0173 },
    // XK_utilde              : LATIN SMALL LETTER U WITH TILDE
    KeysymMapping { x11: 0x0000_03fd, vlc: 0x0169 },
    // XK_umacron             : LATIN SMALL LETTER U WITH MACRON
    KeysymMapping { x11: 0x0000_03fe, vlc: 0x016b },
    // XK_overline            : OVERLINE
    KeysymMapping { x11: 0x0000_047e, vlc: 0x203e },
    // XK_kana_fullstop       : IDEOGRAPHIC FULL STOP
    KeysymMapping { x11: 0x0000_04a1, vlc: 0x3002 },
    // XK_kana_openingbracket : LEFT CORNER BRACKET
    KeysymMapping { x11: 0x0000_04a2, vlc: 0x300c },
    // XK_kana_closingbracket : RIGHT CORNER BRACKET
    KeysymMapping { x11: 0x0000_04a3, vlc: 0x300d },
    // XK_kana_comma          : IDEOGRAPHIC COMMA
    KeysymMapping { x11: 0x0000_04a4, vlc: 0x3001 },
    // XK_kana_conjunctive    : KATAKANA MIDDLE DOT
    KeysymMapping { x11: 0x0000_04a5, vlc: 0x30fb },
    // XK_kana_WO             : KATAKANA LETTER WO
    KeysymMapping { x11: 0x0000_04a6, vlc: 0x30f2 },
    // XK_kana_a              : KATAKANA LETTER SMALL A
    KeysymMapping { x11: 0x0000_04a7, vlc: 0x30a1 },
    // XK_kana_i              : KATAKANA LETTER SMALL I
    KeysymMapping { x11: 0x0000_04a8, vlc: 0x30a3 },
    // XK_kana_u              : KATAKANA LETTER SMALL U
    KeysymMapping { x11: 0x0000_04a9, vlc: 0x30a5 },
    // XK_kana_e              : KATAKANA LETTER SMALL E
    KeysymMapping { x11: 0x0000_04aa, vlc: 0x30a7 },
    // XK_kana_o              : KATAKANA LETTER SMALL O
    KeysymMapping { x11: 0x0000_04ab, vlc: 0x30a9 },
    // XK_kana_ya             : KATAKANA LETTER SMALL YA
    KeysymMapping { x11: 0x0000_04ac, vlc: 0x30e3 },
    // XK_kana_yu             : KATAKANA LETTER SMALL YU
    KeysymMapping { x11: 0x0000_04ad, vlc: 0x30e5 },
    // XK_kana_yo             : KATAKANA LETTER SMALL YO
    KeysymMapping { x11: 0x0000_04ae, vlc: 0x30e7 },
    // XK_kana_tsu            : KATAKANA LETTER SMALL TU
    KeysymMapping { x11: 0x0000_04af, vlc: 0x30c3 },
    // XK_prolongedsound      : KATAKANA-HIRAGANA PROLONGED SOUND MARK
    KeysymMapping { x11: 0x0000_04b0, vlc: 0x30fc },
    // XK_kana_A              : KATAKANA LETTER A
    KeysymMapping { x11: 0x0000_04b1, vlc: 0x30a2 },
    // XK_kana_I              : KATAKANA LETTER I
    KeysymMapping { x11: 0x0000_04b2, vlc: 0x30a4 },
    // XK_kana_U              : KATAKANA LETTER U
    KeysymMapping { x11: 0x0000_04b3, vlc: 0x30a6 },
    // XK_kana_E              : KATAKANA LETTER E
    KeysymMapping { x11: 0x0000_04b4, vlc: 0x30a8 },
    // XK_kana_O              : KATAKANA LETTER O
    KeysymMapping { x11: 0x0000_04b5, vlc: 0x30aa },
    // XK_kana_KA             : KATAKANA LETTER KA
    KeysymMapping { x11: 0x0000_04b6, vlc: 0x30ab },
    // XK_kana_KI             : KATAKANA LETTER KI
    KeysymMapping { x11: 0x0000_04b7, vlc: 0x30ad },
    // XK_kana_KU             : KATAKANA LETTER KU
    KeysymMapping { x11: 0x0000_04b8, vlc: 0x30af },
    // XK_kana_KE             : KATAKANA LETTER KE
    KeysymMapping { x11: 0x0000_04b9, vlc: 0x30b1 },
    // XK_kana_KO             : KATAKANA LETTER KO
    KeysymMapping { x11: 0x0000_04ba, vlc: 0x30b3 },
    // XK_kana_SA             : KATAKANA LETTER SA
    KeysymMapping { x11: 0x0000_04bb, vlc: 0x30b5 },
    // XK_kana_SHI            : KATAKANA LETTER SI
    KeysymMapping { x11: 0x0000_04bc, vlc: 0x30b7 },
    // XK_kana_SU             : KATAKANA LETTER SU
    KeysymMapping { x11: 0x0000_04bd, vlc: 0x30b9 },
    // XK_kana_SE             : KATAKANA LETTER SE
    KeysymMapping { x11: 0x0000_04be, vlc: 0x30bb },
    // XK_kana_SO             : KATAKANA LETTER SO
    KeysymMapping { x11: 0x0000_04bf, vlc: 0x30bd },
    // XK_kana_TA             : KATAKANA LETTER TA
    KeysymMapping { x11: 0x0000_04c0, vlc: 0x30bf },
    // XK_kana_CHI            : KATAKANA LETTER TI
    KeysymMapping { x11: 0x0000_04c1, vlc: 0x30c1 },
    // XK_kana_TSU            : KATAKANA LETTER TU
    KeysymMapping { x11: 0x0000_04c2, vlc: 0x30c4 },
    // XK_kana_TE             : KATAKANA LETTER TE
    KeysymMapping { x11: 0x0000_04c3, vlc: 0x30c6 },
    // XK_kana_TO             : KATAKANA LETTER TO
    KeysymMapping { x11: 0x0000_04c4, vlc: 0x30c8 },
    // XK_kana_NA             : KATAKANA LETTER NA
    KeysymMapping { x11: 0x0000_04c5, vlc: 0x30ca },
    // XK_kana_NI             : KATAKANA LETTER NI
    KeysymMapping { x11: 0x0000_04c6, vlc: 0x30cb },
    // XK_kana_NU             : KATAKANA LETTER NU
    KeysymMapping { x11: 0x0000_04c7, vlc: 0x30cc },
    // XK_kana_NE             : KATAKANA LETTER NE
    KeysymMapping { x11: 0x0000_04c8, vlc: 0x30cd },
    // XK_kana_NO             : KATAKANA LETTER NO
    KeysymMapping { x11: 0x0000_04c9, vlc: 0x30ce },
    // XK_kana_HA             : KATAKANA LETTER HA
    KeysymMapping { x11: 0x0000_04ca, vlc: 0x30cf },
    // XK_kana_HI             : KATAKANA LETTER HI
    KeysymMapping { x11: 0x0000_04cb, vlc: 0x30d2 },
    // XK_kana_FU             : KATAKANA LETTER HU
    KeysymMapping { x11: 0x0000_04cc, vlc: 0x30d5 },
    // XK_kana_HE             : KATAKANA LETTER HE
    KeysymMapping { x11: 0x0000_04cd, vlc: 0x30d8 },
    // XK_kana_HO             : KATAKANA LETTER HO
    KeysymMapping { x11: 0x0000_04ce, vlc: 0x30db },
    // XK_kana_MA             : KATAKANA LETTER MA
    KeysymMapping { x11: 0x0000_04cf, vlc: 0x30de },
    // XK_kana_MI             : KATAKANA LETTER MI
    KeysymMapping { x11: 0x0000_04d0, vlc: 0x30df },
    // XK_kana_MU             : KATAKANA LETTER MU
    KeysymMapping { x11: 0x0000_04d1, vlc: 0x30e0 },
    // XK_kana_ME             : KATAKANA LETTER ME
    KeysymMapping { x11: 0x0000_04d2, vlc: 0x30e1 },
    // XK_kana_MO             : KATAKANA LETTER MO
    KeysymMapping { x11: 0x0000_04d3, vlc: 0x30e2 },
    // XK_kana_YA             : KATAKANA LETTER YA
    KeysymMapping { x11: 0x0000_04d4, vlc: 0x30e4 },
    // XK_kana_YU             : KATAKANA LETTER YU
    KeysymMapping { x11: 0x0000_04d5, vlc: 0x30e6 },
    // XK_kana_YO             : KATAKANA LETTER YO
    KeysymMapping { x11: 0x0000_04d6, vlc: 0x30e8 },
    // XK_kana_RA             : KATAKANA LETTER RA
    KeysymMapping { x11: 0x0000_04d7, vlc: 0x30e9 },
    // XK_kana_RI             : KATAKANA LETTER RI
    KeysymMapping { x11: 0x0000_04d8, vlc: 0x30ea },
    // XK_kana_RU             : KATAKANA LETTER RU
    KeysymMapping { x11: 0x0000_04d9, vlc: 0x30eb },
    // XK_kana_RE             : KATAKANA LETTER RE
    KeysymMapping { x11: 0x0000_04da, vlc: 0x30ec },
    // XK_kana_RO             : KATAKANA LETTER RO
    KeysymMapping { x11: 0x0000_04db, vlc: 0x30ed },
    // XK_kana_WA             : KATAKANA LETTER WA
    KeysymMapping { x11: 0x0000_04dc, vlc: 0x30ef },
    // XK_kana_N              : KATAKANA LETTER N
    KeysymMapping { x11: 0x0000_04dd, vlc: 0x30f3 },
    // XK_voicedsound         : KATAKANA-HIRAGANA VOICED SOUND MARK
    KeysymMapping { x11: 0x0000_04de, vlc: 0x309b },
    // XK_semivoicedsound     : KATAKANA-HIRAGANA SEMI-VOICED SOUND MARK
    KeysymMapping { x11: 0x0000_04df, vlc: 0x309c },
    // XK_Arabic_comma        : ARABIC COMMA
    KeysymMapping { x11: 0x0000_05ac, vlc: 0x060c },
    // XK_Arabic_semicolon    : ARABIC SEMICOLON
    KeysymMapping { x11: 0x0000_05bb, vlc: 0x061b },
    // XK_Arabic_question_mark: ARABIC QUESTION MARK
    KeysymMapping { x11: 0x0000_05bf, vlc: 0x061f },
    // XK_Arabic_hamza        : ARABIC LETTER HAMZA
    KeysymMapping { x11: 0x0000_05c1, vlc: 0x0621 },
    // XK_Arabic_maddaonalef  : ARABIC LETTER ALEF WITH MADDA ABOVE
    KeysymMapping { x11: 0x0000_05c2, vlc: 0x0622 },
    // XK_Arabic_hamzaonalef  : ARABIC LETTER ALEF WITH HAMZA ABOVE
    KeysymMapping { x11: 0x0000_05c3, vlc: 0x0623 },
    // XK_Arabic_hamzaonwaw   : ARABIC LETTER WAW WITH HAMZA ABOVE
    KeysymMapping { x11: 0x0000_05c4, vlc: 0x0624 },
    // XK_Arabic_hamzaunderalef: ARABIC LETTER ALEF WITH HAMZA BELOW
    KeysymMapping { x11: 0x0000_05c5, vlc: 0x0625 },
    // XK_Arabic_hamzaonyeh   : ARABIC LETTER YEH WITH HAMZA ABOVE
    KeysymMapping { x11: 0x0000_05c6, vlc: 0x0626 },
    // XK_Arabic_alef         : ARABIC LETTER ALEF
    KeysymMapping { x11: 0x0000_05c7, vlc: 0x0627 },
    // XK_Arabic_beh          : ARABIC LETTER BEH
    KeysymMapping { x11: 0x0000_05c8, vlc: 0x0628 },
    // XK_Arabic_tehmarbuta   : ARABIC LETTER TEH MARBUTA
    KeysymMapping { x11: 0x0000_05c9, vlc: 0x0629 },
    // XK_Arabic_teh          : ARABIC LETTER TEH
    KeysymMapping { x11: 0x0000_05ca, vlc: 0x062a },
    // XK_Arabic_theh         : ARABIC LETTER THEH
    KeysymMapping { x11: 0x0000_05cb, vlc: 0x062b },
    // XK_Arabic_jeem         : ARABIC LETTER JEEM
    KeysymMapping { x11: 0x0000_05cc, vlc: 0x062c },
    // XK_Arabic_hah          : ARABIC LETTER HAH
    KeysymMapping { x11: 0x0000_05cd, vlc: 0x062d },
    // XK_Arabic_khah         : ARABIC LETTER KHAH
    KeysymMapping { x11: 0x0000_05ce, vlc: 0x062e },
    // XK_Arabic_dal          : ARABIC LETTER DAL
    KeysymMapping { x11: 0x0000_05cf, vlc: 0x062f },
    // XK_Arabic_thal         : ARABIC LETTER THAL
    KeysymMapping { x11: 0x0000_05d0, vlc: 0x0630 },
    // XK_Arabic_ra           : ARABIC LETTER REH
    KeysymMapping { x11: 0x0000_05d1, vlc: 0x0631 },
    // XK_Arabic_zain         : ARABIC LETTER ZAIN
    KeysymMapping { x11: 0x0000_05d2, vlc: 0x0632 },
    // XK_Arabic_seen         : ARABIC LETTER SEEN
    KeysymMapping { x11: 0x0000_05d3, vlc: 0x0633 },
    // XK_Arabic_sheen        : ARABIC LETTER SHEEN
    KeysymMapping { x11: 0x0000_05d4, vlc: 0x0634 },
    // XK_Arabic_sad          : ARABIC LETTER SAD
    KeysymMapping { x11: 0x0000_05d5, vlc: 0x0635 },
    // XK_Arabic_dad          : ARABIC LETTER DAD
    KeysymMapping { x11: 0x0000_05d6, vlc: 0x0636 },
    // XK_Arabic_tah          : ARABIC LETTER TAH
    KeysymMapping { x11: 0x0000_05d7, vlc: 0x0637 },
    // XK_Arabic_zah          : ARABIC LETTER ZAH
    KeysymMapping { x11: 0x0000_05d8, vlc: 0x0638 },
    // XK_Arabic_ain          : ARABIC LETTER AIN
    KeysymMapping { x11: 0x0000_05d9, vlc: 0x0639 },
    // XK_Arabic_ghain        : ARABIC LETTER GHAIN
    KeysymMapping { x11: 0x0000_05da, vlc: 0x063a },
    // XK_Arabic_tatweel      : ARABIC TATWEEL
    KeysymMapping { x11: 0x0000_05e0, vlc: 0x0640 },
    // XK_Arabic_feh          : ARABIC LETTER FEH
    KeysymMapping { x11: 0x0000_05e1, vlc: 0x0641 },
    // XK_Arabic_qaf          : ARABIC LETTER QAF
    KeysymMapping { x11: 0x0000_05e2, vlc: 0x0642 },
    // XK_Arabic_kaf          : ARABIC LETTER KAF
    KeysymMapping { x11: 0x0000_05e3, vlc: 0x0643 },
    // XK_Arabic_lam          : ARABIC LETTER LAM
    KeysymMapping { x11: 0x0000_05e4, vlc: 0x0644 },
    // XK_Arabic_meem         : ARABIC LETTER MEEM
    KeysymMapping { x11: 0x0000_05e5, vlc: 0x0645 },
    // XK_Arabic_noon         : ARABIC LETTER NOON
    KeysymMapping { x11: 0x0000_05e6, vlc: 0x0646 },
    // XK_Arabic_ha           : ARABIC LETTER HEH
    KeysymMapping { x11: 0x0000_05e7, vlc: 0x0647 },
    // XK_Arabic_waw          : ARABIC LETTER WAW
    KeysymMapping { x11: 0x0000_05e8, vlc: 0x0648 },
    // XK_Arabic_alefmaksura  : ARABIC LETTER ALEF MAKSURA
    KeysymMapping { x11: 0x0000_05e9, vlc: 0x0649 },
    // XK_Arabic_yeh          : ARABIC LETTER YEH
    KeysymMapping { x11: 0x0000_05ea, vlc: 0x064a },
    // XK_Arabic_fathatan     : ARABIC FATHATAN
    KeysymMapping { x11: 0x0000_05eb, vlc: 0x064b },
    // XK_Arabic_dammatan     : ARABIC DAMMATAN
    KeysymMapping { x11: 0x0000_05ec, vlc: 0x064c },
    // XK_Arabic_kasratan     : ARABIC KASRATAN
    KeysymMapping { x11: 0x0000_05ed, vlc: 0x064d },
    // XK_Arabic_fatha        : ARABIC FATHA
    KeysymMapping { x11: 0x0000_05ee, vlc: 0x064e },
    // XK_Arabic_damma        : ARABIC DAMMA
    KeysymMapping { x11: 0x0000_05ef, vlc: 0x064f },
    // XK_Arabic_kasra        : ARABIC KASRA
    KeysymMapping { x11: 0x0000_05f0, vlc: 0x0650 },
    // XK_Arabic_shadda       : ARABIC SHADDA
    KeysymMapping { x11: 0x0000_05f1, vlc: 0x0651 },
    // XK_Arabic_sukun        : ARABIC SUKUN
    KeysymMapping { x11: 0x0000_05f2, vlc: 0x0652 },
    // XK_Serbian_dje         : CYRILLIC SMALL LETTER DJE
    KeysymMapping { x11: 0x0000_06a1, vlc: 0x0452 },
    // XK_Macedonia_gje       : CYRILLIC SMALL LETTER GJE
    KeysymMapping { x11: 0x0000_06a2, vlc: 0x0453 },
    // XK_Cyrillic_io         : CYRILLIC SMALL LETTER IO
    KeysymMapping { x11: 0x0000_06a3, vlc: 0x0451 },
    // XK_Ukrainian_ie        : CYRILLIC SMALL LETTER UKRAINIAN IE
    KeysymMapping { x11: 0x0000_06a4, vlc: 0x0454 },
    // XK_Macedonia_dse       : CYRILLIC SMALL LETTER DZE
    KeysymMapping { x11: 0x0000_06a5, vlc: 0x0455 },
    // XK_Ukrainian_i         : CYRILLIC SMALL LETTER BYELORUSSIAN-UKRAINIAN I
    KeysymMapping { x11: 0x0000_06a6, vlc: 0x0456 },
    // XK_Ukrainian_yi        : CYRILLIC SMALL LETTER YI
    KeysymMapping { x11: 0x0000_06a7, vlc: 0x0457 },
    // XK_Cyrillic_je         : CYRILLIC SMALL LETTER JE
    KeysymMapping { x11: 0x0000_06a8, vlc: 0x0458 },
    // XK_Cyrillic_lje        : CYRILLIC SMALL LETTER LJE
    KeysymMapping { x11: 0x0000_06a9, vlc: 0x0459 },
    // XK_Cyrillic_nje        : CYRILLIC SMALL LETTER NJE
    KeysymMapping { x11: 0x0000_06aa, vlc: 0x045a },
    // XK_Serbian_tshe        : CYRILLIC SMALL LETTER TSHE
    KeysymMapping { x11: 0x0000_06ab, vlc: 0x045b },
    // XK_Macedonia_kje       : CYRILLIC SMALL LETTER KJE
    KeysymMapping { x11: 0x0000_06ac, vlc: 0x045c },
    // XK_Ukrainian_ghe_with_upturn: CYRILLIC SMALL LETTER GHE WITH UPTURN
    KeysymMapping { x11: 0x0000_06ad, vlc: 0x0491 },
    // XK_Byelorussian_shortu : CYRILLIC SMALL LETTER SHORT U
    KeysymMapping { x11: 0x0000_06ae, vlc: 0x045e },
    // XK_Cyrillic_dzhe       : CYRILLIC SMALL LETTER DZHE
    KeysymMapping { x11: 0x0000_06af, vlc: 0x045f },
    // XK_numerosign          : NUMERO SIGN
    KeysymMapping { x11: 0x0000_06b0, vlc: 0x2116 },
    // XK_Serbian_DJE         : CYRILLIC CAPITAL LETTER DJE
    KeysymMapping { x11: 0x0000_06b1, vlc: 0x0402 },
    // XK_Macedonia_GJE       : CYRILLIC CAPITAL LETTER GJE
    KeysymMapping { x11: 0x0000_06b2, vlc: 0x0403 },
    // XK_Cyrillic_IO         : CYRILLIC CAPITAL LETTER IO
    KeysymMapping { x11: 0x0000_06b3, vlc: 0x0401 },
    // XK_Ukrainian_IE        : CYRILLIC CAPITAL LETTER UKRAINIAN IE
    KeysymMapping { x11: 0x0000_06b4, vlc: 0x0404 },
    // XK_Macedonia_DSE       : CYRILLIC CAPITAL LETTER DZE
    KeysymMapping { x11: 0x0000_06b5, vlc: 0x0405 },
    // XK_Ukrainian_I         : CYRILLIC CAPITAL LETTER BYELORUSSIAN-UKRAINIAN I
    KeysymMapping { x11: 0x0000_06b6, vlc: 0x0406 },
    // XK_Ukrainian_YI        : CYRILLIC CAPITAL LETTER YI
    KeysymMapping { x11: 0x0000_06b7, vlc: 0x0407 },
    // XK_Cyrillic_JE         : CYRILLIC CAPITAL LETTER JE
    KeysymMapping { x11: 0x0000_06b8, vlc: 0x0408 },
    // XK_Cyrillic_LJE        : CYRILLIC CAPITAL LETTER LJE
    KeysymMapping { x11: 0x0000_06b9, vlc: 0x0409 },
    // XK_Cyrillic_NJE        : CYRILLIC CAPITAL LETTER NJE
    KeysymMapping { x11: 0x0000_06ba, vlc: 0x040a },
    // XK_Serbian_TSHE        : CYRILLIC CAPITAL LETTER TSHE
    KeysymMapping { x11: 0x0000_06bb, vlc: 0x040b },
    // XK_Macedonia_KJE       : CYRILLIC CAPITAL LETTER KJE
    KeysymMapping { x11: 0x0000_06bc, vlc: 0x040c },
    // XK_Ukrainian_GHE_WITH_UPTURN: CYRILLIC CAPITAL LETTER GHE WITH UPTURN
    KeysymMapping { x11: 0x0000_06bd, vlc: 0x0490 },
    // XK_Byelorussian_SHORTU : CYRILLIC CAPITAL LETTER SHORT U
    KeysymMapping { x11: 0x0000_06be, vlc: 0x040e },
    // XK_Cyrillic_DZHE       : CYRILLIC CAPITAL LETTER DZHE
    KeysymMapping { x11: 0x0000_06bf, vlc: 0x040f },
    // XK_Cyrillic_yu         : CYRILLIC SMALL LETTER YU
    KeysymMapping { x11: 0x0000_06c0, vlc: 0x044e },
    // XK_Cyrillic_a          : CYRILLIC SMALL LETTER A
    KeysymMapping { x11: 0x0000_06c1, vlc: 0x0430 },
    // XK_Cyrillic_be         : CYRILLIC SMALL LETTER BE
    KeysymMapping { x11: 0x0000_06c2, vlc: 0x0431 },
    // XK_Cyrillic_tse        : CYRILLIC SMALL LETTER TSE
    KeysymMapping { x11: 0x0000_06c3, vlc: 0x0446 },
    // XK_Cyrillic_de         : CYRILLIC SMALL LETTER DE
    KeysymMapping { x11: 0x0000_06c4, vlc: 0x0434 },
    // XK_Cyrillic_ie         : CYRILLIC SMALL LETTER IE
    KeysymMapping { x11: 0x0000_06c5, vlc: 0x0435 },
    // XK_Cyrillic_ef         : CYRILLIC SMALL LETTER EF
    KeysymMapping { x11: 0x0000_06c6, vlc: 0x0444 },
    // XK_Cyrillic_ghe        : CYRILLIC SMALL LETTER GHE
    KeysymMapping { x11: 0x0000_06c7, vlc: 0x0433 },
    // XK_Cyrillic_ha         : CYRILLIC SMALL LETTER HA
    KeysymMapping { x11: 0x0000_06c8, vlc: 0x0445 },
    // XK_Cyrillic_i          : CYRILLIC SMALL LETTER I
    KeysymMapping { x11: 0x0000_06c9, vlc: 0x0438 },
    // XK_Cyrillic_shorti     : CYRILLIC SMALL LETTER SHORT I
    KeysymMapping { x11: 0x0000_06ca, vlc: 0x0439 },
    // XK_Cyrillic_ka         : CYRILLIC SMALL LETTER KA
    KeysymMapping { x11: 0x0000_06cb, vlc: 0x043a },
    // XK_Cyrillic_el         : CYRILLIC SMALL LETTER EL
    KeysymMapping { x11: 0x0000_06cc, vlc: 0x043b },
    // XK_Cyrillic_em         : CYRILLIC SMALL LETTER EM
    KeysymMapping { x11: 0x0000_06cd, vlc: 0x043c },
    // XK_Cyrillic_en         : CYRILLIC SMALL LETTER EN
    KeysymMapping { x11: 0x0000_06ce, vlc: 0x043d },
    // XK_Cyrillic_o          : CYRILLIC SMALL LETTER O
    KeysymMapping { x11: 0x0000_06cf, vlc: 0x043e },
    // XK_Cyrillic_pe         : CYRILLIC SMALL LETTER PE
    KeysymMapping { x11: 0x0000_06d0, vlc: 0x043f },
    // XK_Cyrillic_ya         : CYRILLIC SMALL LETTER YA
    KeysymMapping { x11: 0x0000_06d1, vlc: 0x044f },
    // XK_Cyrillic_er         : CYRILLIC SMALL LETTER ER
    KeysymMapping { x11: 0x0000_06d2, vlc: 0x0440 },
    // XK_Cyrillic_es         : CYRILLIC SMALL LETTER ES
    KeysymMapping { x11: 0x0000_06d3, vlc: 0x0441 },
    // XK_Cyrillic_te         : CYRILLIC SMALL LETTER TE
    KeysymMapping { x11: 0x0000_06d4, vlc: 0x0442 },
    // XK_Cyrillic_u          : CYRILLIC SMALL LETTER U
    KeysymMapping { x11: 0x0000_06d5, vlc: 0x0443 },
    // XK_Cyrillic_zhe        : CYRILLIC SMALL LETTER ZHE
    KeysymMapping { x11: 0x0000_06d6, vlc: 0x0436 },
    // XK_Cyrillic_ve         : CYRILLIC SMALL LETTER VE
    KeysymMapping { x11: 0x0000_06d7, vlc: 0x0432 },
    // XK_Cyrillic_softsign   : CYRILLIC SMALL LETTER SOFT SIGN
    KeysymMapping { x11: 0x0000_06d8, vlc: 0x044c },
    // XK_Cyrillic_yeru       : CYRILLIC SMALL LETTER YERU
    KeysymMapping { x11: 0x0000_06d9, vlc: 0x044b },
    // XK_Cyrillic_ze         : CYRILLIC SMALL LETTER ZE
    KeysymMapping { x11: 0x0000_06da, vlc: 0x0437 },
    // XK_Cyrillic_sha        : CYRILLIC SMALL LETTER SHA
    KeysymMapping { x11: 0x0000_06db, vlc: 0x0448 },
    // XK_Cyrillic_e          : CYRILLIC SMALL LETTER E
    KeysymMapping { x11: 0x0000_06dc, vlc: 0x044d },
    // XK_Cyrillic_shcha      : CYRILLIC SMALL LETTER SHCHA
    KeysymMapping { x11: 0x0000_06dd, vlc: 0x0449 },
    // XK_Cyrillic_che        : CYRILLIC SMALL LETTER CHE
    KeysymMapping { x11: 0x0000_06de, vlc: 0x0447 },
    // XK_Cyrillic_hardsign   : CYRILLIC SMALL LETTER HARD SIGN
    KeysymMapping { x11: 0x0000_06df, vlc: 0x044a },
    // XK_Cyrillic_YU         : CYRILLIC CAPITAL LETTER YU
    KeysymMapping { x11: 0x0000_06e0, vlc: 0x042e },
    // XK_Cyrillic_A          : CYRILLIC CAPITAL LETTER A
    KeysymMapping { x11: 0x0000_06e1, vlc: 0x0410 },
    // XK_Cyrillic_BE         : CYRILLIC CAPITAL LETTER BE
    KeysymMapping { x11: 0x0000_06e2, vlc: 0x0411 },
    // XK_Cyrillic_TSE        : CYRILLIC CAPITAL LETTER TSE
    KeysymMapping { x11: 0x0000_06e3, vlc: 0x0426 },
    // XK_Cyrillic_DE         : CYRILLIC CAPITAL LETTER DE
    KeysymMapping { x11: 0x0000_06e4, vlc: 0x0414 },
    // XK_Cyrillic_IE         : CYRILLIC CAPITAL LETTER IE
    KeysymMapping { x11: 0x0000_06e5, vlc: 0x0415 },
    // XK_Cyrillic_EF         : CYRILLIC CAPITAL LETTER EF
    KeysymMapping { x11: 0x0000_06e6, vlc: 0x0424 },
    // XK_Cyrillic_GHE        : CYRILLIC CAPITAL LETTER GHE
    KeysymMapping { x11: 0x0000_06e7, vlc: 0x0413 },
    // XK_Cyrillic_HA         : CYRILLIC CAPITAL LETTER HA
    KeysymMapping { x11: 0x0000_06e8, vlc: 0x0425 },
    // XK_Cyrillic_I          : CYRILLIC CAPITAL LETTER I
    KeysymMapping { x11: 0x0000_06e9, vlc: 0x0418 },
    // XK_Cyrillic_SHORTI     : CYRILLIC CAPITAL LETTER SHORT I
    KeysymMapping { x11: 0x0000_06ea, vlc: 0x0419 },
    // XK_Cyrillic_KA         : CYRILLIC CAPITAL LETTER KA
    KeysymMapping { x11: 0x0000_06eb, vlc: 0x041a },
    // XK_Cyrillic_EL         : CYRILLIC CAPITAL LETTER EL
    KeysymMapping { x11: 0x0000_06ec, vlc: 0x041b },
    // XK_Cyrillic_EM         : CYRILLIC CAPITAL LETTER EM
    KeysymMapping { x11: 0x0000_06ed, vlc: 0x041c },
    // XK_Cyrillic_EN         : CYRILLIC CAPITAL LETTER EN
    KeysymMapping { x11: 0x0000_06ee, vlc: 0x041d },
    // XK_Cyrillic_O          : CYRILLIC CAPITAL LETTER O
    KeysymMapping { x11: 0x0000_06ef, vlc: 0x041e },
    // XK_Cyrillic_PE         : CYRILLIC CAPITAL LETTER PE
    KeysymMapping { x11: 0x0000_06f0, vlc: 0x041f },
    // XK_Cyrillic_YA         : CYRILLIC CAPITAL LETTER YA
    KeysymMapping { x11: 0x0000_06f1, vlc: 0x042f },
    // XK_Cyrillic_ER         : CYRILLIC CAPITAL LETTER ER
    KeysymMapping { x11: 0x0000_06f2, vlc: 0x0420 },
    // XK_Cyrillic_ES         : CYRILLIC CAPITAL LETTER ES
    KeysymMapping { x11: 0x0000_06f3, vlc: 0x0421 },
    // XK_Cyrillic_TE         : CYRILLIC CAPITAL LETTER TE
    KeysymMapping { x11: 0x0000_06f4, vlc: 0x0422 },
    // XK_Cyrillic_U          : CYRILLIC CAPITAL LETTER U
    KeysymMapping { x11: 0x0000_06f5, vlc: 0x0423 },
    // XK_Cyrillic_ZHE        : CYRILLIC CAPITAL LETTER ZHE
    KeysymMapping { x11: 0x0000_06f6, vlc: 0x0416 },
    // XK_Cyrillic_VE         : CYRILLIC CAPITAL LETTER VE
    KeysymMapping { x11: 0x0000_06f7, vlc: 0x0412 },
    // XK_Cyrillic_SOFTSIGN   : CYRILLIC CAPITAL LETTER SOFT SIGN
    KeysymMapping { x11: 0x0000_06f8, vlc: 0x042c },
    // XK_Cyrillic_YERU       : CYRILLIC CAPITAL LETTER YERU
    KeysymMapping { x11: 0x0000_06f9, vlc: 0x042b },
    // XK_Cyrillic_ZE         : CYRILLIC CAPITAL LETTER ZE
    KeysymMapping { x11: 0x0000_06fa, vlc: 0x0417 },
    // XK_Cyrillic_SHA        : CYRILLIC CAPITAL LETTER SHA
    KeysymMapping { x11: 0x0000_06fb, vlc: 0x0428 },
    // XK_Cyrillic_E          : CYRILLIC CAPITAL LETTER E
    KeysymMapping { x11: 0x0000_06fc, vlc: 0x042d },
    // XK_Cyrillic_SHCHA      : CYRILLIC CAPITAL LETTER SHCHA
    KeysymMapping { x11: 0x0000_06fd, vlc: 0x0429 },
    // XK_Cyrillic_CHE        : CYRILLIC CAPITAL LETTER CHE
    KeysymMapping { x11: 0x0000_06fe, vlc: 0x0427 },
    // XK_Cyrillic_HARDSIGN   : CYRILLIC CAPITAL LETTER HARD SIGN
    KeysymMapping { x11: 0x0000_06ff, vlc: 0x042a },
    // XK_Greek_ALPHAaccent   : GREEK CAPITAL LETTER ALPHA WITH TONOS
    KeysymMapping { x11: 0x0000_07a1, vlc: 0x0386 },
    // XK_Greek_EPSILONaccent : GREEK CAPITAL LETTER EPSILON WITH TONOS
    KeysymMapping { x11: 0x0000_07a2, vlc: 0x0388 },
    // XK_Greek_ETAaccent     : GREEK CAPITAL LETTER ETA WITH TONOS
    KeysymMapping { x11: 0x0000_07a3, vlc: 0x0389 },
    // XK_Greek_IOTAaccent    : GREEK CAPITAL LETTER IOTA WITH TONOS
    KeysymMapping { x11: 0x0000_07a4, vlc: 0x038a },
    // XK_Greek_IOTAdieresis  : GREEK CAPITAL LETTER IOTA WITH DIALYTIKA
    KeysymMapping { x11: 0x0000_07a5, vlc: 0x03aa },
    // XK_Greek_OMICRONaccent : GREEK CAPITAL LETTER OMICRON WITH TONOS
    KeysymMapping { x11: 0x0000_07a7, vlc: 0x038c },
    // XK_Greek_UPSILONaccent : GREEK CAPITAL LETTER UPSILON WITH TONOS
    KeysymMapping { x11: 0x0000_07a8, vlc: 0x038e },
    // XK_Greek_UPSILONdieresis: GREEK CAPITAL LETTER UPSILON WITH DIALYTIKA
    KeysymMapping { x11: 0x0000_07a9, vlc: 0x03ab },
    // XK_Greek_OMEGAaccent   : GREEK CAPITAL LETTER OMEGA WITH TONOS
    KeysymMapping { x11: 0x0000_07ab, vlc: 0x038f },
    // XK_Greek_accentdieresis: GREEK DIALYTIKA TONOS
    KeysymMapping { x11: 0x0000_07ae, vlc: 0x0385 },
    // XK_Greek_horizbar      : HORIZONTAL BAR
    KeysymMapping { x11: 0x0000_07af, vlc: 0x2015 },
    // XK_Greek_alphaaccent   : GREEK SMALL LETTER ALPHA WITH TONOS
    KeysymMapping { x11: 0x0000_07b1, vlc: 0x03ac },
    // XK_Greek_epsilonaccent : GREEK SMALL LETTER EPSILON WITH TONOS
    KeysymMapping { x11: 0x0000_07b2, vlc: 0x03ad },
    // XK_Greek_etaaccent     : GREEK SMALL LETTER ETA WITH TONOS
    KeysymMapping { x11: 0x0000_07b3, vlc: 0x03ae },
    // XK_Greek_iotaaccent    : GREEK SMALL LETTER IOTA WITH TONOS
    KeysymMapping { x11: 0x0000_07b4, vlc: 0x03af },
    // XK_Greek_iotadieresis  : GREEK SMALL LETTER IOTA WITH DIALYTIKA
    KeysymMapping { x11: 0x0000_07b5, vlc: 0x03ca },
    // XK_Greek_iotaaccentdieresis: GREEK SMALL LETTER IOTA WITH DIALYTIKA AND TONOS
    KeysymMapping { x11: 0x0000_07b6, vlc: 0x0390 },
    // XK_Greek_omicronaccent : GREEK SMALL LETTER OMICRON WITH TONOS
    KeysymMapping { x11: 0x0000_07b7, vlc: 0x03cc },
    // XK_Greek_upsilonaccent : GREEK SMALL LETTER UPSILON WITH TONOS
    KeysymMapping { x11: 0x0000_07b8, vlc: 0x03cd },
    // XK_Greek_upsilondieresis: GREEK SMALL LETTER UPSILON WITH DIALYTIKA
    KeysymMapping { x11: 0x0000_07b9, vlc: 0x03cb },
    // XK_Greek_upsilonaccentdieresis: GREEK SMALL LETTER UPSILON WITH DIALYTIKA AND TONOS
    KeysymMapping { x11: 0x0000_07ba, vlc: 0x03b0 },
    // XK_Greek_omegaaccent   : GREEK SMALL LETTER OMEGA WITH TONOS
    KeysymMapping { x11: 0x0000_07bb, vlc: 0x03ce },
    // XK_Greek_ALPHA         : GREEK CAPITAL LETTER ALPHA
    KeysymMapping { x11: 0x0000_07c1, vlc: 0x0391 },
    // XK_Greek_BETA          : GREEK CAPITAL LETTER BETA
    KeysymMapping { x11: 0x0000_07c2, vlc: 0x0392 },
    // XK_Greek_GAMMA         : GREEK CAPITAL LETTER GAMMA
    KeysymMapping { x11: 0x0000_07c3, vlc: 0x0393 },
    // XK_Greek_DELTA         : GREEK CAPITAL LETTER DELTA
    KeysymMapping { x11: 0x0000_07c4, vlc: 0x0394 },
    // XK_Greek_EPSILON       : GREEK CAPITAL LETTER EPSILON
    KeysymMapping { x11: 0x0000_07c5, vlc: 0x0395 },
    // XK_Greek_ZETA          : GREEK CAPITAL LETTER ZETA
    KeysymMapping { x11: 0x0000_07c6, vlc: 0x0396 },
    // XK_Greek_ETA           : GREEK CAPITAL LETTER ETA
    KeysymMapping { x11: 0x0000_07c7, vlc: 0x0397 },
    // XK_Greek_THETA         : GREEK CAPITAL LETTER THETA
    KeysymMapping { x11: 0x0000_07c8, vlc: 0x0398 },
    // XK_Greek_IOTA          : GREEK CAPITAL LETTER IOTA
    KeysymMapping { x11: 0x0000_07c9, vlc: 0x0399 },
    // XK_Greek_KAPPA         : GREEK CAPITAL LETTER KAPPA
    KeysymMapping { x11: 0x0000_07ca, vlc: 0x039a },
    // XK_Greek_LAMDA         : GREEK CAPITAL LETTER LAMDA
    KeysymMapping { x11: 0x0000_07cb, vlc: 0x039b },
    // XK_Greek_MU            : GREEK CAPITAL LETTER MU
    KeysymMapping { x11: 0x0000_07cc, vlc: 0x039c },
    // XK_Greek_NU            : GREEK CAPITAL LETTER NU
    KeysymMapping { x11: 0x0000_07cd, vlc: 0x039d },
    // XK_Greek_XI            : GREEK CAPITAL LETTER XI
    KeysymMapping { x11: 0x0000_07ce, vlc: 0x039e },
    // XK_Greek_OMICRON       : GREEK CAPITAL LETTER OMICRON
    KeysymMapping { x11: 0x0000_07cf, vlc: 0x039f },
    // XK_Greek_PI            : GREEK CAPITAL LETTER PI
    KeysymMapping { x11: 0x0000_07d0, vlc: 0x03a0 },
    // XK_Greek_RHO           : GREEK CAPITAL LETTER RHO
    KeysymMapping { x11: 0x0000_07d1, vlc: 0x03a1 },
    // XK_Greek_SIGMA         : GREEK CAPITAL LETTER SIGMA
    KeysymMapping { x11: 0x0000_07d2, vlc: 0x03a3 },
    // XK_Greek_TAU           : GREEK CAPITAL LETTER TAU
    KeysymMapping { x11: 0x0000_07d4, vlc: 0x03a4 },
    // XK_Greek_UPSILON       : GREEK CAPITAL LETTER UPSILON
    KeysymMapping { x11: 0x0000_07d5, vlc: 0x03a5 },
    // XK_Greek_PHI           : GREEK CAPITAL LETTER PHI
    KeysymMapping { x11: 0x0000_07d6, vlc: 0x03a6 },
    // XK_Greek_CHI           : GREEK CAPITAL LETTER CHI
    KeysymMapping { x11: 0x0000_07d7, vlc: 0x03a7 },
    // XK_Greek_PSI           : GREEK CAPITAL LETTER PSI
    KeysymMapping { x11: 0x0000_07d8, vlc: 0x03a8 },
    // XK_Greek_OMEGA         : GREEK CAPITAL LETTER OMEGA
    KeysymMapping { x11: 0x0000_07d9, vlc: 0x03a9 },
    // XK_Greek_alpha         : GREEK SMALL LETTER ALPHA
    KeysymMapping { x11: 0x0000_07e1, vlc: 0x03b1 },
    // XK_Greek_beta          : GREEK SMALL LETTER BETA
    KeysymMapping { x11: 0x0000_07e2, vlc: 0x03b2 },
    // XK_Greek_gamma         : GREEK SMALL LETTER GAMMA
    KeysymMapping { x11: 0x0000_07e3, vlc: 0x03b3 },
    // XK_Greek_delta         : GREEK SMALL LETTER DELTA
    KeysymMapping { x11: 0x0000_07e4, vlc: 0x03b4 },
    // XK_Greek_epsilon       : GREEK SMALL LETTER EPSILON
    KeysymMapping { x11: 0x0000_07e5, vlc: 0x03b5 },
    // XK_Greek_zeta          : GREEK SMALL LETTER ZETA
    KeysymMapping { x11: 0x0000_07e6, vlc: 0x03b6 },
    // XK_Greek_eta           : GREEK SMALL LETTER ETA
    KeysymMapping { x11: 0x0000_07e7, vlc: 0x03b7 },
    // XK_Greek_theta         : GREEK SMALL LETTER THETA
    KeysymMapping { x11: 0x0000_07e8, vlc: 0x03b8 },
    // XK_Greek_iota          : GREEK SMALL LETTER IOTA
    KeysymMapping { x11: 0x0000_07e9, vlc: 0x03b9 },
    // XK_Greek_kappa         : GREEK SMALL LETTER KAPPA
    KeysymMapping { x11: 0x0000_07ea, vlc: 0x03ba },
    // XK_Greek_lamda         : GREEK SMALL LETTER LAMDA
    KeysymMapping { x11: 0x0000_07eb, vlc: 0x03bb },
    // XK_Greek_mu            : GREEK SMALL LETTER MU
    KeysymMapping { x11: 0x0000_07ec, vlc: 0x03bc },
    // XK_Greek_nu            : GREEK SMALL LETTER NU
    KeysymMapping { x11: 0x0000_07ed, vlc: 0x03bd },
    // XK_Greek_xi            : GREEK SMALL LETTER XI
    KeysymMapping { x11: 0x0000_07ee, vlc: 0x03be },
    // XK_Greek_omicron       : GREEK SMALL LETTER OMICRON
    KeysymMapping { x11: 0x0000_07ef, vlc: 0x03bf },
    // XK_Greek_pi            : GREEK SMALL LETTER PI
    KeysymMapping { x11: 0x0000_07f0, vlc: 0x03c0 },
    // XK_Greek_rho           : GREEK SMALL LETTER RHO
    KeysymMapping { x11: 0x0000_07f1, vlc: 0x03c1 },
    // XK_Greek_sigma         : GREEK SMALL LETTER SIGMA
    KeysymMapping { x11: 0x0000_07f2, vlc: 0x03c3 },
    // XK_Greek_finalsmallsigma: GREEK SMALL LETTER FINAL SIGMA
    KeysymMapping { x11: 0x0000_07f3, vlc: 0x03c2 },
    // XK_Greek_tau           : GREEK SMALL LETTER TAU
    KeysymMapping { x11: 0x0000_07f4, vlc: 0x03c4 },
    // XK_Greek_upsilon       : GREEK SMALL LETTER UPSILON
    KeysymMapping { x11: 0x0000_07f5, vlc: 0x03c5 },
    // XK_Greek_phi           : GREEK SMALL LETTER PHI
    KeysymMapping { x11: 0x0000_07f6, vlc: 0x03c6 },
    // XK_Greek_chi           : GREEK SMALL LETTER CHI
    KeysymMapping { x11: 0x0000_07f7, vlc: 0x03c7 },
    // XK_Greek_psi           : GREEK SMALL LETTER PSI
    KeysymMapping { x11: 0x0000_07f8, vlc: 0x03c8 },
    // XK_Greek_omega         : GREEK SMALL LETTER OMEGA
    KeysymMapping { x11: 0x0000_07f9, vlc: 0x03c9 },
    // XK_leftradical         : RADICAL SYMBOL BOTTOM
    KeysymMapping { x11: 0x0000_08a1, vlc: 0x23b7 },
    // XK_topleftradical      : BOX DRAWINGS LIGHT DOWN AND RIGHT)
    KeysymMapping { x11: 0x0000_08a2, vlc: 0x250c },
    // XK_horizconnector      : BOX DRAWINGS LIGHT HORIZONTAL)
    KeysymMapping { x11: 0x0000_08a3, vlc: 0x2500 },
    // XK_topintegral         : TOP HALF INTEGRAL
    KeysymMapping { x11: 0x0000_08a4, vlc: 0x2320 },
    // XK_botintegral         : BOTTOM HALF INTEGRAL
    KeysymMapping { x11: 0x0000_08a5, vlc: 0x2321 },
    // XK_vertconnector       : BOX DRAWINGS LIGHT VERTICAL)
    KeysymMapping { x11: 0x0000_08a6, vlc: 0x2502 },
    // XK_topleftsqbracket    : LEFT SQUARE BRACKET UPPER CORNER
    KeysymMapping { x11: 0x0000_08a7, vlc: 0x23a1 },
    // XK_botleftsqbracket    : LEFT SQUARE BRACKET LOWER CORNER
    KeysymMapping { x11: 0x0000_08a8, vlc: 0x23a3 },
    // XK_toprightsqbracket   : RIGHT SQUARE BRACKET UPPER CORNER
    KeysymMapping { x11: 0x0000_08a9, vlc: 0x23a4 },
    // XK_botrightsqbracket   : RIGHT SQUARE BRACKET LOWER CORNER
    KeysymMapping { x11: 0x0000_08aa, vlc: 0x23a6 },
    // XK_topleftparens       : LEFT PARENTHESIS UPPER HOOK
    KeysymMapping { x11: 0x0000_08ab, vlc: 0x239b },
    // XK_botleftparens       : LEFT PARENTHESIS LOWER HOOK
    KeysymMapping { x11: 0x0000_08ac, vlc: 0x239d },
    // XK_toprightparens      : RIGHT PARENTHESIS UPPER HOOK
    KeysymMapping { x11: 0x0000_08ad, vlc: 0x239e },
    // XK_botrightparens      : RIGHT PARENTHESIS LOWER HOOK
    KeysymMapping { x11: 0x0000_08ae, vlc: 0x23a0 },
    // XK_leftmiddlecurlybrace: LEFT CURLY BRACKET MIDDLE PIECE
    KeysymMapping { x11: 0x0000_08af, vlc: 0x23a8 },
    // XK_rightmiddlecurlybrace: RIGHT CURLY BRACKET MIDDLE PIECE
    KeysymMapping { x11: 0x0000_08b0, vlc: 0x23ac },
    // XK_lessthanequal       : LESS-THAN OR EQUAL TO
    KeysymMapping { x11: 0x0000_08bc, vlc: 0x2264 },
    // XK_notequal            : NOT EQUAL TO
    KeysymMapping { x11: 0x0000_08bd, vlc: 0x2260 },
    // XK_greaterthanequal    : GREATER-THAN OR EQUAL TO
    KeysymMapping { x11: 0x0000_08be, vlc: 0x2265 },
    // XK_integral            : INTEGRAL
    KeysymMapping { x11: 0x0000_08bf, vlc: 0x222b },
    // XK_therefore           : THEREFORE
    KeysymMapping { x11: 0x0000_08c0, vlc: 0x2234 },
    // XK_variation           : PROPORTIONAL TO
    KeysymMapping { x11: 0x0000_08c1, vlc: 0x221d },
    // XK_infinity            : INFINITY
    KeysymMapping { x11: 0x0000_08c2, vlc: 0x221e },
    // XK_nabla               : NABLA
    KeysymMapping { x11: 0x0000_08c5, vlc: 0x2207 },
    // XK_approximate         : TILDE OPERATOR
    KeysymMapping { x11: 0x0000_08c8, vlc: 0x223c },
    // XK_similarequal        : ASYMPTOTICALLY EQUAL TO
    KeysymMapping { x11: 0x0000_08c9, vlc: 0x2243 },
    // XK_ifonlyif            : LEFT RIGHT DOUBLE ARROW
    KeysymMapping { x11: 0x0000_08cd, vlc: 0x21d4 },
    // XK_implies             : RIGHTWARDS DOUBLE ARROW
    KeysymMapping { x11: 0x0000_08ce, vlc: 0x21d2 },
    // XK_identical           : IDENTICAL TO
    KeysymMapping { x11: 0x0000_08cf, vlc: 0x2261 },
    // XK_radical             : SQUARE ROOT
    KeysymMapping { x11: 0x0000_08d6, vlc: 0x221a },
    // XK_includedin          : SUBSET OF
    KeysymMapping { x11: 0x0000_08da, vlc: 0x2282 },
    // XK_includes            : SUPERSET OF
    KeysymMapping { x11: 0x0000_08db, vlc: 0x2283 },
    // XK_intersection        : INTERSECTION
    KeysymMapping { x11: 0x0000_08dc, vlc: 0x2229 },
    // XK_union               : UNION
    KeysymMapping { x11: 0x0000_08dd, vlc: 0x222a },
    // XK_logicaland          : LOGICAL AND
    KeysymMapping { x11: 0x0000_08de, vlc: 0x2227 },
    // XK_logicalor           : LOGICAL OR
    KeysymMapping { x11: 0x0000_08df, vlc: 0x2228 },
    // XK_partialderivative   : PARTIAL DIFFERENTIAL
    KeysymMapping { x11: 0x0000_08ef, vlc: 0x2202 },
    // XK_function            : LATIN SMALL LETTER F WITH HOOK
    KeysymMapping { x11: 0x0000_08f6, vlc: 0x0192 },
    // XK_leftarrow           : LEFTWARDS ARROW
    KeysymMapping { x11: 0x0000_08fb, vlc: 0x2190 },
    // XK_uparrow             : UPWARDS ARROW
    KeysymMapping { x11: 0x0000_08fc, vlc: 0x2191 },
    // XK_rightarrow          : RIGHTWARDS ARROW
    KeysymMapping { x11: 0x0000_08fd, vlc: 0x2192 },
    // XK_downarrow           : DOWNWARDS ARROW
    KeysymMapping { x11: 0x0000_08fe, vlc: 0x2193 },
    // XK_soliddiamond        : BLACK DIAMOND
    KeysymMapping { x11: 0x0000_09e0, vlc: 0x25c6 },
    // XK_checkerboard        : MEDIUM SHADE
    KeysymMapping { x11: 0x0000_09e1, vlc: 0x2592 },
    // XK_ht                  : SYMBOL FOR HORIZONTAL TABULATION
    KeysymMapping { x11: 0x0000_09e2, vlc: 0x2409 },
    // XK_ff                  : SYMBOL FOR FORM FEED
    KeysymMapping { x11: 0x0000_09e3, vlc: 0x240c },
    // XK_cr                  : SYMBOL FOR CARRIAGE RETURN
    KeysymMapping { x11: 0x0000_09e4, vlc: 0x240d },
    // XK_lf                  : SYMBOL FOR LINE FEED
    KeysymMapping { x11: 0x0000_09e5, vlc: 0x240a },
    // XK_nl                  : SYMBOL FOR NEWLINE
    KeysymMapping { x11: 0x0000_09e8, vlc: 0x2424 },
    // XK_vt                  : SYMBOL FOR VERTICAL TABULATION
    KeysymMapping { x11: 0x0000_09e9, vlc: 0x240b },
    // XK_lowrightcorner      : BOX DRAWINGS LIGHT UP AND LEFT
    KeysymMapping { x11: 0x0000_09ea, vlc: 0x2518 },
    // XK_uprightcorner       : BOX DRAWINGS LIGHT DOWN AND LEFT
    KeysymMapping { x11: 0x0000_09eb, vlc: 0x2510 },
    // XK_upleftcorner        : BOX DRAWINGS LIGHT DOWN AND RIGHT
    KeysymMapping { x11: 0x0000_09ec, vlc: 0x250c },
    // XK_lowleftcorner       : BOX DRAWINGS LIGHT UP AND RIGHT
    KeysymMapping { x11: 0x0000_09ed, vlc: 0x2514 },
    // XK_crossinglines       : BOX DRAWINGS LIGHT VERTICAL AND HORIZONTAL
    KeysymMapping { x11: 0x0000_09ee, vlc: 0x253c },
    // XK_horizlinescan1      : HORIZONTAL SCAN LINE-1
    KeysymMapping { x11: 0x0000_09ef, vlc: 0x23ba },
    // XK_horizlinescan3      : HORIZONTAL SCAN LINE-3
    KeysymMapping { x11: 0x0000_09f0, vlc: 0x23bb },
    // XK_horizlinescan5      : BOX DRAWINGS LIGHT HORIZONTAL
    KeysymMapping { x11: 0x0000_09f1, vlc: 0x2500 },
    // XK_horizlinescan7      : HORIZONTAL SCAN LINE-7
    KeysymMapping { x11: 0x0000_09f2, vlc: 0x23bc },
    // XK_horizlinescan9      : HORIZONTAL SCAN LINE-9
    KeysymMapping { x11: 0x0000_09f3, vlc: 0x23bd },
    // XK_leftt               : BOX DRAWINGS LIGHT VERTICAL AND RIGHT
    KeysymMapping { x11: 0x0000_09f4, vlc: 0x251c },
    // XK_rightt              : BOX DRAWINGS LIGHT VERTICAL AND LEFT
    KeysymMapping { x11: 0x0000_09f5, vlc: 0x2524 },
    // XK_bott                : BOX DRAWINGS LIGHT UP AND HORIZONTAL
    KeysymMapping { x11: 0x0000_09f6, vlc: 0x2534 },
    // XK_topt                : BOX DRAWINGS LIGHT DOWN AND HORIZONTAL
    KeysymMapping { x11: 0x0000_09f7, vlc: 0x252c },
    // XK_vertbar             : BOX DRAWINGS LIGHT VERTICAL
    KeysymMapping { x11: 0x0000_09f8, vlc: 0x2502 },
    // XK_emspace             : EM SPACE
    KeysymMapping { x11: 0x0000_0aa1, vlc: 0x2003 },
    // XK_enspace             : EN SPACE
    KeysymMapping { x11: 0x0000_0aa2, vlc: 0x2002 },
    // XK_em3space            : THREE-PER-EM SPACE
    KeysymMapping { x11: 0x0000_0aa3, vlc: 0x2004 },
    // XK_em4space            : FOUR-PER-EM SPACE
    KeysymMapping { x11: 0x0000_0aa4, vlc: 0x2005 },
    // XK_digitspace          : FIGURE SPACE
    KeysymMapping { x11: 0x0000_0aa5, vlc: 0x2007 },
    // XK_punctspace          : PUNCTUATION SPACE
    KeysymMapping { x11: 0x0000_0aa6, vlc: 0x2008 },
    // XK_thinspace           : THIN SPACE
    KeysymMapping { x11: 0x0000_0aa7, vlc: 0x2009 },
    // XK_hairspace           : HAIR SPACE
    KeysymMapping { x11: 0x0000_0aa8, vlc: 0x200a },
    // XK_emdash              : EM DASH
    KeysymMapping { x11: 0x0000_0aa9, vlc: 0x2014 },
    // XK_endash              : EN DASH
    KeysymMapping { x11: 0x0000_0aaa, vlc: 0x2013 },
    // XK_signifblank         : OPEN BOX)
    KeysymMapping { x11: 0x0000_0aac, vlc: 0x2423 },
    // XK_ellipsis            : HORIZONTAL ELLIPSIS
    KeysymMapping { x11: 0x0000_0aae, vlc: 0x2026 },
    // XK_doubbaselinedot     : TWO DOT LEADER
    KeysymMapping { x11: 0x0000_0aaf, vlc: 0x2025 },
    // XK_onethird            : VULGAR FRACTION ONE THIRD
    KeysymMapping { x11: 0x0000_0ab0, vlc: 0x2153 },
    // XK_twothirds           : VULGAR FRACTION TWO THIRDS
    KeysymMapping { x11: 0x0000_0ab1, vlc: 0x2154 },
    // XK_onefifth            : VULGAR FRACTION ONE FIFTH
    KeysymMapping { x11: 0x0000_0ab2, vlc: 0x2155 },
    // XK_twofifths           : VULGAR FRACTION TWO FIFTHS
    KeysymMapping { x11: 0x0000_0ab3, vlc: 0x2156 },
    // XK_threefifths         : VULGAR FRACTION THREE FIFTHS
    KeysymMapping { x11: 0x0000_0ab4, vlc: 0x2157 },
    // XK_fourfifths          : VULGAR FRACTION FOUR FIFTHS
    KeysymMapping { x11: 0x0000_0ab5, vlc: 0x2158 },
    // XK_onesixth            : VULGAR FRACTION ONE SIXTH
    KeysymMapping { x11: 0x0000_0ab6, vlc: 0x2159 },
    // XK_fivesixths          : VULGAR FRACTION FIVE SIXTHS
    KeysymMapping { x11: 0x0000_0ab7, vlc: 0x215a },
    // XK_careof              : CARE OF
    KeysymMapping { x11: 0x0000_0ab8, vlc: 0x2105 },
    // XK_figdash             : FIGURE DASH
    KeysymMapping { x11: 0x0000_0abb, vlc: 0x2012 },
    // XK_leftanglebracket    : MATHEMATICAL LEFT ANGLE BRACKET)
    KeysymMapping { x11: 0x0000_0abc, vlc: 0x27e8 },
    // XK_decimalpoint        : FULL STOP)
    KeysymMapping { x11: 0x0000_0abd, vlc: 0x002e },
    // XK_rightanglebracket   : MATHEMATICAL RIGHT ANGLE BRACKET)
    KeysymMapping { x11: 0x0000_0abe, vlc: 0x27e9 },
    // XK_oneeighth           : VULGAR FRACTION ONE EIGHTH
    KeysymMapping { x11: 0x0000_0ac3, vlc: 0x215b },
    // XK_threeeighths        : VULGAR FRACTION THREE EIGHTHS
    KeysymMapping { x11: 0x0000_0ac4, vlc: 0x215c },
    // XK_fiveeighths         : VULGAR FRACTION FIVE EIGHTHS
    KeysymMapping { x11: 0x0000_0ac5, vlc: 0x215d },
    // XK_seveneighths        : VULGAR FRACTION SEVEN EIGHTHS
    KeysymMapping { x11: 0x0000_0ac6, vlc: 0x215e },
    // XK_trademark           : TRADE MARK SIGN
    KeysymMapping { x11: 0x0000_0ac9, vlc: 0x2122 },
    // XK_signaturemark       : SALTIRE)
    KeysymMapping { x11: 0x0000_0aca, vlc: 0x2613 },
    // XK_leftopentriangle    : WHITE LEFT-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0acc, vlc: 0x25c1 },
    // XK_rightopentriangle   : WHITE RIGHT-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0acd, vlc: 0x25b7 },
    // XK_emopencircle        : WHITE CIRCLE)
    KeysymMapping { x11: 0x0000_0ace, vlc: 0x25cb },
    // XK_emopenrectangle     : WHITE VERTICAL RECTANGLE)
    KeysymMapping { x11: 0x0000_0acf, vlc: 0x25af },
    // XK_leftsinglequotemark : LEFT SINGLE QUOTATION MARK
    KeysymMapping { x11: 0x0000_0ad0, vlc: 0x2018 },
    // XK_rightsinglequotemark: RIGHT SINGLE QUOTATION MARK
    KeysymMapping { x11: 0x0000_0ad1, vlc: 0x2019 },
    // XK_leftdoublequotemark : LEFT DOUBLE QUOTATION MARK
    KeysymMapping { x11: 0x0000_0ad2, vlc: 0x201c },
    // XK_rightdoublequotemark: RIGHT DOUBLE QUOTATION MARK
    KeysymMapping { x11: 0x0000_0ad3, vlc: 0x201d },
    // XK_prescription        : PRESCRIPTION TAKE
    KeysymMapping { x11: 0x0000_0ad4, vlc: 0x211e },
    // XK_permille            : PER MILLE SIGN
    KeysymMapping { x11: 0x0000_0ad5, vlc: 0x2030 },
    // XK_minutes             : PRIME
    KeysymMapping { x11: 0x0000_0ad6, vlc: 0x2032 },
    // XK_seconds             : DOUBLE PRIME
    KeysymMapping { x11: 0x0000_0ad7, vlc: 0x2033 },
    // XK_latincross          : LATIN CROSS
    KeysymMapping { x11: 0x0000_0ad9, vlc: 0x271d },
    // XK_filledrectbullet    : BLACK RECTANGLE)
    KeysymMapping { x11: 0x0000_0adb, vlc: 0x25ac },
    // XK_filledlefttribullet : BLACK LEFT-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0adc, vlc: 0x25c0 },
    // XK_filledrighttribullet: BLACK RIGHT-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0add, vlc: 0x25b6 },
    // XK_emfilledcircle      : BLACK CIRCLE)
    KeysymMapping { x11: 0x0000_0ade, vlc: 0x25cf },
    // XK_emfilledrect        : BLACK VERTICAL RECTANGLE)
    KeysymMapping { x11: 0x0000_0adf, vlc: 0x25ae },
    // XK_enopencircbullet    : WHITE BULLET)
    KeysymMapping { x11: 0x0000_0ae0, vlc: 0x25e6 },
    // XK_enopensquarebullet  : WHITE SMALL SQUARE)
    KeysymMapping { x11: 0x0000_0ae1, vlc: 0x25ab },
    // XK_openrectbullet      : WHITE RECTANGLE)
    KeysymMapping { x11: 0x0000_0ae2, vlc: 0x25ad },
    // XK_opentribulletup     : WHITE UP-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0ae3, vlc: 0x25b3 },
    // XK_opentribulletdown   : WHITE DOWN-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0ae4, vlc: 0x25bd },
    // XK_openstar            : WHITE STAR)
    KeysymMapping { x11: 0x0000_0ae5, vlc: 0x2606 },
    // XK_enfilledcircbullet  : BULLET)
    KeysymMapping { x11: 0x0000_0ae6, vlc: 0x2022 },
    // XK_enfilledsqbullet    : BLACK SMALL SQUARE)
    KeysymMapping { x11: 0x0000_0ae7, vlc: 0x25aa },
    // XK_filledtribulletup   : BLACK UP-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0ae8, vlc: 0x25b2 },
    // XK_filledtribulletdown : BLACK DOWN-POINTING TRIANGLE)
    KeysymMapping { x11: 0x0000_0ae9, vlc: 0x25bc },
    // XK_leftpointer         : WHITE LEFT POINTING INDEX)
    KeysymMapping { x11: 0x0000_0aea, vlc: 0x261c },
    // XK_rightpointer        : WHITE RIGHT POINTING INDEX)
    KeysymMapping { x11: 0x0000_0aeb, vlc: 0x261e },
    // XK_club                : BLACK CLUB SUIT
    KeysymMapping { x11: 0x0000_0aec, vlc: 0x2663 },
    // XK_diamond             : BLACK DIAMOND SUIT
    KeysymMapping { x11: 0x0000_0aed, vlc: 0x2666 },
    // XK_heart               : BLACK HEART SUIT
    KeysymMapping { x11: 0x0000_0aee, vlc: 0x2665 },
    // XK_maltesecross        : MALTESE CROSS
    KeysymMapping { x11: 0x0000_0af0, vlc: 0x2720 },
    // XK_dagger              : DAGGER
    KeysymMapping { x11: 0x0000_0af1, vlc: 0x2020 },
    // XK_doubledagger        : DOUBLE DAGGER
    KeysymMapping { x11: 0x0000_0af2, vlc: 0x2021 },
    // XK_checkmark           : CHECK MARK
    KeysymMapping { x11: 0x0000_0af3, vlc: 0x2713 },
    // XK_ballotcross         : BALLOT X
    KeysymMapping { x11: 0x0000_0af4, vlc: 0x2717 },
    // XK_musicalsharp        : MUSIC SHARP SIGN
    KeysymMapping { x11: 0x0000_0af5, vlc: 0x266f },
    // XK_musicalflat         : MUSIC FLAT SIGN
    KeysymMapping { x11: 0x0000_0af6, vlc: 0x266d },
    // XK_malesymbol          : MALE SIGN
    KeysymMapping { x11: 0x0000_0af7, vlc: 0x2642 },
    // XK_femalesymbol        : FEMALE SIGN
    KeysymMapping { x11: 0x0000_0af8, vlc: 0x2640 },
    // XK_telephone           : BLACK TELEPHONE
    KeysymMapping { x11: 0x0000_0af9, vlc: 0x260e },
    // XK_telephonerecorder   : TELEPHONE RECORDER
    KeysymMapping { x11: 0x0000_0afa, vlc: 0x2315 },
    // XK_phonographcopyright : SOUND RECORDING COPYRIGHT
    KeysymMapping { x11: 0x0000_0afb, vlc: 0x2117 },
    // XK_caret               : CARET
    KeysymMapping { x11: 0x0000_0afc, vlc: 0x2038 },
    // XK_singlelowquotemark  : SINGLE LOW-9 QUOTATION MARK
    KeysymMapping { x11: 0x0000_0afd, vlc: 0x201a },
    // XK_doublelowquotemark  : DOUBLE LOW-9 QUOTATION MARK
    KeysymMapping { x11: 0x0000_0afe, vlc: 0x201e },
    // XK_leftcaret           : LESS-THAN SIGN)
    KeysymMapping { x11: 0x0000_0ba3, vlc: 0x003c },
    // XK_rightcaret          : GREATER-THAN SIGN)
    KeysymMapping { x11: 0x0000_0ba6, vlc: 0x003e },
    // XK_downcaret           : LOGICAL OR)
    KeysymMapping { x11: 0x0000_0ba8, vlc: 0x2228 },
    // XK_upcaret             : LOGICAL AND)
    KeysymMapping { x11: 0x0000_0ba9, vlc: 0x2227 },
    // XK_overbar             : MACRON)
    KeysymMapping { x11: 0x0000_0bc0, vlc: 0x00af },
    // XK_downtack            : DOWN TACK
    KeysymMapping { x11: 0x0000_0bc2, vlc: 0x22a4 },
    // XK_upshoe              : INTERSECTION)
    KeysymMapping { x11: 0x0000_0bc3, vlc: 0x2229 },
    // XK_downstile           : LEFT FLOOR
    KeysymMapping { x11: 0x0000_0bc4, vlc: 0x230a },
    // XK_underbar            : LOW LINE)
    KeysymMapping { x11: 0x0000_0bc6, vlc: 0x005f },
    // XK_jot                 : RING OPERATOR
    KeysymMapping { x11: 0x0000_0bca, vlc: 0x2218 },
    // XK_quad                : APL FUNCTIONAL SYMBOL QUAD
    KeysymMapping { x11: 0x0000_0bcc, vlc: 0x2395 },
    // XK_uptack              : UP TACK
    KeysymMapping { x11: 0x0000_0bce, vlc: 0x22a5 },
    // XK_circle              : WHITE CIRCLE
    KeysymMapping { x11: 0x0000_0bcf, vlc: 0x25cb },
    // XK_upstile             : LEFT CEILING
    KeysymMapping { x11: 0x0000_0bd3, vlc: 0x2308 },
    // XK_downshoe            : UNION)
    KeysymMapping { x11: 0x0000_0bd6, vlc: 0x222a },
    // XK_rightshoe           : SUPERSET OF)
    KeysymMapping { x11: 0x0000_0bd8, vlc: 0x2283 },
    // XK_leftshoe            : SUBSET OF)
    KeysymMapping { x11: 0x0000_0bda, vlc: 0x2282 },
    // XK_lefttack            : LEFT TACK
    KeysymMapping { x11: 0x0000_0bdc, vlc: 0x22a3 },
    // XK_righttack           : RIGHT TACK
    KeysymMapping { x11: 0x0000_0bfc, vlc: 0x22a2 },
    // XK_hebrew_doublelowline: DOUBLE LOW LINE
    KeysymMapping { x11: 0x0000_0cdf, vlc: 0x2017 },
    // XK_hebrew_aleph        : HEBREW LETTER ALEF
    KeysymMapping { x11: 0x0000_0ce0, vlc: 0x05d0 },
    // XK_hebrew_bet          : HEBREW LETTER BET
    KeysymMapping { x11: 0x0000_0ce1, vlc: 0x05d1 },
    // XK_hebrew_gimel        : HEBREW LETTER GIMEL
    KeysymMapping { x11: 0x0000_0ce2, vlc: 0x05d2 },
    // XK_hebrew_dalet        : HEBREW LETTER DALET
    KeysymMapping { x11: 0x0000_0ce3, vlc: 0x05d3 },
    // XK_hebrew_he           : HEBREW LETTER HE
    KeysymMapping { x11: 0x0000_0ce4, vlc: 0x05d4 },
    // XK_hebrew_waw          : HEBREW LETTER VAV
    KeysymMapping { x11: 0x0000_0ce5, vlc: 0x05d5 },
    // XK_hebrew_zain         : HEBREW LETTER ZAYIN
    KeysymMapping { x11: 0x0000_0ce6, vlc: 0x05d6 },
    // XK_hebrew_chet         : HEBREW LETTER HET
    KeysymMapping { x11: 0x0000_0ce7, vlc: 0x05d7 },
    // XK_hebrew_tet          : HEBREW LETTER TET
    KeysymMapping { x11: 0x0000_0ce8, vlc: 0x05d8 },
    // XK_hebrew_yod          : HEBREW LETTER YOD
    KeysymMapping { x11: 0x0000_0ce9, vlc: 0x05d9 },
    // XK_hebrew_finalkaph    : HEBREW LETTER FINAL KAF
    KeysymMapping { x11: 0x0000_0cea, vlc: 0x05da },
    // XK_hebrew_kaph         : HEBREW LETTER KAF
    KeysymMapping { x11: 0x0000_0ceb, vlc: 0x05db },
    // XK_hebrew_lamed        : HEBREW LETTER LAMED
    KeysymMapping { x11: 0x0000_0cec, vlc: 0x05dc },
    // XK_hebrew_finalmem     : HEBREW LETTER FINAL MEM
    KeysymMapping { x11: 0x0000_0ced, vlc: 0x05dd },
    // XK_hebrew_mem          : HEBREW LETTER MEM
    KeysymMapping { x11: 0x0000_0cee, vlc: 0x05de },
    // XK_hebrew_finalnun     : HEBREW LETTER FINAL NUN
    KeysymMapping { x11: 0x0000_0cef, vlc: 0x05df },
    // XK_hebrew_nun          : HEBREW LETTER NUN
    KeysymMapping { x11: 0x0000_0cf0, vlc: 0x05e0 },
    // XK_hebrew_samech       : HEBREW LETTER SAMEKH
    KeysymMapping { x11: 0x0000_0cf1, vlc: 0x05e1 },
    // XK_hebrew_ayin         : HEBREW LETTER AYIN
    KeysymMapping { x11: 0x0000_0cf2, vlc: 0x05e2 },
    // XK_hebrew_finalpe      : HEBREW LETTER FINAL PE
    KeysymMapping { x11: 0x0000_0cf3, vlc: 0x05e3 },
    // XK_hebrew_pe           : HEBREW LETTER PE
    KeysymMapping { x11: 0x0000_0cf4, vlc: 0x05e4 },
    // XK_hebrew_finalzade    : HEBREW LETTER FINAL TSADI
    KeysymMapping { x11: 0x0000_0cf5, vlc: 0x05e5 },
    // XK_hebrew_zade         : HEBREW LETTER TSADI
    KeysymMapping { x11: 0x0000_0cf6, vlc: 0x05e6 },
    // XK_hebrew_qoph         : HEBREW LETTER QOF
    KeysymMapping { x11: 0x0000_0cf7, vlc: 0x05e7 },
    // XK_hebrew_resh         : HEBREW LETTER RESH
    KeysymMapping { x11: 0x0000_0cf8, vlc: 0x05e8 },
    // XK_hebrew_shin         : HEBREW LETTER SHIN
    KeysymMapping { x11: 0x0000_0cf9, vlc: 0x05e9 },
    // XK_hebrew_taw          : HEBREW LETTER TAV
    KeysymMapping { x11: 0x0000_0cfa, vlc: 0x05ea },
    // XK_Thai_kokai          : THAI CHARACTER KO KAI
    KeysymMapping { x11: 0x0000_0da1, vlc: 0x0e01 },
    // XK_Thai_khokhai        : THAI CHARACTER KHO KHAI
    KeysymMapping { x11: 0x0000_0da2, vlc: 0x0e02 },
    // XK_Thai_khokhuat       : THAI CHARACTER KHO KHUAT
    KeysymMapping { x11: 0x0000_0da3, vlc: 0x0e03 },
    // XK_Thai_khokhwai       : THAI CHARACTER KHO KHWAI
    KeysymMapping { x11: 0x0000_0da4, vlc: 0x0e04 },
    // XK_Thai_khokhon        : THAI CHARACTER KHO KHON
    KeysymMapping { x11: 0x0000_0da5, vlc: 0x0e05 },
    // XK_Thai_khorakhang     : THAI CHARACTER KHO RAKHANG
    KeysymMapping { x11: 0x0000_0da6, vlc: 0x0e06 },
    // XK_Thai_ngongu         : THAI CHARACTER NGO NGU
    KeysymMapping { x11: 0x0000_0da7, vlc: 0x0e07 },
    // XK_Thai_chochan        : THAI CHARACTER CHO CHAN
    KeysymMapping { x11: 0x0000_0da8, vlc: 0x0e08 },
    // XK_Thai_choching       : THAI CHARACTER CHO CHING
    KeysymMapping { x11: 0x0000_0da9, vlc: 0x0e09 },
    // XK_Thai_chochang       : THAI CHARACTER CHO CHANG
    KeysymMapping { x11: 0x0000_0daa, vlc: 0x0e0a },
    // XK_Thai_soso           : THAI CHARACTER SO SO
    KeysymMapping { x11: 0x0000_0dab, vlc: 0x0e0b },
    // XK_Thai_chochoe        : THAI CHARACTER CHO CHOE
    KeysymMapping { x11: 0x0000_0dac, vlc: 0x0e0c },
    // XK_Thai_yoying         : THAI CHARACTER YO YING
    KeysymMapping { x11: 0x0000_0dad, vlc: 0x0e0d },
    // XK_Thai_dochada        : THAI CHARACTER DO CHADA
    KeysymMapping { x11: 0x0000_0dae, vlc: 0x0e0e },
    // XK_Thai_topatak        : THAI CHARACTER TO PATAK
    KeysymMapping { x11: 0x0000_0daf, vlc: 0x0e0f },
    // XK_Thai_thothan        : THAI CHARACTER THO THAN
    KeysymMapping { x11: 0x0000_0db0, vlc: 0x0e10 },
    // XK_Thai_thonangmontho  : THAI CHARACTER THO NANGMONTHO
    KeysymMapping { x11: 0x0000_0db1, vlc: 0x0e11 },
    // XK_Thai_thophuthao     : THAI CHARACTER THO PHUTHAO
    KeysymMapping { x11: 0x0000_0db2, vlc: 0x0e12 },
    // XK_Thai_nonen          : THAI CHARACTER NO NEN
    KeysymMapping { x11: 0x0000_0db3, vlc: 0x0e13 },
    // XK_Thai_dodek          : THAI CHARACTER DO DEK
    KeysymMapping { x11: 0x0000_0db4, vlc: 0x0e14 },
    // XK_Thai_totao          : THAI CHARACTER TO TAO
    KeysymMapping { x11: 0x0000_0db5, vlc: 0x0e15 },
    // XK_Thai_thothung       : THAI CHARACTER THO THUNG
    KeysymMapping { x11: 0x0000_0db6, vlc: 0x0e16 },
    // XK_Thai_thothahan      : THAI CHARACTER THO THAHAN
    KeysymMapping { x11: 0x0000_0db7, vlc: 0x0e17 },
    // XK_Thai_thothong       : THAI CHARACTER THO THONG
    KeysymMapping { x11: 0x0000_0db8, vlc: 0x0e18 },
    // XK_Thai_nonu           : THAI CHARACTER NO NU
    KeysymMapping { x11: 0x0000_0db9, vlc: 0x0e19 },
    // XK_Thai_bobaimai       : THAI CHARACTER BO BAIMAI
    KeysymMapping { x11: 0x0000_0dba, vlc: 0x0e1a },
    // XK_Thai_popla          : THAI CHARACTER PO PLA
    KeysymMapping { x11: 0x0000_0dbb, vlc: 0x0e1b },
    // XK_Thai_phophung       : THAI CHARACTER PHO PHUNG
    KeysymMapping { x11: 0x0000_0dbc, vlc: 0x0e1c },
    // XK_Thai_fofa           : THAI CHARACTER FO FA
    KeysymMapping { x11: 0x0000_0dbd, vlc: 0x0e1d },
    // XK_Thai_phophan        : THAI CHARACTER PHO PHAN
    KeysymMapping { x11: 0x0000_0dbe, vlc: 0x0e1e },
    // XK_Thai_fofan          : THAI CHARACTER FO FAN
    KeysymMapping { x11: 0x0000_0dbf, vlc: 0x0e1f },
    // XK_Thai_phosamphao     : THAI CHARACTER PHO SAMPHAO
    KeysymMapping { x11: 0x0000_0dc0, vlc: 0x0e20 },
    // XK_Thai_moma           : THAI CHARACTER MO MA
    KeysymMapping { x11: 0x0000_0dc1, vlc: 0x0e21 },
    // XK_Thai_yoyak          : THAI CHARACTER YO YAK
    KeysymMapping { x11: 0x0000_0dc2, vlc: 0x0e22 },
    // XK_Thai_rorua          : THAI CHARACTER RO RUA
    KeysymMapping { x11: 0x0000_0dc3, vlc: 0x0e23 },
    // XK_Thai_ru             : THAI CHARACTER RU
    KeysymMapping { x11: 0x0000_0dc4, vlc: 0x0e24 },
    // XK_Thai_loling         : THAI CHARACTER LO LING
    KeysymMapping { x11: 0x0000_0dc5, vlc: 0x0e25 },
    // XK_Thai_lu             : THAI CHARACTER LU
    KeysymMapping { x11: 0x0000_0dc6, vlc: 0x0e26 },
    // XK_Thai_wowaen         : THAI CHARACTER WO WAEN
    KeysymMapping { x11: 0x0000_0dc7, vlc: 0x0e27 },
    // XK_Thai_sosala         : THAI CHARACTER SO SALA
    KeysymMapping { x11: 0x0000_0dc8, vlc: 0x0e28 },
    // XK_Thai_sorusi         : THAI CHARACTER SO RUSI
    KeysymMapping { x11: 0x0000_0dc9, vlc: 0x0e29 },
    // XK_Thai_sosua          : THAI CHARACTER SO SUA
    KeysymMapping { x11: 0x0000_0dca, vlc: 0x0e2a },
    // XK_Thai_hohip          : THAI CHARACTER HO HIP
    KeysymMapping { x11: 0x0000_0dcb, vlc: 0x0e2b },
    // XK_Thai_lochula        : THAI CHARACTER LO CHULA
    KeysymMapping { x11: 0x0000_0dcc, vlc: 0x0e2c },
    // XK_Thai_oang           : THAI CHARACTER O ANG
    KeysymMapping { x11: 0x0000_0dcd, vlc: 0x0e2d },
    // XK_Thai_honokhuk       : THAI CHARACTER HO NOKHUK
    KeysymMapping { x11: 0x0000_0dce, vlc: 0x0e2e },
    // XK_Thai_paiyannoi      : THAI CHARACTER PAIYANNOI
    KeysymMapping { x11: 0x0000_0dcf, vlc: 0x0e2f },
    // XK_Thai_saraa          : THAI CHARACTER SARA A
    KeysymMapping { x11: 0x0000_0dd0, vlc: 0x0e30 },
    // XK_Thai_maihanakat     : THAI CHARACTER MAI HAN-AKAT
    KeysymMapping { x11: 0x0000_0dd1, vlc: 0x0e31 },
    // XK_Thai_saraaa         : THAI CHARACTER SARA AA
    KeysymMapping { x11: 0x0000_0dd2, vlc: 0x0e32 },
    // XK_Thai_saraam         : THAI CHARACTER SARA AM
    KeysymMapping { x11: 0x0000_0dd3, vlc: 0x0e33 },
    // XK_Thai_sarai          : THAI CHARACTER SARA I
    KeysymMapping { x11: 0x0000_0dd4, vlc: 0x0e34 },
    // XK_Thai_saraii         : THAI CHARACTER SARA II
    KeysymMapping { x11: 0x0000_0dd5, vlc: 0x0e35 },
    // XK_Thai_saraue         : THAI CHARACTER SARA UE
    KeysymMapping { x11: 0x0000_0dd6, vlc: 0x0e36 },
    // XK_Thai_sarauee        : THAI CHARACTER SARA UEE
    KeysymMapping { x11: 0x0000_0dd7, vlc: 0x0e37 },
    // XK_Thai_sarau          : THAI CHARACTER SARA U
    KeysymMapping { x11: 0x0000_0dd8, vlc: 0x0e38 },
    // XK_Thai_sarauu         : THAI CHARACTER SARA UU
    KeysymMapping { x11: 0x0000_0dd9, vlc: 0x0e39 },
    // XK_Thai_phinthu        : THAI CHARACTER PHINTHU
    KeysymMapping { x11: 0x0000_0dda, vlc: 0x0e3a },
    // XK_Thai_baht           : THAI CURRENCY SYMBOL BAHT
    KeysymMapping { x11: 0x0000_0ddf, vlc: 0x0e3f },
    // XK_Thai_sarae          : THAI CHARACTER SARA E
    KeysymMapping { x11: 0x0000_0de0, vlc: 0x0e40 },
    // XK_Thai_saraae         : THAI CHARACTER SARA AE
    KeysymMapping { x11: 0x0000_0de1, vlc: 0x0e41 },
    // XK_Thai_sarao          : THAI CHARACTER SARA O
    KeysymMapping { x11: 0x0000_0de2, vlc: 0x0e42 },
    // XK_Thai_saraaimaimuan  : THAI CHARACTER SARA AI MAIMUAN
    KeysymMapping { x11: 0x0000_0de3, vlc: 0x0e43 },
    // XK_Thai_saraaimaimalai : THAI CHARACTER SARA AI MAIMALAI
    KeysymMapping { x11: 0x0000_0de4, vlc: 0x0e44 },
    // XK_Thai_lakkhangyao    : THAI CHARACTER LAKKHANGYAO
    KeysymMapping { x11: 0x0000_0de5, vlc: 0x0e45 },
    // XK_Thai_maiyamok       : THAI CHARACTER MAIYAMOK
    KeysymMapping { x11: 0x0000_0de6, vlc: 0x0e46 },
    // XK_Thai_maitaikhu      : THAI CHARACTER MAITAIKHU
    KeysymMapping { x11: 0x0000_0de7, vlc: 0x0e47 },
    // XK_Thai_maiek          : THAI CHARACTER MAI EK
    KeysymMapping { x11: 0x0000_0de8, vlc: 0x0e48 },
    // XK_Thai_maitho         : THAI CHARACTER MAI THO
    KeysymMapping { x11: 0x0000_0de9, vlc: 0x0e49 },
    // XK_Thai_maitri         : THAI CHARACTER MAI TRI
    KeysymMapping { x11: 0x0000_0dea, vlc: 0x0e4a },
    // XK_Thai_maichattawa    : THAI CHARACTER MAI CHATTAWA
    KeysymMapping { x11: 0x0000_0deb, vlc: 0x0e4b },
    // XK_Thai_thanthakhat    : THAI CHARACTER THANTHAKHAT
    KeysymMapping { x11: 0x0000_0dec, vlc: 0x0e4c },
    // XK_Thai_nikhahit       : THAI CHARACTER NIKHAHIT
    KeysymMapping { x11: 0x0000_0ded, vlc: 0x0e4d },
    // XK_Thai_leksun         : THAI DIGIT ZERO
    KeysymMapping { x11: 0x0000_0df0, vlc: 0x0e50 },
    // XK_Thai_leknung        : THAI DIGIT ONE
    KeysymMapping { x11: 0x0000_0df1, vlc: 0x0e51 },
    // XK_Thai_leksong        : THAI DIGIT TWO
    KeysymMapping { x11: 0x0000_0df2, vlc: 0x0e52 },
    // XK_Thai_leksam         : THAI DIGIT THREE
    KeysymMapping { x11: 0x0000_0df3, vlc: 0x0e53 },
    // XK_Thai_leksi          : THAI DIGIT FOUR
    KeysymMapping { x11: 0x0000_0df4, vlc: 0x0e54 },
    // XK_Thai_lekha          : THAI DIGIT FIVE
    KeysymMapping { x11: 0x0000_0df5, vlc: 0x0e55 },
    // XK_Thai_lekhok         : THAI DIGIT SIX
    KeysymMapping { x11: 0x0000_0df6, vlc: 0x0e56 },
    // XK_Thai_lekchet        : THAI DIGIT SEVEN
    KeysymMapping { x11: 0x0000_0df7, vlc: 0x0e57 },
    // XK_Thai_lekpaet        : THAI DIGIT EIGHT
    KeysymMapping { x11: 0x0000_0df8, vlc: 0x0e58 },
    // XK_Thai_lekkao         : THAI DIGIT NINE
    KeysymMapping { x11: 0x0000_0df9, vlc: 0x0e59 },
    // XK_Korean_Won          : WON SIGN)
    KeysymMapping { x11: 0x0000_0eff, vlc: 0x20a9 },
    // XK_OE                  : LATIN CAPITAL LIGATURE OE
    KeysymMapping { x11: 0x0000_13bc, vlc: 0x0152 },
    // XK_oe                  : LATIN SMALL LIGATURE OE
    KeysymMapping { x11: 0x0000_13bd, vlc: 0x0153 },
    // XK_Ydiaeresis          : LATIN CAPITAL LETTER Y WITH DIAERESIS
    KeysymMapping { x11: 0x0000_13be, vlc: 0x0178 },
    // XK_EuroSign            : EURO SIGN
    KeysymMapping { x11: 0x0000_20ac, vlc: 0x20ac },
];

/// Number of entries in [`LEGACY_KEYSYM_MAP`].
pub const fn keysym_count() -> usize {
    LEGACY_KEYSYM_MAP.len()
}

/// Binary-searches [`LEGACY_KEYSYM_MAP`] for a legacy X11 KeySym, returning its
/// mapped Unicode code point (mirroring `bsearch(..., old, ..., keysymcmp)` in
/// `modules/video_output/xcb/xkb.c`).
pub fn lookup_legacy_keysym(x11_keysym: u32) -> Option<u32> {
    LEGACY_KEYSYM_MAP
        .binary_search_by_key(&x11_keysym, |entry| entry.x11)
        .ok()
        .map(|idx| LEGACY_KEYSYM_MAP[idx].vlc)
}

/// Looks up a legacy X11 KeySym and returns the corresponding Rust `char`.
pub fn lookup_legacy_keysym_char(x11_keysym: u32) -> Option<char> {
    lookup_legacy_keysym(x11_keysym).and_then(char::from_u32)
}

/// Reverse-looks up the lowest X11 KeySym in [`LEGACY_KEYSYM_MAP`] that maps to
/// the given Unicode code point, if present.
pub fn reverse_lookup_keysym(ucs: u32) -> Option<u32> {
    LEGACY_KEYSYM_MAP
        .iter()
        .find(|entry| entry.vlc == ucs)
        .map(|entry| entry.x11)
}

/// Verifies that [`LEGACY_KEYSYM_MAP`] is strictly ascending by X11 KeySym.
pub fn is_sorted_strictly() -> bool {
    LEGACY_KEYSYM_MAP
        .windows(2)
        .all(|pair| pair[0].x11 < pair[1].x11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_strictly_sorted_and_valid_unicode() {
        assert_eq!(keysym_count(), 672);
        assert!(is_sorted_strictly());
        for entry in LEGACY_KEYSYM_MAP {
            assert!(
                entry.unicode_char().is_some(),
                "invalid Unicode scalar 0x{:x} for KeySym 0x{:x}",
                entry.vlc,
                entry.x11
            );
        }
    }

    #[test]
    fn lookup_boundary_and_representative_keysyms() {
        // First and last entries
        assert_eq!(lookup_legacy_keysym(0x01a1), Some(0x0104)); // XK_Aogonek -> 'Ą'
        assert_eq!(lookup_legacy_keysym_char(0x01a1), Some('Ą'));
        assert_eq!(lookup_legacy_keysym(0x20ac), Some(0x20ac)); // XK_EuroSign -> '€'
        assert_eq!(lookup_legacy_keysym_char(0x20ac), Some('€'));

        // Representative entries across scripts
        assert_eq!(lookup_legacy_keysym_char(0x04a1), Some('。')); // XK_kana_fullstop
        assert_eq!(lookup_legacy_keysym_char(0x05c7), Some('ا')); // XK_Arabic_alef
        assert_eq!(lookup_legacy_keysym_char(0x06e1), Some('А')); // XK_Cyrillic_A
        assert_eq!(lookup_legacy_keysym_char(0x07d9), Some('Ω')); // XK_Greek_OMEGA
        assert_eq!(lookup_legacy_keysym_char(0x0ce0), Some('א')); // XK_hebrew_aleph
        assert_eq!(lookup_legacy_keysym_char(0x0da1), Some('ก')); // XK_Thai_kokai
        assert_eq!(lookup_legacy_keysym_char(0x13bc), Some('Œ')); // XK_OE
    }

    #[test]
    fn lookup_missing_and_reverse_lookup() {
        assert_eq!(lookup_legacy_keysym(0x0000), None);
        assert_eq!(lookup_legacy_keysym(0x01a0), None);
        assert_eq!(lookup_legacy_keysym(0x01a4), None);
        assert_eq!(lookup_legacy_keysym(0xffff_ffff), None);
        assert_eq!(lookup_legacy_keysym_char(0x0041), None);

        assert_eq!(reverse_lookup_keysym(0x20ac), Some(0x20ac));
        assert_eq!(reverse_lookup_keysym(0x20a9), Some(0x0eff));
        assert_eq!(reverse_lookup_keysym(0x0041), None);
    }
}
