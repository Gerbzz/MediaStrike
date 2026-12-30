//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlqueryparams.hpp`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/medialibrary/mlqueryparams.hpp` (GPL-2.0-or-later,
//!   Copyright (C) 2020 VLC authors and VideoLAN)
//! - `modules/gui/qt/medialibrary/mlqueryparams.cpp` (GPL-2.0-or-later)
//! - `include/vlc_media_library.h` (`vlc_ml_sorting_criteria_t`,
//!   `vlc_ml_query_params_t`, `vlc_ml_query_params_create`; LGPL-2.1-or-later,
//!   Copyright (C) 2008-2010 the VideoLAN Team and AUTHORS)

use crate::prelude::*;

/// Sorting criteria for medialibrary queries (`vlc_ml_sorting_criteria_t`).
///
/// Default depends on the entity type:
/// - By track number (and disc number) for album tracks
/// - Alphabetical order for others
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_ml_sorting_criteria_t {
    #[default]
    VLC_ML_SORTING_DEFAULT = 0,
    VLC_ML_SORTING_ALPHA,
    VLC_ML_SORTING_DURATION,
    VLC_ML_SORTING_INSERTIONDATE,
    VLC_ML_SORTING_LASTMODIFICATIONDATE,
    VLC_ML_SORTING_RELEASEDATE,
    VLC_ML_SORTING_FILESIZE,
    VLC_ML_SORTING_ARTIST,
    VLC_ML_SORTING_PLAYCOUNT,
    VLC_ML_SORTING_ALBUM,
    VLC_ML_SORTING_FILENAME,
    VLC_ML_SORTING_TRACKNUMBER,
    VLC_ML_SORTING_RATING,
    VLC_ML_SORTING_TRACKNUMBER_ALBUM_RELEASE_YEAR,
}

/// Idiomatic Rust alias for [`vlc_ml_sorting_criteria_t`].
pub type VlcMlSortingCriteria = vlc_ml_sorting_criteria_t;

/// Generic parameter set for medialibrary queries (`vlc_ml_query_params_t`).
///
/// Construct defaults via [`vlc_ml_query_params_create`] or `Default::default()`.
/// The borrowed `psz_pattern` slice remains valid for the lifetime `'a` of the
/// owning [`MLQueryParams`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct vlc_ml_query_params_t<'a> {
    pub psz_pattern: Option<&'a str>,
    pub i_nbResults: u32,
    pub i_offset: u32,
    pub i_sort: vlc_ml_sorting_criteria_t,
    pub b_desc: bool,
    pub b_favorite_only: bool,
    pub b_public_only: bool,
}

/// Idiomatic Rust alias for [`vlc_ml_query_params_t`].
pub type VlcMlQueryParams<'a> = vlc_ml_query_params_t<'a>;

impl Default for vlc_ml_query_params_t<'_> {
    fn default() -> Self {
        vlc_ml_query_params_create()
    }
}

/// Create a default [`vlc_ml_query_params_t`] instance matching upstream
/// `vlc_ml_query_params_create()`.
pub const fn vlc_ml_query_params_create<'a>() -> vlc_ml_query_params_t<'a> {
    vlc_ml_query_params_t {
        psz_pattern: None,
        i_nbResults: 0,
        i_offset: 0,
        i_sort: vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DEFAULT,
        b_desc: false,
        b_favorite_only: false,
        b_public_only: false,
    }
}

/// Owned version of `vlc_ml_query_params_t`, so that it can be moved or cloned.
///
/// Mirrors `MLQueryParams` from `modules/gui/qt/medialibrary/mlqueryparams.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLQueryParams {
    search_pattern_utf8: Option<String>,
    nb_results: u32,
    offset: u32,
    sort: vlc_ml_sorting_criteria_t,
    desc: bool,
}

impl MLQueryParams {
    /// Construct query parameters with explicit pagination (`index`, `count`).
    ///
    /// Mirrors `MLQueryParams(QByteArray searchPatternUtf8, vlc_ml_sorting_criteria_t sort, bool desc, size_t index, size_t count)`.
    /// Passing `None` corresponds to a null `QByteArray` (`psz_pattern = None`);
    /// passing `Some(String::new())` corresponds to a non-null empty `QByteArray`.
    pub fn new(
        search_pattern_utf8: Option<String>,
        sort: vlc_ml_sorting_criteria_t,
        desc: bool,
        index: usize,
        count: usize,
    ) -> Self {
        Self {
            search_pattern_utf8,
            nb_results: count as u32,
            offset: index as u32,
            sort,
            desc,
        }
    }

    /// Construct query parameters without pagination (`index = 0`, `count = 0`).
    ///
    /// Mirrors `MLQueryParams(QByteArray patternUtf8, vlc_ml_sorting_criteria_t sort, bool desc)`.
    pub fn unpaged(
        pattern_utf8: Option<String>,
        sort: vlc_ml_sorting_criteria_t,
        desc: bool,
    ) -> Self {
        Self::new(pattern_utf8, sort, desc, 0, 0)
    }

    /// Checked constructor from raw UTF-8 bytes and `usize` pagination bounds.
    ///
    /// Returns [`VlcError::InvalidArg`] if `search_pattern_utf8` is not valid
    /// UTF-8 or if `index` / `count` exceeds `u32::MAX`.
    pub fn try_from_utf8_bytes(
        search_pattern_utf8: Option<Vec<u8>>,
        sort: vlc_ml_sorting_criteria_t,
        desc: bool,
        index: usize,
        count: usize,
    ) -> VlcResult<Self> {
        let pattern = match search_pattern_utf8 {
            Some(bytes) => Some(
                String::from_utf8(bytes)
                    .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 search pattern: {e}")))?,
            ),
            None => None,
        };
        let nb_results = u32::try_from(count)
            .map_err(|_| VlcError::InvalidArg(format!("result count {count} exceeds u32::MAX")))?;
        let offset = u32::try_from(index)
            .map_err(|_| VlcError::InvalidArg(format!("offset {index} exceeds u32::MAX")))?;
        Ok(Self {
            search_pattern_utf8: pattern,
            nb_results,
            offset,
            sort,
            desc,
        })
    }

    /// Expose the `MLQueryParams` content as a borrowed [`vlc_ml_query_params_t`].
    ///
    /// The returned value is valid as long as this `MLQueryParams` instance is alive.
    pub fn to_c_query_params(&self) -> vlc_ml_query_params_t<'_> {
        let mut params = vlc_ml_query_params_create();
        if let Some(ref pattern) = self.search_pattern_utf8 {
            params.psz_pattern = Some(pattern.as_str());
        }
        params.i_nbResults = self.nb_results;
        params.i_offset = self.offset;
        params.i_sort = self.sort;
        params.b_desc = self.desc;
        params
    }

    /// C++ naming alias for [`Self::to_c_query_params`].
    pub fn toCQueryParams(&self) -> vlc_ml_query_params_t<'_> {
        self.to_c_query_params()
    }

    /// Return the owned UTF-8 search pattern, if present.
    pub fn search_pattern_utf8(&self) -> Option<&str> {
        self.search_pattern_utf8.as_deref()
    }

    /// Return the requested maximum number of results (`0` means unbounded).
    pub const fn nb_results(&self) -> u32 {
        self.nb_results
    }

    /// Return the pagination offset.
    pub const fn offset(&self) -> u32 {
        self.offset
    }

    /// Return the sorting criteria.
    pub const fn sort(&self) -> vlc_ml_sorting_criteria_t {
        self.sort
    }

    /// Return whether sorting is descending.
    pub const fn desc(&self) -> bool {
        self.desc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_c_query_params_matches_create() {
        let created = vlc_ml_query_params_create();
        let defaulted = vlc_ml_query_params_t::default();
        assert_eq!(created, defaulted);
        assert_eq!(created.psz_pattern, None);
        assert_eq!(created.i_nbResults, 0);
        assert_eq!(created.i_offset, 0);
        assert_eq!(created.i_sort, vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DEFAULT);
        assert!(!created.b_desc);
        assert!(!created.b_favorite_only);
        assert!(!created.b_public_only);
    }

    #[test]
    fn paged_and_unpaged_to_c_query_params() {
        let paged = MLQueryParams::new(
            Some("beethoven".to_owned()),
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ARTIST,
            true,
            25,
            50,
        );
        let c_paged = paged.toCQueryParams();
        assert_eq!(c_paged.psz_pattern, Some("beethoven"));
        assert_eq!(c_paged.i_offset, 25);
        assert_eq!(c_paged.i_nbResults, 50);
        assert_eq!(c_paged.i_sort, vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ARTIST);
        assert!(c_paged.b_desc);
        assert!(!c_paged.b_favorite_only);
        assert!(!c_paged.b_public_only);

        let unpaged = MLQueryParams::unpaged(
            Some("symphony".to_owned()),
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DURATION,
            false,
        );
        let c_unpaged = unpaged.to_c_query_params();
        assert_eq!(c_unpaged.psz_pattern, Some("symphony"));
        assert_eq!(c_unpaged.i_offset, 0);
        assert_eq!(c_unpaged.i_nbResults, 0);
        assert_eq!(
            c_unpaged.i_sort,
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DURATION
        );
        assert!(!c_unpaged.b_desc);
    }

    #[test]
    fn null_vs_empty_pattern_semantics() {
        let null_pat = MLQueryParams::unpaged(
            None,
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ALPHA,
            false,
        );
        assert_eq!(null_pat.to_c_query_params().psz_pattern, None);
        assert_eq!(null_pat.search_pattern_utf8(), None);

        let empty_pat = MLQueryParams::unpaged(
            Some(String::new()),
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ALPHA,
            false,
        );
        assert_eq!(empty_pat.to_c_query_params().psz_pattern, Some(""));
        assert_eq!(empty_pat.search_pattern_utf8(), Some(""));
    }

    #[test]
    fn try_from_utf8_bytes_validates_utf8_and_bounds() {
        let ok = MLQueryParams::try_from_utf8_bytes(
            Some("café".as_bytes().to_vec()),
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ALBUM,
            true,
            10,
            20,
        )
        .expect("valid UTF-8 and u32 bounds should succeed");
        assert_eq!(ok.search_pattern_utf8(), Some("café"));
        assert_eq!(ok.offset(), 10);
        assert_eq!(ok.nb_results(), 20);
        assert_eq!(ok.sort(), vlc_ml_sorting_criteria_t::VLC_ML_SORTING_ALBUM);
        assert!(ok.desc());

        let bad_utf8 = MLQueryParams::try_from_utf8_bytes(
            Some(vec![0xff, 0xfe]),
            vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DEFAULT,
            false,
            0,
            0,
        );
        assert!(matches!(bad_utf8, Err(VlcError::InvalidArg(_))));

        if let Some(overflow) = (u32::MAX as usize).checked_add(1) {
            let bad_count = MLQueryParams::try_from_utf8_bytes(
                None,
                vlc_ml_sorting_criteria_t::VLC_ML_SORTING_DEFAULT,
                false,
                0,
                overflow,
            );
            assert!(matches!(bad_count, Err(VlcError::InvalidArg(_))));
        }
    }
}
