//! Pure-Rust port of `videolan/vlc` `include/vlc_iso_lang.h`
//! (with the self-contained ISO-639 table and lookup logic from `src/text/iso_lang.c`
//! and `src/text/iso-639_def.h`).
//!
//! Original C header copyright (C) 1998-2004 VLC authors and VideoLAN.
//! Authors: Stéphane Borel <stef@via.ecp.fr>,
//!          Arnaud de Bossoreille de Ribou <bozo@via.ecp.fr>.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// ISO-639 language record (`struct iso639_lang_t`).
///
/// Mirrors the fields of `struct iso639_lang_t` from `include/vlc_iso_lang.h`:
/// - `eng_name`: English description (`psz_eng_name`)
/// - `iso639_1`: 2-character ISO-639-1 code, or `""` when absent (`psz_iso639_1`)
/// - `iso639_2t`: 3-character ISO-639-2/T terminological code (`psz_iso639_2T`)
/// - `iso639_2b`: 3-character ISO-639-2/B bibliographic code, or `""` when absent (`psz_iso639_2B`)
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Iso639Lang {
    /// Description in English (`psz_eng_name`).
    pub eng_name: &'static str,
    /// ISO-639-1 (2 characters) code (`psz_iso639_1`).
    pub iso639_1: &'static str,
    /// ISO-639-2/T (3 characters) code (`psz_iso639_2T`).
    pub iso639_2t: &'static str,
    /// ISO-639-2/B (3 characters) code (`psz_iso639_2B`).
    pub iso639_2b: &'static str,
}

/// Upstream C struct name alias for [`Iso639Lang`].
#[allow(non_camel_case_types)]
pub type iso639_lang_t = Iso639Lang;

impl Iso639Lang {
    /// Creates a new [`Iso639Lang`] record with all four fields (`LANG_CODE`).
    pub const fn new(
        eng_name: &'static str,
        iso639_1: &'static str,
        iso639_2t: &'static str,
        iso639_2b: &'static str,
    ) -> Self {
        Self {
            eng_name,
            iso639_1,
            iso639_2t,
            iso639_2b,
        }
    }

    /// Creates a record with only an ISO-639-2/T code (`LANG_CODE2`).
    pub const fn with_2t_only(eng_name: &'static str, iso639_2t: &'static str) -> Self {
        Self::new(eng_name, "", iso639_2t, "")
    }

    /// Creates a record with ISO-639-2/T and ISO-639-2/B codes (`LANG_CODE3`).
    pub const fn with_2tb(
        eng_name: &'static str,
        iso639_2t: &'static str,
        iso639_2b: &'static str,
    ) -> Self {
        Self::new(eng_name, "", iso639_2t, iso639_2b)
    }

    /// Returns `true` if this language has an ISO-639-1 2-letter code.
    pub const fn has_iso639_1(&self) -> bool {
        !self.iso639_1.is_empty()
    }

    /// Returns `true` if this language has an ISO-639-2/B 3-letter code.
    pub const fn has_iso639_2b(&self) -> bool {
        !self.iso639_2b.is_empty()
    }

    /// Returns the most compact non-empty ISO code (`iso639_1`, then `iso639_2t`, then `iso639_2b`).
    pub const fn preferred_code(&self) -> &'static str {
        if !self.iso639_1.is_empty() {
            self.iso639_1
        } else if !self.iso639_2t.is_empty() {
            self.iso639_2t
        } else {
            self.iso639_2b
        }
    }
}

impl fmt::Display for Iso639Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = self.preferred_code();
        if code.is_empty() {
            f.write_str(self.eng_name)
        } else {
            write!(f, "{} ({})", self.eng_name, code)
        }
    }
}

#[inline]
fn eq_case_insensitive(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(b)
    } else {
        a.chars()
            .flat_map(char::to_lowercase)
            .eq(b.chars().flat_map(char::to_lowercase))
    }
}

/// Searches a slice of [`Iso639Lang`] records using VLC's ISO-639 lookup rules.
///
/// - If `code.len() == 2`, searches `iso639_1` (case-insensitive).
/// - If `code.len() == 3`, searches `iso639_2b` first and falls back to `iso639_2t`
///   (case-insensitive).
/// - If `try_name` is `true` and no code matched (with non-empty `code`), performs
///   a case-insensitive search against `eng_name`.
pub fn vlc_find_iso639_in<'a>(
    languages: &'a [Iso639Lang],
    code: &str,
    try_name: bool,
) -> Option<&'a Iso639Lang> {
    let len = code.len();
    let mut result: Option<&'a Iso639Lang> = None;

    if len == 2 {
        result = languages
            .iter()
            .find(|lang| !lang.iso639_1.is_empty() && lang.iso639_1.eq_ignore_ascii_case(code));
    } else if len == 3 {
        result = languages
            .iter()
            .find(|lang| !lang.iso639_2b.is_empty() && lang.iso639_2b.eq_ignore_ascii_case(code));
        if result.is_none() {
            result = languages
                .iter()
                .find(|lang| !lang.iso639_2t.is_empty() && lang.iso639_2t.eq_ignore_ascii_case(code));
        }
    }

    if try_name && result.is_none() && len != 0 {
        result = languages
            .iter()
            .find(|lang| eq_case_insensitive(lang.eng_name, code));
    }

    result
}

/// Tries to find the language record for the given ISO-639 language code.
///
/// The provided `code` should either be a two-character ISO-639-1 code or a
/// three-character ISO-639-2 code. For 3-character codes, `iso639_2b` is
/// searched first, falling back to `iso639_2t` if no match is found (case-insensitive).
///
/// If `try_name` is `true`, a case-insensitive search of English language names
/// is performed as a last resort.
///
/// Returns `Some(&Iso639Lang)` for the matching record, or `None` if no match.
pub fn vlc_find_iso639(code: &str, try_name: bool) -> Option<&'static Iso639Lang> {
    vlc_find_iso639_in(ISO639_LANGUAGES, code, try_name)
}

/// Built-in ISO-639 language code table (`p_languages` from `src/text/iso-639_def.h`).
pub const ISO639_LANGUAGES: &[Iso639Lang] = &[
    Iso639Lang::new("Abkhazian", "ab", "abk", "abk"),
    Iso639Lang::with_2tb("Achinese", "ace", "ace"),
    Iso639Lang::with_2tb("Acoli", "ach", "ach"),
    Iso639Lang::with_2tb("Adangme", "ada", "ada"),
    Iso639Lang::with_2tb("Adyghe; Adygei", "ady", "ady"),
    Iso639Lang::new("Afar", "aa", "aar", "aar"),
    Iso639Lang::with_2tb("Afrihili", "afh", "afh"),
    Iso639Lang::new("Afrikaans", "af", "afr", "afr"),
    Iso639Lang::with_2tb("Afro-Asiatic (Other)", "afa", "afa"),
    Iso639Lang::with_2tb("Ainu", "ain", "ain"),
    Iso639Lang::new("Akan", "ak", "aka", "aka"),
    Iso639Lang::with_2tb("Akkadian", "akk", "akk"),
    Iso639Lang::new("Albanian", "sq", "sqi", "alb"),
    Iso639Lang::with_2tb("Aleut", "ale", "ale"),
    Iso639Lang::with_2tb("Algonquian languages", "alg", "alg"),
    Iso639Lang::with_2tb("Southern Altai", "alt", "alt"),
    Iso639Lang::with_2tb("Altaic (Other)", "tut", "tut"),
    Iso639Lang::new("Amharic", "am", "amh", "amh"),
    Iso639Lang::with_2tb("Angika", "anp", "anp"),
    Iso639Lang::with_2tb("Apache languages", "apa", "apa"),
    Iso639Lang::new("Arabic", "ar", "ara", "ara"),
    Iso639Lang::new("Aragonese", "an", "arg", "arg"),
    Iso639Lang::with_2tb("Aramaic", "arc", "arc"),
    Iso639Lang::with_2tb("Arapaho", "arp", "arp"),
    Iso639Lang::with_2tb("Araucanian", "arn", "arn"),
    Iso639Lang::with_2tb("Arawak", "arw", "arw"),
    Iso639Lang::new("Armenian", "hy", "hye", "arm"),
    Iso639Lang::with_2tb("Aromanian; Arumanian; Macedo-Romanian", "rup", "rup"),
    Iso639Lang::new("Assamese", "as", "asm", "asm"),
    Iso639Lang::with_2tb("Asturian; Bable", "ast", "ast"),
    Iso639Lang::with_2tb("Athapascan languages", "ath", "ath"),
    Iso639Lang::with_2tb("Australian languages", "aus", "aus"),
    Iso639Lang::with_2tb("Austronesian (Other)", "map", "map"),
    Iso639Lang::new("Avaric", "av", "ava", "ava"),
    Iso639Lang::new("Avestan", "ae", "ave", "ave"),
    Iso639Lang::with_2tb("Awadhi", "awa", "awa"),
    Iso639Lang::with_2tb("Aguaruna", "agr", "agr"),
    Iso639Lang::new("Aymara, Southern", "ay", "ayc", "ayc"),
    Iso639Lang::new("Aymara", "ay", "aym", "aym"),
    Iso639Lang::new("Azerbaijani", "az", "aze", "aze"),
    Iso639Lang::new("North Azerbaijani", "az", "azj", "aze"),
    Iso639Lang::new("South Azerbaijani", "az", "azb", "aze"),
    Iso639Lang::with_2tb("Balinese", "ban", "ban"),
    Iso639Lang::with_2tb("Baltic (Other)", "bat", "bat"),
    Iso639Lang::with_2tb("Baluchi", "bal", "bal"),
    Iso639Lang::new("Bambara", "bm", "bam", "bam"),
    Iso639Lang::with_2tb("Bamileke languages", "bai", "bai"),
    Iso639Lang::with_2tb("Banda", "bad", "bad"),
    Iso639Lang::with_2tb("Bantu (Other)", "bnt", "bnt"),
    Iso639Lang::with_2tb("Basa", "bas", "bas"),
    Iso639Lang::new("Bashkir", "ba", "bak", "bak"),
    Iso639Lang::new("Basque", "eu", "eus", "baq"),
    Iso639Lang::with_2tb("Batak (Indonesia)", "btk", "btk"),
    Iso639Lang::with_2tb("Beja", "bej", "bej"),
    Iso639Lang::new("Belarusian", "be", "bel", "bel"),
    Iso639Lang::with_2tb("Bemba", "bem", "bem"),
    Iso639Lang::new("Bangla", "bn", "ben", "ben"),
    Iso639Lang::with_2tb("Berber (Other)", "ber", "ber"),
    Iso639Lang::with_2tb("Bhili", "bhb", "bhb"),
    Iso639Lang::with_2tb("Bhojpuri", "bho", "bho"),
    Iso639Lang::new("Bihari", "bh", "bih", "bih"),
    Iso639Lang::with_2tb("Bikol", "bik", "bik"),
    Iso639Lang::with_2tb("Bini", "bin", "bin"),
    Iso639Lang::new("Bislama", "bi", "bis", "bis"),
    Iso639Lang::with_2tb("Blin; Bilin", "byn", "byn"),
    Iso639Lang::with_2tb("Bodo", "brx", "brx"),
    Iso639Lang::new("Bosnian", "bs", "bos", "bos"),
    Iso639Lang::with_2tb("Braj", "bra", "bra"),
    Iso639Lang::new("Breton", "br", "bre", "bre"),
    Iso639Lang::with_2tb("Buginese", "bug", "bug"),
    Iso639Lang::new("Bulgarian", "bg", "bul", "bul"),
    Iso639Lang::with_2tb("Buriat", "bua", "bua"),
    Iso639Lang::new("Burmese", "my", "mya", "bur"),
    Iso639Lang::with_2tb("Caddo", "cad", "cad"),
    Iso639Lang::with_2tb("Carib", "car", "car"),
    Iso639Lang::new("Catalan; Valencian", "ca", "cat", "cat"),
    Iso639Lang::with_2tb("Caucasian (Other)", "cau", "cau"),
    Iso639Lang::with_2tb("Cebuano", "ceb", "ceb"),
    Iso639Lang::with_2tb("Celtic (Other)", "cel", "cel"),
    Iso639Lang::with_2tb("Central American Indian (Other)", "cai", "cai"),
    Iso639Lang::with_2tb("Central Nahuatl", "nhn", "nhn"),
    Iso639Lang::with_2tb("Central Sama", "sml", "sml"),
    Iso639Lang::with_2tb("Chagatai", "chg", "chg"),
    Iso639Lang::with_2tb("Chamic languages", "cmc", "cmc"),
    Iso639Lang::new("Chamorro", "ch", "cha", "cha"),
    Iso639Lang::new("Chechen", "ce", "che", "che"),
    Iso639Lang::with_2tb("Cherokee", "chr", "chr"),
    Iso639Lang::with_2tb("Cheyenne", "chy", "chy"),
    Iso639Lang::with_2t_only("Chhattisgarhi", "hne"),
    Iso639Lang::with_2tb("Chibcha", "chb", "chb"),
    Iso639Lang::new("Chichewa; Chewa; Nyanja", "ny", "nya", "nya"),
    Iso639Lang::with_2tb("Chiga", "cgg", "cgg"),
    Iso639Lang::new("Chinese", "zh", "zho", "chi"),
    Iso639Lang::with_2tb("Chinook jargon", "chn", "chn"),
    Iso639Lang::with_2tb("Chipewyan", "chp", "chp"),
    Iso639Lang::with_2tb("Choctaw", "cho", "cho"),
    Iso639Lang::new("Church Slavic; Church Slavonic", "cu", "chu", "chu"),
    Iso639Lang::with_2tb("Chuukese", "chk", "chk"),
    Iso639Lang::new("Chuvash", "cv", "chv", "chv"),
    Iso639Lang::with_2tb("Coptic", "cop", "cop"),
    Iso639Lang::new("Cornish", "kw", "cor", "cor"),
    Iso639Lang::new("Corsican", "co", "cos", "cos"),
    Iso639Lang::with_2tb("Creek", "mus", "mus"),
    Iso639Lang::new("Cree", "cr", "cre", "cre"),
    Iso639Lang::with_2tb("Creoles and pidgins (Other)", "crp", "crp"),
    Iso639Lang::with_2tb("Creoles and pidgins, English based (Other)", "cpe", "cpe"),
    Iso639Lang::with_2tb("Creoles and pidgins, French-based (Other)", "cpf", "cpf"),
    Iso639Lang::with_2tb("Creoles and pidgins, Portuguese-based (Other)", "cpp", "cpp"),
    Iso639Lang::with_2tb("Crimean Tatar; Crimean Turkish", "crh", "crh"),
    Iso639Lang::new("Croatian", "hr", "hrv", "scr"),
    Iso639Lang::with_2tb("Cushitic (Other)", "cus", "cus"),
    Iso639Lang::new("Czech", "cs", "ces", "cze"),
    Iso639Lang::with_2tb("Dakota", "dak", "dak"),
    Iso639Lang::new("Danish", "da", "dan", "dan"),
    Iso639Lang::with_2tb("Dargwa", "dar", "dar"),
    Iso639Lang::with_2tb("Dayak", "day", "day"),
    Iso639Lang::with_2tb("Delaware", "del", "del"),
    Iso639Lang::with_2tb("Dinka", "din", "din"),
    Iso639Lang::new("Divehi", "dv", "div", "div"),
    Iso639Lang::with_2tb("Dogrib", "dgr", "dgr"),
    Iso639Lang::with_2tb("Dogri", "doi", "doi"),
    Iso639Lang::with_2tb("Dravidian (Other)", "dra", "dra"),
    Iso639Lang::with_2tb("Duala", "dua", "dua"),
    Iso639Lang::new("Dutch; Flemish", "nl", "nld", "dut"),
    Iso639Lang::with_2tb("Dyula", "dyu", "dyu"),
    Iso639Lang::new("Dzongkha", "dz", "dzo", "dzo"),
    Iso639Lang::with_2tb("Efik", "efi", "efi"),
    Iso639Lang::with_2tb("Ekajuk", "eka", "eka"),
    Iso639Lang::with_2tb("Elamite", "elx", "elx"),
    Iso639Lang::new("English", "en", "eng", "eng"),
    Iso639Lang::with_2tb("Erzya", "myv", "myv"),
    Iso639Lang::new("Esperanto", "eo", "epo", "epo"),
    Iso639Lang::new("Estonian", "et", "est", "est"),
    Iso639Lang::new("Ewe", "ee", "ewe", "ewe"),
    Iso639Lang::with_2tb("Ewondo", "ewo", "ewo"),
    Iso639Lang::with_2tb("Fang", "fan", "fan"),
    Iso639Lang::with_2tb("Fanti", "fat", "fat"),
    Iso639Lang::new("Faroese", "fo", "fao", "fao"),
    Iso639Lang::with_2tb("Fiji Hindi", "hif", "hif"),
    Iso639Lang::new("Fijian", "fj", "fij", "fij"),
    Iso639Lang::with_2tb("Filipino; Pilipino", "fil", "fil"),
    Iso639Lang::new("Finnish", "fi", "fin", "fin"),
    Iso639Lang::with_2tb("Finno-Ugrian (Other)", "fiu", "fiu"),
    Iso639Lang::with_2tb("Fon", "fon", "fon"),
    Iso639Lang::new("French", "fr", "fra", "fre"),
    Iso639Lang::with_2tb("Northern Frisian", "frr", "frr"),
    Iso639Lang::with_2tb("Eastern Frisian", "frs", "frs"),
    Iso639Lang::new("Western Frisian", "fy", "fry", "fry"),
    Iso639Lang::with_2tb("Friulian", "fur", "fur"),
    Iso639Lang::new("Fulah", "ff", "ful", "ful"),
    Iso639Lang::new("Gaelic; Scottish Gaelic", "gd", "gla", "gla"),
    Iso639Lang::new("Galician", "gl", "glg", "glg"),
    Iso639Lang::with_2tb("Gan Chinese", "gan", "gan"),
    Iso639Lang::new("Ganda", "lg", "lug", "lug"),
    Iso639Lang::with_2tb("Gayo", "gay", "gay"),
    Iso639Lang::with_2tb("Ga", "gaa", "gaa"),
    Iso639Lang::with_2tb("Gbaya", "gba", "gba"),
    Iso639Lang::with_2tb("Geez", "gez", "gez"),
    Iso639Lang::new("Georgian", "ka", "kat", "geo"),
    Iso639Lang::with_2tb("Germanic (Other)", "gem", "gem"),
    Iso639Lang::new("German", "de", "deu", "ger"),
    Iso639Lang::with_2tb("Swiss German; Alemannic", "gsw", "gsw"),
    Iso639Lang::with_2tb("Gilbertese", "gil", "gil"),
    Iso639Lang::with_2tb("Gondi", "gon", "gon"),
    Iso639Lang::with_2tb("Gorontalo", "gor", "gor"),
    Iso639Lang::with_2tb("Gothic", "got", "got"),
    Iso639Lang::with_2tb("Grebo", "grb", "grb"),
    Iso639Lang::new("Greek, Modern", "el", "ell", "gre"),
    Iso639Lang::new("Guarani", "gn", "grn", "grn"),
    Iso639Lang::new("Gujarati", "gu", "guj", "guj"),
    Iso639Lang::with_2tb("Gwich´in", "gwi", "gwi"),
    Iso639Lang::with_2tb("Haida", "hai", "hai"),
    Iso639Lang::new("Haitian; Haitian Creole", "ht", "hat", "hat"),
    Iso639Lang::with_2tb("Hakka Chinese", "hak", "hak"),
    Iso639Lang::new("Hausa", "ha", "hau", "hau"),
    Iso639Lang::with_2tb("Hawaiian", "haw", "haw"),
    Iso639Lang::new("Hebrew", "he", "heb", "heb"),
    Iso639Lang::new("Herero", "hz", "her", "her"),
    Iso639Lang::with_2tb("Hiligaynon", "hil", "hil"),
    Iso639Lang::with_2tb("Himachali", "him", "him"),
    Iso639Lang::new("Hindi", "hi", "hin", "hin"),
    Iso639Lang::new("Hiri Motu", "ho", "hmo", "hmo"),
    Iso639Lang::with_2tb("Hittite", "hit", "hit"),
    Iso639Lang::with_2tb("Hmong", "hmn", "hmn"),
    Iso639Lang::with_2tb("Huizhou Chinese", "czh", "czh"),
    Iso639Lang::new("Hungarian", "hu", "hun", "hun"),
    Iso639Lang::with_2tb("Hupa", "hup", "hup"),
    Iso639Lang::with_2tb("Iban", "iba", "iba"),
    Iso639Lang::new("Icelandic", "is", "isl", "ice"),
    Iso639Lang::new("Ido", "io", "ido", "ido"),
    Iso639Lang::new("Igbo", "ig", "ibo", "ibo"),
    Iso639Lang::with_2tb("Ijo", "ijo", "ijo"),
    Iso639Lang::with_2tb("Iloko", "ilo", "ilo"),
    Iso639Lang::with_2tb("Inari Sami", "smn", "smn"),
    Iso639Lang::with_2tb("Indic (Other)", "inc", "inc"),
    Iso639Lang::with_2tb("Indo-European (Other)", "ine", "ine"),
    Iso639Lang::new("Indonesian", "id", "ind", "ind"),
    Iso639Lang::with_2tb("Ingush", "inh", "inh"),
    Iso639Lang::new("Interlingua", "ia", "ina", "ina"),
    Iso639Lang::new("Interlingue", "ie", "ile", "ile"),
    Iso639Lang::new("Inuktitut", "iu", "iku", "iku"),
    Iso639Lang::new("Inupiaq", "ik", "ipk", "ipk"),
    Iso639Lang::with_2tb("Iranian (Other)", "ira", "ira"),
    Iso639Lang::new("Irish", "ga", "gle", "gle"),
    Iso639Lang::with_2tb("Iroquoian languages", "iro", "iro"),
    Iso639Lang::new("Italian", "it", "ita", "ita"),
    Iso639Lang::new("Japanese", "ja", "jpn", "jpn"),
    Iso639Lang::new("Javanese", "jv", "jav", "jav"),
    Iso639Lang::with_2tb("Jinyu Chinese", "cjy", "cjy"),
    Iso639Lang::with_2tb("Judeo-Arabic", "jrb", "jrb"),
    Iso639Lang::with_2tb("Judeo-Persian", "jpr", "jpr"),
    Iso639Lang::with_2tb("Kabardian", "kbd", "kbd"),
    Iso639Lang::with_2tb("Kabyle", "kab", "kab"),
    Iso639Lang::with_2tb("Kachin", "kac", "kac"),
    Iso639Lang::new("Kalaallisut; Greenlandic", "kl", "kal", "kal"),
    Iso639Lang::with_2tb("Kalmyk", "xal", "xal"),
    Iso639Lang::with_2tb("Kamba", "kam", "kam"),
    Iso639Lang::new("Kannada", "kn", "kan", "kan"),
    Iso639Lang::new("Kanuri", "kr", "kau", "kau"),
    Iso639Lang::with_2tb("Kara-Kalpak", "kaa", "kaa"),
    Iso639Lang::with_2tb("Karachay-Balkar", "krc", "krc"),
    Iso639Lang::with_2tb("Karbi", "mjw", "mjw"),
    Iso639Lang::with_2tb("Karelian", "krl", "krl"),
    Iso639Lang::with_2tb("Karen", "kar", "kar"),
    Iso639Lang::new("Kashmiri", "ks", "kas", "kas"),
    Iso639Lang::with_2tb("Kashubian", "csb", "csb"),
    Iso639Lang::with_2tb("Kawi", "kaw", "kaw"),
    Iso639Lang::new("Kazakh", "kk", "kaz", "kaz"),
    Iso639Lang::with_2tb("Khasi", "kha", "kha"),
    Iso639Lang::new("Khmer", "km", "khm", "khm"),
    Iso639Lang::with_2tb("Khoisan (Other)", "khi", "khi"),
    Iso639Lang::with_2tb("Khotanese", "kho", "kho"),
    Iso639Lang::new("Kikuyu; Gikuyu", "ki", "kik", "kik"),
    Iso639Lang::with_2tb("Kimbundu", "kmb", "kmb"),
    Iso639Lang::new("Kinyarwanda", "rw", "kin", "kin"),
    Iso639Lang::new("Kirghiz", "ky", "kir", "kir"),
    Iso639Lang::with_2tb("Klingon; tlhIngan-Hol", "tlh", "tlh"),
    Iso639Lang::new("Komi", "kv", "kom", "kom"),
    Iso639Lang::new("Kongo", "kg", "kon", "kon"),
    Iso639Lang::with_2tb("Konkani", "kok", "kok"),
    Iso639Lang::new("Korean", "ko", "kor", "kor"),
    Iso639Lang::with_2tb("Kosraean", "kos", "kos"),
    Iso639Lang::with_2tb("Kpelle", "kpe", "kpe"),
    Iso639Lang::with_2tb("Kru", "kro", "kro"),
    Iso639Lang::new("Kuanyama; Kwanyama", "kj", "kua", "kua"),
    Iso639Lang::with_2tb("Kumyk", "kum", "kum"),
    Iso639Lang::new("Kurdish", "ku", "kur", "kur"),
    Iso639Lang::with_2tb("Kurukh", "kru", "kru"),
    Iso639Lang::with_2tb("Kutenai", "kut", "kut"),
    Iso639Lang::with_2tb("Ladino", "lad", "lad"),
    Iso639Lang::with_2tb("Lahnda", "lah", "lah"),
    Iso639Lang::with_2tb("Lamba", "lam", "lam"),
    Iso639Lang::new("Lao", "lo", "lao", "lao"),
    Iso639Lang::new("Latin", "la", "lat", "lat"),
    Iso639Lang::new("Latvian", "lv", "lav", "lav"),
    Iso639Lang::with_2tb("Lezghian", "lez", "lez"),
    Iso639Lang::with_2tb("Ligurian", "lij", "lij"),
    Iso639Lang::new("Limburgan; Limburger; Limburgish", "li", "lim", "lim"),
    Iso639Lang::new("Lingala", "ln", "lin", "lin"),
    Iso639Lang::with_2tb("Literary Chinese", "lzh", "lzh"),
    Iso639Lang::new("Lithuanian", "lt", "lit", "lit"),
    Iso639Lang::with_2tb("Lojban", "jbo", "jbo"),
    Iso639Lang::with_2tb("Low German; Low Saxon", "nds", "nds"),
    Iso639Lang::with_2tb("Lower Sorbian", "dsb", "dsb"),
    Iso639Lang::with_2tb("Lozi", "loz", "loz"),
    Iso639Lang::new("Luba-Katanga", "lu", "lub", "lub"),
    Iso639Lang::with_2tb("Luba-Lulua", "lua", "lua"),
    Iso639Lang::with_2tb("Luiseno", "lui", "lui"),
    Iso639Lang::with_2tb("Lule Sami", "smj", "smj"),
    Iso639Lang::with_2tb("Lunda", "lun", "lun"),
    Iso639Lang::with_2tb("Luo (Kenya and Tanzania)", "luo", "luo"),
    Iso639Lang::with_2tb("Lushai", "lus", "lus"),
    Iso639Lang::new("Luxembourgish; Letzeburgesch", "lb", "ltz", "ltz"),
    Iso639Lang::new("Macedonian", "mk", "mkd", "mac"),
    Iso639Lang::with_2tb("Madurese", "mad", "mad"),
    Iso639Lang::with_2tb("Magahi", "mag", "mag"),
    Iso639Lang::with_2tb("Maithili", "mai", "mai"),
    Iso639Lang::with_2tb("Makasar", "mak", "mak"),
    Iso639Lang::new("Malagasy", "mg", "mlg", "mlg"),
    Iso639Lang::new("Malayalam", "ml", "mal", "mal"),
    Iso639Lang::new("Malay", "ms", "msa", "may"),
    Iso639Lang::new("Maltese", "mt", "mlt", "mlt"),
    Iso639Lang::with_2tb("Manchu", "mnc", "mnc"),
    Iso639Lang::with_2tb("Mandarin Chinese", "cmn", "cmn"),
    Iso639Lang::with_2tb("Mandar", "mdr", "mdr"),
    Iso639Lang::with_2tb("Mandingo", "man", "man"),
    Iso639Lang::with_2tb("Manipuri", "mni", "mni"),
    Iso639Lang::with_2tb("Manobo languages", "mno", "mno"),
    Iso639Lang::new("Manx", "gv", "glv", "glv"),
    Iso639Lang::new("Maori", "mi", "mri", "mao"),
    Iso639Lang::new("Marathi", "mr", "mar", "mar"),
    Iso639Lang::with_2tb("Mari", "chm", "chm"),
    Iso639Lang::new("Marshallese", "mh", "mah", "mah"),
    Iso639Lang::with_2tb("Marwari", "mwr", "mwr"),
    Iso639Lang::with_2tb("Masai", "mas", "mas"),
    Iso639Lang::with_2tb("Morisyen", "mfe", "mfe"),
    Iso639Lang::with_2tb("Mayan languages", "myn", "myn"),
    Iso639Lang::with_2tb("Meadow Mari", "mhr", "mhr"),
    Iso639Lang::with_2tb("Mende", "men", "men"),
    Iso639Lang::with_2tb("Mi'kmaq; Micmac", "mic", "mic"),
    Iso639Lang::with_2tb("Miskito", "miq", "miq"),
    Iso639Lang::with_2tb("Minangkabau", "min", "min"),
    Iso639Lang::with_2tb("Min Bei Chinese", "mnp", "mnp"),
    Iso639Lang::with_2tb("Min Dong Chinese", "cdo", "cdo"),
    Iso639Lang::with_2tb("Min Nan Chinese", "nan", "nan"),
    Iso639Lang::with_2tb("Min Zhong Chinese", "czo", "czo"),
    Iso639Lang::with_2tb("Mirandese", "mwl", "mwl"),
    Iso639Lang::with_2tb("Miscellaneous languages", "mis", "mis"),
    Iso639Lang::with_2tb("Mohawk", "moh", "moh"),
    Iso639Lang::with_2tb("Moksha", "mdf", "mdf"),
    Iso639Lang::new("Moldavian", "mo", "mol", "mol"),
    Iso639Lang::with_2tb("Mon", "mnw", "mnw"),
    Iso639Lang::with_2tb("Mon-Khmer (Other)", "mkh", "mkh"),
    Iso639Lang::new("Mongolian", "mn", "mon", "mon"),
    Iso639Lang::with_2tb("Mongo", "lol", "lol"),
    Iso639Lang::with_2tb("Moroccan Arabic", "ary", "ary"),
    Iso639Lang::with_2tb("Mossi", "mos", "mos"),
    Iso639Lang::with_2tb("Multiple languages", "mul", "mul"),
    Iso639Lang::with_2tb("Munda languages", "mun", "mun"),
    Iso639Lang::with_2tb("Nahuatl", "nah", "nah"),
    Iso639Lang::new("Nauru", "na", "nau", "nau"),
    Iso639Lang::new("Navajo; Navaho", "nv", "nav", "nav"),
    Iso639Lang::new("Ndebele, North; North Ndebele", "nd", "nde", "nde"),
    Iso639Lang::new("Ndebele, South; South Ndebele", "nr", "nbl", "nbl"),
    Iso639Lang::new("Ndonga", "ng", "ndo", "ndo"),
    Iso639Lang::with_2tb("Neapolitan", "nap", "nap"),
    Iso639Lang::with_2tb("Nepal Bhasa; Newari", "new", "new"),
    Iso639Lang::new("Nepali", "ne", "nep", "nep"),
    Iso639Lang::with_2tb("Nias", "nia", "nia"),
    Iso639Lang::with_2tb("Niger-Kordofanian (Other)", "nic", "nic"),
    Iso639Lang::with_2tb("Nilo-Saharan (Other)", "ssa", "ssa"),
    Iso639Lang::with_2tb("Niuean", "niu", "niu"),
    Iso639Lang::with_2tb("N'Ko", "nqo", "nqo"),
    Iso639Lang::with_2tb("Nogai", "nog", "nog"),
    Iso639Lang::with_2tb("North American Indian", "nai", "nai"),
    Iso639Lang::new("Northern Sami", "se", "sme", "sme"),
    Iso639Lang::with_2tb("Northern Sotho; Pedi; Sepedi", "nso", "nso"),
    Iso639Lang::new("Norwegian Bokmål", "nb", "nob", "nob"),
    Iso639Lang::new("Norwegian Nynorsk", "nn", "nno", "nno"),
    Iso639Lang::new("Norwegian", "no", "nor", "nor"),
    Iso639Lang::with_2tb("Nubian languages", "nub", "nub"),
    Iso639Lang::with_2tb("Nyamwezi", "nym", "nym"),
    Iso639Lang::with_2tb("Nyankole", "nyn", "nyn"),
    Iso639Lang::with_2tb("Nyoro", "nyo", "nyo"),
    Iso639Lang::with_2tb("Nzima", "nzi", "nzi"),
    Iso639Lang::new("Occitan; Provençal", "oc", "oci", "oci"),
    Iso639Lang::new("Ojibwa", "oj", "oji", "oji"),
    Iso639Lang::new("Odia", "or", "ori", "ori"),
    Iso639Lang::new("Oromo", "om", "orm", "orm"),
    Iso639Lang::with_2tb("Osage", "osa", "osa"),
    Iso639Lang::new("Ossetian; Ossetic", "os", "oss", "oss"),
    Iso639Lang::with_2tb("Otomian languages", "oto", "oto"),
    Iso639Lang::with_2tb("Pahlavi", "pal", "pal"),
    Iso639Lang::with_2tb("Palauan", "pau", "pau"),
    Iso639Lang::new("Pali", "pi", "pli", "pli"),
    Iso639Lang::with_2tb("Pampanga", "pam", "pam"),
    Iso639Lang::with_2tb("Pangasinan", "pag", "pag"),
    Iso639Lang::new("Panjabi; Punjabi", "pa", "pan", "pan"),
    Iso639Lang::with_2tb("Papiamento", "pap", "pap"),
    Iso639Lang::with_2tb("Papuan (Other)", "paa", "paa"),
    Iso639Lang::new("Persian", "fa", "fas", "per"),
    Iso639Lang::with_2tb("Philippine (Other)", "phi", "phi"),
    Iso639Lang::with_2tb("Phoenician", "phn", "phn"),
    Iso639Lang::with_2tb("Pohnpeian", "pon", "pon"),
    Iso639Lang::new("Polish", "pl", "pol", "pol"),
    Iso639Lang::new("Portuguese", "pt", "por", "por"),
    Iso639Lang::with_2tb("Prakrit languages", "pra", "pra"),
    Iso639Lang::with_2tb("Pu-Xian Chinese", "cpx", "cpx"),
    Iso639Lang::new("Pushto", "ps", "pus", "pus"),
    Iso639Lang::new("Quechua", "qu", "que", "que"),
    Iso639Lang::with_2tb("Quechua, Southern", "quz", "quz"),
    Iso639Lang::new("Raeto-Romance", "rm", "roh", "roh"),
    Iso639Lang::with_2tb("Rajasthani", "raj", "raj"),
    Iso639Lang::with_2tb("Rapanui", "rap", "rap"),
    Iso639Lang::with_2tb("Rarotongan", "rar", "rar"),
    Iso639Lang::with_2tb("Romance (Other)", "roa", "roa"),
    Iso639Lang::new("Romanian", "ro", "ron", "rum"),
    Iso639Lang::with_2tb("Romany", "rom", "rom"),
    Iso639Lang::new("Rundi", "rn", "run", "run"),
    Iso639Lang::new("Russian", "ru", "rus", "rus"),
    Iso639Lang::with_2tb("Samogitian", "sgs", "sgs"),
    Iso639Lang::with_2tb("Salishan languages", "sal", "sal"),
    Iso639Lang::with_2tb("Samaritan Aramaic", "sam", "sam"),
    Iso639Lang::with_2tb("Sami languages (Other)", "smi", "smi"),
    Iso639Lang::new("Samoan", "sm", "smo", "smo"),
    Iso639Lang::with_2tb("Sandawe", "sad", "sad"),
    Iso639Lang::new("Sango", "sg", "sag", "sag"),
    Iso639Lang::new("Sanskrit", "sa", "san", "san"),
    Iso639Lang::with_2tb("Santali", "sat", "sat"),
    Iso639Lang::new("Sardinian", "sc", "srd", "srd"),
    Iso639Lang::with_2tb("Sasak", "sas", "sas"),
    Iso639Lang::with_2tb("Scots", "sco", "sco"),
    Iso639Lang::with_2tb("Selkup", "sel", "sel"),
    Iso639Lang::with_2tb("Semitic (Other)", "sem", "sem"),
    Iso639Lang::new("Serbian", "sr", "srp", "scc"),
    Iso639Lang::with_2tb("Serer", "srr", "srr"),
    Iso639Lang::with_2tb("Shan", "shn", "shn"),
    Iso639Lang::new("Shona", "sn", "sna", "sna"),
    Iso639Lang::with_2tb("Shuswap", "shs", "shs"),
    Iso639Lang::new("Sichuan Yi", "ii", "iii", "iii"),
    Iso639Lang::with_2tb("Sicilian", "scn", "scn"),
    Iso639Lang::with_2tb("Sidamo", "sid", "sid"),
    Iso639Lang::with_2tb("Sign Languages", "sgn", "sgn"),
    Iso639Lang::with_2tb("Siksika", "bla", "bla"),
    Iso639Lang::with_2tb("Silesian", "szl", "szl"),
    Iso639Lang::new("Sindhi", "sd", "snd", "snd"),
    Iso639Lang::new("Sinhala; Sinhalese", "si", "sin", "sin"),
    Iso639Lang::with_2tb("Sino-Tibetan (Other)", "sit", "sit"),
    Iso639Lang::with_2tb("Siouan languages", "sio", "sio"),
    Iso639Lang::with_2tb("Skolt Sami", "sms", "sms"),
    Iso639Lang::with_2tb("Slave (Athapascan)", "den", "den"),
    Iso639Lang::with_2tb("Slavic (Other)", "sla", "sla"),
    Iso639Lang::new("Slovak", "sk", "slk", "slo"),
    Iso639Lang::new("Slovenian", "sl", "slv", "slv"),
    Iso639Lang::with_2tb("Sogdian", "sog", "sog"),
    Iso639Lang::new("Somali", "so", "som", "som"),
    Iso639Lang::with_2tb("Songhai", "son", "son"),
    Iso639Lang::with_2tb("Soninke", "snk", "snk"),
    Iso639Lang::with_2tb("Sorani", "ckb", "ckb"),
    Iso639Lang::with_2tb("Sorbian languages", "wen", "wen"),
    Iso639Lang::new("Sotho, Southern", "st", "sot", "sot"),
    Iso639Lang::with_2tb("South American Indian (Other)", "sai", "sai"),
    Iso639Lang::with_2tb("Southern Sami", "sma", "sma"),
    Iso639Lang::new("Spanish; Castilian", "es", "spa", "spa"),
    Iso639Lang::with_2tb("Sranan Tongo", "srn", "srn"),
    Iso639Lang::with_2tb("Sukuma", "suk", "suk"),
    Iso639Lang::with_2tb("Sumerian", "sux", "sux"),
    Iso639Lang::new("Sundanese", "su", "sun", "sun"),
    Iso639Lang::with_2tb("Susu", "sus", "sus"),
    Iso639Lang::new("Swahili", "sw", "swa", "swa"),
    Iso639Lang::new("Swati", "ss", "ssw", "ssw"),
    Iso639Lang::new("Swedish", "sv", "swe", "swe"),
    Iso639Lang::with_2tb("Syriac", "syr", "syr"),
    Iso639Lang::new("Tagalog", "tl", "tgl", "tgl"),
    Iso639Lang::new("Tahitian", "ty", "tah", "tah"),
    Iso639Lang::with_2tb("Tai (Other)", "tai", "tai"),
    Iso639Lang::new("Tajik", "tg", "tgk", "tgk"),
    Iso639Lang::with_2tb("Talossan", "tzl", "tzl"),
    Iso639Lang::with_2tb("Tamashek", "tmh", "tmh"),
    Iso639Lang::new("Tamil", "ta", "tam", "tam"),
    Iso639Lang::new("Tatar", "tt", "tat", "tat"),
    Iso639Lang::new("Telugu", "te", "tel", "tel"),
    Iso639Lang::with_2tb("Tereno", "ter", "ter"),
    Iso639Lang::with_2tb("Tetum", "tet", "tet"),
    Iso639Lang::new("Thai", "th", "tha", "tha"),
    Iso639Lang::with_2tb("Tharu, Chitwani", "the", "the"),
    Iso639Lang::new("Tibetan", "bo", "bod", "tib"),
    Iso639Lang::with_2tb("Tigre", "tig", "tig"),
    Iso639Lang::new("Tigrinya", "ti", "tir", "tir"),
    Iso639Lang::with_2tb("Timne", "tem", "tem"),
    Iso639Lang::with_2tb("Tiv", "tiv", "tiv"),
    Iso639Lang::with_2tb("Tlingit", "tli", "tli"),
    Iso639Lang::with_2tb("Tok Pisin", "tpi", "tpi"),
    Iso639Lang::with_2tb("Tokelau", "tkl", "tkl"),
    Iso639Lang::with_2tb("Tonga (Nyasa)", "tog", "tog"),
    Iso639Lang::new("Tonga (Tonga Islands)", "to", "ton", "ton"),
    Iso639Lang::with_2tb("Tsimshian", "tsi", "tsi"),
    Iso639Lang::new("Tsonga", "ts", "tso", "tso"),
    Iso639Lang::new("Tswana", "tn", "tsn", "tsn"),
    Iso639Lang::with_2tb("Tulu", "tcy", "tcy"),
    Iso639Lang::with_2tb("Tumbuka", "tum", "tum"),
    Iso639Lang::with_2tb("Tupi languages", "tup", "tup"),
    Iso639Lang::new("Turkish", "tr", "tur", "tur"),
    Iso639Lang::new("Turkmen", "tk", "tuk", "tuk"),
    Iso639Lang::with_2tb("Tuvalu", "tvl", "tvl"),
    Iso639Lang::with_2tb("Tuvinian", "tyv", "tyv"),
    Iso639Lang::new("Twi", "tw", "twi", "twi"),
    Iso639Lang::with_2tb("Udmurt", "udm", "udm"),
    Iso639Lang::with_2tb("Ugaritic", "uga", "uga"),
    Iso639Lang::new("Uighur; Uyghur", "ug", "uig", "uig"),
    Iso639Lang::new("Ukrainian", "uk", "ukr", "ukr"),
    Iso639Lang::with_2tb("Umbundu", "umb", "umb"),
    Iso639Lang::with_2tb("Unami Delaware", "unm", "unm"),
    Iso639Lang::with_2tb("Undetermined", "und", "und"),
    Iso639Lang::with_2tb("Upper Sorbian", "hsb", "hsb"),
    Iso639Lang::new("Urdu", "ur", "urd", "urd"),
    Iso639Lang::new("Uzbek", "uz", "uzb", "uzb"),
    Iso639Lang::with_2tb("Vai", "vai", "vai"),
    Iso639Lang::new("Venda", "ve", "ven", "ven"),
    Iso639Lang::new("Vietnamese", "vi", "vie", "vie"),
    Iso639Lang::new("Volapük", "vo", "vol", "vol"),
    Iso639Lang::with_2tb("Votic", "vot", "vot"),
    Iso639Lang::with_2tb("Wakashan languages", "wak", "wak"),
    Iso639Lang::with_2tb("Walser", "wae", "wae"),
    Iso639Lang::with_2tb("Walaita", "wal", "wal"),
    Iso639Lang::new("Walloon", "wa", "wln", "wln"),
    Iso639Lang::with_2tb("Waray", "war", "war"),
    Iso639Lang::with_2tb("Washo", "was", "was"),
    Iso639Lang::new("Welsh", "cy", "cym", "wel"),
    Iso639Lang::new("Wolof", "wo", "wol", "wol"),
    Iso639Lang::with_2tb("Wu Chinese", "wuu", "wuu"),
    Iso639Lang::new("Xhosa", "xh", "xho", "xho"),
    Iso639Lang::with_2tb("Xiang Chinese", "hsn", "hsn"),
    Iso639Lang::with_2tb("Yakut", "sah", "sah"),
    Iso639Lang::with_2tb("Yao", "yao", "yao"),
    Iso639Lang::with_2tb("Yau (Uruwa)", "yuw", "yuw"),
    Iso639Lang::with_2tb("Yapese", "yap", "yap"),
    Iso639Lang::new("Yiddish", "yi", "yid", "yid"),
    Iso639Lang::new("Yoruba", "yo", "yor", "yor"),
    Iso639Lang::with_2tb("Yue Chinese", "yue", "yue"),
    Iso639Lang::with_2tb("Yupik languages", "ypk", "ypk"),
    Iso639Lang::with_2tb("Zande", "znd", "znd"),
    Iso639Lang::with_2tb("Zapotec", "zap", "zap"),
    Iso639Lang::with_2tb("Zenaga", "zen", "zen"),
    Iso639Lang::new("Zhuang; Chuang", "za", "zha", "zha"),
    Iso639Lang::new("Zulu", "zu", "zul", "zul"),
    Iso639Lang::with_2tb("Zuni", "zun", "zun"),
    Iso639Lang::with_2tb("Zaza; Dimili; Dimli; Kirdki; Kirmanjki; Zazaki", "zza", "zza"),
    // Custom VLC additions
    Iso639Lang::new("On Screen Display", "od", "osd", "osd"),
    Iso639Lang::with_2tb("Original audio", "qaa", "qaa"),
    Iso639Lang::new("Hebrew", "iw", "heb", "heb"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iso639_1_lookup_case_insensitive() {
        let en = vlc_find_iso639("en", false).expect("English ISO-639-1 lookup");
        assert_eq!(en.eng_name, "English");
        assert_eq!(en.iso639_1, "en");
        assert_eq!(en.iso639_2t, "eng");
        assert_eq!(en.iso639_2b, "eng");

        let fr_upper = vlc_find_iso639("FR", false).expect("French uppercase lookup");
        assert_eq!(fr_upper.eng_name, "French");

        let osd = vlc_find_iso639("od", false).expect("VLC custom OSD lookup");
        assert_eq!(osd.eng_name, "On Screen Display");
        assert_eq!(osd.iso639_2t, "osd");

        let he_dvd = vlc_find_iso639("iw", false).expect("Legacy Hebrew DVD code");
        assert_eq!(he_dvd.eng_name, "Hebrew");

        assert!(vlc_find_iso639("zz", false).is_none());
    }

    #[test]
    fn test_iso639_2_b_and_t_lookup() {
        let fr_b = vlc_find_iso639("FRE", false).expect("French ISO-639-2/B");
        let fr_t = vlc_find_iso639("fra", false).expect("French ISO-639-2/T");
        assert_eq!(fr_b, fr_t);
        assert_eq!(fr_b.eng_name, "French");

        let hne = vlc_find_iso639("hne", false).expect("Chhattisgarhi ISO-639-2/T only");
        assert_eq!(hne.eng_name, "Chhattisgarhi");
        assert!(!hne.has_iso639_1());
        assert!(!hne.has_iso639_2b());
        assert_eq!(hne.preferred_code(), "hne");

        let qaa = vlc_find_iso639("qaa", false).expect("Original audio custom entry");
        assert_eq!(qaa.eng_name, "Original audio");
    }

    #[test]
    fn test_try_name_lookup_and_empty_code() {
        assert!(vlc_find_iso639("French", false).is_none());
        let fr = vlc_find_iso639("fReNcH", true).expect("Name lookup with try_name=true");
        assert_eq!(fr.iso639_1, "fr");

        let nb = vlc_find_iso639("norwegian bokmål", true).expect("Unicode name lookup");
        assert_eq!(nb.iso639_1, "nb");

        assert!(vlc_find_iso639("", true).is_none());
        assert!(vlc_find_iso639("no-such-language", true).is_none());
    }

    #[test]
    fn test_table_code_invariants() {
        assert!(!ISO639_LANGUAGES.is_empty());
        for lang in ISO639_LANGUAGES {
            assert!(!lang.eng_name.is_empty());
            assert!(
                lang.iso639_1.is_empty()
                    || (lang.iso639_1.len() == 2
                        && lang.iso639_1.bytes().all(|b| b.is_ascii_lowercase())),
                "invalid iso639_1 in {lang:?}"
            );
            assert!(
                lang.iso639_2t.len() == 3
                    && lang.iso639_2t.bytes().all(|b| b.is_ascii_lowercase()),
                "invalid iso639_2t in {lang:?}"
            );
            assert!(
                lang.iso639_2b.is_empty()
                    || (lang.iso639_2b.len() == 3
                        && lang.iso639_2b.bytes().all(|b| b.is_ascii_lowercase())),
                "invalid iso639_2b in {lang:?}"
            );
        }
    }
}
