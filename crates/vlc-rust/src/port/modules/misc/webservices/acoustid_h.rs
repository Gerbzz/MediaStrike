//! Pure-Rust port of `videolan/vlc` `modules/misc/webservices/acoustid.h`.
//!
//! AcoustID webservice parser data structures, constants, and lookup interface.
//!
//! Upstream provenance:
//! - Source: `modules/misc/webservices/acoustid.h`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Default VideoLAN anonymized AcoustID proxy host (`ACOUSTID_ANON_SERVER`).
pub const ACOUSTID_ANON_SERVER: &str = "fingerprint.videolan.org";

/// Default path on the VideoLAN anonymized AcoustID proxy (`ACOUSTID_ANON_SERVER_PATH`).
pub const ACOUSTID_ANON_SERVER_PATH: &str = "/acoustid.php";

/// Fixed byte length of a MusicBrainz recording UUID (`MB_ID_SIZE`).
pub const MB_ID_SIZE: usize = 36;

/// Single MusicBrainz recording match associated with an AcoustID result (`acoustid_mb_result_t`).
#[derive(Clone, PartialEq, Eq)]
pub struct AcoustidMbResult {
    /// Primary artist name (`psz_artist`), if present.
    pub psz_artist: Option<String>,
    /// Recording title (`psz_title`), if present.
    pub psz_title: Option<String>,
    /// Fixed 36-byte MusicBrainz recording UUID buffer (`s_musicbrainz_id`).
    pub s_musicbrainz_id: [u8; MB_ID_SIZE],
}

/// Upstream C type alias for [`AcoustidMbResult`].
#[allow(non_camel_case_types)]
pub type acoustid_mb_result_t = AcoustidMbResult;

impl Default for AcoustidMbResult {
    fn default() -> Self {
        Self {
            psz_artist: None,
            psz_title: None,
            s_musicbrainz_id: [0u8; MB_ID_SIZE],
        }
    }
}

impl fmt::Debug for AcoustidMbResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let end = self
            .s_musicbrainz_id
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(MB_ID_SIZE);
        let mb_id = String::from_utf8_lossy(&self.s_musicbrainz_id[..end]);
        f.debug_struct("AcoustidMbResult")
            .field("psz_artist", &self.psz_artist)
            .field("psz_title", &self.psz_title)
            .field("s_musicbrainz_id", &mb_id)
            .finish()
    }
}

impl AcoustidMbResult {
    /// Creates an empty [`AcoustidMbResult`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the MusicBrainz ID as a UTF-8 string slice (trimmed at the first NUL byte),
    /// or `None` if empty or not valid UTF-8.
    pub fn musicbrainz_id(&self) -> Option<&str> {
        let end = self
            .s_musicbrainz_id
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(MB_ID_SIZE);
        if end == 0 {
            return None;
        }
        std::str::from_utf8(&self.s_musicbrainz_id[..end]).ok()
    }

    /// Copies up to [`MB_ID_SIZE`] bytes of `id` into `s_musicbrainz_id`, zero-padding any remainder.
    pub fn set_musicbrainz_id(&mut self, id: &str) {
        self.s_musicbrainz_id = [0u8; MB_ID_SIZE];
        let bytes = id.as_bytes();
        let len = bytes.len().min(MB_ID_SIZE);
        self.s_musicbrainz_id[..len].copy_from_slice(&bytes[..len]);
    }

    /// Clears artist, title, and MusicBrainz ID fields.
    pub fn release(&mut self) {
        self.psz_artist = None;
        self.psz_title = None;
        self.s_musicbrainz_id = [0u8; MB_ID_SIZE];
    }
}

/// Single AcoustID lookup match and its associated MusicBrainz recordings (`acoustid_result_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcoustidResult {
    /// Match confidence score (`d_score`), typically in `[0.0, 1.0]`.
    pub d_score: f64,
    /// AcoustID UUID (`psz_id`), if present.
    pub psz_id: Option<String>,
    /// Matched MusicBrainz recordings (`recordings.p_recordings` / `recordings.count`).
    pub recordings: Vec<AcoustidMbResult>,
}

/// Upstream C type alias for [`AcoustidResult`].
#[allow(non_camel_case_types)]
pub type acoustid_result_t = AcoustidResult;

impl AcoustidResult {
    /// Creates an empty [`AcoustidResult`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of matched MusicBrainz recordings (`recordings.count`).
    pub fn recordings_count(&self) -> usize {
        self.recordings.len()
    }

    /// Releases owned fields and clears all recordings (`acoustid_result_release`).
    pub fn release(&mut self) {
        acoustid_result_release(self);
    }
}

/// Collection of AcoustID lookup results (`acoustid_results_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcoustidResults {
    /// Result entries (`p_results`).
    pub p_results: Vec<AcoustidResult>,
}

/// Upstream C type alias for [`AcoustidResults`].
#[allow(non_camel_case_types)]
pub type acoustid_results_t = AcoustidResults;

impl AcoustidResults {
    /// Creates an empty [`AcoustidResults`] collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of AcoustID results (`count`).
    pub fn count(&self) -> usize {
        self.p_results.len()
    }

    /// Returns `true` when there are no results.
    pub fn is_empty(&self) -> bool {
        self.p_results.is_empty()
    }

    /// Releases every contained result and empties the collection.
    pub fn release(&mut self) {
        for result in &mut self.p_results {
            acoustid_result_release(result);
        }
        self.p_results.clear();
    }
}

/// Chromaprint audio fingerprint query and its populated lookup results (`acoustid_fingerprint_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcoustidFingerprint {
    /// Encoded Chromaprint fingerprint string (`psz_fingerprint`).
    pub psz_fingerprint: Option<String>,
    /// Track duration in seconds (`i_duration`).
    pub i_duration: u32,
    /// Lookup results populated by [`acoustid_lookup_fingerprint`].
    pub results: AcoustidResults,
}

/// Upstream C type alias for [`AcoustidFingerprint`].
#[allow(non_camel_case_types)]
pub type acoustid_fingerprint_t = AcoustidFingerprint;

impl AcoustidFingerprint {
    /// Creates a new [`AcoustidFingerprint`] query with empty results.
    pub fn new(fingerprint: Option<String>, duration_sec: u32) -> Self {
        Self {
            psz_fingerprint: fingerprint,
            i_duration: duration_sec,
            results: AcoustidResults::new(),
        }
    }
}

/// AcoustID webservice configuration (`acoustid_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AcoustidConfig {
    /// Custom AcoustID server hostname (`psz_server`). When `None`, uses the VideoLAN proxy.
    pub psz_server: Option<String>,
    /// AcoustID client API key (`psz_apikey`) used with custom servers.
    pub psz_apikey: Option<String>,
}

/// Upstream C type alias for [`AcoustidConfig`].
#[allow(non_camel_case_types)]
pub type acoustid_config_t = AcoustidConfig;

impl AcoustidConfig {
    /// Creates a new [`AcoustidConfig`].
    pub fn new(server: Option<String>, apikey: Option<String>) -> Self {
        Self {
            psz_server: server,
            psz_apikey: apikey,
        }
    }

    /// Returns `true` when queries route through the anonymized VideoLAN proxy.
    pub fn is_anonymous(&self) -> bool {
        self.psz_server.is_none()
    }

    /// Builds the HTTPS lookup URL for `data`, or returns `None` if `data.psz_fingerprint` is absent.
    pub fn lookup_url(&self, data: &AcoustidFingerprint) -> Option<String> {
        let fingerprint = data.psz_fingerprint.as_deref()?;
        if let Some(server) = self.psz_server.as_deref() {
            let apikey = self.psz_apikey.as_deref().unwrap_or("");
            Some(format!(
                "https://{server}/v2/lookup?client={apikey}&meta=recordings+tracks+usermeta+releases&duration={}&fingerprint={fingerprint}",
                data.i_duration
            ))
        } else {
            Some(format!(
                "https://{ACOUSTID_ANON_SERVER}{ACOUSTID_ANON_SERVER_PATH}?meta=recordings+tracks+usermeta+releases&duration={}&fingerprint={fingerprint}",
                data.i_duration
            ))
        }
    }
}

/// Backend contract for executing an AcoustID fingerprint lookup (`acoustid_lookup_fingerprint`).
pub trait AcoustidService {
    /// Executes an AcoustID lookup for `data` using `config` and populates `data.results`.
    fn lookup_fingerprint(
        &mut self,
        config: &AcoustidConfig,
        data: &mut AcoustidFingerprint,
    ) -> VlcResult<()>;
}

/// Builds the AcoustID lookup URL for `config` and `data`, returning `None` if no fingerprint is set.
pub fn build_acoustid_lookup_url(
    config: &AcoustidConfig,
    data: &AcoustidFingerprint,
) -> Option<String> {
    config.lookup_url(data)
}

/// Queries the AcoustID webservice for `data` (`acoustid_lookup_fingerprint`).
///
/// Mirrors upstream behavior: if `data.psz_fingerprint` is `None`, returns `Ok(())` immediately
/// without contacting `service`.
pub fn acoustid_lookup_fingerprint<S: AcoustidService>(
    service: &mut S,
    config: &AcoustidConfig,
    data: &mut AcoustidFingerprint,
) -> VlcResult<()> {
    if data.psz_fingerprint.is_none() {
        return Ok(());
    }
    service.lookup_fingerprint(config, data)
}

/// Releases the owned strings and recordings inside an [`AcoustidResult`] (`acoustid_result_release`).
pub fn acoustid_result_release(result: &mut AcoustidResult) {
    result.psz_id = None;
    for recording in &mut result.recordings {
        recording.release();
    }
    result.recordings.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAcoustidService {
        calls: usize,
        last_url: Option<String>,
    }

    impl AcoustidService for MockAcoustidService {
        fn lookup_fingerprint(
            &mut self,
            config: &AcoustidConfig,
            data: &mut AcoustidFingerprint,
        ) -> VlcResult<()> {
            self.calls += 1;
            self.last_url = config.lookup_url(data);
            let mut rec = AcoustidMbResult::new();
            rec.psz_artist = Some("Artist".to_owned());
            rec.psz_title = Some("Title".to_owned());
            rec.set_musicbrainz_id("12345678-1234-1234-1234-1234567890ab");
            data.results.p_results.push(AcoustidResult {
                d_score: 0.95,
                psz_id: Some("acoustid-uuid".to_owned()),
                recordings: vec![rec],
            });
            Ok(())
        }
    }

    #[test]
    fn constants_match_upstream() {
        assert_eq!(ACOUSTID_ANON_SERVER, "fingerprint.videolan.org");
        assert_eq!(ACOUSTID_ANON_SERVER_PATH, "/acoustid.php");
        assert_eq!(MB_ID_SIZE, 36);
    }

    #[test]
    fn musicbrainz_id_roundtrip_and_truncation() {
        let mut rec = AcoustidMbResult::default();
        assert_eq!(rec.musicbrainz_id(), None);

        let uuid = "12345678-1234-5678-90ab-1234567890ab";
        rec.set_musicbrainz_id(uuid);
        assert_eq!(rec.musicbrainz_id(), Some(uuid));

        let too_long = "12345678-1234-5678-90ab-1234567890ab-extra";
        rec.set_musicbrainz_id(too_long);
        assert_eq!(rec.musicbrainz_id(), Some(uuid));

        rec.release();
        assert_eq!(rec.musicbrainz_id(), None);
        assert!(rec.psz_artist.is_none());
        assert!(rec.psz_title.is_none());
    }

    #[test]
    fn lookup_url_formatting() {
        let empty = AcoustidFingerprint::new(None, 120);
        let anon_cfg = AcoustidConfig::default();
        assert!(anon_cfg.is_anonymous());
        assert_eq!(build_acoustid_lookup_url(&anon_cfg, &empty), None);

        let fp = AcoustidFingerprint::new(Some("AQAA".to_owned()), 215);
        assert_eq!(
            build_acoustid_lookup_url(&anon_cfg, &fp).as_deref(),
            Some(
                "https://fingerprint.videolan.org/acoustid.php?meta=recordings+tracks+usermeta+releases&duration=215&fingerprint=AQAA"
            )
        );

        let custom_cfg = AcoustidConfig::new(
            Some("api.acoustid.org".to_owned()),
            Some("secret-key".to_owned()),
        );
        assert!(!custom_cfg.is_anonymous());
        assert_eq!(
            build_acoustid_lookup_url(&custom_cfg, &fp).as_deref(),
            Some(
                "https://api.acoustid.org/v2/lookup?client=secret-key&meta=recordings+tracks+usermeta+releases&duration=215&fingerprint=AQAA"
            )
        );
    }

    #[test]
    fn release_and_lookup_contract() {
        let mut service = MockAcoustidService {
            calls: 0,
            last_url: None,
        };
        let cfg = AcoustidConfig::default();

        let mut no_fp = AcoustidFingerprint::new(None, 10);
        acoustid_lookup_fingerprint(&mut service, &cfg, &mut no_fp).unwrap();
        assert_eq!(service.calls, 0);
        assert!(no_fp.results.is_empty());

        let mut with_fp = AcoustidFingerprint::new(Some("FPDATA".to_owned()), 180);
        acoustid_lookup_fingerprint(&mut service, &cfg, &mut with_fp).unwrap();
        assert_eq!(service.calls, 1);
        assert_eq!(
            service.last_url.as_deref(),
            Some(
                "https://fingerprint.videolan.org/acoustid.php?meta=recordings+tracks+usermeta+releases&duration=180&fingerprint=FPDATA"
            )
        );
        assert_eq!(with_fp.results.count(), 1);
        assert_eq!(with_fp.results.p_results[0].recordings_count(), 1);

        acoustid_result_release(&mut with_fp.results.p_results[0]);
        assert!(with_fp.results.p_results[0].psz_id.is_none());
        assert_eq!(with_fp.results.p_results[0].recordings_count(), 0);
    }
}
