//! Pure-Rust port of upstream `videolan/vlc` `modules/gui/qt/medialibrary/mlqueryparams.cpp`
//! (and its companion header contract `mlqueryparams.hpp` / `vlc_ml_query_params_t`).
//!
//! Preserves upstream VideoLAN provenance:
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//! / GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// Sorting criteria for medialibrary queries (`vlc_ml_sorting_criteria_t` in
/// `include/vlc_media_library.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlSortingCriteria {
    /// Default sorting depends on the entity type (track/disc number for album
    /// tracks; alphabetical order for others).
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    FileName = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

impl VlcMlSortingCriteria {
    /// Converts a raw integer sorting criterion into [`VlcMlSortingCriteria`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Default),
            1 => Some(Self::Alpha),
            2 => Some(Self::Duration),
            3 => Some(Self::InsertionDate),
            4 => Some(Self::LastModificationDate),
            5 => Some(Self::ReleaseDate),
            6 => Some(Self::FileSize),
            7 => Some(Self::Artist),
            8 => Some(Self::PlayCount),
            9 => Some(Self::Album),
            10 => Some(Self::FileName),
            11 => Some(Self::TrackNumber),
            12 => Some(Self::Rating),
            13 => Some(Self::TrackNumberAlbumReleaseYear),
            _ => None,
        }
    }

    /// Returns the raw discriminant matching `vlc_ml_sorting_criteria_t`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Generic parameter view for medialibrary queries (`vlc_ml_query_params_t`).
///
/// Mirrors the C struct produced by `vlc_ml_query_params_create()` and
/// returned by `MLQueryParams::toCQueryParams() const`. The borrowed
/// `psz_pattern` slice remains valid as long as the owning [`MlQueryParams`]
/// instance is alive.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams<'a> {
    pub psz_pattern: Option<&'a str>,
    pub i_nb_results: u32,
    pub i_offset: u32,
    pub i_sort: VlcMlSortingCriteria,
    pub b_desc: bool,
    pub b_favorite_only: bool,
    pub b_public_only: bool,
}

/// Default-initializes a [`VlcMlQueryParams`] (`vlc_ml_query_params_create()`).
pub const fn vlc_ml_query_params_create<'a>() -> VlcMlQueryParams<'a> {
    VlcMlQueryParams {
        psz_pattern: None,
        i_nb_results: 0,
        i_offset: 0,
        i_sort: VlcMlSortingCriteria::Default,
        b_desc: false,
        b_favorite_only: false,
        b_public_only: false,
    }
}

/// Owned Rust counterpart of `MLQueryParams` (`modules/gui/qt/medialibrary/mlqueryparams.hpp`
/// & `.cpp`), storing UTF-8 search parameters so they can be freely moved or cloned.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlQueryParams {
    search_pattern_utf8: Option<String>,
    nb_results: u32,
    offset: u32,
    sort: VlcMlSortingCriteria,
    desc: bool,
}

impl MlQueryParams {
    /// Constructs an [`MlQueryParams`] matching the 5-argument C++ constructor
    /// `MLQueryParams(QByteArray searchPatternUtf8, vlc_ml_sorting_criteria_t sort, bool desc, size_t index, size_t count)`.
    ///
    /// Out-of-range `index` or `count` values saturate to `u32::MAX`. Use
    /// [`MlQueryParams::try_new`] when strict `u32` bounds checking is desired.
    pub fn new(
        search_pattern_utf8: Option<String>,
        sort: VlcMlSortingCriteria,
        desc: bool,
        index: usize,
        count: usize,
    ) -> Self {
        Self {
            search_pattern_utf8,
            nb_results: u32::try_from(count).unwrap_or(u32::MAX),
            offset: u32::try_from(index).unwrap_or(u32::MAX),
            sort,
            desc,
        }
    }

    /// Checked variant of [`MlQueryParams::new`] that returns [`VlcError::InvalidArg`]
    /// if `index` or `count` exceeds `u32::MAX`.
    pub fn try_new(
        search_pattern_utf8: Option<String>,
        sort: VlcMlSortingCriteria,
        desc: bool,
        index: usize,
        count: usize,
    ) -> VlcResult<Self> {
        let offset = u32::try_from(index)
            .map_err(|_| VlcError::InvalidArg("query offset exceeds u32::MAX".to_owned()))?;
        let nb_results = u32::try_from(count)
            .map_err(|_| VlcError::InvalidArg("query result count exceeds u32::MAX".to_owned()))?;
        Ok(Self {
            search_pattern_utf8,
            nb_results,
            offset,
            sort,
            desc,
        })
    }

    /// Constructs an [`MlQueryParams`] from optional raw UTF-8 bytes
    /// (preserving the `QByteArray` `isNull()` vs non-null empty `""` distinction).
    pub fn from_utf8_bytes(
        search_pattern_utf8: Option<Vec<u8>>,
        sort: VlcMlSortingCriteria,
        desc: bool,
        index: usize,
        count: usize,
    ) -> VlcResult<Self> {
        let pattern = match search_pattern_utf8 {
            Some(bytes) => Some(
                String::from_utf8(bytes)
                    .map_err(|_| VlcError::InvalidArg("searchPatternUtf8 is not valid UTF-8".to_owned()))?,
            ),
            None => None,
        };
        Self::try_new(pattern, sort, desc, index, count)
    }

    /// Constructs an [`MlQueryParams`] matching the 3-argument C++ delegating constructor
    /// `MLQueryParams(QByteArray patternUtf8, vlc_ml_sorting_criteria_t sort, bool desc)`.
    pub fn with_pattern_sort_desc(
        pattern_utf8: Option<String>,
        sort: VlcMlSortingCriteria,
        desc: bool,
    ) -> Self {
        Self::new(pattern_utf8, sort, desc, 0, 0)
    }

    /// Exposes the [`MlQueryParams`] content as a [`VlcMlQueryParams`] view.
    ///
    /// Direct port of `MLQueryParams::toCQueryParams() const`.
    /// When `search_pattern_utf8` is `None` (analogous to `searchPatternUtf8.isNull()`),
    /// `psz_pattern` remains `None` (`NULL`); when `Some("")`, `psz_pattern` is `Some("")`.
    pub fn to_c_query_params(&self) -> VlcMlQueryParams<'_> {
        let mut params = vlc_ml_query_params_create();
        if let Some(pattern) = self.search_pattern_utf8.as_deref() {
            params.psz_pattern = Some(pattern);
        }
        params.i_nb_results = self.nb_results;
        params.i_offset = self.offset;
        params.i_sort = self.sort;
        params.b_desc = self.desc;
        params
    }

    /// Returns the owned search pattern if present (non-null).
    pub fn search_pattern(&self) -> Option<&str> {
        self.search_pattern_utf8.as_deref()
    }

    /// Returns the requested maximum number of results (`nbResults`).
    pub const fn nb_results(&self) -> u32 {
        self.nb_results
    }

    /// Returns the pagination offset (`offset`).
    pub const fn offset(&self) -> u32 {
        self.offset
    }

    /// Returns the sorting criterion (`sort`).
    pub const fn sort(&self) -> VlcMlSortingCriteria {
        self.sort
    }

    /// Returns whether sorting is descending (`desc`).
    pub const fn is_desc(&self) -> bool {
        self.desc
    }
}

impl Default for MlQueryParams {
    fn default() -> Self {
        Self::with_pattern_sort_desc(None, VlcMlSortingCriteria::Default, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_query_params_matches_vlc_ml_query_params_create() {
        let created = vlc_ml_query_params_create();
        assert_eq!(created.psz_pattern, None);
        assert_eq!(created.i_nb_results, 0);
        assert_eq!(created.i_offset, 0);
        assert_eq!(created.i_sort, VlcMlSortingCriteria::Default);
        assert!(!created.b_desc);
        assert!(!created.b_favorite_only);
        assert!(!created.b_public_only);

        let owned = MlQueryParams::default();
        assert_eq!(owned.to_c_query_params(), created);
    }

    #[test]
    fn to_c_query_params_preserves_null_vs_empty_and_fields() {
        let with_pattern = MlQueryParams::new(
            Some("beethoven".to_owned()),
            VlcMlSortingCriteria::Album,
            true,
            25,
            50,
        );
        let c_params = with_pattern.to_c_query_params();
        assert_eq!(c_params.psz_pattern, Some("beethoven"));
        assert_eq!(c_params.i_offset, 25);
        assert_eq!(c_params.i_nb_results, 50);
        assert_eq!(c_params.i_sort, VlcMlSortingCriteria::Album);
        assert!(c_params.b_desc);
        assert!(!c_params.b_favorite_only);
        assert!(!c_params.b_public_only);

        // Non-null empty QByteArray("") maps to Some(""), distinct from null (None).
        let with_empty = MlQueryParams::with_pattern_sort_desc(
            Some(String::new()),
            VlcMlSortingCriteria::Alpha,
            false,
        );
        let empty_c_params = with_empty.to_c_query_params();
        assert_eq!(empty_c_params.psz_pattern, Some(""));
        assert_eq!(empty_c_params.i_offset, 0);
        assert_eq!(empty_c_params.i_nb_results, 0);
        assert_eq!(empty_c_params.i_sort, VlcMlSortingCriteria::Alpha);
        assert!(!empty_c_params.b_desc);
    }

    #[test]
    fn utf8_validation_and_bounds_checks() {
        let valid = MlQueryParams::from_utf8_bytes(
            Some(b"jazz".to_vec()),
            VlcMlSortingCriteria::Artist,
            false,
            10,
            20,
        )
        .expect("valid UTF-8 bytes should succeed");
        assert_eq!(valid.search_pattern(), Some("jazz"));
        assert_eq!(valid.offset(), 10);
        assert_eq!(valid.nb_results(), 20);
        assert_eq!(valid.sort(), VlcMlSortingCriteria::Artist);
        assert!(!valid.is_desc());

        let invalid_utf8 = MlQueryParams::from_utf8_bytes(
            Some(vec![0xff, 0xfe]),
            VlcMlSortingCriteria::Default,
            false,
            0,
            0,
        );
        assert!(matches!(invalid_utf8, Err(VlcError::InvalidArg(_))));

        if usize::BITS > 32 {
            let overflow = MlQueryParams::try_new(
                None,
                VlcMlSortingCriteria::Default,
                false,
                (u32::MAX as usize) + 1,
                1,
            );
            assert!(matches!(overflow, Err(VlcError::InvalidArg(_))));
        }
    }

    #[test]
    fn sorting_criteria_roundtrip() {
        for raw in 0..=13 {
            let criteria = VlcMlSortingCriteria::from_raw(raw).expect("valid discriminant");
            assert_eq!(criteria.as_raw(), raw);
        }
        assert_eq!(VlcMlSortingCriteria::from_raw(-1), None);
        assert_eq!(VlcMlSortingCriteria::from_raw(14), None);
    }
}
