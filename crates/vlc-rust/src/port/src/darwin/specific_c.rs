//! Pure-Rust port of `videolan/vlc` `src/darwin/specific.c`.
//!
//! Upstream file: `src/darwin/specific.c` (Darwin-specific initialization and configuration).
//! Copyright (C) 2001-2009 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (see upstream `videolan/vlc`
//! `src/darwin/specific.c` for full license terms).
//!
//! Note on Rust 2024 safety: process-global `std::env::set_var` is `unsafe` in Rust
//! edition 2024, so environment state is modeled via [`DarwinSystemEnv`] and queried
//! safely without `unsafe` blocks.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;

/// Environment variable name checked and populated by `system_Init` when `ENABLE_NLS` is active.
pub const ENV_LANG: &str = "LANG";

/// Fixed C stack buffer size (`char psz_locale[50]`) used when extracting the
/// UTF-8 locale identifier in `system_Init`.
pub const MAX_LOCALE_BUF_LEN: usize = 50;

/// Opaque LibVLC instance handle corresponding to `libvlc_int_t *` in `system_Configure`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LibVlcInt {
    pub object_name: String,
}

impl LibVlcInt {
    /// Creates a new instance handle with the given object name.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
        }
    }
}

/// Safe environment container mirroring the `getenv("LANG")` / `setenv("LANG", ..., 1)`
/// interaction in `src/darwin/specific.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DarwinSystemEnv {
    vars: HashMap<String, String>,
}

impl DarwinSystemEnv {
    /// Creates an empty environment map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds a [`DarwinSystemEnv`] by safely reading `LANG` from the current process
    /// environment (`std::env::var`), if set.
    pub fn from_process_lang() -> Self {
        let mut env = Self::new();
        if let Ok(lang) = std::env::var(ENV_LANG) {
            env.set(ENV_LANG, lang);
        }
        env
    }

    /// Returns the value of an environment variable if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }

    /// Sets or overwrites an environment variable (`setenv(..., ..., 1)`).
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.vars.insert(key.into(), value.into());
    }

    /// Removes an environment variable and returns its previous value, if any.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.vars.remove(key)
    }

    /// Convenience accessor for the `LANG` variable.
    pub fn lang(&self) -> Option<&str> {
        self.get(ENV_LANG)
    }
}

/// Abstraction over Darwin CoreFoundation locale discovery:
/// - `CFLocaleCopyAvailableLocaleIdentifiers()`
/// - `CFBundleCopyLocalizationsForPreferences(all_locales, NULL)`
pub trait DarwinLocaleProvider {
    /// Returns all available locale identifiers (`CFLocaleCopyAvailableLocaleIdentifiers`).
    fn available_locale_identifiers(&self) -> Vec<String>;

    /// Filters/orders available locales against System Preferences preferred languages
    /// (`CFBundleCopyLocalizationsForPreferences(all_locales, NULL)`).
    fn copy_localizations_for_preferences(&self, available_locales: &[String]) -> Vec<String>;
}

/// Deterministic, pure-Rust [`DarwinLocaleProvider`] backed by explicit available locales
/// and user-preferred language rankings (mirroring System Preferences.app `AppleLanguages`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaticDarwinLocaleProvider {
    pub available_locales: Vec<String>,
    pub preferred_languages: Vec<String>,
}

impl StaticDarwinLocaleProvider {
    /// Constructs a provider with the given available locales and preferred languages.
    pub fn new<I, J, S1, S2>(available_locales: I, preferred_languages: J) -> Self
    where
        I: IntoIterator<Item = S1>,
        J: IntoIterator<Item = S2>,
        S1: Into<String>,
        S2: Into<String>,
    {
        Self {
            available_locales: available_locales.into_iter().map(Into::into).collect(),
            preferred_languages: preferred_languages.into_iter().map(Into::into).collect(),
        }
    }
}

impl DarwinLocaleProvider for StaticDarwinLocaleProvider {
    fn available_locale_identifiers(&self) -> Vec<String> {
        self.available_locales.clone()
    }

    fn copy_localizations_for_preferences(&self, available_locales: &[String]) -> Vec<String> {
        let mut matched = Vec::new();
        for pref in &self.preferred_languages {
            if let Some(found) = match_locale_identifier(pref, available_locales) {
                if !matched.iter().any(|existing: &String| existing == found) {
                    matched.push(found.to_owned());
                }
            }
        }
        matched
    }
}

/// Result of running [`system_init`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemInitOutcome {
    /// `ENABLE_NLS` is disabled; no locale lookup was performed.
    NlsDisabled,
    /// `LANG` was already present in the environment and was left untouched.
    LangAlreadySet(String),
    /// Resolved the top preferred localization and wrote it to `LANG`.
    LangSet(String),
    /// `CFBundleCopyLocalizationsForPreferences` returned no usable localizations.
    NoPreferredLocalization,
}

/// Encodes `input` into a UTF-8 string bounded to `buf_size - 1` bytes so it fits
/// inside a C buffer of `buf_size` bytes including the trailing NUL terminator
/// (mirroring `CFStringGetCString(..., psz_locale, sizeof(psz_locale), kCFStringEncodingUTF8)`).
pub fn encode_utf8_cstr_bounded(input: &str, buf_size: usize) -> Option<String> {
    if buf_size == 0 {
        return None;
    }
    let max_bytes = buf_size - 1;
    if input.len() <= max_bytes {
        return Some(input.to_owned());
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    Some(input[..end].to_owned())
}

fn normalize_locale_tag(tag: &str) -> String {
    tag.trim().replace('-', "_").to_ascii_lowercase()
}

fn match_locale_identifier<'a>(pref: &str, available_locales: &'a [String]) -> Option<&'a str> {
    let norm_pref = normalize_locale_tag(pref);
    if norm_pref.is_empty() {
        return None;
    }

    // 1. Exact canonical match (ignoring `-` vs `_` and ASCII case).
    if let Some(exact) = available_locales
        .iter()
        .find(|loc| normalize_locale_tag(loc) == norm_pref)
    {
        return Some(exact.as_str());
    }

    // 2. Primary language subtag fallback (e.g. "fr-CA" -> "fr" or "fr_FR").
    let primary = norm_pref.split('_').next().unwrap_or("");
    if primary.is_empty() {
        return None;
    }
    if let Some(primary_exact) = available_locales
        .iter()
        .find(|loc| normalize_locale_tag(loc) == primary)
    {
        return Some(primary_exact.as_str());
    }

    available_locales
        .iter()
        .find(|loc| {
            let norm_loc = normalize_locale_tag(loc);
            norm_loc
                .split('_')
                .next()
                .is_some_and(|lang| lang == primary)
        })
        .map(String::as_str)
}

/// Fill in program language from Darwin System Preferences when `LANG` is unset.
///
/// Mirrors `void system_Init(void)` in `src/darwin/specific.c`:
/// - When `enable_nls` is `true` and `LANG` is unset in `env`, queries
///   `available_locale_identifiers` and `copy_localizations_for_preferences`.
/// - If at least one localization is returned, truncates the first entry to fit
///   [`MAX_LOCALE_BUF_LEN`] (50 bytes including NUL) and sets `LANG`.
pub fn system_init(
    env: &mut DarwinSystemEnv,
    provider: &dyn DarwinLocaleProvider,
    enable_nls: bool,
) -> SystemInitOutcome {
    if !enable_nls {
        return SystemInitOutcome::NlsDisabled;
    }

    if let Some(existing) = env.get(ENV_LANG) {
        return SystemInitOutcome::LangAlreadySet(existing.to_owned());
    }

    let all_locales = provider.available_locale_identifiers();
    let preferred_locales = provider.copy_localizations_for_preferences(&all_locales);

    if let Some(user_language) = preferred_locales.first() {
        if let Some(bounded) = encode_utf8_cstr_bounded(user_language, MAX_LOCALE_BUF_LEN) {
            env.set(ENV_LANG, bounded.clone());
            return SystemInitOutcome::LangSet(bounded);
        }
    }

    SystemInitOutcome::NoPreferredLocalization
}

/// Check for system-specific configuration options on Darwin.
///
/// Mirrors `void system_Configure(libvlc_int_t *p_this, int i_argc, const char *const ppsz_argv[])`
/// in `src/darwin/specific.c`, which intentionally ignores its parameters and does nothing.
pub fn system_configure(_p_this: Option<&mut LibVlcInt>, _argv: &[&str]) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_init_sets_lang_from_preferred_locale_when_unset() {
        let mut env = DarwinSystemEnv::new();
        let provider = StaticDarwinLocaleProvider::new(
            ["en_US", "fr_FR", "ja_JP"],
            ["fr-FR", "en-US"],
        );

        let outcome = system_init(&mut env, &provider, true);
        assert_eq!(outcome, SystemInitOutcome::LangSet("fr_FR".to_owned()));
        assert_eq!(env.lang(), Some("fr_FR"));
    }

    #[test]
    fn system_init_preserves_existing_lang_env() {
        let mut env = DarwinSystemEnv::new();
        env.set(ENV_LANG, "de_DE.UTF-8");
        let provider = StaticDarwinLocaleProvider::new(["en_US", "fr_FR"], ["fr-FR"]);

        let outcome = system_init(&mut env, &provider, true);
        assert_eq!(
            outcome,
            SystemInitOutcome::LangAlreadySet("de_DE.UTF-8".to_owned())
        );
        assert_eq!(env.lang(), Some("de_DE.UTF-8"));
    }

    #[test]
    fn system_init_handles_nls_disabled_and_empty_preferences() {
        let mut env = DarwinSystemEnv::new();
        let provider = StaticDarwinLocaleProvider::new(["en_US"], ["en-US"]);
        assert_eq!(
            system_init(&mut env, &provider, false),
            SystemInitOutcome::NlsDisabled
        );
        assert_eq!(env.lang(), None);

        let empty_provider = StaticDarwinLocaleProvider::new(["en_US"], ["es-ES"]);
        assert_eq!(
            system_init(&mut env, &empty_provider, true),
            SystemInitOutcome::NoPreferredLocalization
        );
        assert_eq!(env.lang(), None);
    }

    #[test]
    fn locale_buffer_truncation_respects_50_byte_limit_and_utf8_boundaries() {
        // 48 ASCII bytes + 3-byte UTF-8 char ('é' is 2 bytes, '€' is 3 bytes) -> 51 bytes total.
        let mut long_locale = "a".repeat(48);
        long_locale.push('€');

        let bounded = encode_utf8_cstr_bounded(&long_locale, MAX_LOCALE_BUF_LEN).unwrap();
        assert_eq!(bounded.len(), 48);
        assert!(bounded.len() < MAX_LOCALE_BUF_LEN);
        assert_eq!(encode_utf8_cstr_bounded("en_US", 0), None);
    }

    #[test]
    fn system_configure_is_safe_noop() {
        let mut vlc = LibVlcInt::new("libvlc");
        system_configure(Some(&mut vlc), &["vlc", "--verbose=2"]);
        system_configure(None, &[]);
        assert_eq!(vlc.object_name, "libvlc");
    }
}
