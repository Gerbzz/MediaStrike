//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/meta.c` (and `meta.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/mp4/meta.c`
//! - Copyright (C) 2001-2004, 2010, 2014 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Packs a 4-byte atom/handler code into a VLC FourCC `u32` (little-endian byte order).
pub const fn fourcc(bytes: [u8; 4]) -> u32 {
    VlcFourcc::from_bytes(bytes).0
}

// Atom and handler FourCC constants used in MP4 metadata handling.
pub const ATOM_0X40_PRM: u32 = fourcc([b'@', b'P', b'R', b'M']);
pub const ATOM_0X40_PRQ: u32 = fourcc([b'@', b'P', b'R', b'Q']);
pub const ATOM_0XA9_NAM: u32 = fourcc([0xa9, b'n', b'a', b'm']);
pub const ATOM_0XA9_AUT: u32 = fourcc([0xa9, b'a', b'u', b't']);
pub const ATOM_0XA9_ART: u32 = fourcc([0xa9, b'A', b'R', b'T']);
pub const ATOM_0XA9_CPY: u32 = fourcc([0xa9, b'c', b'p', b'y']);
pub const ATOM_0XA9_DAY: u32 = fourcc([0xa9, b'd', b'a', b'y']);
pub const ATOM_0XA9_DES: u32 = fourcc([0xa9, b'd', b'e', b's']);
pub const ATOM_0XA9_GEN: u32 = fourcc([0xa9, b'g', b'e', b'n']);
pub const ATOM_0XA9_ALB: u32 = fourcc([0xa9, b'a', b'l', b'b']);
pub const ATOM_0XA9_TRK: u32 = fourcc([0xa9, b't', b'r', b'k']);
pub const ATOM_0XA9_CMT: u32 = fourcc([0xa9, b'c', b'm', b't']);
pub const ATOM_0XA9_URL: u32 = fourcc([0xa9, b'u', b'r', b'l']);
pub const ATOM_0XA9_TOO: u32 = fourcc([0xa9, b't', b'o', b'o']);
pub const ATOM_0XA9_ENC: u32 = fourcc([0xa9, b'e', b'n', b'c']);
pub const ATOM_0XA9_PUB: u32 = fourcc([0xa9, b'p', b'u', b'b']);
pub const ATOM_0XA9_DIR: u32 = fourcc([0xa9, b'd', b'i', b'r']);
pub const ATOM_DESC: u32 = fourcc([b'd', b'e', b's', b'c']);
pub const ATOM_MCPS: u32 = fourcc([b'M', b'C', b'P', b'S']);
pub const ATOM_AART: u32 = fourcc([b'a', b'A', b'R', b'T']);

pub const ATOM_0XA9_WRT: u32 = fourcc([0xa9, b'w', b'r', b't']);
pub const ATOM_0XA9_COM: u32 = fourcc([0xa9, b'c', b'o', b'm']);
pub const ATOM_0XA9_PRD: u32 = fourcc([0xa9, b'p', b'r', b'd']);
pub const ATOM_0XA9_INF: u32 = fourcc([0xa9, b'i', b'n', b'f']);
pub const ATOM_0XA9_DIS: u32 = fourcc([0xa9, b'd', b'i', b's']);
pub const ATOM_0XA9_REQ: u32 = fourcc([0xa9, b'r', b'e', b'q']);
pub const ATOM_0XA9_FMT: u32 = fourcc([0xa9, b'f', b'm', b't']);
pub const ATOM_0XA9_DSA: u32 = fourcc([0xa9, b'd', b's', b'a']);
pub const ATOM_0XA9_HST: u32 = fourcc([0xa9, b'h', b's', b't']);
pub const ATOM_0XA9_PRF: u32 = fourcc([0xa9, b'p', b'r', b'f']);
pub const ATOM_0XA9_OPE: u32 = fourcc([0xa9, b'o', b'p', b'e']);
pub const ATOM_0XA9_SRC: u32 = fourcc([0xa9, b's', b'r', b'c']);
pub const ATOM_0XA9_WRN: u32 = fourcc([0xa9, b'w', b'r', b'n']);
pub const ATOM_0XA9_SWR: u32 = fourcc([0xa9, b's', b'w', b'r']);
pub const ATOM_0XA9_LYR: u32 = fourcc([0xa9, b'l', b'y', b'r']);
pub const ATOM_0XA9_MAK: u32 = fourcc([0xa9, b'm', b'a', b'k']);
pub const ATOM_0XA9_MOD: u32 = fourcc([0xa9, b'm', b'o', b'd']);
pub const ATOM_0XA9_PRD_UPPER: u32 = fourcc([0xa9, b'P', b'R', b'D']);
pub const ATOM_0XA9_GRP: u32 = fourcc([0xa9, b'g', b'r', b'p']);
pub const ATOM_0XA9_ST3: u32 = fourcc([0xa9, b's', b't', b'3']);
pub const ATOM_0XA9_ARG: u32 = fourcc([0xa9, b'a', b'r', b'g']);
pub const ATOM_0XA9_ARD: u32 = fourcc([0xa9, b'a', b'r', b'd']);
pub const ATOM_0XA9_CAK: u32 = fourcc([0xa9, b'c', b'a', b'k']);
pub const ATOM_0XA9_CON: u32 = fourcc([0xa9, b'c', b'o', b'n']);
pub const ATOM_0XA9_LNT: u32 = fourcc([0xa9, b'l', b'n', b't']);
pub const ATOM_0XA9_PHG: u32 = fourcc([0xa9, b'p', b'h', b'g']);
pub const ATOM_0XA9_SNE: u32 = fourcc([0xa9, b's', b'n', b'e']);
pub const ATOM_0XA9_SOL: u32 = fourcc([0xa9, b's', b'o', b'l']);
pub const ATOM_0XA9_THX: u32 = fourcc([0xa9, b't', b'h', b'x']);
pub const ATOM_0XA9_XPD: u32 = fourcc([0xa9, b'x', b'p', b'd']);
pub const ATOM_FLVR: u32 = fourcc([b'f', b'l', b'v', b'r']);
pub const ATOM_VNDR: u32 = fourcc([b'v', b'n', b'd', b'r']);
pub const ATOM_XID_: u32 = fourcc([b'x', b'i', b'd', b' ']);
pub const ATOM_GSHH: u32 = fourcc([b'g', b's', b'h', b'h']);
pub const ATOM_GSPM: u32 = fourcc([b'g', b's', b'p', b'm']);
pub const ATOM_GSPU: u32 = fourcc([b'g', b's', b'p', b'u']);
pub const ATOM_GSSD: u32 = fourcc([b'g', b's', b's', b'd']);
pub const ATOM_GSST: u32 = fourcc([b'g', b's', b's', b't']);
pub const ATOM_GSTD: u32 = fourcc([b'g', b's', b't', b'd']);
pub const ATOM_PURL: u32 = fourcc([b'p', b'u', b'r', b'l']);

pub const ATOM_DATA: u32 = fourcc([b'd', b'a', b't', b'a']);
pub const ATOM_UDTA: u32 = fourcc([b'u', b'd', b't', b'a']);
pub const ATOM_MEAN: u32 = fourcc([b'm', b'e', b'a', b'n']);
pub const ATOM_NAME: u32 = fourcc([b'n', b'a', b'm', b'e']);
pub const ATOM_AT_ID: u32 = fourcc([b'a', b't', b'I', b'D']);
pub const ATOM_CN_ID: u32 = fourcc([b'c', b'n', b'I', b'D']);
pub const ATOM_CPIL: u32 = fourcc([b'c', b'p', b'i', b'l']);
pub const ATOM_DISK: u32 = fourcc([b'd', b'i', b's', b'k']);
pub const ATOM_GNRE: u32 = fourcc([b'g', b'n', b'r', b'e']);
pub const ATOM_RTNG: u32 = fourcc([b'r', b't', b'n', b'g']);
pub const ATOM_TRKN: u32 = fourcc([b't', b'r', b'k', b'n']);
pub const ATOM_ITUN: u32 = fourcc([b'-', b'-', b'-', b'-']);
pub const ATOM_KEYS: u32 = fourcc([b'k', b'e', b'y', b's']);
pub const ATOM_ID32: u32 = fourcc([b'I', b'D', b'3', b'2']);

pub const HANDLER_MDTA: u32 = fourcc([b'm', b'd', b't', b'a']);
pub const HANDLER_MDIR: u32 = fourcc([b'm', b'd', b'i', b'r']);
pub const HANDLER_ID32: u32 = ATOM_ID32;

/// Standard VLC metadata field type (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
    Title,
    Artist,
    Genre,
    Copyright,
    Album,
    TrackNumber,
    Description,
    Rating,
    Date,
    Setting,
    Url,
    Language,
    NowPlaying,
    EsNowPlaying,
    Publisher,
    EncodedBy,
    ArtworkUrl,
    TrackId,
    TrackTotal,
    Director,
    Season,
    Episode,
    ShowName,
    Actors,
    AlbumArtist,
    DiscNumber,
    DiscTotal,
    Compilation,
}

impl VlcMetaType {
    /// Returns the canonical VLC POSIX metadata name (`vlc_meta_TypeToString`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "Track number",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying | Self::EsNowPlaying => "Now Playing",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "Encoded by",
            Self::ArtworkUrl => "Artwork URL",
            Self::TrackId => "Track ID",
            Self::TrackTotal => "Number of Tracks",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "Show Name",
            Self::Actors => "Actors",
            Self::AlbumArtist => "Album Artist",
            Self::DiscNumber => "Disc number",
            Self::DiscTotal => "Total disc number",
            Self::Compilation => "Compilation",
        }
    }
}

/// Well-known data types from the MP4 `data` box (`DATA_WKT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DataWellKnownType {
    Reserved,
    Utf8,
    Utf16,
    Sjis,
    Utf8Sort,
    Utf16Sort,
    Jpeg,
    Png,
    BeSigned,
    BeUnsigned,
    BeFloat32,
    BeFloat64,
    Bmp,
    QuicktimeMetadataAtom,
    Unknown(u32),
}

impl From<u32> for DataWellKnownType {
    fn from(v: u32) -> Self {
        match v {
            0 => Self::Reserved,
            1 => Self::Utf8,
            2 => Self::Utf16,
            3 => Self::Sjis,
            4 => Self::Utf8Sort,
            5 => Self::Utf16Sort,
            13 => Self::Jpeg,
            14 => Self::Png,
            21 => Self::BeSigned,
            22 => Self::BeUnsigned,
            23 => Self::BeFloat32,
            24 => Self::BeFloat64,
            27 => Self::Bmp,
            28 => Self::QuicktimeMetadataAtom,
            other => Self::Unknown(other),
        }
    }
}

/// Payload of an MP4 `data` atom (`MP4_Box_data_data_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4BoxDataData {
    pub well_known_type: DataWellKnownType,
    pub locale_country: u16,
    pub locale_language: u16,
    pub blob: Vec<u8>,
}

/// Single entry inside an MP4 `keys` atom.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4KeysEntry {
    pub namespace: u32,
    pub value: String,
}

/// Payload of an MP4 `keys` atom (`MP4_Box_data_keys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4BoxDataKeys {
    pub entries: Vec<Mp4KeysEntry>,
}

/// Extended payload variants for an `Mp4Box`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum Mp4BoxPayload {
    #[default]
    None,
    Data(Mp4BoxDataData),
    Binary(Vec<u8>),
    Keys(Mp4BoxDataKeys),
}

/// Pure-Rust representation of `MP4_Box_t` for metadata trees.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4Box {
    pub box_type: u32,
    pub handler: u32,
    pub index: u32,
    pub payload: Mp4BoxPayload,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    /// Creates an empty container or leaf box with the given FourCC type.
    pub fn new(box_type: u32) -> Self {
        Self {
            box_type,
            handler: 0,
            index: 0,
            payload: Mp4BoxPayload::None,
            children: Vec::new(),
        }
    }

    /// Finds the first direct child with the specified FourCC type (`MP4_BoxGet` single-segment).
    pub fn find_child(&self, box_type: u32) -> Option<&Mp4Box> {
        self.children.iter().find(|c| c.box_type == box_type)
    }

    /// Finds the first direct child whose 4-byte ASCII name matches `name`.
    pub fn find_child_name(&self, name: &str) -> Option<&Mp4Box> {
        let bytes = name.as_bytes();
        if bytes.len() != 4 {
            return None;
        }
        let target = fourcc([bytes[0], bytes[1], bytes[2], bytes[3]]);
        self.find_child(target)
    }
}

/// Parsed iTunes freeform (`----`) triplet payload (`struct qt_itunes_triplet_data`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum QtItunesTripletData {
    Smpb {
        delay: u32,
        padding: u32,
        original_samplescount: u64,
    },
    Norm {
        volume_adjust: f32,
        peak: f32,
    },
    EncodingParams {
        target_bitrate: u32,
        target_quality: u32,
    },
}

pub const XA9_TYPE_TO_META: &[(u32, VlcMetaType)] = &[
    (ATOM_0X40_PRM, VlcMetaType::EncodedBy),
    (ATOM_0X40_PRQ, VlcMetaType::EncodedBy),
    (ATOM_0XA9_NAM, VlcMetaType::Title),
    (ATOM_0XA9_AUT, VlcMetaType::Artist),
    (ATOM_0XA9_ART, VlcMetaType::Artist),
    (ATOM_0XA9_CPY, VlcMetaType::Copyright),
    (ATOM_0XA9_DAY, VlcMetaType::Date),
    (ATOM_0XA9_DES, VlcMetaType::Description),
    (ATOM_0XA9_GEN, VlcMetaType::Genre),
    (ATOM_0XA9_ALB, VlcMetaType::Album),
    (ATOM_0XA9_TRK, VlcMetaType::TrackNumber),
    (ATOM_0XA9_CMT, VlcMetaType::Description),
    (ATOM_0XA9_URL, VlcMetaType::Url),
    (ATOM_0XA9_TOO, VlcMetaType::EncodedBy),
    (ATOM_0XA9_ENC, VlcMetaType::EncodedBy),
    (ATOM_0XA9_PUB, VlcMetaType::Publisher),
    (ATOM_0XA9_DIR, VlcMetaType::Director),
    (ATOM_DESC, VlcMetaType::Description),
    (ATOM_MCPS, VlcMetaType::EncodedBy),
    (ATOM_AART, VlcMetaType::AlbumArtist),
];

pub const XA9_TYPE_TO_EXTRA_META: &[(u32, &str)] = &[
    (ATOM_0XA9_WRT, "Writer"),
    (ATOM_0XA9_COM, "Composer"),
    (ATOM_0XA9_PRD, "Producer"),
    (ATOM_0XA9_INF, "Information"),
    (ATOM_0XA9_DIS, "Disclaimer"),
    (ATOM_0XA9_REQ, "Requirements"),
    (ATOM_0XA9_FMT, "Original Format"),
    (ATOM_0XA9_DSA, "Display Source As"),
    (ATOM_0XA9_HST, "Host Computer"),
    (ATOM_0XA9_PRF, "Performers"),
    (ATOM_0XA9_OPE, "Original Performer"),
    (ATOM_0XA9_SRC, "Providers Source Content"),
    (ATOM_0XA9_WRN, "Warning"),
    (ATOM_0XA9_SWR, "Software"),
    (ATOM_0XA9_LYR, "Lyrics"),
    (ATOM_0XA9_MAK, "Record Company"),
    (ATOM_0XA9_MOD, "Model"),
    (ATOM_0XA9_PRD_UPPER, "Product"),
    (ATOM_0XA9_GRP, "Grouping"),
    (ATOM_0XA9_GEN, "Genre"),
    (ATOM_0XA9_ST3, "Sub-Title"),
    (ATOM_0XA9_ARG, "Arranger"),
    (ATOM_0XA9_ARD, "Art Director"),
    (ATOM_0XA9_CAK, "Copyright Acknowledgement"),
    (ATOM_0XA9_CON, "Conductor"),
    (ATOM_0XA9_DES, "Song Description"),
    (ATOM_0XA9_LNT, "Liner Notes"),
    (ATOM_0XA9_PHG, "Phonogram Rights"),
    (ATOM_0XA9_PUB, "Publisher"),
    (ATOM_0XA9_SNE, "Sound Engineer"),
    (ATOM_0XA9_SOL, "Soloist"),
    (ATOM_0XA9_THX, "Thanks"),
    (ATOM_0XA9_XPD, "Executive Producer"),
    (ATOM_AART, "Album Artist"),
    (ATOM_FLVR, "Encoding Params"),
    (ATOM_VNDR, "Vendor"),
    (ATOM_XID_, "Catalog Number"),
    (ATOM_GSHH, "YouTube Host"),
    (ATOM_GSPM, "YouTube Ping Message"),
    (ATOM_GSPU, "YouTube Ping Url"),
    (ATOM_GSSD, "YouTube Source Data"),
    (ATOM_GSST, "YouTube Start Time"),
    (ATOM_GSTD, "YouTube Track Duration"),
    (ATOM_PURL, "Podcast URL"),
];

pub const COM_APPLE_QUICKTIME_TO_META: &[(&str, VlcMetaType)] = &[
    ("displayname", VlcMetaType::NowPlaying),
    ("software", VlcMetaType::EncodedBy),
    ("Encoded_With", VlcMetaType::EncodedBy),
    ("album", VlcMetaType::Album),
    ("artist", VlcMetaType::Artist),
    ("comment", VlcMetaType::Description),
    ("description", VlcMetaType::Description),
    ("copyright", VlcMetaType::Copyright),
    ("creationdate", VlcMetaType::Date),
    ("director", VlcMetaType::Director),
    ("genre", VlcMetaType::Genre),
    ("publisher", VlcMetaType::Publisher),
];

pub const COM_APPLE_QUICKTIME_TO_EXTRA_META: &[(&str, &str)] = &[
    ("information", "Information"),
    ("keywords", "Keywords"),
    ("make", "Vendor"),
];

pub const ID3_GENRES_COUNT: usize = 148;

/// Standard ID3v1/ID3v2 numeric genre table (`ID3Genres.h`).
pub const ID3_GENRES: [&str; ID3_GENRES_COUNT] = [
    "Blues",
    "Classic Rock",
    "Country",
    "Dance",
    "Disco",
    "Funk",
    "Grunge",
    "Hip-Hop",
    "Jazz",
    "Metal",
    "New Age",
    "Oldies",
    "Other",
    "Pop",
    "R&B",
    "Rap",
    "Reggae",
    "Rock",
    "Techno",
    "Industrial",
    "Alternative",
    "Ska",
    "Death Metal",
    "Pranks",
    "Soundtrack",
    "Euro-Techno",
    "Ambient",
    "Trip-Hop",
    "Vocal",
    "Jazz+Funk",
    "Fusion",
    "Trance",
    "Classical",
    "Instrumental",
    "Acid",
    "House",
    "Game",
    "Sound Clip",
    "Gospel",
    "Noise",
    "Alternative Rock",
    "Bass",
    "Soul",
    "Punk",
    "Space",
    "Meditative",
    "Instrumental Pop",
    "Instrumental Rock",
    "Ethnic",
    "Gothic",
    "Darkwave",
    "Techno-Industrial",
    "Electronic",
    "Pop-Folk",
    "Eurodance",
    "Dream",
    "Southern Rock",
    "Comedy",
    "Cult",
    "Gangsta",
    "Top 40",
    "Christian Rap",
    "Pop/Funk",
    "Jungle",
    "Native American",
    "Cabaret",
    "New Wave",
    "Psychedelic",
    "Rave",
    "Showtunes",
    "Trailer",
    "Lo-Fi",
    "Tribal",
    "Acid Punk",
    "Acid Jazz",
    "Polka",
    "Retro",
    "Musical",
    "Rock & Roll",
    "Hard Rock",
    "Folk",
    "Folk-Rock",
    "National Folk",
    "Swing",
    "Fast Fusion",
    "Bebob",
    "Latin",
    "Revival",
    "Celtic",
    "Bluegrass",
    "Avantgarde",
    "Gothic Rock",
    "Progressive Rock",
    "Psychedelic Rock",
    "Symphonic Rock",
    "Slow Rock",
    "Big Band",
    "Chorus",
    "Easy Listening",
    "Acoustic",
    "Humour",
    "Speech",
    "Chanson",
    "Opera",
    "Chamber Music",
    "Sonata",
    "Symphony",
    "Booty Bass",
    "Primus",
    "Porn Groove",
    "Satire",
    "Slow Jam",
    "Club",
    "Tango",
    "Samba",
    "Folklore",
    "Ballad",
    "Power Ballad",
    "Rhythmic Soul",
    "Freestyle",
    "Duet",
    "Punk Rock",
    "Drum Solo",
    "Acapella",
    "Euro-House",
    "Dance Hall",
    "Goa",
    "Drum & Bass",
    "Club - House",
    "Hardcore",
    "Terror",
    "Indie",
    "BritPop",
    "Negerpunk",
    "Polsk Punk",
    "Beat",
    "Christian Gangsta Rap",
    "Heavy Metal",
    "Black Metal",
    "Crossover",
    "Contemporary Christian",
    "Christian Rock",
    "Merengue",
    "Salsa",
    "Thrash Metal",
    "Anime",
    "JPop",
    "Synthpop",
];

// MacRoman high-byte table (0x80..=0xFF) for Macintosh QuickTime strings.
const MAC_ROMAN_HIGH: [char; 128] = [
    'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è',
    'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö', 'õ', 'ú', 'ù', 'û', 'ü',
    '†', '°', '¢', '£', '§', '•', '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø',
    '∞', '±', '≤', '≥', '¥', 'µ', '∂', '∑', '∏', 'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø',
    '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{00A0}', 'À', 'Ã', 'Õ', 'Œ', 'œ',
    '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›', 'ﬁ', 'ﬂ',
    '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í', 'Î', 'Ï', 'Ì', 'Ó', 'Ô',
    '\u{F8FF}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
];

fn ensure_utf8_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_len = err.valid_up_to();
                if valid_len > 0 {
                    // Safe because `from_utf8` verified `[..valid_len]` is valid UTF-8.
                    if let Ok(valid) = std::str::from_utf8(&rest[..valid_len]) {
                        out.push_str(valid);
                    }
                }
                out.push('?');
                let skip = err.error_len().unwrap_or(1);
                rest = &rest[valid_len + skip..];
            }
        }
    }
    out
}

fn decode_utf16_be(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn decode_utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn decode_utf16_bom(bytes: &[u8]) -> String {
    if bytes.len() >= 2 {
        if bytes[0] == 0xFE && bytes[1] == 0xFF {
            return decode_utf16_be(&bytes[2..]);
        }
        if bytes[0] == 0xFF && bytes[1] == 0xFE {
            return decode_utf16_le(&bytes[2..]);
        }
    }
    decode_utf16_be(bytes)
}

fn decode_mac_roman(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(MAC_ROMAN_HIGH[(b - 0x80) as usize]);
        }
    }
    out
}

fn decode_iso_8859_1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn decode_sjis_basic(bytes: &[u8]) -> String {
    // Pure-Rust ASCII + half-width katakana + lossy fallback for Shift-JIS blobs.
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
        } else if (0xA1..=0xDF).contains(&b) {
            if let Some(ch) = char::from_u32(0xFF61 + u32::from(b - 0xA1)) {
                out.push(ch);
            }
            i += 1;
        } else if i + 1 < bytes.len() {
            out.push(char::REPLACEMENT_CHARACTER);
            i += 2;
        } else {
            out.push(char::REPLACEMENT_CHARACTER);
            i += 1;
        }
    }
    out
}

fn trim_nul(s: String) -> String {
    match s.find('\0') {
        Some(idx) => s[..idx].to_string(),
        None => s,
    }
}

/// Decodes a QuickTime 16-bit language code into a 3-byte ISO-639-2/T tag (`languages.h`).
///
/// Returns `Some((iso_bytes, is_mac_table))` on success, or `None` if unmapped / `"und"` (`0x55C4`).
pub fn decode_qt_language_code(language_code: u16) -> Option<([u8; 3], bool)> {
    const QT_TO_ISO639_2T_LOWER: &[u8] = concat!(
        "eng", "fra", "deu", "ita", "nld",
        "swe", "spa", "dan", "por", "nor",
        "heb", "jpn", "ara", "fin", "gre",
        "isl", "mlt", "tur", "hrv", "zho",
        "urd", "hin", "tha", "kor", "lit",
        "pol", "hun", "est", "lav", "sme",
        "fao", "fas", "rus", "zho", "nld",
        "gle", "sqi", "ron", "ces", "slk",
        "slv", "yid", "srp", "mkd", "bul",
        "ukr", "bel", "uzb", "kaz", "aze",
        "aze", "hye", "kat", "mol", "kir",
        "tgk", "tuk", "mon", "mon", "pus",
        "kur", "kas", "snd", "bod", "nep",
        "san", "mar", "ben", "asm", "guj",
        "pan", "ori", "mal", "kan", "tam",
        "tel", "sin", "mya", "khm", "lao",
        "vie", "ind", "tgl", "msa", "msa",
        "amh", "tir", "orm", "som", "swa",
        "kin", "run", "nya", "mlg", "epo",
    )
    .as_bytes();

    const QT_TO_ISO639_2T_UPPER: &[u8] = concat!(
        "cym", "eus", "cat", "lat", "que",
        "grn", "aym", "tat", "uig", "dzo",
        "jaw", "sun", "glg", "afr", "bre",
        "iku", "gla", "glv", "gle", "ton",
        "gre",
    )
    .as_bytes();

    if language_code < 0x400 || language_code == 0x7FFF {
        let slice = if language_code <= 94 {
            let start = usize::from(language_code) * 3;
            &QT_TO_ISO639_2T_LOWER[start..start + 3]
        } else if (128..=148).contains(&language_code) {
            let start = usize::from(language_code - 128) * 3;
            &QT_TO_ISO639_2T_UPPER[start..start + 3]
        } else {
            return None;
        };
        Some(([slice[0], slice[1], slice[2]], true))
    } else {
        if language_code == 0x55C4 {
            return None;
        }
        let c0 = (((language_code >> 10) & 0x1F) as u8).wrapping_add(0x60);
        let c1 = (((language_code >> 5) & 0x1F) as u8).wrapping_add(0x60);
        let c2 = ((language_code & 0x1F) as u8).wrapping_add(0x60);
        Some(([c0, c1, c2], false))
    }
}

/// Converts a `data` box payload into a UTF-8 `String` (`StringConvert`).
pub fn string_convert(data: &Mp4BoxDataData) -> Option<String> {
    if data.blob.is_empty() {
        return None;
    }

    let s = match data.well_known_type {
        DataWellKnownType::Utf8 | DataWellKnownType::Utf8Sort => ensure_utf8_bytes(&data.blob),
        DataWellKnownType::Utf16 | DataWellKnownType::Utf16Sort => decode_utf16_be(&data.blob),
        DataWellKnownType::Sjis => decode_sjis_basic(&data.blob),
        _ => return None,
    };
    Some(trim_nul(s))
}

/// Extracts a UTF-8 metadata string from an `Mp4Box` (`ExtractString`).
pub fn extract_string(p_box: &Mp4Box) -> Option<String> {
    if p_box.box_type == ATOM_DATA {
        if let Mp4BoxPayload::Data(ref d) = p_box.payload {
            return string_convert(d);
        }
        return None;
    }

    if let Some(p_data) = p_box.find_child(ATOM_DATA) {
        if let Mp4BoxPayload::Data(ref d) = p_data.payload {
            return string_convert(d);
        }
        return None;
    }

    if let Mp4BoxPayload::Binary(ref blob) = p_box.payload {
        let len = blob.iter().position(|&b| b == 0).unwrap_or(blob.len());
        return Some(ensure_utf8_bytes(&blob[..len]));
    }

    None
}

/// Maps a QuickTime `com.apple.quicktime.*` key suffix to standard/extra metadata (`AppleNameToMeta`).
pub fn apple_name_to_meta(name: &str) -> (Option<VlcMetaType>, Option<&'static str>) {
    let mut meta_type = None;
    let mut meta_key = None;

    for &(naming, ty) in COM_APPLE_QUICKTIME_TO_META {
        if naming == name {
            meta_type = Some(ty);
            break;
        }
    }

    for &(naming, key) in COM_APPLE_QUICKTIME_TO_EXTRA_META {
        if naming == name {
            meta_key = Some(key);
            break;
        }
    }

    (meta_type, meta_key)
}

/// Maps an MP4/QuickTime atom FourCC to standard/extra metadata (`AtomXA9ToMeta`).
pub fn atom_xa9_to_meta(box_type: u32) -> (Option<VlcMetaType>, Option<&'static str>) {
    let mut meta_type = None;
    let mut meta_key = None;

    for &(atom, ty) in XA9_TYPE_TO_META {
        if atom == box_type {
            meta_type = Some(ty);
            break;
        }
    }

    for &(atom, key) in XA9_TYPE_TO_EXTRA_META {
        if atom == box_type {
            meta_key = Some(key);
            break;
        }
    }

    (meta_type, meta_key)
}

/// Populates `meta` from an `Mp4Box` using either an Apple QuickTime key name or atom type (`SetMeta`).
pub fn set_meta(
    meta: &mut VlcMeta,
    box_type: u32,
    name: Option<&str>,
    p_box: &Mp4Box,
) -> bool {
    let (meta_type, meta_key) = match name {
        Some(n) => apple_name_to_meta(n),
        None => atom_xa9_to_meta(box_type),
    };

    if meta_type.is_none() && meta_key.is_none() {
        return false;
    }

    if let Some(val) = extract_string(p_box) {
        if let Some(ty) = meta_type {
            meta.set(ty.as_str(), val);
        } else if let Some(key) = meta_key {
            meta.set(key, val);
        }
    }

    true
}

/// Extracts QuickTime `udta` international multi-language strings (`ExtractIntlStrings`).
pub fn extract_intl_strings(
    meta: &mut VlcMeta,
    p_box: &Mp4Box,
    parent_type: Option<u32>,
) -> bool {
    if p_box.find_child(ATOM_DATA).is_some() {
        return false;
    }

    let (mut meta_type, mut meta_key) = atom_xa9_to_meta(p_box.box_type);
    if meta_type.is_none() && meta_key.is_none() {
        return false;
    }

    if parent_type != Some(ATOM_UDTA) {
        return false;
    }

    let blob = match p_box.payload {
        Mp4BoxPayload::Binary(ref b) => b,
        _ => return false,
    };

    let mut meta_intl = VlcMeta::new();
    let mut offset = 0usize;

    while blob.len().saturating_sub(offset) >= 4 {
        let len = u16::from_be_bytes([blob[offset], blob[offset + 1]]) as usize;
        let lang_code = u16::from_be_bytes([blob[offset + 2], blob[offset + 3]]);
        offset += 4;

        if len > blob.len() - offset {
            offset -= 4;
            break;
        }

        let lang_str = match decode_qt_language_code(lang_code) {
            Some((iso, _)) => String::from_utf8_lossy(&iso).into_owned(),
            None => String::new(),
        };

        let slice = &blob[offset..offset + len];
        let decoded = if lang_code >= 0x400 && lang_code != 0x7FFF {
            if len >= 2 && slice[0] == 0xFE && slice[1] == 0xFF {
                decode_utf16_be(slice)
            } else {
                ensure_utf8_bytes(slice)
            }
        } else {
            decode_mac_roman(slice)
        };
        let data = trim_nul(decoded);

        if let Some(ty) = meta_type {
            meta_intl.set(ty.as_str(), data);
            meta_key = Some(ty.as_str());
            meta_type = None;
        } else if let Some(key) = meta_key {
            meta_intl.set(format!("{key} ({lang_str})"), data);
        }

        offset += len;
    }

    let consumed_all = offset == blob.len();
    if consumed_all {
        for (k, v) in meta_intl.fields {
            meta.set(k, v);
        }
    }
    consumed_all
}

/// Parses an iTunes `----` (`mean`/`name`/`data`) metadata triplet (`ParseTriplet`).
pub fn parse_triplet<F>(p_box: &Mp4Box, ns: Option<&str>, key: Option<&str>, mut callback: F)
where
    F: FnMut(&str, &Mp4BoxDataData),
{
    let ns_bytes = ns.map_or(&[][..], str::as_bytes);
    let key_bytes = key.map_or(&[][..], str::as_bytes);

    let Some(p_mean) = p_box.find_child(ATOM_MEAN) else {
        return;
    };
    let Some(p_name) = p_box.find_child(ATOM_NAME) else {
        return;
    };
    let Some(p_data) = p_box.find_child(ATOM_DATA) else {
        return;
    };

    let Mp4BoxPayload::Binary(ref mean_blob) = p_mean.payload else {
        return;
    };
    let Mp4BoxPayload::Binary(ref name_blob) = p_name.payload else {
        return;
    };
    let Mp4BoxPayload::Data(ref data_payload) = p_data.payload else {
        return;
    };

    if mean_blob.len() < 4 + ns_bytes.len() || name_blob.len() < 4 + key_bytes.len() {
        return;
    }

    if !ns_bytes.is_empty()
        && &mean_blob[4..4 + ns_bytes.len()] != ns_bytes
        && name_blob.len() - 4 != ns_bytes.len()
    {
        return;
    }

    if key.is_some()
        && !key_bytes.is_empty()
        && &name_blob[4..4 + key_bytes.len()] != key_bytes
        && name_blob.len() - 4 != key_bytes.len()
    {
        return;
    }

    let raw_name = &name_blob[4..];
    let name_len = raw_name.iter().position(|&b| b == 0).unwrap_or(raw_name.len());
    let key_str = ensure_utf8_bytes(&raw_name[..name_len]);
    callback(&key_str, data_payload);
}

fn parse_hex_u32(tok: &str) -> Option<u32> {
    let stripped = tok
        .strip_prefix("0x")
        .or_else(|| tok.strip_prefix("0X"))
        .unwrap_or(tok);
    u32::from_str_radix(stripped, 16).ok()
}

fn parse_hex_u64(tok: &str) -> Option<u64> {
    let stripped = tok
        .strip_prefix("0x")
        .or_else(|| tok.strip_prefix("0X"))
        .unwrap_or(tok);
    u64::from_str_radix(stripped, 16).ok()
}

fn itunes_triplet_callback(
    meta: &mut VlcMeta,
    itunes_cb: &mut Option<&mut dyn FnMut(&QtItunesTripletData)>,
    key: &str,
    data: &Mp4BoxDataData,
) {
    if key == "iTunSMPB" {
        if let Some(val) = string_convert(data) {
            let mut toks = val.split_ascii_whitespace();
            let _skip = toks.next();
            if let (Some(t1), Some(t2), Some(t3)) = (toks.next(), toks.next(), toks.next()) {
                if let (Some(delay), Some(padding), Some(original_samplescount)) =
                    (parse_hex_u32(t1), parse_hex_u32(t2), parse_hex_u64(t3))
                {
                    if let Some(cb) = itunes_cb.as_mut() {
                        let parsed = QtItunesTripletData::Smpb {
                            delay,
                            padding,
                            original_samplescount,
                        };
                        cb(&parsed);
                    }
                }
            }
        }
    } else if key == "iTunNORM" {
        if let Some(val) = string_convert(data) {
            let toks: Vec<&str> = val.split_ascii_whitespace().take(8).collect();
            if toks.len() == 8 {
                if let (Some(v0), Some(v1), Some(v2), Some(v3)) = (
                    parse_hex_u32(toks[0]),
                    parse_hex_u32(toks[1]),
                    parse_hex_u32(toks[6]),
                    parse_hex_u32(toks[7]),
                ) {
                    let vol = v0.max(v1);
                    let peak_raw = v2.max(v3);
                    if vol != 0 && peak_raw != 0 {
                        let volume_adjust = (-10.0 * (f64::from(vol) / 1000.0).log10()) as f32;
                        let peak = (f64::from(peak_raw) / 32768.0) as f32;
                        if let Some(cb) = itunes_cb.as_mut() {
                            let parsed = QtItunesTripletData::Norm {
                                volume_adjust,
                                peak,
                            };
                            cb(&parsed);
                        }
                    }
                }
            }
        }
    } else if key == "Encoding Params" {
        let mut target_bitrate = 0u32;
        let mut target_quality = 0u32;
        for chunk in data.blob.chunks_exact(8) {
            let id = &chunk[0..4];
            let val = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            if id == b"brat" {
                target_bitrate = val;
            } else if id == b"vbrq" {
                target_quality = val;
            }
        }
        if let Some(cb) = itunes_cb.as_mut() {
            let parsed = QtItunesTripletData::EncodingParams {
                target_bitrate,
                target_quality,
            };
            cb(&parsed);
        }
    } else if key.len() >= 11 && key[..11].eq_ignore_ascii_case("REPLAYGAIN_") {
        if let Some(val) = string_convert(data) {
            meta.set(key, val);
        }
    }
}

/// Processes a single `mdir` / `udta` metadata box (`SetupmdirMeta`).
pub fn setup_mdir_meta(
    meta: &mut VlcMeta,
    p_box: &Mp4Box,
    parent_type: Option<u32>,
    mut itunes_cb: Option<&mut dyn FnMut(&QtItunesTripletData)>,
) {
    let data_payload = p_box.find_child(ATOM_DATA).and_then(|d| match d.payload {
        Mp4BoxPayload::Data(ref inner) => Some(inner),
        _ => None,
    });

    let Some(p_data) = data_payload else {
        if extract_intl_strings(meta, p_box, parent_type) {
            return;
        }
        set_meta(meta, p_box.box_type, None, p_box);
        return;
    };

    match p_box.box_type {
        ATOM_AT_ID => {
            if p_data.blob.len() >= 4 && p_data.well_known_type == DataWellKnownType::BeSigned {
                let id = i32::from_be_bytes([
                    p_data.blob[0],
                    p_data.blob[1],
                    p_data.blob[2],
                    p_data.blob[3],
                ]);
                meta.set("iTunes Account ID", id.to_string());
            }
        }
        ATOM_CN_ID => {
            if p_data.blob.len() >= 4 && p_data.well_known_type == DataWellKnownType::BeSigned {
                let id = i32::from_be_bytes([
                    p_data.blob[0],
                    p_data.blob[1],
                    p_data.blob[2],
                    p_data.blob[3],
                ]);
                meta.set("iTunes Catalog ID", id.to_string());
            }
        }
        ATOM_CPIL => {
            if !p_data.blob.is_empty() && p_data.well_known_type == DataWellKnownType::BeSigned {
                meta.set(
                    VlcMetaType::Compilation.as_str(),
                    if p_data.blob[0] != 0 { "1" } else { "0" },
                );
            }
        }
        ATOM_DISK => {
            if p_data.blob.len() >= 6 && p_data.well_known_type == DataWellKnownType::Reserved {
                let disc_num = u16::from_be_bytes([p_data.blob[2], p_data.blob[3]]);
                let disc_total = u16::from_be_bytes([p_data.blob[4], p_data.blob[5]]);
                meta.set(VlcMetaType::DiscNumber.as_str(), disc_num.to_string());
                meta.set(VlcMetaType::DiscTotal.as_str(), disc_total.to_string());
            }
        }
        ATOM_GNRE => {
            if p_data.blob.len() >= 2 && p_data.well_known_type == DataWellKnownType::Reserved {
                let genre = u16::from_be_bytes([p_data.blob[0], p_data.blob[1]]) as usize;
                if genre > 0 && genre <= ID3_GENRES_COUNT {
                    meta.set(VlcMetaType::Genre.as_str(), ID3_GENRES[genre - 1]);
                }
            }
        }
        ATOM_RTNG => {
            if !p_data.blob.is_empty() {
                let rating = match p_data.blob[0] {
                    0x04 => "Explicit",
                    0x02 => "Clean",
                    _ => "None",
                };
                meta.set("Rating", rating);
            }
        }
        ATOM_TRKN => {
            if p_data.blob.len() >= 4 && p_data.well_known_type == DataWellKnownType::Reserved {
                let trk_num = u16::from_be_bytes([p_data.blob[2], p_data.blob[3]]);
                meta.set(VlcMetaType::TrackNumber.as_str(), trk_num.to_string());
                if p_data.blob.len() >= 8 {
                    let trk_total = u16::from_be_bytes([p_data.blob[4], p_data.blob[5]]);
                    if trk_total != 0 {
                        meta.set(VlcMetaType::TrackTotal.as_str(), trk_total.to_string());
                    }
                }
            }
        }
        ATOM_ITUN => {
            parse_triplet(p_box, Some("com.apple.iTunes"), None, |k, d| {
                itunes_triplet_callback(meta, &mut itunes_cb, k, d);
            });
        }
        _ => {
            set_meta(meta, p_box.box_type, None, p_box);
        }
    }
}

/// Processes a single `mdta` metadata box using its associated `keys` table (`SetupmdtaMeta`).
pub fn setup_mdta_meta(meta: &mut VlcMeta, p_box: &Mp4Box, keys: Option<&Mp4BoxDataKeys>) {
    let Some(keys) = keys else {
        return;
    };
    if keys.entries.is_empty() {
        return;
    }
    if p_box.index == 0 || (p_box.index as usize) > keys.entries.len() {
        return;
    }

    let entry = &keys.entries[(p_box.index as usize) - 1];
    if entry.namespace == HANDLER_MDTA {
        if let Some(rest) = entry.value.strip_prefix("com.apple.quicktime.") {
            set_meta(meta, 0, Some(rest), p_box);
        }
    } else if entry.namespace == ATOM_UDTA {
        if let Some(utf) = extract_string(p_box) {
            let b = utf.as_bytes();
            if b.len() == 4 {
                set_meta(meta, fourcc([b[0], b[1], b[2], b[3]]), None, p_box);
            }
        }
    }
}

// ID3v2 helpers matching `modules/meta_engine/ID3Tag.h`, `ID3Meta.h`, and `ID3Text.h`.
const ID3_ENCODING_ISO_8859_1: u8 = 0x00;
const ID3_ENCODING_UTF16: u8 = 0x01;
const ID3_ENCODING_UTF16BE: u8 = 0x02;
const ID3_ENCODING_UTF8: u8 = 0x03;

fn id3_read_size(buf: &[u8], syncsafe: bool) -> u32 {
    if !syncsafe {
        return u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
    }
    (u32::from(buf[3]) & 0x7F)
        | ((u32::from(buf[2]) & 0x7F) << 7)
        | ((u32::from(buf[1]) & 0x7F) << 14)
        | ((u32::from(buf[0]) & 0x7F) << 21)
}

fn id3_is_tag(buf: &[u8], footer: bool) -> bool {
    if buf.len() < 10 {
        return false;
    }
    let magic = if footer { b"3DI" } else { b"ID3" };
    &buf[0..3] == magic
        && buf[3] < 0xFF
        && buf[4] < 0xFF
        && (u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]) & 0x8080_8080) == 0
}

fn id3_text_conv(buf: &[u8], charset: u8) -> Option<String> {
    if buf.is_empty() || charset > ID3_ENCODING_UTF8 {
        return None;
    }
    let decoded = match charset {
        ID3_ENCODING_ISO_8859_1 => decode_iso_8859_1(buf),
        ID3_ENCODING_UTF16 => decode_utf16_bom(buf),
        ID3_ENCODING_UTF16BE => decode_utf16_be(buf),
        ID3_ENCODING_UTF8 => ensure_utf8_bytes(buf),
        _ => return None,
    };
    Some(trim_nul(decoded))
}

fn id3_text_convert(buf: &[u8]) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    id3_text_conv(&buf[1..], buf[0])
}

fn id3_text_terminator_size(charset: u8) -> usize {
    if charset == ID3_ENCODING_UTF16 || charset == ID3_ENCODING_UTF16BE {
        2
    } else {
        1
    }
}

fn id3_text_length(buf: &[u8], charset: u8) -> Option<usize> {
    if id3_text_terminator_size(charset) == 2 {
        let mut i = 0usize;
        while i + 1 < buf.len() {
            if buf[i] == 0 && buf[i + 1] == 0 {
                return Some(i);
            }
            i += 2;
        }
        None
    } else {
        buf.iter().position(|&b| b == 0)
    }
}

fn id3_handle_tag(meta: &mut VlcMeta, tag: u32, payload: &[u8]) {
    const ID3_TAG_TO_META: &[(u32, Option<VlcMetaType>, Option<&str>)] = &[
        (fourcc(*b"TALB"), Some(VlcMetaType::Album), None),
        (fourcc(*b"TCMP"), Some(VlcMetaType::Compilation), None),
        (fourcc(*b"TDRC"), Some(VlcMetaType::Date), None),
        (fourcc(*b"TENC"), None, Some("Encoder")),
        (fourcc(*b"TIT2"), Some(VlcMetaType::Title), None),
        (fourcc(*b"TOPE"), None, Some("Original Artist")),
        (fourcc(*b"TORY"), None, Some("Original Release Year")),
        (fourcc(*b"TPE1"), Some(VlcMetaType::Artist), None),
        (fourcc(*b"TPE2"), Some(VlcMetaType::AlbumArtist), None),
        (fourcc(*b"TRSN"), Some(VlcMetaType::Publisher), None),
        (fourcc(*b"TRSO"), None, Some("Radio Station Owner")),
    ];

    if tag == fourcc(*b"WXXX") {
        if payload.len() > 13 {
            let rest = &payload[1..];
            let desc_len = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
            if desc_len + 1 < rest.len() && desc_len > 11 && &rest[..11] == b"artworkURL_" {
                let url = ensure_utf8_bytes(&rest[desc_len + 1..]);
                meta.set(VlcMetaType::ArtworkUrl.as_str(), trim_nul(url));
            }
        }
    } else if tag == fourcc(*b"TXXX") {
        if let Some(key) = id3_text_convert(payload) {
            let charset = payload[0];
            let key_len = id3_text_length(&payload[1..], charset);
            let val_offset = match key_len {
                Some(klen) => 1 + klen + id3_text_terminator_size(charset),
                None => payload.len(),
            };
            if val_offset < payload.len()
                && key.len() >= 11
                && key[..11].eq_ignore_ascii_case("REPLAYGAIN_")
            {
                if let Some(val) = id3_text_conv(&payload[val_offset..], charset) {
                    meta.set(key, val);
                }
            }
        }
    } else if fourcc([b'T', 0, 0, 0]) & 0xFF == (tag & 0xFF) {
        for &(t, ty, extra) in ID3_TAG_TO_META {
            if t == tag {
                if let Some(val) = id3_text_convert(payload) {
                    if !val.is_empty() {
                        if let Some(extra_key) = extra {
                            meta.set(extra_key, val);
                        } else if let Some(meta_ty) = ty {
                            meta.set(meta_ty.as_str(), val);
                        }
                    }
                }
                break;
            }
        }
    }
}

fn id3tag_parse(peek: &[u8], meta: &mut VlcMeta) -> usize {
    if !id3_is_tag(peek, false) {
        return 0;
    }

    let id3_size = id3_read_size(&peek[6..10], true) as usize;
    if id3_size > peek.len() - 10 {
        return 0;
    }

    let mut total_size = id3_size + 10;
    if peek.len() > total_size && id3_is_tag(&peek[total_size..], true) {
        total_size += 10;
    }

    let id3_major = peek[3];
    let id3_flags = peek[5];
    let mut offset = 10usize;
    let mut frame_length = id3_size;

    if (id3_major == 3 || id3_major == 4) && (id3_flags & 0x40) != 0 {
        if frame_length < 6 {
            return 0;
        }
        let mut exthdr = id3_read_size(&peek[offset..offset + 4], true) as usize;
        if id3_major == 3 {
            if exthdr != 6 && exthdr != 10 {
                return 0;
            }
            exthdr += 4;
        }
        if frame_length < exthdr {
            return 0;
        }
        offset += exthdr;
        frame_length -= exthdr;
    }

    while frame_length > 10 {
        let tag_name = fourcc([
            peek[offset],
            peek[offset + 1],
            peek[offset + 2],
            peek[offset + 3],
        ]);
        let frame_size =
            id3_read_size(&peek[offset + 4..offset + 8], id3_major != 3) as usize;
        if frame_size > frame_length - 10 {
            break;
        }
        if frame_size != 0 {
            id3_handle_tag(meta, tag_name, &peek[offset + 10..offset + 10 + frame_size]);
        }
        offset += frame_size + 10;
        frame_length -= frame_size + 10;
    }

    total_size
}

/// Processes a 3GPP / ETSI TS 126 244 `ID32` metadata box (`SetupID3v2Meta`).
pub fn setup_id3v2_meta(meta: &mut VlcMeta, p_box: &Mp4Box) {
    let Some(p_binary) = p_box.find_child(ATOM_ID32) else {
        return;
    };
    let Mp4BoxPayload::Binary(ref blob) = p_binary.payload else {
        return;
    };
    if blob.len() < 6 + 20 + 1 {
        return;
    }
    id3tag_parse(&blob[6..], meta);
}

/// Extracts all MP4 metadata from an `udta` or `ilst` container box (`SetupMeta`).
pub fn setup_meta(
    meta: &mut VlcMeta,
    udta_or_ilst: &Mp4Box,
    parent: Option<&Mp4Box>,
    mut itunes_cb: Option<&mut dyn FnMut(&QtItunesTripletData)>,
) {
    let handler = if parent.is_some() {
        udta_or_ilst.handler
    } else {
        0
    };

    let keys = parent
        .and_then(|p| p.find_child(ATOM_KEYS))
        .and_then(|k| match k.payload {
            Mp4BoxPayload::Keys(ref inner) => Some(inner),
            _ => None,
        });

    for p_box in &udta_or_ilst.children {
        match handler {
            HANDLER_MDTA => setup_mdta_meta(meta, p_box, keys),
            HANDLER_ID32 => setup_id3v2_meta(meta, p_box),
            _ => {
                let cb_opt = match itunes_cb.as_mut() {
                    Some(cb) => Some(&mut **cb as &mut dyn FnMut(&QtItunesTripletData)),
                    None => None,
                };
                setup_mdir_meta(meta, p_box, Some(udta_or_ilst.box_type), cb_opt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_data_box(wkt: DataWellKnownType, blob: Vec<u8>) -> Mp4Box {
        let mut b = Mp4Box::new(ATOM_DATA);
        b.payload = Mp4BoxPayload::Data(Mp4BoxDataData {
            well_known_type: wkt,
            locale_country: 0,
            locale_language: 0,
            blob,
        });
        b
    }

    #[test]
    fn test_qt_language_code_and_xa9_mapping() {
        assert_eq!(decode_qt_language_code(0), Some((*b"eng", true)));
        assert_eq!(decode_qt_language_code(132), Some((*b"que", true)));
        // "fra" -> ((6)<<10) | ((18)<<5) | 1 = 0x1A41
        assert_eq!(decode_qt_language_code(0x1A41), Some((*b"fra", false)));
        // "und"
        assert_eq!(decode_qt_language_code(0x55C4), None);

        let (ty, key) = atom_xa9_to_meta(ATOM_0XA9_NAM);
        assert_eq!(ty, Some(VlcMetaType::Title));
        assert_eq!(key, None);
        assert_eq!(apple_name_to_meta("displayname"), (Some(VlcMetaType::NowPlaying), None));
        assert_eq!(apple_name_to_meta("keywords"), (None, Some("Keywords")));
    }

    #[test]
    fn test_mdir_tags_and_intl_strings() {
        let mut ilst = Mp4Box::new(fourcc(*b"ilst"));
        ilst.handler = HANDLER_MDIR;

        let mut nam = Mp4Box::new(ATOM_0XA9_NAM);
        nam.children.push(make_data_box(DataWellKnownType::Utf8, b"Hello MP4".to_vec()));
        ilst.children.push(nam);

        let mut trkn = Mp4Box::new(ATOM_TRKN);
        trkn.children.push(make_data_box(
            DataWellKnownType::Reserved,
            vec![0, 0, 0, 3, 0, 12, 0, 0],
        ));
        ilst.children.push(trkn);

        let mut gnre = Mp4Box::new(ATOM_GNRE);
        gnre.children
            .push(make_data_box(DataWellKnownType::Reserved, vec![0, 18])); // 18 -> Rock
        ilst.children.push(gnre);

        let parent = Mp4Box::new(fourcc(*b"meta"));
        let mut meta = VlcMeta::new();
        setup_meta(&mut meta, &ilst, Some(&parent), None);

        assert_eq!(meta.get("Title"), Some("Hello MP4"));
        assert_eq!(meta.get("Track number"), Some("3"));
        assert_eq!(meta.get("Number of Tracks"), Some("12"));
        assert_eq!(meta.get("Genre"), Some("Rock"));

        // International udta strings (two entries: eng + fra)
        let mut udta = Mp4Box::new(ATOM_UDTA);
        let mut cmt = Mp4Box::new(ATOM_0XA9_CMT);
        let mut blob = Vec::new();
        blob.extend_from_slice(&4u16.to_be_bytes());
        blob.extend_from_slice(&0u16.to_be_bytes()); // Mac English ("eng")
        blob.extend_from_slice(b"Note");
        blob.extend_from_slice(&5u16.to_be_bytes());
        blob.extend_from_slice(&0x1A41u16.to_be_bytes()); // ISO "fra" UTF-8
        blob.extend_from_slice(b"Salut");
        cmt.payload = Mp4BoxPayload::Binary(blob);
        udta.children.push(cmt);

        let mut meta_udta = VlcMeta::new();
        setup_meta(&mut meta_udta, &udta, None, None);
        assert_eq!(meta_udta.get("Description"), Some("Note"));
        assert_eq!(meta_udta.get("Description (fra)"), Some("Salut"));
    }

    #[test]
    fn test_itunes_triplets_and_mdta_keys() {
        let mut itun_smpb = Mp4Box::new(ATOM_ITUN);
        let mut mean = Mp4Box::new(ATOM_MEAN);
        mean.payload = Mp4BoxPayload::Binary(b"\0\0\0\0com.apple.iTunes".to_vec());
        let mut name = Mp4Box::new(ATOM_NAME);
        name.payload = Mp4BoxPayload::Binary(b"\0\0\0\0iTunSMPB".to_vec());
        let data = make_data_box(
            DataWellKnownType::Utf8,
            b" 00000000 00000840 00000180 00000000000AC440".to_vec(),
        );
        itun_smpb.children.extend([mean, name, data]);

        let mut itun_rg = Mp4Box::new(ATOM_ITUN);
        let mut mean_rg = Mp4Box::new(ATOM_MEAN);
        mean_rg.payload = Mp4BoxPayload::Binary(b"\0\0\0\0com.apple.iTunes".to_vec());
        let mut name_rg = Mp4Box::new(ATOM_NAME);
        name_rg.payload = Mp4BoxPayload::Binary(b"\0\0\0\0REPLAYGAIN_TRACK_GAIN".to_vec());
        let data_rg = make_data_box(DataWellKnownType::Utf8, b"-6.50 dB".to_vec());
        itun_rg.children.extend([mean_rg, name_rg, data_rg]);

        let mut ilst = Mp4Box::new(fourcc(*b"ilst"));
        ilst.handler = HANDLER_MDIR;
        ilst.children.extend([itun_smpb, itun_rg]);

        let parent = Mp4Box::new(fourcc(*b"meta"));
        let mut meta = VlcMeta::new();
        let mut captured = Vec::new();
        setup_meta(
            &mut meta,
            &ilst,
            Some(&parent),
            Some(&mut |triplet| captured.push(*triplet)),
        );

        assert_eq!(meta.get("REPLAYGAIN_TRACK_GAIN"), Some("-6.50 dB"));
        assert_eq!(
            captured,
            vec![QtItunesTripletData::Smpb {
                delay: 0x840,
                padding: 0x180,
                original_samplescount: 0xAC440,
            }]
        );

        // MDTA keys lookup
        let mut meta_box = Mp4Box::new(fourcc(*b"meta"));
        let mut keys_box = Mp4Box::new(ATOM_KEYS);
        keys_box.payload = Mp4BoxPayload::Keys(Mp4BoxDataKeys {
            entries: vec![Mp4KeysEntry {
                namespace: HANDLER_MDTA,
                value: "com.apple.quicktime.artist".to_string(),
            }],
        });
        meta_box.children.push(keys_box);

        let mut mdta_ilst = Mp4Box::new(fourcc(*b"ilst"));
        mdta_ilst.handler = HANDLER_MDTA;
        let mut item = Mp4Box::new(1);
        item.index = 1;
        item.children
            .push(make_data_box(DataWellKnownType::Utf8, b"Ada".to_vec()));
        mdta_ilst.children.push(item);

        let mut mdta_meta = VlcMeta::new();
        setup_meta(&mut mdta_meta, &mdta_ilst, Some(&meta_box), None);
        assert_eq!(mdta_meta.get("Artist"), Some("Ada"));
    }

    #[test]
    fn test_id3v2_in_mp4() {
        // Build a minimal ID3v2.4 tag with TIT2 ("Hi") inside an ID32 box (6-byte 3GPP header).
        let frame_payload = b"\x03Hi"; // UTF-8
        let mut id3_body = Vec::new();
        id3_body.extend_from_slice(b"TIT2");
        id3_body.extend_from_slice(&[0, 0, 0, frame_payload.len() as u8]);
        id3_body.extend_from_slice(&[0, 0]);
        id3_body.extend_from_slice(frame_payload);
        // Pad to ensure >= 27 bytes total (6 + 21)
        id3_body.extend_from_slice(&[0u8; 8]);

        let mut blob = vec![0u8; 6];
        blob.extend_from_slice(b"ID3");
        blob.push(4); // v2.4
        blob.push(0);
        blob.push(0);
        let sz = id3_body.len() as u32;
        blob.push(((sz >> 21) & 0x7F) as u8);
        blob.push(((sz >> 14) & 0x7F) as u8);
        blob.push(((sz >> 7) & 0x7F) as u8);
        blob.push((sz & 0x7F) as u8);
        blob.extend_from_slice(&id3_body);

        let mut id32 = Mp4Box::new(ATOM_ID32);
        id32.payload = Mp4BoxPayload::Binary(blob);
        let mut wrapper = Mp4Box::new(fourcc(*b"meta"));
        wrapper.children.push(id32);

        let mut ilst = Mp4Box::new(fourcc(*b"ilst"));
        ilst.handler = HANDLER_ID32;
        ilst.children.push(wrapper);

        let parent = Mp4Box::new(fourcc(*b"root"));
        let mut meta = VlcMeta::new();
        setup_meta(&mut meta, &ilst, Some(&parent), None);
        assert_eq!(meta.get("Title"), Some("Hi"));
    }
}
