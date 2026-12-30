//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/help/aboutmodel.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/dialogs/help/aboutmodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Provides the read-only singleton metadata model (`AboutModel`) exposed to the
//! Qt/QML Help/About dialog, exposing license, authors, thanks, and version text
//! decoded from UTF-8 upstream constants (`psz_license`, `psz_authors`,
//! `psz_thanks`, and `VERSION_MESSAGE`).

use std::sync::OnceLock;

#[allow(unused_imports)]
use crate::prelude::*;

/// QML uncreatable diagnostic message from `QML_UNCREATABLE(...)` in `aboutmodel.hpp`.
pub const ABOUT_MODEL_QML_UNCREATABLE_REASON: &str = "AboutModel is meant to be a singleton.";

/// Marks whether `AboutModel` behaves as a QML singleton (`QML_SINGLETON`).
pub const ABOUT_MODEL_IS_QML_SINGLETON: bool = true;

/// Default UTF-8 license text corresponding to `psz_license` from `<vlc_about.h>`.
pub const PSZ_LICENSE: &str =
    "GNU General Public License v2.0 or later (GPL-2.0-or-later) / GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)";

/// Default UTF-8 authors text corresponding to `psz_authors` from `<vlc_about.h>`.
pub const PSZ_AUTHORS: &str = "VLC authors and VideoLAN";

/// Default UTF-8 thanks text corresponding to `psz_thanks` from `<vlc_about.h>`.
pub const PSZ_THANKS: &str = "The VideoLAN community and contributors";

/// Default UTF-8 version message corresponding to `VERSION_MESSAGE` from `config.h`.
pub const VERSION_MESSAGE: &str = "VLC media player (MediaStrike pure-Rust port)";

/// Decodes a UTF-8 byte slice into a `String` using replacement characters on
/// malformed sequences, matching `QString::fromUtf8(const char *)`.
pub fn qstring_from_utf8(bytes: &[u8]) -> String {
    let trimmed = match bytes.iter().position(|&b| b == 0) {
        Some(nul) => &bytes[..nul],
        None => bytes,
    };
    String::from_utf8_lossy(trimmed).into_owned()
}

/// Strictly decodes a NUL-terminated or raw UTF-8 byte slice into a `String`.
pub fn try_qstring_from_utf8(bytes: &[u8]) -> VlcResult<String> {
    let trimmed = match bytes.iter().position(|&b| b == 0) {
        Some(nul) => &bytes[..nul],
        None => bytes,
    };
    std::str::from_utf8(trimmed)
        .map(str::to_owned)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in about metadata: {e}")))
}

/// Pure-Rust representation of `AboutModel` (`QObject` singleton in `aboutmodel.hpp`).
///
/// Upstream declares four constant `Q_PROPERTY` accessors:
/// - `license` -> `getLicense()`
/// - `authors` -> `getAuthors()`
/// - `thanks`  -> `getThanks()`
/// - `version` -> `getVersion()`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutModel {
    license: String,
    authors: String,
    thanks: String,
    version: String,
}

impl Default for AboutModel {
    fn default() -> Self {
        Self::new()
    }
}

impl AboutModel {
    /// Constructs an `AboutModel` populated with the default compile-time
    /// UTF-8 metadata (`PSZ_LICENSE`, `PSZ_AUTHORS`, `PSZ_THANKS`, `VERSION_MESSAGE`).
    pub fn new() -> Self {
        Self {
            license: Self::license_text().to_owned(),
            authors: Self::authors_text().to_owned(),
            thanks: Self::thanks_text().to_owned(),
            version: Self::version_text().to_owned(),
        }
    }

    /// Factory method mirroring `AboutModel::create(QQmlEngine *, QJSEngine *)`.
    pub fn create() -> Self {
        Self::new()
    }

    /// Returns the process-wide singleton instance corresponding to `QML_SINGLETON`.
    pub fn singleton() -> &'static Self {
        static INSTANCE: OnceLock<AboutModel> = OnceLock::new();
        INSTANCE.get_or_init(Self::new)
    }

    /// Constructs an `AboutModel` from explicit string fields.
    pub fn with_metadata(
        license: impl Into<String>,
        authors: impl Into<String>,
        thanks: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        Self {
            license: license.into(),
            authors: authors.into(),
            thanks: thanks.into(),
            version: version.into(),
        }
    }

    /// Constructs an `AboutModel` from raw C UTF-8 byte slices (lossy, like `QString::fromUtf8`).
    pub fn from_utf8_slices(
        license: &[u8],
        authors: &[u8],
        thanks: &[u8],
        version: &[u8],
    ) -> Self {
        Self {
            license: qstring_from_utf8(license),
            authors: qstring_from_utf8(authors),
            thanks: qstring_from_utf8(thanks),
            version: qstring_from_utf8(version),
        }
    }

    /// Strictly constructs an `AboutModel` from raw UTF-8 byte slices.
    pub fn try_from_utf8_slices(
        license: &[u8],
        authors: &[u8],
        thanks: &[u8],
        version: &[u8],
    ) -> VlcResult<Self> {
        Ok(Self {
            license: try_qstring_from_utf8(license)?,
            authors: try_qstring_from_utf8(authors)?,
            thanks: try_qstring_from_utf8(thanks)?,
            version: try_qstring_from_utf8(version)?,
        })
    }

    /// Static equivalent of `AboutModel::getLicense()`.
    pub const fn license_text() -> &'static str {
        PSZ_LICENSE
    }

    /// Static equivalent of `AboutModel::getAuthors()`.
    pub const fn authors_text() -> &'static str {
        PSZ_AUTHORS
    }

    /// Static equivalent of `AboutModel::getThanks()`.
    pub const fn thanks_text() -> &'static str {
        PSZ_THANKS
    }

    /// Static equivalent of `AboutModel::getVersion()`.
    pub const fn version_text() -> &'static str {
        VERSION_MESSAGE
    }

    /// Instance accessor for the `license` QML property (`getLicense`).
    pub fn get_license(&self) -> &str {
        &self.license
    }

    /// Instance accessor for the `authors` QML property (`getAuthors`).
    pub fn get_authors(&self) -> &str {
        &self.authors
    }

    /// Instance accessor for the `thanks` QML property (`getThanks`).
    pub fn get_thanks(&self) -> &str {
        &self.thanks
    }

    /// Instance accessor for the `version` QML property (`getVersion`).
    pub fn get_version(&self) -> &str {
        &self.version
    }

    /// Looks up a constant `Q_PROPERTY` by its QML property name.
    pub fn property(&self, name: &str) -> Option<&str> {
        match name {
            "license" => Some(self.get_license()),
            "authors" => Some(self.get_authors()),
            "thanks" => Some(self.get_thanks()),
            "version" => Some(self.get_version()),
            _ => None,
        }
    }

    /// Exports the model properties into a `VlcMeta` key-value map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("license", self.get_license());
        meta.set("authors", self.get_authors());
        meta.set("thanks", self.get_thanks());
        meta.set("version", self.get_version());
        meta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_and_create_match_static_defaults() {
        let singleton = AboutModel::singleton();
        let created = AboutModel::create();
        let defaulted = AboutModel::default();

        assert_eq!(singleton, &created);
        assert_eq!(created, defaulted);
        assert_eq!(singleton.get_license(), AboutModel::license_text());
        assert_eq!(singleton.get_authors(), AboutModel::authors_text());
        assert_eq!(singleton.get_thanks(), AboutModel::thanks_text());
        assert_eq!(singleton.get_version(), AboutModel::version_text());
        assert!(!singleton.get_license().is_empty());
        assert!(!singleton.get_authors().is_empty());
        assert!(!singleton.get_thanks().is_empty());
        assert!(!singleton.get_version().is_empty());
    }

    #[test]
    fn q_property_lookup_and_meta_export() {
        let model = AboutModel::with_metadata("GPL-2.0", "Alice\nBob", "Carol", "4.0.0-dev");

        assert_eq!(model.property("license"), Some("GPL-2.0"));
        assert_eq!(model.property("authors"), Some("Alice\nBob"));
        assert_eq!(model.property("thanks"), Some("Carol"));
        assert_eq!(model.property("version"), Some("4.0.0-dev"));
        assert_eq!(model.property("nonexistent"), None);

        let meta = model.to_vlc_meta();
        assert_eq!(meta.get("license"), Some("GPL-2.0"));
        assert_eq!(meta.get("authors"), Some("Alice\nBob"));
        assert_eq!(meta.get("thanks"), Some("Carol"));
        assert_eq!(meta.get("version"), Some("4.0.0-dev"));
    }

    #[test]
    fn utf8_decoding_handles_nul_and_invalid_sequences() {
        let model = AboutModel::from_utf8_slices(
            b"GPLv2\0ignored",
            b"VideoLAN\xE2\x80\x94Team",
            b"Contributors\xff",
            b"4.0.0",
        );

        assert_eq!(model.get_license(), "GPLv2");
        assert_eq!(model.get_authors(), "VideoLAN\u{2014}Team");
        assert_eq!(model.get_thanks(), "Contributors\u{FFFD}");
        assert_eq!(model.get_version(), "4.0.0");

        let err = AboutModel::try_from_utf8_slices(b"ok", b"ok", b"\xff", b"ok").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn qml_singleton_constants_match_upstream() {
        assert!(ABOUT_MODEL_IS_QML_SINGLETON);
        assert_eq!(
            ABOUT_MODEL_QML_UNCREATABLE_REASON,
            "AboutModel is meant to be a singleton."
        );
    }
}
