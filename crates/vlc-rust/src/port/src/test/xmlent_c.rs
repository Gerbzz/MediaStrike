//! Pure-Rust port of `videolan/vlc` `src/test/xmlent.c` (XML entities test).
//!
//! Upstream provenance:
//! - Source: `src/test/xmlent.c` (Copyright (C) 2006, 2008 Rémi Denis-Courmont)
//! - Helper reference: `vlc_xml_decode` / `vlc_xml_encode` semantics from `src/text/strings.c`
//! - License: LGPL-2.1-or-later

use std::cmp::Ordering;

use crate::prelude::*;

/// Upstream VLC test module identifier (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_xmlent";

/// Sorted table of well-known XML/HTML named character entities (`entity;`, UTF-8 replacement)
/// matching `xml_entities[]` in `src/text/strings.c`.
pub const XML_ENTITIES: &[(&str, &str)] = &[
    ("AElig;", "Æ"),
    ("Aacute;", "Á"),
    ("Acirc;", "Â"),
    ("Agrave;", "À"),
    ("Aring;", "Å"),
    ("Atilde;", "Ã"),
    ("Auml;", "Ä"),
    ("Ccedil;", "Ç"),
    ("Dagger;", "‡"),
    ("ETH;", "Ð"),
    ("Eacute;", "É"),
    ("Ecirc;", "Ê"),
    ("Egrave;", "È"),
    ("Euml;", "Ë"),
    ("Iacute;", "Í"),
    ("Icirc;", "Î"),
    ("Igrave;", "Ì"),
    ("Iuml;", "Ï"),
    ("Ntilde;", "Ñ"),
    ("OElig;", "Œ"),
    ("Oacute;", "Ó"),
    ("Ocirc;", "Ô"),
    ("Ograve;", "Ò"),
    ("Oslash;", "Ø"),
    ("Otilde;", "Õ"),
    ("Ouml;", "Ö"),
    ("Scaron;", "Š"),
    ("THORN;", "Þ"),
    ("Uacute;", "Ú"),
    ("Ucirc;", "Û"),
    ("Ugrave;", "Ù"),
    ("Uuml;", "Ü"),
    ("Yacute;", "Ý"),
    ("Yuml;", "Ÿ"),
    ("aacute;", "á"),
    ("acirc;", "â"),
    ("acute;", "´"),
    ("aelig;", "æ"),
    ("agrave;", "à"),
    ("amp;", "&"),
    ("apos;", "'"),
    ("aring;", "å"),
    ("atilde;", "ã"),
    ("auml;", "ä"),
    ("bdquo;", "„"),
    ("brvbar;", "¦"),
    ("ccedil;", "ç"),
    ("cedil;", "¸"),
    ("cent;", "¢"),
    ("circ;", "ˆ"),
    ("copy;", "©"),
    ("curren;", "¤"),
    ("dagger;", "†"),
    ("deg;", "°"),
    ("divide;", "÷"),
    ("eacute;", "é"),
    ("ecirc;", "ê"),
    ("egrave;", "è"),
    ("eth;", "ð"),
    ("euml;", "ë"),
    ("euro;", "€"),
    ("frac12;", "½"),
    ("frac14;", "¼"),
    ("frac34;", "¾"),
    ("gt;", ">"),
    ("hellip;", "…"),
    ("iacute;", "í"),
    ("icirc;", "î"),
    ("iexcl;", "¡"),
    ("igrave;", "ì"),
    ("iquest;", "¿"),
    ("iuml;", "ï"),
    ("laquo;", "«"),
    ("ldquo;", "“"),
    ("lsaquo;", "‹"),
    ("lsquo;", "‘"),
    ("lt;", "<"),
    ("macr;", "¯"),
    ("mdash;", "—"),
    ("micro;", "µ"),
    ("middot;", "·"),
    ("nbsp;", "\u{00A0}"),
    ("ndash;", "–"),
    ("not;", "¬"),
    ("ntilde;", "ñ"),
    ("oacute;", "ó"),
    ("ocirc;", "ô"),
    ("oelig;", "œ"),
    ("ograve;", "ò"),
    ("ordf;", "ª"),
    ("ordm;", "º"),
    ("oslash;", "ø"),
    ("otilde;", "õ"),
    ("ouml;", "ö"),
    ("para;", "¶"),
    ("permil;", "‰"),
    ("plusmn;", "±"),
    ("pound;", "£"),
    ("quot;", "\""),
    ("raquo;", "»"),
    ("rdquo;", "”"),
    ("reg;", "®"),
    ("rsaquo;", "›"),
    ("rsquo;", "’"),
    ("sbquo;", "‚"),
    ("scaron;", "š"),
    ("sect;", "§"),
    ("shy;", "\u{00AD}"),
    ("sup1;", "¹"),
    ("sup2;", "²"),
    ("sup3;", "³"),
    ("szlig;", "ß"),
    ("thorn;", "þ"),
    ("tilde;", "˜"),
    ("times;", "×"),
    ("trade;", "™"),
    ("uacute;", "ú"),
    ("ucirc;", "û"),
    ("ugrave;", "ù"),
    ("uml;", "¨"),
    ("uuml;", "ü"),
    ("yacute;", "ý"),
    ("yen;", "¥"),
    ("yuml;", "ÿ"),
];

/// Decodes XML/HTML named and numeric character entities (`&amp;`, `&#DDD;`, `&#xHHHH;`)
/// in `input`, preserving unrecognized or malformed sequences verbatim (`vlc_xml_decode`).
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];

        if let Some(after_hash) = after_amp.strip_prefix('#') {
            if let Some((cp, consumed)) = parse_numeric_entity(after_hash) {
                if cp != 0 {
                    if let Some(ch) = char::from_u32(cp) {
                        out.push(ch);
                    }
                }
                rest = &after_hash[consumed..];
                continue;
            }
        } else if let Ok(idx) = XML_ENTITIES.binary_search_by(|&(entity, _)| {
            if after_amp.starts_with(entity) {
                Ordering::Equal
            } else {
                entity.cmp(after_amp)
            }
        }) {
            let (entity, replacement) = XML_ENTITIES[idx];
            out.push_str(replacement);
            rest = &after_amp[entity.len()..];
            continue;
        }

        out.push('&');
        rest = after_amp;
    }

    out.push_str(rest);
    out
}

fn parse_numeric_entity(after_hash: &str) -> Option<(u32, usize)> {
    // Uppercase 'X' is intentionally rejected, matching `vlc_xml_decode` (`psz_value[2] == 'x'`).
    let (digits_src, radix, prefix_len) = if let Some(hex_part) = after_hash.strip_prefix('x') {
        (hex_part, 16, 1)
    } else {
        (after_hash, 10, 0)
    };

    let digit_len = digits_src
        .bytes()
        .take_while(|b| match radix {
            16 => b.is_ascii_hexdigit(),
            _ => b.is_ascii_digit(),
        })
        .count();

    if digit_len == 0 {
        return None;
    }

    let tail = &digits_src[digit_len..];
    if !tail.starts_with(';') {
        return None;
    }

    let cp = u32::from_str_radix(&digits_src[..digit_len], radix).ok()?;
    Some((cp, prefix_len + digit_len + 1))
}

/// Encodes XML special characters (`"`, `&`, `'`, `<`, `>`), strips disallowed C0 controls,
/// and encodes C1 controls (`128..160` except `133`) as decimal entities (`vlc_xml_encode`).
pub fn vlc_xml_encode(input: &str) -> VlcResult<String> {
    let mut out = String::with_capacity(input.len());

    for ch in input.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => out.push(ch),
            c if (c as u32) < 32 => {
                // C0 control code not allowed in XML (except 9, 10, and 13).
            }
            c if (128..160).contains(&(c as u32)) => {
                use std::fmt::Write as _;
                let _ = write!(out, "&#{};", c as u32);
            }
            c => out.push(c),
        }
    }

    Ok(out)
}

/// Byte-slice variant of `vlc_xml_encode` that returns `VlcError::InvalidArg` on invalid UTF-8,
/// matching `vlc_xml_encode` setting `errno = EILSEQ` and returning `NULL`.
pub fn vlc_xml_encode_bytes(input: &[u8]) -> VlcResult<String> {
    let s = std::str::from_utf8(input)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 input: {e}")))?;
    vlc_xml_encode(s)
}

/// Verifies `vlc_xml_decode(input) == expected`, mirroring `decode()` in `src/test/xmlent.c`.
pub fn decode(input: &str, expected: &str) -> VlcResult<()> {
    let got = vlc_xml_decode(input);
    if got != expected {
        return Err(VlcError::Generic(format!(
            "decode mismatch for {input:?}: expected {expected:?}, got {got:?}"
        )));
    }
    Ok(())
}

/// Verifies `vlc_xml_encode(input) == expected`, mirroring `encode()` in `src/test/xmlent.c`.
pub fn encode(input: &str, expected: &str) -> VlcResult<()> {
    let got = vlc_xml_encode(input)?;
    if got != expected {
        return Err(VlcError::Generic(format!(
            "encode mismatch for {input:?}: expected {expected:?}, got {got:?}"
        )));
    }
    Ok(())
}

/// Runs the full upstream test sequence from `main()` in `src/test/xmlent.c`.
pub fn run_xmlent_tests() -> VlcResult<()> {
    decode(
        "This should not be modified 1234",
        "This should not be modified 1234",
    )?;

    let decoded_name = "Rémi\u{00A0}François\u{00A0}&\u{00A0}Émile";
    decode(
        "R&eacute;mi&nbsp;Fran&ccedil;ois&nbsp;&amp;&nbsp;&Eacute;mile",
        decoded_name,
    )?;
    decode(
        "R&#233;mi&nbsp;Fran&#231;ois&nbsp;&amp;&nbsp;&#201;mile",
        decoded_name,
    )?;
    decode(
        "R&#xe9;mi&nbsp;Fran&#xe7;ois&nbsp;&amp;&nbsp;&#xc9;mile",
        decoded_name,
    )?;
    decode(
        "R&#xE9;mi&nbsp;Fran&#xE7;ois&nbsp;&amp;&nbsp;&#xC9;mile",
        decoded_name,
    )?;

    decode("", "")?;

    // Tests with invalid input
    decode("&<\"'", "&<\"'")?;
    decode("&oelig", "&oelig")?;

    encode("", "")?;
    encode("a'àc\"çe&én<ño>ö1:", "a&#39;àc&quot;çe&amp;én&lt;ño&gt;ö1:")?;
    encode("\u{0081}\u{0085}", "&#129;\u{0085}")?;
    encode(" \t\r\n", " \t\r\n")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_xmlent_main_vectors_pass() {
        assert_eq!(VLC_MODULE_NAME, "test_xmlent");
        assert_eq!(run_xmlent_tests(), Ok(()));
    }

    #[test]
    fn xml_entities_table_is_strictly_sorted() {
        for pair in XML_ENTITIES.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "entity table out of order: {:?} >= {:?}",
                pair[0].0,
                pair[1].0
            );
        }
        assert_eq!(vlc_xml_decode("&lt;&gt;&amp;&quot;&apos;&euro;&shy;"), "<>&\"'€\u{00AD}");
    }

    #[test]
    fn decode_numeric_edge_cases() {
        assert_eq!(vlc_xml_decode("a&#0;b&#x0;c"), "abc");
        assert_eq!(vlc_xml_decode("&#x1F600;&#128512;"), "😀😀");
        assert_eq!(vlc_xml_decode("&#X41;&#12a;&#;&#x;"), "&#X41;&#12a;&#;&#x;");
    }

    #[test]
    fn encode_c0_c1_and_invalid_utf8_handling() {
        assert_eq!(vlc_xml_encode("\x00\x01\t\n\r\x1Fok").unwrap(), "\t\n\rok");
        assert_eq!(
            vlc_xml_encode("\u{0080}\u{0085}\u{009F}").unwrap(),
            "&#128;\u{0085}&#159;"
        );
        assert!(matches!(
            vlc_xml_encode_bytes(&[0xFF, 0xFE]),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
