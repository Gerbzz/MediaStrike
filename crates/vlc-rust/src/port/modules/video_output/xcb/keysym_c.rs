//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/keysym.c`.
//!
//! Code generator for X11 key definitions (`X11/keysymdef.h`), mapping XK
//! keysym values to Unicode codepoints and emitting a sorted C-style lookup
//! table while excluding Latin-1 (`<= 0xff`) and direct Unicode keysyms
//! (`0x0100_0100..=0x0110_ffff`).
//!
//! Upstream provenance:
//! - File: `modules/video_output/xcb/keysym.c`
//! - Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, BufWriter, Cursor, Write};

use crate::prelude::*;

/// Maximum byte length of `xname` (`char xname[32]`, scanned with `%31s`).
pub const XNAME_MAX_LEN: usize = 31;

/// Maximum byte length of `uname` (`char uname[64]`, scanned with `%63[^*]`).
pub const UNAME_MAX_LEN: usize = 63;

/// Upper bound (inclusive) of Latin-1 keysyms omitted from the generated table.
pub const LATIN1_MAX: u32 = 0xff;

/// Lower bound (inclusive) of direct Unicode keysyms omitted from the table.
pub const UNICODE_KEYSYM_MIN: u32 = 0x100_0100;

/// Upper bound (inclusive) of direct Unicode keysyms omitted from the table.
pub const UNICODE_KEYSYM_MAX: u32 = 0x110_ffff;

/// Generated table header lines emitted before sorted entries.
pub const GENERATED_HEADER: &str = concat!(
    "/* This file is generated automatically. Do not edit! */\n",
    "/* Entries are sorted from the smallest to the largest XK */\n",
);

/// Parsed X11 keysym definition (`struct keysym`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keysym {
    pub xname: String,
    pub uname: String,
    pub xsym: u32,
    pub usym: u32,
}

/// Compare two `Keysym` entries by their X11 keysym value (`cmpkey`).
pub fn cmpkey(a: &Keysym, b: &Keysym) -> Ordering {
    a.xsym.cmp(&b.xsym)
}

/// Returns `true` if `xsym` is handled directly (Latin-1 or Unicode range) and
/// therefore skipped by `printkey`.
pub const fn is_excluded_keysym(xsym: u32) -> bool {
    xsym <= LATIN1_MAX || (xsym >= UNICODE_KEYSYM_MIN && xsym <= UNICODE_KEYSYM_MAX)
}

const fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn skip_c_space(s: &str) -> &str {
    let mut idx = 0;
    for b in s.bytes() {
        if is_c_space(b) {
            idx += 1;
        } else {
            break;
        }
    }
    &s[idx..]
}

/// Take up to `max_bytes` of non-whitespace UTF-8 characters (`%31s`).
fn take_non_space(s: &str, max_bytes: usize) -> Option<(&str, &str)> {
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii() && is_c_space(ch as u8) {
            break;
        }
        let next = idx + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    if end == 0 {
        None
    } else {
        Some((&s[..end], &s[end..]))
    }
}

/// Parse an unsigned hexadecimal `u32` (`%"SCNx32"`).
fn parse_scn_x32(s: &str) -> Option<(u32, &str)> {
    let mut rest = skip_c_space(s);
    let mut neg = false;
    if let Some(after) = rest.strip_prefix('-') {
        neg = true;
        rest = after;
    } else if let Some(after) = rest.strip_prefix('+') {
        rest = after;
    }

    if let Some(after) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if after.as_bytes().first().is_some_and(u8::is_ascii_hexdigit) {
            rest = after;
        }
    }

    let mut digits = 0usize;
    let mut val = 0u32;
    for &b in rest.as_bytes() {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'a'..=b'f' => (b - b'a' + 10) as u32,
            b'A'..=b'F' => (b - b'A' + 10) as u32,
            _ => break,
        };
        val = val.wrapping_mul(16).wrapping_add(d);
        digits += 1;
    }

    if digits == 0 {
        None
    } else {
        let result = if neg { val.wrapping_neg() } else { val };
        Some((result, &rest[digits..]))
    }
}

/// Take up to `max_bytes` of characters other than `'*'` (`%63[^*]`).
fn take_until_asterisk(s: &str, max_bytes: usize) -> &str {
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if ch == '*' {
            break;
        }
        let next = idx + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    &s[..end]
}

/// Parse a single `#define XK_...` line from `X11/keysymdef.h`.
///
/// Matches the upstream `sscanf` pattern:
/// `"#define XK_%31s 0x%"SCNx32" /*%*cU+%"SCNx32" %63[^*]"`
pub fn parse_keysym_line(line: &str) -> Option<Keysym> {
    let rest = line.strip_prefix("#define")?;
    let rest = skip_c_space(rest);
    let rest = rest.strip_prefix("XK_")?;
    let (xname, rest) = take_non_space(rest, XNAME_MAX_LEN)?;
    let rest = skip_c_space(rest);
    let rest = rest.strip_prefix("0x")?;
    let (xsym, rest) = parse_scn_x32(rest)?;
    let rest = skip_c_space(rest);
    let rest = rest.strip_prefix("/*")?;

    // `%*c`: consume any single character before `U+`.
    let mut chars = rest.chars();
    chars.next()?;
    let rest = chars.as_str();

    let rest = rest.strip_prefix("U+")?;
    let (usym, rest) = parse_scn_x32(rest)?;

    // Optional whitespace and optional `%63[^*]` description.
    let rest = skip_c_space(rest);
    let uname = take_until_asterisk(rest, UNAME_MAX_LEN);

    Some(Keysym {
        xname: xname.to_owned(),
        uname: uname.to_owned(),
        xsym,
        usym,
    })
}

/// Format a single `Keysym` entry as C table source (`printkey`), returning
/// `None` for excluded Latin-1 and Unicode keysyms.
pub fn format_key_entry(sym: &Keysym) -> Option<String> {
    if is_excluded_keysym(sym.xsym) {
        return None;
    }
    Some(format!(
        "/* XK_{:<20}: {}*/\n{{ 0x{:08x}, 0x{:04x} }},\n",
        sym.xname, sym.uname, sym.xsym, sym.usym
    ))
}

/// Parse all `XK_*` definitions from `reader` into a sorted map keyed by `xsym`.
///
/// Matches `tsearch` duplicate handling: when multiple lines share the same
/// `xsym`, the first occurrence is retained.
pub fn parse_and_collect<R: BufRead>(mut reader: R) -> VlcResult<BTreeMap<u32, Keysym>> {
    let mut entries = BTreeMap::new();
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        if let Some(sym) = parse_keysym_line(&line) {
            entries.entry(sym.xsym).or_insert(sym);
        }
    }

    Ok(entries)
}

/// Parse `X11/keysymdef.h` input from `reader` and write the sorted C lookup
/// table to `writer`, returning the number of emitted entries (`parse`).
pub fn generate_keysym_table<R: BufRead, W: Write>(
    reader: R,
    mut writer: W,
) -> VlcResult<usize> {
    let entries = parse_and_collect(reader)?;

    writer
        .write_all(GENERATED_HEADER.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let mut emitted = 0usize;
    for sym in entries.values() {
        if let Some(formatted) = format_key_entry(sym) {
            writer
                .write_all(formatted.as_bytes())
                .map_err(|e| VlcError::Io(e.to_string()))?;
            emitted += 1;
        }
    }

    writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(emitted)
}

/// Convenience wrapper generating the C lookup table from an in-memory string.
pub fn generate_keysym_table_from_str(input: &str) -> VlcResult<String> {
    let mut out = Vec::new();
    generate_keysym_table(Cursor::new(input.as_bytes()), &mut out)?;
    String::from_utf8(out).map_err(|e| VlcError::Io(e.to_string()))
}

/// CLI entrypoint equivalent to `main()` reading `stdin` and writing `stdout`.
pub fn run_stdio() -> VlcResult<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let reader = BufReader::new(stdin.lock());
    let writer = BufWriter::new(stdout.lock());
    generate_keysym_table(reader, writer)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_minimal_keysym_lines() {
        let full = "#define XK_BackSpace                     0xff08  /* U+0008 BACKSPACE */\n";
        let sym = parse_keysym_line(full).expect("should parse standard line");
        assert_eq!(sym.xname, "BackSpace");
        assert_eq!(sym.xsym, 0xff08);
        assert_eq!(sym.usym, 0x0008);
        assert_eq!(sym.uname, "BACKSPACE ");

        let no_desc = "#define XK_CustomKey 0x1234 /*(U+0041*/\n";
        let sym2 = parse_keysym_line(no_desc).expect("should parse without uname");
        assert_eq!(sym2.xname, "CustomKey");
        assert_eq!(sym2.xsym, 0x1234);
        assert_eq!(sym2.usym, 0x0041);
        assert_eq!(sym2.uname, "");

        assert!(parse_keysym_line("#define XK_NoUnicode 0xff09 /* no codepoint */").is_none());
        assert!(parse_keysym_line("/* unrelated comment */").is_none());
    }

    #[test]
    fn filters_latin1_and_unicode_ranges() {
        assert!(is_excluded_keysym(0x0020));
        assert!(is_excluded_keysym(0x00ff));
        assert!(!is_excluded_keysym(0x0100));
        assert!(is_excluded_keysym(0x100_0100));
        assert!(is_excluded_keysym(0x110_ffff));
        assert!(!is_excluded_keysym(0x111_0000));
    }

    #[test]
    fn sorts_deduplicates_and_formats_table() {
        let input = "\
#define XK_space                         0x0020  /* U+0020 SPACE */
#define XK_Greek_ALPHA                   0x07c1  /* U+0391 GREEK CAPITAL LETTER ALPHA */
#define XK_BackSpace                     0xff08  /* U+0008 BACKSPACE */
#define XK_DuplicateBS                   0xff08  /* U+0008 SHOULD BE IGNORED */
#define XK_UnicodeDirect                 0x1000100 /* U+0100 LATIN CAPITAL LETTER A WITH MACRON */
#define XK_Aogonek                       0x01a1  /* U+0104 LATIN CAPITAL LETTER A WITH OGONEK */
";
        let output = generate_keysym_table_from_str(input).expect("generation should succeed");
        let expected = "\
/* This file is generated automatically. Do not edit! */
/* Entries are sorted from the smallest to the largest XK */
/* XK_Aogonek             : LATIN CAPITAL LETTER A WITH OGONEK */
{ 0x000001a1, 0x0104 },
/* XK_Greek_ALPHA         : GREEK CAPITAL LETTER ALPHA */
{ 0x000007c1, 0x0391 },
/* XK_BackSpace           : BACKSPACE */
{ 0x0000ff08, 0x0008 },
";
        assert_eq!(output, expected);
    }

    #[test]
    fn respects_field_length_limits_and_cmpkey() {
        let long_xname = "A".repeat(40);
        let line = format!("#define XK_{long_xname} 0x0200 /* U+0200 DESC */");
        // `%31s` stops after 31 chars, leaving 'A' before " 0x...", so match fails just like sscanf.
        assert!(parse_keysym_line(&line).is_none());

        let exact_xname = "B".repeat(31);
        let long_uname = "C".repeat(80);
        let line2 = format!("#define XK_{exact_xname} 0x0200 /* U+0200 {long_uname} */");
        let sym = parse_keysym_line(&line2).expect("31-char xname should parse");
        assert_eq!(sym.xname.len(), XNAME_MAX_LEN);
        assert_eq!(sym.uname.len(), UNAME_MAX_LEN);

        let a = Keysym {
            xname: "a".into(),
            uname: String::new(),
            xsym: 0x0100,
            usym: 0x0100,
        };
        let b = Keysym {
            xname: "b".into(),
            uname: String::new(),
            xsym: 0x0200,
            usym: 0x0200,
        };
        assert_eq!(cmpkey(&a, &b), Ordering::Less);
        assert_eq!(cmpkey(&b, &a), Ordering::Greater);
        assert_eq!(cmpkey(&a, &a), Ordering::Equal);
    }
}
