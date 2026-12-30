//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/nsspeechsynthesizer.m`.
//!
//! Original work:
//! - File: `modules/text_renderer/nsspeechsynthesizer.m` ("Simple text to Speech renderer for Mac OS X")
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module preserves the VLC text-renderer filter lifecycle (`Create`, `Destroy`,
//! `RenderText`), deduplication of consecutive spoken lines, newline skipping, locale
//! detection, and voice selection (including skipping legacy voices `"Agnes"` and
//! `"Albert"`) in 100% safe pure Rust.

use crate::prelude::*;

/// Upstream VLC module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Speech synthesis for Mac OS X";

/// Upstream VLC module subcategory (`set_subcategory(SUBCAT_VIDEO_SUBPIC)`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_SUBPIC";

/// Upstream VLC text renderer capability priority (`set_callback_text_renderer(Create, 0)`).
pub const MODULE_PRIORITY: i32 = 0;

/// Legacy voice names explicitly skipped during automatic locale voice selection.
pub const EXCLUDED_VOICES: [&str; 2] = ["Agnes", "Albert"];

/// Prefix length (`NSMakeRange(0, 2)`) used when matching a voice's language tag
/// (e.g. `"en_US"`) against a detected 2-letter ISO 639-1 language code (e.g. `"en"`).
pub const LOCALE_PREFIX_LEN: usize = 2;

/// A single styled/text segment within a subpicture region (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextSegment {
    /// UTF-8 text payload (`psz_text`), or `None` if absent.
    pub text: Option<String>,
}

impl TextSegment {
    /// Creates a new text segment with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
        }
    }

    /// Creates an empty segment with `text: None` (equivalent to `psz_text == NULL`).
    pub fn empty() -> Self {
        Self { text: None }
    }
}

/// Input subpicture region passed to `RenderText` (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureRegion {
    /// Sequence of text segments (`p_text` linked list in C).
    pub segments: Vec<TextSegment>,
    /// Region chroma format (`vlc_fourcc_t`), unused by speech synthesis.
    pub chroma: VlcFourcc,
}

impl SubpictureRegion {
    /// Builds a subpicture region from a list of text segments.
    pub fn from_segments(segments: Vec<TextSegment>) -> Self {
        Self {
            segments,
            chroma: VlcFourcc::default(),
        }
    }
}

/// Metadata describing an available speech synthesis voice (`NSSpeechSynthesizer attributesForVoice:`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceAttributes {
    /// Platform-independent voice identifier (e.g. `"com.apple.speech.synthesis.voice.Alex"`).
    pub identifier: String,
    /// Human-readable voice name (`"VoiceName"`).
    pub name: String,
    /// Locale / language tag (`"VoiceLanguage"`, e.g. `"en_US"`).
    pub language: String,
}

impl VoiceAttributes {
    /// Creates a new voice attribute descriptor.
    pub fn new(
        identifier: impl Into<String>,
        name: impl Into<String>,
        language: impl Into<String>,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            name: name.into(),
            language: language.into(),
        }
    }
}

/// Abstraction over a speech synthesizer engine mirroring `NSSpeechSynthesizer`.
pub trait SpeechSynthesizer {
    /// Returns all available voices in selection order.
    fn available_voices(&self) -> &[VoiceAttributes];

    /// Selects a voice by its identifier. Returns `true` if the voice exists and was selected.
    fn set_voice(&mut self, voice_identifier: &str) -> bool;

    /// Returns the currently active voice identifier, if any.
    fn current_voice(&self) -> Option<&str>;

    /// Begins speaking `text`.
    fn start_speaking_string(&mut self, text: &str);

    /// Immediately stops any ongoing speech synthesis.
    fn stop_speaking(&mut self);

    /// Returns `true` if the synthesizer is currently marked as speaking.
    fn is_speaking(&self) -> bool;
}

/// Pure-Rust in-memory speech synthesizer implementation modeling `NSSpeechSynthesizer` state.
#[derive(Debug, Clone)]
pub struct NativeSpeechSynthesizer {
    voices: Vec<VoiceAttributes>,
    active_voice: Option<String>,
    spoken_history: Vec<String>,
    speaking: bool,
}

impl Default for NativeSpeechSynthesizer {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeSpeechSynthesizer {
    /// Creates a synthesizer pre-populated with standard macOS-style voice entries,
    /// including `"Agnes"` and `"Albert"` so exclusion rules behave identically to upstream.
    pub fn new() -> Self {
        let voices = vec![
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Agnes", "Agnes", "en_US"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Albert", "Albert", "en_US"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Alex", "Alex", "en_US"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Thomas", "Thomas", "fr_FR"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Anna", "Anna", "de_DE"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Monica", "Monica", "es_ES"),
            VoiceAttributes::new("com.apple.speech.synthesis.voice.Kyoko", "Kyoko", "ja_JP"),
        ];
        Self::with_voices(voices)
    }

    /// Creates a synthesizer with a custom voice catalog.
    pub fn with_voices(voices: Vec<VoiceAttributes>) -> Self {
        Self {
            voices,
            active_voice: None,
            spoken_history: Vec::new(),
            speaking: false,
        }
    }

    /// Returns the ordered history of utterances dispatched via `start_speaking_string`.
    pub fn spoken_history(&self) -> &[String] {
        &self.spoken_history
    }
}

impl SpeechSynthesizer for NativeSpeechSynthesizer {
    fn available_voices(&self) -> &[VoiceAttributes] {
        &self.voices
    }

    fn set_voice(&mut self, voice_identifier: &str) -> bool {
        if self.voices.iter().any(|v| v.identifier == voice_identifier) {
            self.active_voice = Some(voice_identifier.to_owned());
            true
        } else {
            false
        }
    }

    fn current_voice(&self) -> Option<&str> {
        self.active_voice.as_deref()
    }

    fn start_speaking_string(&mut self, text: &str) {
        self.speaking = true;
        self.spoken_history.push(text.to_owned());
    }

    fn stop_speaking(&mut self) {
        self.speaking = false;
    }

    fn is_speaking(&self) -> bool {
        self.speaking
    }
}

/// Pure-Rust language code detector mirroring `languageCodeForString`
/// (`CFStringTokenizerCopyBestStringLanguage`).
///
/// Returns a two-letter ISO 639-1 language code when identifiable, or `None` when
/// the input contains no linguistic content (e.g. whitespace or punctuation only).
pub fn language_code_for_string(input: &str) -> Option<String> {
    if input.trim().is_empty() {
        return None;
    }

    let mut has_kana = false;
    let mut has_cjk = false;
    let mut has_hangul = false;
    let mut has_cyrillic = false;
    let mut has_arabic = false;
    let mut has_hebrew = false;
    let mut has_greek = false;
    let mut latin_letters = 0usize;

    for ch in input.chars() {
        match ch {
            '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' => has_kana = true,
            '\u{4E00}'..='\u{9FFF}' => has_cjk = true,
            '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' => has_hangul = true,
            '\u{0400}'..='\u{04FF}' => has_cyrillic = true,
            '\u{0600}'..='\u{06FF}' => has_arabic = true,
            '\u{0590}'..='\u{05FF}' => has_hebrew = true,
            '\u{0370}'..='\u{03FF}' => has_greek = true,
            c if c.is_alphabetic() => latin_letters += 1,
            _ => {}
        }
    }

    if has_kana {
        return Some("ja".to_owned());
    }
    if has_hangul {
        return Some("ko".to_owned());
    }
    if has_cjk {
        return Some("zh".to_owned());
    }
    if has_cyrillic {
        return Some("ru".to_owned());
    }
    if has_arabic {
        return Some("ar".to_owned());
    }
    if has_hebrew {
        return Some("he".to_owned());
    }
    if has_greek {
        return Some("el".to_owned());
    }
    if latin_letters == 0 {
        return None;
    }

    let lower = input.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();

    let mut fr_score = 0usize;
    let mut de_score = 0usize;
    let mut es_score = 0usize;
    let mut en_score = 0usize;

    for ch in lower.chars() {
        match ch {
            'ß' | 'ä' | 'ö' | 'ü' => de_score += 2,
            'ç' | 'œ' | 'à' | 'è' | 'ê' | 'é' => fr_score += 2,
            'ñ' | '¿' | '¡' => es_score += 2,
            _ => {}
        }
    }

    for &word in &words {
        if matches!(
            word,
            "der" | "die" | "das" | "und" | "ist" | "nicht" | "ich" | "ein" | "eine" | "hallo"
        ) {
            de_score += 2;
        }
        if matches!(
            word,
            "le" | "la" | "les" | "des" | "une" | "est" | "bonjour" | "merci" | "avec" | "pour"
        ) {
            fr_score += 2;
        }
        if matches!(
            word,
            "el" | "los" | "las" | "una" | "por" | "para" | "hola" | "gracias" | "con" | "que"
        ) {
            es_score += 2;
        }
        if matches!(
            word,
            "the" | "and" | "is" | "are" | "this" | "that" | "hello" | "world" | "with" | "for"
        ) {
            en_score += 2;
        }
    }

    let candidates = [
        ("de", de_score),
        ("fr", fr_score),
        ("es", es_score),
        ("en", en_score),
    ];
    if let Some(&(lang, score)) = candidates.iter().max_by_key(|&&(_, s)| s)
        && score > 0
    {
        return Some(lang.to_owned());
    }

    Some("en".to_owned())
}

/// Filter instance state mirroring `filter_sys_t` in `nsspeechsynthesizer.m`.
#[derive(Debug)]
pub struct SpeechRenderer<S: SpeechSynthesizer = NativeSpeechSynthesizer> {
    /// Underlying speech synthesizer backend (`speechSynthesizer`).
    pub synthesizer: S,
    /// Active 2-letter locale string (`currentLocale`, initialized to `""`).
    pub current_locale: String,
    /// Last spoken string (`lastString`, initialized to `""`), used to avoid repeating lines.
    pub last_string: String,
    /// Captured `msg_Dbg` messages for diagnostic verification.
    pub debug_log: Vec<String>,
}

/// Type alias matching upstream `filter_sys_t`.
pub type FilterSys = SpeechRenderer<NativeSpeechSynthesizer>;

impl SpeechRenderer<NativeSpeechSynthesizer> {
    /// Mirrors `Create(filter_t *)` using the default `NativeSpeechSynthesizer`.
    pub fn create() -> Self {
        Self::with_synthesizer(NativeSpeechSynthesizer::new())
    }
}

impl<S: SpeechSynthesizer> SpeechRenderer<S> {
    /// Creates a `SpeechRenderer` wrapping a custom `SpeechSynthesizer` implementation.
    pub fn with_synthesizer(synthesizer: S) -> Self {
        Self {
            synthesizer,
            current_locale: String::new(),
            last_string: String::new(),
            debug_log: Vec::new(),
        }
    }

    /// Mirrors `Destroy(filter_t *)`: stops speaking and clears retained string/locale state.
    pub fn destroy(&mut self) {
        self.synthesizer.stop_speaking();
        self.last_string.clear();
        self.current_locale.clear();
    }

    /// Mirrors `RenderText(filter_t *, const subpicture_region_t *, const vlc_fourcc_t *)`
    /// using the built-in `language_code_for_string` detector.
    ///
    /// Always returns `Ok(None)` (`NULL` in C) because speech synthesis outputs audio
    /// directly and does not produce a rendered video subpicture region.
    pub fn render_text(
        &mut self,
        region_in: &SubpictureRegion,
        chroma_list: &[VlcFourcc],
    ) -> VlcResult<Option<SubpictureRegion>> {
        self.render_text_with_detector(region_in, chroma_list, language_code_for_string)
    }

    /// Same as [`Self::render_text`], but allows injecting a custom language detector.
    pub fn render_text_with_detector<F>(
        &mut self,
        region_in: &SubpictureRegion,
        _chroma_list: &[VlcFourcc],
        detector: F,
    ) -> VlcResult<Option<SubpictureRegion>>
    where
        F: Fn(&str) -> Option<String>,
    {
        for segment in &region_in.segments {
            let Some(raw_text) = segment.text.as_deref() else {
                continue;
            };
            if raw_text.is_empty() {
                continue;
            }
            if self.last_string == raw_text {
                continue;
            }
            if raw_text == "\n" {
                continue;
            }

            self.last_string = raw_text.to_owned();
            self.debug_log.push(format!("Speaking '{raw_text}'"));

            if let Some(detected_locale) = detector(raw_text)
                && detected_locale != self.current_locale
            {
                self.current_locale = detected_locale;
                self.debug_log.push(format!(
                    "switching speaker locale to '{}'",
                    self.current_locale
                ));

                let mut selected_voice: Option<String> = None;
                for voice in self.synthesizer.available_voices() {
                    let prefix: String = voice.language.chars().take(LOCALE_PREFIX_LEN).collect();
                    if prefix.chars().count() == LOCALE_PREFIX_LEN
                        && prefix == self.current_locale
                    {
                        self.debug_log
                            .push(format!("switched to voice '{}'", voice.name));
                        if EXCLUDED_VOICES.contains(&voice.name.as_str()) {
                            continue;
                        }
                        selected_voice = Some(voice.identifier.clone());
                        break;
                    }
                }

                if let Some(voice_id) = selected_voice {
                    let _ = self.synthesizer.set_voice(&voice_id);
                }
            }

            self.synthesizer.start_speaking_string(raw_text);
        }

        Ok(None)
    }
}

impl<S: SpeechSynthesizer> Drop for SpeechRenderer<S> {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Mirrors the C `Create(filter_t *)` entry point.
pub fn create_filter() -> VlcResult<FilterSys> {
    Ok(SpeechRenderer::create())
}

/// Mirrors the C `Destroy(filter_t *)` entry point.
pub fn destroy_filter(mut filter: FilterSys) {
    filter.destroy();
}

/// Mirrors the C `RenderText(filter_t *, const subpicture_region_t *, const vlc_fourcc_t *)`
/// callback in `vlc_filter_operations`.
pub fn render_text(
    filter: &mut FilterSys,
    region_in: &SubpictureRegion,
    chroma_list: &[VlcFourcc],
) -> VlcResult<Option<SubpictureRegion>> {
    filter.render_text(region_in, chroma_list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_null_empty_newline_and_duplicate_segments() {
        let mut filter = create_filter().expect("create_filter must succeed");
        let region = SubpictureRegion::from_segments(vec![
            TextSegment::empty(),
            TextSegment::new(""),
            TextSegment::new("\n"),
            TextSegment::new("Hello world"),
            TextSegment::new("Hello world"),
            TextSegment::new("\n"),
            TextSegment::new("Next line"),
        ]);

        let out = render_text(&mut filter, &region, &[]).expect("render_text must succeed");
        assert!(out.is_none());
        assert_eq!(
            filter.synthesizer.spoken_history(),
            &["Hello world".to_owned(), "Next line".to_owned()]
        );
        assert_eq!(filter.last_string, "Next line");
        assert!(filter.synthesizer.is_speaking());

        destroy_filter(filter);
    }

    #[test]
    fn skips_agnes_and_albert_and_selects_matching_locale_voice() {
        let mut filter = create_filter().expect("create_filter must succeed");

        let en_region = SubpictureRegion::from_segments(vec![TextSegment::new("Hello world")]);
        render_text(&mut filter, &en_region, &[]).expect("english render");
        assert_eq!(filter.current_locale, "en");
        assert_eq!(
            filter.synthesizer.current_voice(),
            Some("com.apple.speech.synthesis.voice.Alex")
        );

        let fr_region =
            SubpictureRegion::from_segments(vec![TextSegment::new("Bonjour et merci")]);
        render_text(&mut filter, &fr_region, &[]).expect("french render");
        assert_eq!(filter.current_locale, "fr");
        assert_eq!(
            filter.synthesizer.current_voice(),
            Some("com.apple.speech.synthesis.voice.Thomas")
        );
    }

    #[test]
    fn destroy_stops_speaking_and_clears_state() {
        let mut filter = create_filter().expect("create_filter must succeed");
        let region = SubpictureRegion::from_segments(vec![TextSegment::new("Bonjour")]);
        render_text(&mut filter, &region, &[]).expect("render");
        assert!(filter.synthesizer.is_speaking());
        assert!(!filter.current_locale.is_empty());
        assert!(!filter.last_string.is_empty());

        filter.destroy();
        assert!(!filter.synthesizer.is_speaking());
        assert!(filter.current_locale.is_empty());
        assert!(filter.last_string.is_empty());
    }

    #[test]
    fn language_detector_handles_scripts_and_non_linguistic_input() {
        assert_eq!(language_code_for_string("   "), None);
        assert_eq!(language_code_for_string("12345!?"), None);
        assert_eq!(
            language_code_for_string("こんにちは世界"),
            Some("ja".to_owned())
        );
        assert_eq!(
            language_code_for_string("Das ist nicht gut"),
            Some("de".to_owned())
        );
        assert_eq!(
            language_code_for_string("Hola, muchas gracias"),
            Some("es".to_owned())
        );
    }
}
