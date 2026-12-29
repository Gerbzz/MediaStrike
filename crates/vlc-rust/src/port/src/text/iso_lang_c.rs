//! Pure-Rust port of `videolan/vlc` `src/text/iso_lang.c`
//! (with definitions from `src/text/iso-639_def.h` and `include/vlc_iso_lang.h`).
//!
//! Upstream copyright & license:
//! Copyright (C) 1998-2004 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Decodes ISO-639-1 (2-character), ISO-639-2/T (3-character terminology),
//! ISO-639-2/B (3-character bibliographic), and English language names.

/// An ISO-639 language record (`struct iso639_lang_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Iso639Lang {
    /// Description in English (`psz_eng_name`).
    pub eng_name: &'static str,
    /// ISO-639-1 (2-character) code (`psz_iso639_1`), or `""` if none.
    pub iso639_1: &'static str,
    /// ISO-639-2/T (3-character) terminology/native code (`psz_iso639_2T`).
    pub iso639_2t: &'static str,
    /// ISO-639-2/B (3-character) bibliographic/English code (`psz_iso639_2B`), or `""` if none.
    pub iso639_2b: &'static str,
}

const fn lang_code(
    eng_name: &'static str,
    iso639_1: &'static str,
    iso639_2t: &'static str,
    iso639_2b: &'static str,
) -> Iso639Lang {
    Iso639Lang {
        eng_name,
        iso639_1,
        iso639_2t,
        iso639_2b,
    }
}

const fn lang_code2(eng_name: &'static str, iso639_2t: &'static str) -> Iso639Lang {
    Iso639Lang {
        eng_name,
        iso639_1: "",
        iso639_2t,
        iso639_2b: "",
    }
}

const fn lang_code3(
    eng_name: &'static str,
    iso639_2t: &'static str,
    iso639_2b: &'static str,
) -> Iso639Lang {
    Iso639Lang {
        eng_name,
        iso639_1: "",
        iso639_2t,
        iso639_2b,
    }
}

/// Master ISO-639 language table (`p_languages` from `src/text/iso-639_def.h`).
pub static ISO639_LANGUAGES: &[Iso639Lang] = &[
    // Definitions taken from GNU glibc
    lang_code("Abkhazian", "ab", "abk", "abk"),
    lang_code3("Achinese", "ace", "ace"),
    lang_code3("Acoli", "ach", "ach"),
    lang_code3("Adangme", "ada", "ada"),
    lang_code3("Adyghe; Adygei", "ady", "ady"),
    lang_code("Afar", "aa", "aar", "aar"),
    lang_code3("Afrihili", "afh", "afh"),
    lang_code("Afrikaans", "af", "afr", "afr"),
    lang_code3("Afro-Asiatic (Other)", "afa", "afa"),
    lang_code3("Ainu", "ain", "ain"),
    lang_code("Akan", "ak", "aka", "aka"),
    lang_code3("Akkadian", "akk", "akk"),
    lang_code("Albanian", "sq", "sqi", "alb"),
    lang_code3("Aleut", "ale", "ale"),
    lang_code3("Algonquian languages", "alg", "alg"),
    lang_code3("Southern Altai", "alt", "alt"),
    lang_code3("Altaic (Other)", "tut", "tut"),
    lang_code("Amharic", "am", "amh", "amh"),
    lang_code3("Angika", "anp", "anp"),
    lang_code3("Apache languages", "apa", "apa"),
    lang_code("Arabic", "ar", "ara", "ara"),
    lang_code("Aragonese", "an", "arg", "arg"),
    lang_code3("Aramaic", "arc", "arc"),
    lang_code3("Arapaho", "arp", "arp"),
    lang_code3("Araucanian", "arn", "arn"),
    lang_code3("Arawak", "arw", "arw"),
    lang_code("Armenian", "hy", "hye", "arm"),
    lang_code3("Aromanian; Arumanian; Macedo-Romanian", "rup", "rup"),
    lang_code("Assamese", "as", "asm", "asm"),
    lang_code3("Asturian; Bable", "ast", "ast"),
    lang_code3("Athapascan languages", "ath", "ath"),
    lang_code3("Australian languages", "aus", "aus"),
    lang_code3("Austronesian (Other)", "map", "map"),
    lang_code("Avaric", "av", "ava", "ava"),
    lang_code("Avestan", "ae", "ave", "ave"),
    lang_code3("Awadhi", "awa", "awa"),
    lang_code3("Aguaruna", "agr", "agr"),
    lang_code("Aymara, Southern", "ay", "ayc", "ayc"),
    lang_code("Aymara", "ay", "aym", "aym"),
    lang_code("Azerbaijani", "az", "aze", "aze"),
    lang_code("North Azerbaijani", "az", "azj", "aze"),
    lang_code("South Azerbaijani", "az", "azb", "aze"),
    lang_code3("Balinese", "ban", "ban"),
    lang_code3("Baltic (Other)", "bat", "bat"),
    lang_code3("Baluchi", "bal", "bal"),
    lang_code("Bambara", "bm", "bam", "bam"),
    lang_code3("Bamileke languages", "bai", "bai"),
    lang_code3("Banda", "bad", "bad"),
    lang_code3("Bantu (Other)", "bnt", "bnt"),
    lang_code3("Basa", "bas", "bas"),
    lang_code("Bashkir", "ba", "bak", "bak"),
    lang_code("Basque", "eu", "eus", "baq"),
    lang_code3("Batak (Indonesia)", "btk", "btk"),
    lang_code3("Beja", "bej", "bej"),
    lang_code("Belarusian", "be", "bel", "bel"),
    lang_code3("Bemba", "bem", "bem"),
    lang_code("Bangla", "bn", "ben", "ben"),
    lang_code3("Berber (Other)", "ber", "ber"),
    lang_code3("Bhili", "bhb", "bhb"),
    lang_code3("Bhojpuri", "bho", "bho"),
    lang_code("Bihari", "bh", "bih", "bih"),
    lang_code3("Bikol", "bik", "bik"),
    lang_code3("Bini", "bin", "bin"),
    lang_code("Bislama", "bi", "bis", "bis"),
    lang_code3("Blin; Bilin", "byn", "byn"),
    lang_code3("Bodo", "brx", "brx"),
    lang_code("Bosnian", "bs", "bos", "bos"),
    lang_code3("Braj", "bra", "bra"),
    lang_code("Breton", "br", "bre", "bre"),
    lang_code3("Buginese", "bug", "bug"),
    lang_code("Bulgarian", "bg", "bul", "bul"),
    lang_code3("Buriat", "bua", "bua"),
    lang_code("Burmese", "my", "mya", "bur"),
    lang_code3("Caddo", "cad", "cad"),
    lang_code3("Carib", "car", "car"),
    lang_code("Catalan; Valencian", "ca", "cat", "cat"),
    lang_code3("Caucasian (Other)", "cau", "cau"),
    lang_code3("Cebuano", "ceb", "ceb"),
    lang_code3("Celtic (Other)", "cel", "cel"),
    lang_code3("Central American Indian (Other)", "cai", "cai"),
    lang_code3("Central Nahuatl", "nhn", "nhn"),
    lang_code3("Central Sama", "sml", "sml"),
    lang_code3("Chagatai", "chg", "chg"),
    lang_code3("Chamic languages", "cmc", "cmc"),
    lang_code("Chamorro", "ch", "cha", "cha"),
    lang_code("Chechen", "ce", "che", "che"),
    lang_code3("Cherokee", "chr", "chr"),
    lang_code3("Cheyenne", "chy", "chy"),
    lang_code2("Chhattisgarhi", "hne"),
    lang_code3("Chibcha", "chb", "chb"),
    lang_code("Chichewa; Chewa; Nyanja", "ny", "nya", "nya"),
    lang_code3("Chiga", "cgg", "cgg"),
    lang_code("Chinese", "zh", "zho", "chi"),
    lang_code3("Chinook jargon", "chn", "chn"),
    lang_code3("Chipewyan", "chp", "chp"),
    lang_code3("Choctaw", "cho", "cho"),
    lang_code("Church Slavic; Church Slavonic", "cu", "chu", "chu"),
    lang_code3("Chuukese", "chk", "chk"),
    lang_code("Chuvash", "cv", "chv", "chv"),
    lang_code3("Coptic", "cop", "cop"),
    lang_code("Cornish", "kw", "cor", "cor"),
    lang_code("Corsican", "co", "cos", "cos"),
    lang_code3("Creek", "mus", "mus"),
    lang_code("Cree", "cr", "cre", "cre"),
    lang_code3("Creoles and pidgins (Other)", "crp", "crp"),
    lang_code3("Creoles and pidgins, English based (Other)", "cpe", "cpe"),
    lang_code3("Creoles and pidgins, French-based (Other)", "cpf", "cpf"),
    lang_code3("Creoles and pidgins, Portuguese-based (Other)", "cpp", "cpp"),
    lang_code3("Crimean Tatar; Crimean Turkish", "crh", "crh"),
    lang_code("Croatian", "hr", "hrv", "scr"),
    lang_code3("Cushitic (Other)", "cus", "cus"),
    lang_code("Czech", "cs", "ces", "cze"),
    lang_code3("Dakota", "dak", "dak"),
    lang_code("Danish", "da", "dan", "dan"),
    lang_code3("Dargwa", "dar", "dar"),
    lang_code3("Dayak", "day", "day"),
    lang_code3("Delaware", "del", "del"),
    lang_code3("Dinka", "din", "din"),
    lang_code("Divehi", "dv", "div", "div"),
    lang_code3("Dogrib", "dgr", "dgr"),
    lang_code3("Dogri", "doi", "doi"),
    lang_code3("Dravidian (Other)", "dra", "dra"),
    lang_code3("Duala", "dua", "dua"),
    lang_code("Dutch; Flemish", "nl", "nld", "dut"),
    lang_code3("Dyula", "dyu", "dyu"),
    lang_code("Dzongkha", "dz", "dzo", "dzo"),
    lang_code3("Efik", "efi", "efi"),
    lang_code3("Ekajuk", "eka", "eka"),
    lang_code3("Elamite", "elx", "elx"),
    lang_code("English", "en", "eng", "eng"),
    lang_code3("Erzya", "myv", "myv"),
    lang_code("Esperanto", "eo", "epo", "epo"),
    lang_code("Estonian", "et", "est", "est"),
    lang_code("Ewe", "ee", "ewe", "ewe"),
    lang_code3("Ewondo", "ewo", "ewo"),
    lang_code3("Fang", "fan", "fan"),
    lang_code3("Fanti", "fat", "fat"),
    lang_code("Faroese", "fo", "fao", "fao"),
    lang_code3("Fiji Hindi", "hif", "hif"),
    lang_code("Fijian", "fj", "fij", "fij"),
    lang_code3("Filipino; Pilipino", "fil", "fil"),
    lang_code("Finnish", "fi", "fin", "fin"),
    lang_code3("Finno-Ugrian (Other)", "fiu", "fiu"),
    lang_code3("Fon", "fon", "fon"),
    lang_code("French", "fr", "fra", "fre"),
    lang_code3("Northern Frisian", "frr", "frr"),
    lang_code3("Eastern Frisian", "frs", "frs"),
    lang_code("Western Frisian", "fy", "fry", "fry"),
    lang_code3("Friulian", "fur", "fur"),
    lang_code("Fulah", "ff", "ful", "ful"),
    lang_code("Gaelic; Scottish Gaelic", "gd", "gla", "gla"),
    lang_code("Galician", "gl", "glg", "glg"),
    lang_code3("Gan Chinese", "gan", "gan"),
    lang_code("Ganda", "lg", "lug", "lug"),
    lang_code3("Gayo", "gay", "gay"),
    lang_code3("Ga", "gaa", "gaa"),
    lang_code3("Gbaya", "gba", "gba"),
    lang_code3("Geez", "gez", "gez"),
    lang_code("Georgian", "ka", "kat", "geo"),
    lang_code3("Germanic (Other)", "gem", "gem"),
    lang_code("German", "de", "deu", "ger"),
    lang_code3("Swiss German; Alemannic", "gsw", "gsw"),
    lang_code3("Gilbertese", "gil", "gil"),
    lang_code3("Gondi", "gon", "gon"),
    lang_code3("Gorontalo", "gor", "gor"),
    lang_code3("Gothic", "got", "got"),
    lang_code3("Grebo", "grb", "grb"),
    lang_code("Greek, Modern", "el", "ell", "gre"),
    lang_code("Guarani", "gn", "grn", "grn"),
    lang_code("Gujarati", "gu", "guj", "guj"),
    lang_code3("Gwich´in", "gwi", "gwi"),
    lang_code3("Haida", "hai", "hai"),
    lang_code("Haitian; Haitian Creole", "ht", "hat", "hat"),
    lang_code3("Hakka Chinese", "hak", "hak"),
    lang_code("Hausa", "ha", "hau", "hau"),
    lang_code3("Hawaiian", "haw", "haw"),
    lang_code("Hebrew", "he", "heb", "heb"),
    lang_code("Herero", "hz", "her", "her"),
    lang_code3("Hiligaynon", "hil", "hil"),
    lang_code3("Himachali", "him", "him"),
    lang_code("Hindi", "hi", "hin", "hin"),
    lang_code("Hiri Motu", "ho", "hmo", "hmo"),
    lang_code3("Hittite", "hit", "hit"),
    lang_code3("Hmong", "hmn", "hmn"),
    lang_code3("Huizhou Chinese", "czh", "czh"),
    lang_code("Hungarian", "hu", "hun", "hun"),
    lang_code3("Hupa", "hup", "hup"),
    lang_code3("Iban", "iba", "iba"),
    lang_code("Icelandic", "is", "isl", "ice"),
    lang_code("Ido", "io", "ido", "ido"),
    lang_code("Igbo", "ig", "ibo", "ibo"),
    lang_code3("Ijo", "ijo", "ijo"),
    lang_code3("Iloko", "ilo", "ilo"),
    lang_code3("Inari Sami", "smn", "smn"),
    lang_code3("Indic (Other)", "inc", "inc"),
    lang_code3("Indo-European (Other)", "ine", "ine"),
    lang_code("Indonesian", "id", "ind", "ind"),
    lang_code3("Ingush", "inh", "inh"),
    lang_code("Interlingua", "ia", "ina", "ina"),
    lang_code("Interlingue", "ie", "ile", "ile"),
    lang_code("Inuktitut", "iu", "iku", "iku"),
    lang_code("Inupiaq", "ik", "ipk", "ipk"),
    lang_code3("Iranian (Other)", "ira", "ira"),
    lang_code("Irish", "ga", "gle", "gle"),
    lang_code3("Iroquoian languages", "iro", "iro"),
    lang_code("Italian", "it", "ita", "ita"),
    lang_code("Japanese", "ja", "jpn", "jpn"),
    lang_code("Javanese", "jv", "jav", "jav"),
    lang_code3("Jinyu Chinese", "cjy", "cjy"),
    lang_code3("Judeo-Arabic", "jrb", "jrb"),
    lang_code3("Judeo-Persian", "jpr", "jpr"),
    lang_code3("Kabardian", "kbd", "kbd"),
    lang_code3("Kabyle", "kab", "kab"),
    lang_code3("Kachin", "kac", "kac"),
    lang_code("Kalaallisut; Greenlandic", "kl", "kal", "kal"),
    lang_code3("Kalmyk", "xal", "xal"),
    lang_code3("Kamba", "kam", "kam"),
    lang_code("Kannada", "kn", "kan", "kan"),
    lang_code("Kanuri", "kr", "kau", "kau"),
    lang_code3("Kara-Kalpak", "kaa", "kaa"),
    lang_code3("Karachay-Balkar", "krc", "krc"),
    lang_code3("Karbi", "mjw", "mjw"),
    lang_code3("Karelian", "krl", "krl"),
    lang_code3("Karen", "kar", "kar"),
    lang_code("Kashmiri", "ks", "kas", "kas"),
    lang_code3("Kashubian", "csb", "csb"),
    lang_code3("Kawi", "kaw", "kaw"),
    lang_code("Kazakh", "kk", "kaz", "kaz"),
    lang_code3("Khasi", "kha", "kha"),
    lang_code("Khmer", "km", "khm", "khm"),
    lang_code3("Khoisan (Other)", "khi", "khi"),
    lang_code3("Khotanese", "kho", "kho"),
    lang_code("Kikuyu; Gikuyu", "ki", "kik", "kik"),
    lang_code3("Kimbundu", "kmb", "kmb"),
    lang_code("Kinyarwanda", "rw", "kin", "kin"),
    lang_code("Kirghiz", "ky", "kir", "kir"),
    lang_code3("Klingon; tlhIngan-Hol", "tlh", "tlh"),
    lang_code("Komi", "kv", "kom", "kom"),
    lang_code("Kongo", "kg", "kon", "kon"),
    lang_code3("Konkani", "kok", "kok"),
    lang_code("Korean", "ko", "kor", "kor"),
    lang_code3("Kosraean", "kos", "kos"),
    lang_code3("Kpelle", "kpe", "kpe"),
    lang_code3("Kru", "kro", "kro"),
    lang_code("Kuanyama; Kwanyama", "kj", "kua", "kua"),
    lang_code3("Kumyk", "kum", "kum"),
    lang_code("Kurdish", "ku", "kur", "kur"),
    lang_code3("Kurukh", "kru", "kru"),
    lang_code3("Kutenai", "kut", "kut"),
    lang_code3("Ladino", "lad", "lad"),
    lang_code3("Lahnda", "lah", "lah"),
    lang_code3("Lamba", "lam", "lam"),
    lang_code("Lao", "lo", "lao", "lao"),
    lang_code("Latin", "la", "lat", "lat"),
    lang_code("Latvian", "lv", "lav", "lav"),
    lang_code3("Lezghian", "lez", "lez"),
    lang_code3("Ligurian", "lij", "lij"),
    lang_code("Limburgan; Limburger; Limburgish", "li", "lim", "lim"),
    lang_code("Lingala", "ln", "lin", "lin"),
    lang_code3("Literary Chinese", "lzh", "lzh"),
    lang_code("Lithuanian", "lt", "lit", "lit"),
    lang_code3("Lojban", "jbo", "jbo"),
    lang_code3("Low German; Low Saxon", "nds", "nds"),
    lang_code3("Lower Sorbian", "dsb", "dsb"),
    lang_code3("Lozi", "loz", "loz"),
    lang_code("Luba-Katanga", "lu", "lub", "lub"),
    lang_code3("Luba-Lulua", "lua", "lua"),
    lang_code3("Luiseno", "lui", "lui"),
    lang_code3("Lule Sami", "smj", "smj"),
    lang_code3("Lunda", "lun", "lun"),
    lang_code3("Luo (Kenya and Tanzania)", "luo", "luo"),
    lang_code3("Lushai", "lus", "lus"),
    lang_code("Luxembourgish; Letzeburgesch", "lb", "ltz", "ltz"),
    lang_code("Macedonian", "mk", "mkd", "mac"),
    lang_code3("Madurese", "mad", "mad"),
    lang_code3("Magahi", "mag", "mag"),
    lang_code3("Maithili", "mai", "mai"),
    lang_code3("Makasar", "mak", "mak"),
    lang_code("Malagasy", "mg", "mlg", "mlg"),
    lang_code("Malayalam", "ml", "mal", "mal"),
    lang_code("Malay", "ms", "msa", "may"),
    lang_code("Maltese", "mt", "mlt", "mlt"),
    lang_code3("Manchu", "mnc", "mnc"),
    lang_code3("Mandarin Chinese", "cmn", "cmn"),
    lang_code3("Mandar", "mdr", "mdr"),
    lang_code3("Mandingo", "man", "man"),
    lang_code3("Manipuri", "mni", "mni"),
    lang_code3("Manobo languages", "mno", "mno"),
    lang_code("Manx", "gv", "glv", "glv"),
    lang_code("Maori", "mi", "mri", "mao"),
    lang_code("Marathi", "mr", "mar", "mar"),
    lang_code3("Mari", "chm", "chm"),
    lang_code("Marshallese", "mh", "mah", "mah"),
    lang_code3("Marwari", "mwr", "mwr"),
    lang_code3("Masai", "mas", "mas"),
    lang_code3("Morisyen", "mfe", "mfe"),
    lang_code3("Mayan languages", "myn", "myn"),
    lang_code3("Meadow Mari", "mhr", "mhr"),
    lang_code3("Mende", "men", "men"),
    lang_code3("Mi'kmaq; Micmac", "mic", "mic"),
    lang_code3("Miskito", "miq", "miq"),
    lang_code3("Minangkabau", "min", "min"),
    lang_code3("Min Bei Chinese", "mnp", "mnp"),
    lang_code3("Min Dong Chinese", "cdo", "cdo"),
    lang_code3("Min Nan Chinese", "nan", "nan"),
    lang_code3("Min Zhong Chinese", "czo", "czo"),
    lang_code3("Mirandese", "mwl", "mwl"),
    lang_code3("Miscellaneous languages", "mis", "mis"),
    lang_code3("Mohawk", "moh", "moh"),
    lang_code3("Moksha", "mdf", "mdf"),
    lang_code("Moldavian", "mo", "mol", "mol"),
    lang_code3("Mon", "mnw", "mnw"),
    lang_code3("Mon-Khmer (Other)", "mkh", "mkh"),
    lang_code("Mongolian", "mn", "mon", "mon"),
    lang_code3("Mongo", "lol", "lol"),
    lang_code3("Moroccan Arabic", "ary", "ary"),
    lang_code3("Mossi", "mos", "mos"),
    lang_code3("Multiple languages", "mul", "mul"),
    lang_code3("Munda languages", "mun", "mun"),
    lang_code3("Nahuatl", "nah", "nah"),
    lang_code("Nauru", "na", "nau", "nau"),
    lang_code("Navajo; Navaho", "nv", "nav", "nav"),
    lang_code("Ndebele, North; North Ndebele", "nd", "nde", "nde"),
    lang_code("Ndebele, South; South Ndebele", "nr", "nbl", "nbl"),
    lang_code("Ndonga", "ng", "ndo", "ndo"),
    lang_code3("Neapolitan", "nap", "nap"),
    lang_code3("Nepal Bhasa; Newari", "new", "new"),
    lang_code("Nepali", "ne", "nep", "nep"),
    lang_code3("Nias", "nia", "nia"),
    lang_code3("Niger-Kordofanian (Other)", "nic", "nic"),
    lang_code3("Nilo-Saharan (Other)", "ssa", "ssa"),
    lang_code3("Niuean", "niu", "niu"),
    lang_code3("N'Ko", "nqo", "nqo"),
    lang_code3("Nogai", "nog", "nog"),
    lang_code3("North American Indian", "nai", "nai"),
    lang_code("Northern Sami", "se", "sme", "sme"),
    lang_code3("Northern Sotho; Pedi; Sepedi", "nso", "nso"),
    lang_code("Norwegian Bokmål", "nb", "nob", "nob"),
    lang_code("Norwegian Nynorsk", "nn", "nno", "nno"),
    lang_code("Norwegian", "no", "nor", "nor"),
    lang_code3("Nubian languages", "nub", "nub"),
    lang_code3("Nyamwezi", "nym", "nym"),
    lang_code3("Nyankole", "nyn", "nyn"),
    lang_code3("Nyoro", "nyo", "nyo"),
    lang_code3("Nzima", "nzi", "nzi"),
    lang_code("Occitan; Provençal", "oc", "oci", "oci"),
    lang_code("Ojibwa", "oj", "oji", "oji"),
    lang_code("Odia", "or", "ori", "ori"),
    lang_code("Oromo", "om", "orm", "orm"),
    lang_code3("Osage", "osa", "osa"),
    lang_code("Ossetian; Ossetic", "os", "oss", "oss"),
    lang_code3("Otomian languages", "oto", "oto"),
    lang_code3("Pahlavi", "pal", "pal"),
    lang_code3("Palauan", "pau", "pau"),
    lang_code("Pali", "pi", "pli", "pli"),
    lang_code3("Pampanga", "pam", "pam"),
    lang_code3("Pangasinan", "pag", "pag"),
    lang_code("Panjabi; Punjabi", "pa", "pan", "pan"),
    lang_code3("Papiamento", "pap", "pap"),
    lang_code3("Papuan (Other)", "paa", "paa"),
    lang_code("Persian", "fa", "fas", "per"),
    lang_code3("Philippine (Other)", "phi", "phi"),
    lang_code3("Phoenician", "phn", "phn"),
    lang_code3("Pohnpeian", "pon", "pon"),
    lang_code("Polish", "pl", "pol", "pol"),
    lang_code("Portuguese", "pt", "por", "por"),
    lang_code3("Prakrit languages", "pra", "pra"),
    lang_code3("Pu-Xian Chinese", "cpx", "cpx"),
    lang_code("Pushto", "ps", "pus", "pus"),
    lang_code("Quechua", "qu", "que", "que"),
    lang_code3("Quechua, Southern", "quz", "quz"),
    lang_code("Raeto-Romance", "rm", "roh", "roh"),
    lang_code3("Rajasthani", "raj", "raj"),
    lang_code3("Rapanui", "rap", "rap"),
    lang_code3("Rarotongan", "rar", "rar"),
    lang_code3("Romance (Other)", "roa", "roa"),
    lang_code("Romanian", "ro", "ron", "rum"),
    lang_code3("Romany", "rom", "rom"),
    lang_code("Rundi", "rn", "run", "run"),
    lang_code("Russian", "ru", "rus", "rus"),
    lang_code3("Samogitian", "sgs", "sgs"),
    lang_code3("Salishan languages", "sal", "sal"),
    lang_code3("Samaritan Aramaic", "sam", "sam"),
    lang_code3("Sami languages (Other)", "smi", "smi"),
    lang_code("Samoan", "sm", "smo", "smo"),
    lang_code3("Sandawe", "sad", "sad"),
    lang_code("Sango", "sg", "sag", "sag"),
    lang_code("Sanskrit", "sa", "san", "san"),
    lang_code3("Santali", "sat", "sat"),
    lang_code("Sardinian", "sc", "srd", "srd"),
    lang_code3("Sasak", "sas", "sas"),
    lang_code3("Scots", "sco", "sco"),
    lang_code3("Selkup", "sel", "sel"),
    lang_code3("Semitic (Other)", "sem", "sem"),
    lang_code("Serbian", "sr", "srp", "scc"),
    lang_code3("Serer", "srr", "srr"),
    lang_code3("Shan", "shn", "shn"),
    lang_code("Shona", "sn", "sna", "sna"),
    lang_code3("Shuswap", "shs", "shs"),
    lang_code("Sichuan Yi", "ii", "iii", "iii"),
    lang_code3("Sicilian", "scn", "scn"),
    lang_code3("Sidamo", "sid", "sid"),
    lang_code3("Sign Languages", "sgn", "sgn"),
    lang_code3("Siksika", "bla", "bla"),
    lang_code3("Silesian", "szl", "szl"),
    lang_code("Sindhi", "sd", "snd", "snd"),
    lang_code("Sinhala; Sinhalese", "si", "sin", "sin"),
    lang_code3("Sino-Tibetan (Other)", "sit", "sit"),
    lang_code3("Siouan languages", "sio", "sio"),
    lang_code3("Skolt Sami", "sms", "sms"),
    lang_code3("Slave (Athapascan)", "den", "den"),
    lang_code3("Slavic (Other)", "sla", "sla"),
    lang_code("Slovak", "sk", "slk", "slo"),
    lang_code("Slovenian", "sl", "slv", "slv"),
    lang_code3("Sogdian", "sog", "sog"),
    lang_code("Somali", "so", "som", "som"),
    lang_code3("Songhai", "son", "son"),
    lang_code3("Soninke", "snk", "snk"),
    lang_code3("Sorani", "ckb", "ckb"),
    lang_code3("Sorbian languages", "wen", "wen"),
    lang_code("Sotho, Southern", "st", "sot", "sot"),
    lang_code3("South American Indian (Other)", "sai", "sai"),
    lang_code3("Southern Sami", "sma", "sma"),
    lang_code("Spanish; Castilian", "es", "spa", "spa"),
    lang_code3("Sranan Tongo", "srn", "srn"),
    lang_code3("Sukuma", "suk", "suk"),
    lang_code3("Sumerian", "sux", "sux"),
    lang_code("Sundanese", "su", "sun", "sun"),
    lang_code3("Susu", "sus", "sus"),
    lang_code("Swahili", "sw", "swa", "swa"),
    lang_code("Swati", "ss", "ssw", "ssw"),
    lang_code("Swedish", "sv", "swe", "swe"),
    lang_code3("Syriac", "syr", "syr"),
    lang_code("Tagalog", "tl", "tgl", "tgl"),
    lang_code("Tahitian", "ty", "tah", "tah"),
    lang_code3("Tai (Other)", "tai", "tai"),
    lang_code("Tajik", "tg", "tgk", "tgk"),
    lang_code3("Talossan", "tzl", "tzl"),
    lang_code3("Tamashek", "tmh", "tmh"),
    lang_code("Tamil", "ta", "tam", "tam"),
    lang_code("Tatar", "tt", "tat", "tat"),
    lang_code("Telugu", "te", "tel", "tel"),
    lang_code3("Tereno", "ter", "ter"),
    lang_code3("Tetum", "tet", "tet"),
    lang_code("Thai", "th", "tha", "tha"),
    lang_code3("Tharu, Chitwani", "the", "the"),
    lang_code("Tibetan", "bo", "bod", "tib"),
    lang_code3("Tigre", "tig", "tig"),
    lang_code("Tigrinya", "ti", "tir", "tir"),
    lang_code3("Timne", "tem", "tem"),
    lang_code3("Tiv", "tiv", "tiv"),
    lang_code3("Tlingit", "tli", "tli"),
    lang_code3("Tok Pisin", "tpi", "tpi"),
    lang_code3("Tokelau", "tkl", "tkl"),
    lang_code3("Tonga (Nyasa)", "tog", "tog"),
    lang_code("Tonga (Tonga Islands)", "to", "ton", "ton"),
    lang_code3("Tsimshian", "tsi", "tsi"),
    lang_code("Tsonga", "ts", "tso", "tso"),
    lang_code("Tswana", "tn", "tsn", "tsn"),
    lang_code3("Tulu", "tcy", "tcy"),
    lang_code3("Tumbuka", "tum", "tum"),
    lang_code3("Tupi languages", "tup", "tup"),
    lang_code("Turkish", "tr", "tur", "tur"),
    lang_code("Turkmen", "tk", "tuk", "tuk"),
    lang_code3("Tuvalu", "tvl", "tvl"),
    lang_code3("Tuvinian", "tyv", "tyv"),
    lang_code("Twi", "tw", "twi", "twi"),
    lang_code3("Udmurt", "udm", "udm"),
    lang_code3("Ugaritic", "uga", "uga"),
    lang_code("Uighur; Uyghur", "ug", "uig", "uig"),
    lang_code("Ukrainian", "uk", "ukr", "ukr"),
    lang_code3("Umbundu", "umb", "umb"),
    lang_code3("Unami Delaware", "unm", "unm"),
    lang_code3("Undetermined", "und", "und"),
    lang_code3("Upper Sorbian", "hsb", "hsb"),
    lang_code("Urdu", "ur", "urd", "urd"),
    lang_code("Uzbek", "uz", "uzb", "uzb"),
    lang_code3("Vai", "vai", "vai"),
    lang_code("Venda", "ve", "ven", "ven"),
    lang_code("Vietnamese", "vi", "vie", "vie"),
    lang_code("Volapük", "vo", "vol", "vol"),
    lang_code3("Votic", "vot", "vot"),
    lang_code3("Wakashan languages", "wak", "wak"),
    lang_code3("Walser", "wae", "wae"),
    lang_code3("Walaita", "wal", "wal"),
    lang_code("Walloon", "wa", "wln", "wln"),
    lang_code3("Waray", "war", "war"),
    lang_code3("Washo", "was", "was"),
    lang_code("Welsh", "cy", "cym", "wel"),
    lang_code("Wolof", "wo", "wol", "wol"),
    lang_code3("Wu Chinese", "wuu", "wuu"),
    lang_code("Xhosa", "xh", "xho", "xho"),
    lang_code3("Xiang Chinese", "hsn", "hsn"),
    lang_code3("Yakut", "sah", "sah"),
    lang_code3("Yao", "yao", "yao"),
    lang_code3("Yau (Uruwa)", "yuw", "yuw"),
    lang_code3("Yapese", "yap", "yap"),
    lang_code("Yiddish", "yi", "yid", "yid"),
    lang_code("Yoruba", "yo", "yor", "yor"),
    lang_code3("Yue Chinese", "yue", "yue"),
    lang_code3("Yupik languages", "ypk", "ypk"),
    lang_code3("Zande", "znd", "znd"),
    lang_code3("Zapotec", "zap", "zap"),
    lang_code3("Zenaga", "zen", "zen"),
    lang_code("Zhuang; Chuang", "za", "zha", "zha"),
    lang_code("Zulu", "zu", "zul", "zul"),
    lang_code3("Zuni", "zun", "zun"),
    lang_code3("Zaza; Dimili; Dimli; Kirdki; Kirmanjki; Zazaki", "zza", "zza"),
    // Custom VLC additions
    lang_code("On Screen Display", "od", "osd", "osd"),
    lang_code3("Original audio", "qaa", "qaa"),
    lang_code("Hebrew", "iw", "heb", "heb"), // for old DVDs
];

fn get_lang_1(code: &str) -> Option<&'static Iso639Lang> {
    ISO639_LANGUAGES
        .iter()
        .find(|lang| lang.iso639_1.eq_ignore_ascii_case(code))
}

fn get_lang_2t(code: &str) -> Option<&'static Iso639Lang> {
    ISO639_LANGUAGES
        .iter()
        .find(|lang| lang.iso639_2t.eq_ignore_ascii_case(code))
}

fn get_lang_2b(code: &str) -> Option<&'static Iso639Lang> {
    ISO639_LANGUAGES
        .iter()
        .find(|lang| lang.iso639_2b.eq_ignore_ascii_case(code))
}

fn get_lang_name(name: &str) -> Option<&'static Iso639Lang> {
    ISO639_LANGUAGES
        .iter()
        .find(|lang| lang.eng_name.eq_ignore_ascii_case(name))
}

/// Tries to find the language record for the given ISO-639 language code.
///
/// Matches a two-character ISO-639-1 code or a three-character ISO-639-2 code
/// (searching ISO-639-2/B first, falling back to ISO-639-2/T), case-insensitively.
/// If `try_name` is `true` and no code matched (and `code` is non-empty), falls
/// back to a case-insensitive search against `eng_name`.
pub fn vlc_find_iso639(code: &str, try_name: bool) -> Option<&'static Iso639Lang> {
    let mut result = match code.len() {
        2 => get_lang_1(code),
        3 => get_lang_2b(code).or_else(|| get_lang_2t(code)),
        _ => None,
    };

    if try_name && result.is_none() && !code.is_empty() {
        result = get_lang_name(code);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_count_and_custom_entries() {
        assert_eq!(ISO639_LANGUAGES.len(), 511);

        let osd = vlc_find_iso639("od", false).expect("custom OSD code");
        assert_eq!(osd.eng_name, "On Screen Display");
        assert_eq!(osd.iso639_2t, "osd");

        let legacy_heb = vlc_find_iso639("iw", false).expect("legacy DVD Hebrew code");
        assert_eq!(legacy_heb.eng_name, "Hebrew");
        assert_eq!(legacy_heb.iso639_2t, "heb");
    }

    #[test]
    fn lookup_iso639_1_and_2b_2t_precedence() {
        let fr_1 = vlc_find_iso639("FR", false).expect("case-insensitive 639-1");
        assert_eq!(fr_1.eng_name, "French");
        assert_eq!(fr_1.iso639_2t, "fra");
        assert_eq!(fr_1.iso639_2b, "fre");

        let fr_2b = vlc_find_iso639("Fre", false).expect("639-2B");
        assert_eq!(fr_2b, fr_1);

        let fr_2t = vlc_find_iso639("FRA", false).expect("639-2T fallback");
        assert_eq!(fr_2t, fr_1);

        // 2-param entry (ISO-639-2/T only, empty 2B)
        let hne = vlc_find_iso639("hne", false).expect("Chhattisgarhi 2T-only");
        assert_eq!(hne.eng_name, "Chhattisgarhi");
        assert_eq!(hne.iso639_1, "");
        assert_eq!(hne.iso639_2b, "");
    }

    #[test]
    fn lookup_by_name_and_empty_or_missing() {
        assert!(vlc_find_iso639("", true).is_none());
        assert!(vlc_find_iso639("", false).is_none());
        assert!(vlc_find_iso639("English", false).is_none());

        let en = vlc_find_iso639("english", true).expect("name lookup");
        assert_eq!(en.iso639_1, "en");
        assert_eq!(en.iso639_2t, "eng");

        assert!(vlc_find_iso639("xx", true).is_none());
        assert!(vlc_find_iso639("zzz", true).is_none());
    }
}
