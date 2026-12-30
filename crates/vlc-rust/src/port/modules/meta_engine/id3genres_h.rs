//! ID3 genre table ported from upstream `videolan/vlc`:
//! `modules/meta_engine/ID3Genres.h`.
//!
//! Copyright (C) 2002-2003 VLC authors and VideoLAN
//!
//! Authors:
//! - Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - John Freed <okvlc@johnfreed.com>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

/// Number of standard and Winamp-extended ID3v1/ID3v2 genre entries (`ID3_GENRES_COUNT`).
pub const ID3_GENRES_COUNT: usize = 148;

/// Static lookup table of ID3 genre strings indexed by ID3v1 genre code (`ID3_ppsz_genres`).
///
/// Indices `0..=79` correspond to the original ID3v1 specification, and
/// `80..=147` correspond to the Winamp/ID3v2.3+ extensions.
pub const ID3_PPSZ_GENRES: [&str; ID3_GENRES_COUNT] = [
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

/// Returns the ID3 genre string for `genre_id` if `genre_id < ID3_GENRES_COUNT`.
#[inline]
pub const fn id3_genre_name(genre_id: usize) -> Option<&'static str> {
    if genre_id < ID3_GENRES_COUNT {
        Some(ID3_PPSZ_GENRES[genre_id])
    } else {
        None
    }
}

/// Finds the ID3 genre index matching `name` using ASCII case-insensitive comparison.
pub fn id3_genre_index(name: &str) -> Option<usize> {
    ID3_PPSZ_GENRES
        .iter()
        .position(|&genre| genre.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_count_and_boundaries() {
        assert_eq!(ID3_GENRES_COUNT, 148);
        assert_eq!(ID3_PPSZ_GENRES.len(), ID3_GENRES_COUNT);
        assert_eq!(id3_genre_name(0), Some("Blues"));
        assert_eq!(id3_genre_name(17), Some("Rock"));
        assert_eq!(id3_genre_name(79), Some("Hard Rock"));
        assert_eq!(id3_genre_name(80), Some("Folk"));
        assert_eq!(id3_genre_name(147), Some("Synthpop"));
        assert_eq!(id3_genre_name(ID3_GENRES_COUNT), None);
        assert_eq!(id3_genre_name(255), None);
    }

    #[test]
    fn winamp_extension_spellings_match_upstream() {
        assert_eq!(ID3_PPSZ_GENRES[29], "Jazz+Funk");
        assert_eq!(ID3_PPSZ_GENRES[62], "Pop/Funk");
        assert_eq!(ID3_PPSZ_GENRES[85], "Bebob");
        assert_eq!(ID3_PPSZ_GENRES[128], "Club - House");
        assert_eq!(ID3_PPSZ_GENRES[145], "Anime");
        assert_eq!(ID3_PPSZ_GENRES[146], "JPop");
    }

    #[test]
    fn reverse_lookup_is_case_insensitive_and_unique() {
        assert_eq!(id3_genre_index("Blues"), Some(0));
        assert_eq!(id3_genre_index("hip-hop"), Some(7));
        assert_eq!(id3_genre_index("SYNTHPOP"), Some(147));
        assert_eq!(id3_genre_index("Nonexistent Genre"), None);

        for (idx, &genre) in ID3_PPSZ_GENRES.iter().enumerate() {
            assert!(!genre.is_empty());
            assert_eq!(id3_genre_index(genre), Some(idx));
        }
    }
}
