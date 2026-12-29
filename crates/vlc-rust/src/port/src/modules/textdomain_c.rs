//! Pure-Rust port of `videolan/vlc` `src/modules/textdomain.c`
//! ("Modules text domain management").
//!
//! Upstream provenance:
//! - Source: `src/modules/textdomain.c`
//! - Copyright (C) 2010 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! LibVLC and its in-tree plugins share the [`PACKAGE_NAME`] gettext domain
//! without altering the process-wide default `textdomain()`, ensuring host
//! applications using LibVLC keep their own localization domain intact.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use crate::prelude::*;

/// Upstream LibVLC gettext package domain name (`PACKAGE_NAME`).
pub const PACKAGE_NAME: &str = "vlc";

/// Default locale directory placeholder when no OS locale path is configured.
pub const DEFAULT_LOCALE_DIR: &str = "locale";

/// Required message output codeset for LibVLC (`bind_textdomain_codeset`).
pub const UTF8_CODESET: &str = "UTF-8";

/// Sentinel path used by `textdomain.c` to unbind a text domain if UTF-8
/// codeset binding fails, avoiding broken message encoding.
pub const UNBOUND_LOCALE_DIR: &str = "/DOES_NOT_EXIST";

/// Binding state for a single gettext domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDomainBinding {
    pub domain: String,
    pub locale_dir: String,
    pub codeset: Option<String>,
    pub bound: bool,
}

impl TextDomainBinding {
    /// Returns `true` when this domain is actively bound to a valid directory
    /// (i.e., not unbound to [`UNBOUND_LOCALE_DIR`]).
    pub fn is_active(&self) -> bool {
        self.bound && self.locale_dir != UNBOUND_LOCALE_DIR
    }
}

/// Pure-Rust in-memory model of VLC's gettext text-domain registry.
///
/// Mirrors the behavior of `vlc_bindtextdomain`, `vlc_gettext`, and
/// `vlc_ngettext` in `src/modules/textdomain.c`:
/// - Never sets a global default `textdomain` (`default_domain` stays `None`).
/// - Enforces UTF-8 codeset binding on [`PACKAGE_NAME`], unbinding to
///   [`UNBOUND_LOCALE_DIR`] if UTF-8 encoding is unavailable.
/// - Skips domain lookup when `msgid` is empty (preventing `.mo` header lookup).
#[derive(Debug, Default)]
pub struct TextDomainRegistry {
    bindings: HashMap<String, TextDomainBinding>,
    translations: HashMap<(String, String), String>,
    plural_translations: HashMap<(String, String, String), (String, String)>,
    default_domain: Option<String>,
    nls_enabled: bool,
}

impl TextDomainRegistry {
    /// Creates a new registry with NLS lookup enabled and no default domain set.
    pub fn new() -> Self {
        Self {
            bindings: HashMap::new(),
            translations: HashMap::new(),
            plural_translations: HashMap::new(),
            default_domain: None,
            nls_enabled: true,
        }
    }

    /// Creates a registry simulating a build with `ENABLE_NLS` disabled.
    pub fn new_without_nls() -> Self {
        Self {
            nls_enabled: false,
            ..Self::new()
        }
    }

    /// Returns whether NLS translation lookups are enabled.
    pub fn is_nls_enabled(&self) -> bool {
        self.nls_enabled
    }

    /// Returns the process-wide default domain if any (always `None` in LibVLC,
    /// matching `textdomain.c` which intentionally avoids `textdomain(PACKAGE_NAME)`).
    pub fn default_domain(&self) -> Option<&str> {
        self.default_domain.as_deref()
    }

    /// Returns the binding record for `domain`, if present.
    pub fn binding(&self, domain: &str) -> Option<&TextDomainBinding> {
        self.bindings.get(domain)
    }

    /// Binds `domain` using the provided locale directory and requested codeset,
    /// faithfully modeling `vlc_bindtextdomain()` under `ENABLE_NLS`.
    ///
    /// Mirrors upstream behavior:
    /// 1. Fails with [`VlcError::NotFound`] if `locale_dir` is `None` or empty.
    /// 2. Binds `domain` -> `locale_dir`.
    /// 3. Attempts `bind_textdomain_codeset(PACKAGE_NAME, codeset)`. Only
    ///    `"UTF-8"` (case-insensitive) is accepted by LibVLC; if unavailable,
    ///    unbinds [`PACKAGE_NAME`] to [`UNBOUND_LOCALE_DIR`] and returns
    ///    [`VlcError::Unsupported`].
    pub fn bind_textdomain_with_config(
        &mut self,
        domain: &str,
        locale_dir: Option<&str>,
        codeset: Option<&str>,
    ) -> VlcResult<()> {
        if domain.is_empty() {
            return Err(VlcError::InvalidArg("text domain must not be empty".to_owned()));
        }

        if !self.nls_enabled {
            return Ok(());
        }

        let upath = match locale_dir {
            Some(path) if !path.is_empty() => path,
            _ => {
                return Err(VlcError::NotFound(format!(
                    "{domain}: locale directory not found"
                )));
            }
        };

        if upath == UNBOUND_LOCALE_DIR {
            return Err(VlcError::NotFound(format!(
                "{domain}: text domain not found in {upath}"
            )));
        }

        self.bindings.insert(
            domain.to_owned(),
            TextDomainBinding {
                domain: domain.to_owned(),
                locale_dir: upath.to_owned(),
                codeset: None,
                bound: true,
            },
        );

        let requested_codeset = codeset.unwrap_or(UTF8_CODESET);
        if !requested_codeset.eq_ignore_ascii_case(UTF8_CODESET) {
            // Unbind PACKAGE_NAME to avoid broken encoding, matching:
            // `bindtextdomain(PACKAGE_NAME, "/DOES_NOT_EXIST");`
            self.bindings.insert(
                PACKAGE_NAME.to_owned(),
                TextDomainBinding {
                    domain: PACKAGE_NAME.to_owned(),
                    locale_dir: UNBOUND_LOCALE_DIR.to_owned(),
                    codeset: None,
                    bound: false,
                },
            );
            return Err(VlcError::Unsupported(format!(
                "{domain}: UTF-8 encoding not available (got {requested_codeset})"
            )));
        }

        let pkg_entry = self
            .bindings
            .entry(PACKAGE_NAME.to_owned())
            .or_insert_with(|| TextDomainBinding {
                domain: PACKAGE_NAME.to_owned(),
                locale_dir: upath.to_owned(),
                codeset: None,
                bound: true,
            });
        pkg_entry.codeset = Some(UTF8_CODESET.to_owned());

        Ok(())
    }

    /// Binds `domain` with [`DEFAULT_LOCALE_DIR`] and [`UTF8_CODESET`].
    pub fn bind_textdomain(&mut self, domain: &str) -> VlcResult<()> {
        self.bind_textdomain_with_config(domain, Some(DEFAULT_LOCALE_DIR), Some(UTF8_CODESET))
    }

    /// Registers a singular translation in `domain` for testing or runtime
    /// localization catalogs.
    pub fn set_translation(
        &mut self,
        domain: impl Into<String>,
        msgid: impl Into<String>,
        translated: impl Into<String>,
    ) {
        self.translations
            .insert((domain.into(), msgid.into()), translated.into());
    }

    /// Registers singular and plural translations in `domain`.
    pub fn set_plural_translation(
        &mut self,
        domain: impl Into<String>,
        msgid: impl Into<String>,
        plural: impl Into<String>,
        translated_singular: impl Into<String>,
        translated_plural: impl Into<String>,
    ) {
        self.plural_translations.insert(
            (domain.into(), msgid.into(), plural.into()),
            (translated_singular.into(), translated_plural.into()),
        );
    }

    /// Looks up a translated message in `domain` (`dgettext(domain, msgid)`).
    pub fn dgettext<'a>(&self, domain: &str, msgid: &'a str) -> Cow<'a, str> {
        if !self.nls_enabled || msgid.is_empty() {
            return Cow::Borrowed(msgid);
        }

        let is_bound = self
            .bindings
            .get(domain)
            .is_some_and(TextDomainBinding::is_active);
        if !is_bound {
            return Cow::Borrowed(msgid);
        }

        match self
            .translations
            .get(&(domain.to_owned(), msgid.to_owned()))
        {
            Some(translated) => Cow::Owned(translated.clone()),
            None => Cow::Borrowed(msgid),
        }
    }

    /// Looks up a pluralized translated message in `domain` (`dngettext(domain, msgid, plural, n)`).
    pub fn dngettext<'a>(&self, domain: &str, msgid: &'a str, plural: &'a str, n: u64) -> Cow<'a, str> {
        let fallback = if n == 1 { msgid } else { plural };
        if !self.nls_enabled || msgid.is_empty() {
            return Cow::Borrowed(fallback);
        }

        let is_bound = self
            .bindings
            .get(domain)
            .is_some_and(TextDomainBinding::is_active);
        if !is_bound {
            return Cow::Borrowed(fallback);
        }

        match self
            .plural_translations
            .get(&(domain.to_owned(), msgid.to_owned(), plural.to_owned()))
        {
            Some((singular_tr, plural_tr)) => {
                if n == 1 {
                    Cow::Owned(singular_tr.clone())
                } else {
                    Cow::Owned(plural_tr.clone())
                }
            }
            None => Cow::Borrowed(fallback),
        }
    }

    /// In-tree plugin singular translation (`vlc_gettext`).
    pub fn vlc_gettext<'a>(&self, msgid: &'a str) -> Cow<'a, str> {
        self.dgettext(PACKAGE_NAME, msgid)
    }

    /// In-tree plugin plural translation (`vlc_ngettext`).
    pub fn vlc_ngettext<'a>(&self, msgid: &'a str, plural: &'a str, n: u64) -> Cow<'a, str> {
        self.dngettext(PACKAGE_NAME, msgid, plural, n)
    }
}

fn global_registry() -> &'static RwLock<TextDomainRegistry> {
    static REGISTRY: OnceLock<RwLock<TextDomainRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(TextDomainRegistry::new()))
}

/// Binds a localization text domain for VLC modules (`vlc_bindtextdomain`).
///
/// Mirrors `int vlc_bindtextdomain(const char *domain)` from
/// `src/modules/textdomain.c`.
pub fn vlc_bindtextdomain(domain: &str) -> VlcResult<()> {
    let mut guard = global_registry()
        .write()
        .map_err(|_| VlcError::Generic("textdomain registry lock poisoned".to_owned()))?;
    guard.bind_textdomain(domain)
}

/// Translates `msgid` using the shared LibVLC [`PACKAGE_NAME`] gettext domain
/// (`vlc_gettext`).
///
/// Mirrors `const char *vlc_gettext(const char *msgid)` from
/// `src/modules/textdomain.c`: empty strings are returned directly without
/// invoking domain lookup.
pub fn vlc_gettext(msgid: &str) -> Cow<'_, str> {
    if msgid.is_empty() {
        return Cow::Borrowed(msgid);
    }
    match global_registry().read() {
        Ok(guard) => Cow::Owned(guard.vlc_gettext(msgid).into_owned()),
        Err(_) => Cow::Borrowed(msgid),
    }
}

/// Translates singular/plural forms using the shared LibVLC [`PACKAGE_NAME`]
/// gettext domain (`vlc_ngettext`).
///
/// Mirrors `const char *vlc_ngettext(const char *msgid, const char *plural, unsigned long n)`
/// from `src/modules/textdomain.c`.
pub fn vlc_ngettext<'a>(msgid: &'a str, plural: &'a str, n: u64) -> Cow<'a, str> {
    let fallback = if n == 1 { msgid } else { plural };
    if msgid.is_empty() {
        return Cow::Borrowed(fallback);
    }
    match global_registry().read() {
        Ok(guard) => Cow::Owned(guard.vlc_ngettext(msgid, plural, n).into_owned()),
        Err(_) => Cow::Borrowed(fallback),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_succeeds_and_preserves_none_default_domain() {
        let mut reg = TextDomainRegistry::new();
        assert_eq!(reg.bind_textdomain(PACKAGE_NAME), Ok(()));

        let binding = reg.binding(PACKAGE_NAME).expect("PACKAGE_NAME should be bound");
        assert!(binding.is_active());
        assert_eq!(binding.codeset.as_deref(), Some(UTF8_CODESET));
        // LibVLC intentionally avoids calling textdomain(PACKAGE_NAME)
        assert_eq!(reg.default_domain(), None);
    }

    #[test]
    fn bind_rejects_missing_dir_and_unbinds_on_non_utf8_codeset() {
        let mut reg = TextDomainRegistry::new();
        assert!(matches!(
            reg.bind_textdomain(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            reg.bind_textdomain_with_config(PACKAGE_NAME, None, Some(UTF8_CODESET)),
            Err(VlcError::NotFound(_))
        ));

        // First bind cleanly, then fail codeset negotiation: PACKAGE_NAME must be unbound.
        assert_eq!(reg.bind_textdomain(PACKAGE_NAME), Ok(()));
        let err = reg.bind_textdomain_with_config("vlc-plugin", Some("/usr/share/locale"), Some("ISO-8859-1"));
        assert!(matches!(err, Err(VlcError::Unsupported(_))));

        let pkg = reg.binding(PACKAGE_NAME).expect("PACKAGE_NAME entry should exist");
        assert!(!pkg.is_active());
        assert_eq!(pkg.locale_dir, UNBOUND_LOCALE_DIR);
    }

    #[test]
    fn gettext_skips_empty_msgid_and_translates_bound_domain() {
        let mut reg = TextDomainRegistry::new();
        reg.set_translation(PACKAGE_NAME, "", "HEADER_METADATA_MUST_NOT_RETURN");
        reg.set_translation(PACKAGE_NAME, "Play", "Lecture");

        // Before binding, falls back to original msgid.
        assert_eq!(reg.vlc_gettext("Play"), "Play");

        assert_eq!(reg.bind_textdomain(PACKAGE_NAME), Ok(()));
        // Empty msgid must bypass dgettext lookup (matches `if (likely(*msgid))`).
        assert_eq!(reg.vlc_gettext(""), "");
        assert_eq!(reg.vlc_gettext("Play"), "Lecture");
        assert_eq!(reg.vlc_gettext("Untranslated"), "Untranslated");
    }

    #[test]
    fn ngettext_selects_singular_and_plural_forms_correctly() {
        let mut reg = TextDomainRegistry::new();
        reg.set_plural_translation(
            PACKAGE_NAME,
            "1 item",
            "%lu items",
            "1 élément",
            "%lu éléments",
        );

        // Fallback when unbound or NLS disabled
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 0), "%lu items");
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 1), "1 item");
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 5), "%lu items");

        // Bound with translations
        assert_eq!(reg.bind_textdomain(PACKAGE_NAME), Ok(()));
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 0), "%lu éléments");
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 1), "1 élément");
        assert_eq!(reg.vlc_ngettext("1 item", "%lu items", 2), "%lu éléments");
        // Empty msgid bypasses translation lookup
        assert_eq!(reg.vlc_ngettext("", "plural", 1), "");
        assert_eq!(reg.vlc_ngettext("", "plural", 2), "plural");
    }

    #[test]
    fn global_api_and_non_nls_fallback_work() {
        let mut no_nls = TextDomainRegistry::new_without_nls();
        assert_eq!(
            no_nls.bind_textdomain_with_config("any", None, Some("ASCII")),
            Ok(())
        );
        assert_eq!(no_nls.vlc_gettext("Hello"), "Hello");

        assert_eq!(vlc_bindtextdomain(PACKAGE_NAME), Ok(()));
        assert_eq!(vlc_gettext(""), "");
        assert_eq!(vlc_gettext("Stop"), "Stop");
        assert_eq!(vlc_ngettext("1 track", "%lu tracks", 1), "1 track");
        assert_eq!(vlc_ngettext("1 track", "%lu tracks", 3), "%lu tracks");
    }
}
