//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_text.cpp`
//! (and its companion header `modules/gui/skins2/utils/var_text.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)
//!
//! Implements the `skins2` text variable (`VarText`), which supports dynamic
//! `"$X"` variable substitution (`$H`, `$T`, `$t`, `$L`, `$l`, `$D`, `$d`, `$V`,
//! `$N`, `$F`, `$B`, `$S`, `$R`), selective observer registration for referenced
//! variables, change deduplication, and downstream observer notifications.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Variable type identifier matching upstream `VarText::m_type`.
pub const VAR_TEXT_TYPE: &str = "text";

/// Upstream variable sources that a [`VarText`] may observe when variable
/// substitution (`subst_vars`) is enabled.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObservedVar {
    /// Help text (`$H`), sourced from `VarManager::getHelpText()`.
    HelpText,
    /// Stream time (`$T`, `$t`, `$L`, `$l`, `$D`, `$d`), sourced from `VlcProc::getTimeVar()`.
    Time,
    /// Volume percentage (`$V`), sourced from `VlcProc::getVolumeVar()`.
    Volume,
    /// Stream name (`$N`), sourced from `VlcProc::getStreamNameVar()`.
    StreamName,
    /// Stream URI (`$F`), sourced from `VlcProc::getStreamURIVar()`.
    StreamUri,
    /// Stream bit rate (`$B`), sourced from `VlcProc::getStreamBitRateVar()`.
    StreamBitRate,
    /// Stream sample rate (`$S`), sourced from `VlcProc::getStreamSampleRateVar()`.
    StreamSampleRate,
    /// Playback speed (`$R`), sourced from `VlcProc::getSpeedVar()`.
    Speed,
}

/// Read-only provider supplying the runtime strings resolved by [`VarText::get`],
/// mirroring `VarManager` and `VlcProc` in upstream `var_text.cpp`.
pub trait VarTextProvider {
    /// Help text (`$H`, `VarManager::getHelpText().get()`).
    fn help_text(&self) -> String;
    /// Current playback time (`$T` / `$t`, `StreamTime::getAsStringCurrTime(short_format)`).
    fn curr_time(&self, short_format: bool) -> String;
    /// Remaining playback time (`$L` / `$l`, `StreamTime::getAsStringTimeLeft(short_format)`).
    fn time_left(&self, short_format: bool) -> String;
    /// Total stream duration (`$D` / `$d`, `StreamTime::getAsStringDuration(short_format)`).
    fn duration(&self, short_format: bool) -> String;
    /// Volume as percentage string (`$V`, `Volume::getAsStringPercent()`).
    fn volume_percent(&self) -> String;
    /// Stream display name (`$N`, `VlcProc::getStreamNameVar().get()`).
    fn stream_name(&self) -> String;
    /// Stream URI (`$F`, `VlcProc::getStreamURIVar().get()`).
    fn stream_uri(&self) -> String;
    /// Stream bitrate string (`$B`, `VlcProc::getStreamBitRateVar().get()`).
    fn stream_bit_rate(&self) -> String;
    /// Stream sample rate string (`$S`, `VlcProc::getStreamSampleRateVar().get()`).
    fn stream_sample_rate(&self) -> String;
    /// Playback speed string (`$R`, `VlcProc::getSpeedVar().get()`).
    fn speed(&self) -> String;
}

/// In-memory [`VarTextProvider`] storing values for all supported `$X` tokens.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VarTextContext {
    pub help_text: String,
    pub curr_time: String,
    pub curr_time_short: String,
    pub time_left: String,
    pub time_left_short: String,
    pub duration: String,
    pub duration_short: String,
    pub volume_percent: String,
    pub stream_name: String,
    pub stream_uri: String,
    pub stream_bit_rate: String,
    pub stream_sample_rate: String,
    pub speed: String,
}

impl VarTextProvider for VarTextContext {
    fn help_text(&self) -> String {
        self.help_text.clone()
    }

    fn curr_time(&self, short_format: bool) -> String {
        if short_format {
            self.curr_time_short.clone()
        } else {
            self.curr_time.clone()
        }
    }

    fn time_left(&self, short_format: bool) -> String {
        if short_format {
            self.time_left_short.clone()
        } else {
            self.time_left.clone()
        }
    }

    fn duration(&self, short_format: bool) -> String {
        if short_format {
            self.duration_short.clone()
        } else {
            self.duration.clone()
        }
    }

    fn volume_percent(&self) -> String {
        self.volume_percent.clone()
    }

    fn stream_name(&self) -> String {
        self.stream_name.clone()
    }

    fn stream_uri(&self) -> String {
        self.stream_uri.clone()
    }

    fn stream_bit_rate(&self) -> String {
        self.stream_bit_rate.clone()
    }

    fn stream_sample_rate(&self) -> String {
        self.stream_sample_rate.clone()
    }

    fn speed(&self) -> String {
        self.speed.clone()
    }
}

/// Snapshot passed to downstream [`VarText`] observers upon `notify()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VarTextSnapshot<'a> {
    pub raw_text: &'a str,
    pub last_text: &'a str,
    pub subst_vars: bool,
    pub notify_count: u64,
}

type ObserverCallback = Box<dyn FnMut(&VarTextSnapshot<'_>) + Send>;

/// Skin string variable (`VarText`) supporting `"$X"` placeholder substitution
/// and observer notifications.
pub struct VarText {
    /// Raw text template (`m_text`).
    text: String,
    /// Last expanded text observed during `onUpdate` (`m_lastText`).
    last_text: String,
    /// Whether `"$X"` variables are substituted (`m_substVars`).
    subst_vars: bool,
    /// Set of upstream variable sources currently observed by this `VarText`.
    observed_vars: BTreeSet<ObservedVar>,
    /// Downstream observers subscribed to this `Subject<VarText>`.
    observers: BTreeMap<u64, ObserverCallback>,
    /// Monotonic observer ID generator.
    next_observer_id: u64,
    /// Number of times `notify()` has been invoked.
    notify_count: u64,
}

impl Default for VarText {
    fn default() -> Self {
        Self::new(true)
    }
}

impl fmt::Debug for VarText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarText")
            .field("type", &VAR_TEXT_TYPE)
            .field("text", &self.text)
            .field("last_text", &self.last_text)
            .field("subst_vars", &self.subst_vars)
            .field("observed_vars", &self.observed_vars)
            .field("observer_count", &self.observers.len())
            .field("notify_count", &self.notify_count)
            .finish()
    }
}

impl Drop for VarText {
    fn drop(&mut self) {
        if self.subst_vars {
            self.del_observers();
        }
    }
}

impl VarText {
    /// Create a new `VarText` variable.
    ///
    /// Set `subst_vars` to `true` to replace `"$X"` variables in [`Self::get`],
    /// matching `VarText::VarText(intf_thread_t*, bool substVars = true)`.
    pub fn new(subst_vars: bool) -> Self {
        Self {
            text: String::new(),
            last_text: String::new(),
            subst_vars,
            observed_vars: BTreeSet::new(),
            observers: BTreeMap::new(),
            next_observer_id: 1,
            notify_count: 0,
        }
    }

    /// Return the variable type identifier (`"text"`, `VarText::getType()`).
    pub fn get_type(&self) -> &'static str {
        VAR_TEXT_TYPE
    }

    /// Return whether `"$X"` variable substitution is enabled.
    pub fn subst_vars(&self) -> bool {
        self.subst_vars
    }

    /// Return the raw unexpanded text template (`m_text`).
    pub fn raw_text(&self) -> &str {
        &self.text
    }

    /// Return the last expanded text cached by `on_update` (`m_lastText`).
    pub fn last_text(&self) -> &str {
        &self.last_text
    }

    /// Return the total number of `notify()` dispatches emitted so far.
    pub fn notify_count(&self) -> u64 {
        self.notify_count
    }

    /// Return the set of upstream variable sources currently observed.
    pub fn observed_vars(&self) -> &BTreeSet<ObservedVar> {
        &self.observed_vars
    }

    /// Check whether a specific upstream variable source is currently observed.
    pub fn is_observing(&self, var: ObservedVar) -> bool {
        self.observed_vars.contains(&var)
    }

    /// Resolve and return the text (`VarText::get()`).
    ///
    /// When `subst_vars` is `false`, returns the raw text unmodified.
    /// Otherwise `$H` is replaced at most once first (in case the help text
    /// contains other `$X` variables), followed by all occurrences of
    /// `$T`, `$t`, `$L`, `$l`, `$D`, `$d`, `$V`, `$N`, `$F`, `$B`, `$S`, and `$R`
    /// in that exact order.
    pub fn get(&self, provider: &dyn VarTextProvider) -> String {
        if !self.subst_vars {
            return self.text.clone();
        }

        let mut temp = self.text.clone();

        // $H is processed first, in case the help string contains other variables
        // to replace. And it is replaced only once, in case one of these other
        // variables is $H...
        if let Some(pos) = temp.find("$H") {
            let help = provider.help_text();
            temp.replace_range(pos..pos + 2, &help);
        }

        if temp.contains('$') {
            replace_all_token(&mut temp, "$T", &provider.curr_time(false));
            replace_all_token(&mut temp, "$t", &provider.curr_time(true));
            replace_all_token(&mut temp, "$L", &provider.time_left(false));
            replace_all_token(&mut temp, "$l", &provider.time_left(true));
            replace_all_token(&mut temp, "$D", &provider.duration(false));
            replace_all_token(&mut temp, "$d", &provider.duration(true));
            replace_all_token(&mut temp, "$V", &provider.volume_percent());
            replace_all_token(&mut temp, "$N", &provider.stream_name());
            replace_all_token(&mut temp, "$F", &provider.stream_uri());
            replace_all_token(&mut temp, "$B", &provider.stream_bit_rate());
            replace_all_token(&mut temp, "$S", &provider.stream_sample_rate());
            replace_all_token(&mut temp, "$R", &provider.speed());
        }

        temp
    }

    /// Set the internal text (`VarText::set()`).
    ///
    /// Returns early without re-subscribing or notifying if `text` equals the
    /// current raw text (preventing infinite update loops).
    pub fn set(&mut self, text: impl Into<String>) {
        let next = text.into();
        if next == self.text {
            return;
        }

        self.text = next;

        if self.subst_vars {
            // Stop observing other variables
            self.del_observers();

            // Observe needed variables
            if self.text.contains("$H") {
                self.observed_vars.insert(ObservedVar::HelpText);
            }
            if self.text.contains("$T")
                || self.text.contains("$t")
                || self.text.contains("$L")
                || self.text.contains("$l")
                || self.text.contains("$D")
                || self.text.contains("$d")
            {
                self.observed_vars.insert(ObservedVar::Time);
            }
            if self.text.contains("$V") {
                self.observed_vars.insert(ObservedVar::Volume);
            }
            if self.text.contains("$N") {
                self.observed_vars.insert(ObservedVar::StreamName);
            }
            if self.text.contains("$F") {
                self.observed_vars.insert(ObservedVar::StreamUri);
            }
            if self.text.contains("$B") {
                self.observed_vars.insert(ObservedVar::StreamBitRate);
            }
            if self.text.contains("$S") {
                self.observed_vars.insert(ObservedVar::StreamSampleRate);
            }
            if self.text.contains("$R") {
                self.observed_vars.insert(ObservedVar::Speed);
            }
        }

        self.notify();
    }

    /// Called when an observed variable is modified (`VarText::onUpdate`).
    ///
    /// Re-evaluates [`Self::get`]; if the resulting text differs from
    /// `last_text`, updates `last_text`, notifies observers, and returns `true`.
    pub fn on_update(&mut self, provider: &dyn VarTextProvider) -> bool {
        let new_text = self.get(provider);
        if new_text != self.last_text {
            self.last_text = new_text;
            self.notify();
            true
        } else {
            false
        }
    }

    /// Alias matching `VarText::onUpdate(Subject<VarPercent>&, void*)`.
    pub fn on_update_percent(&mut self, provider: &dyn VarTextProvider) -> bool {
        self.on_update(provider)
    }

    /// Alias matching `VarText::onUpdate(Subject<VarText>&, void*)`.
    pub fn on_update_text(&mut self, provider: &dyn VarTextProvider) -> bool {
        self.on_update(provider)
    }

    /// Stop observing all upstream variables (`VarText::delObservers`).
    pub fn del_observers(&mut self) {
        self.observed_vars.clear();
    }

    /// Register a downstream observer callback (`Subject<VarText>::addObserver`)
    /// and return its removal token.
    pub fn add_observer<F>(&mut self, callback: F) -> u64
    where
        F: FnMut(&VarTextSnapshot<'_>) + Send + 'static,
    {
        let id = self.next_observer_id;
        self.next_observer_id = self.next_observer_id.wrapping_add(1).max(1);
        self.observers.insert(id, Box::new(callback));
        id
    }

    /// Remove a downstream observer by token (`Subject<VarText>::delObserver`).
    pub fn del_observer(&mut self, id: u64) -> bool {
        self.observers.remove(&id).is_some()
    }

    /// Return the number of registered downstream observers.
    pub fn observer_count(&self) -> usize {
        self.observers.len()
    }

    /// Notify all downstream observers (`Subject<VarText>::notify`).
    pub fn notify(&mut self) {
        self.notify_count += 1;
        let snapshot = VarTextSnapshot {
            raw_text: &self.text,
            last_text: &self.last_text,
            subst_vars: self.subst_vars,
            notify_count: self.notify_count,
        };
        for cb in self.observers.values_mut() {
            cb(&snapshot);
        }
    }
}

/// Replace all non-overlapping occurrences of `token` in `text` with `replacement`.
/// Advancing `start` past each replacement guarantees termination even if
/// `replacement` itself contains `token`.
fn replace_all_token(text: &mut String, token: &str, replacement: &str) {
    let mut start = 0;
    while let Some(rel_pos) = text[start..].find(token) {
        let pos = start + rel_pos;
        text.replace_range(pos..pos + token.len(), replacement);
        start = pos + replacement.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn sample_context() -> VarTextContext {
        VarTextContext {
            help_text: "Track $N ($V%) [nested $H]".to_string(),
            curr_time: "0:01:23".to_string(),
            curr_time_short: "1:23".to_string(),
            time_left: "-0:02:00".to_string(),
            time_left_short: "-2:00".to_string(),
            duration: "0:03:23".to_string(),
            duration_short: "3:23".to_string(),
            volume_percent: "75".to_string(),
            stream_name: "Test Song".to_string(),
            stream_uri: "file:///music/test.flac".to_string(),
            stream_bit_rate: "1024".to_string(),
            stream_sample_rate: "48".to_string(),
            speed: "1.00x".to_string(),
        }
    }

    #[test]
    fn type_and_disabled_substitution() {
        let ctx = sample_context();
        let mut vt = VarText::new(false);
        assert_eq!(vt.get_type(), "text");
        assert!(!vt.subst_vars());

        vt.set("Playing $N at $V%");
        assert_eq!(vt.get(&ctx), "Playing $N at $V%");
        assert!(vt.observed_vars().is_empty());
    }

    #[test]
    fn substitutes_all_tokens_and_help_once_first() {
        let ctx = sample_context();
        let mut vt = VarText::new(true);
        vt.set("$H | $H | $T/$t | $L/$l | $D/$d | $V% | $N | $F | $B kbps | $S kHz | $R");

        let rendered = vt.get(&ctx);
        assert_eq!(
            rendered,
            "Track Test Song (75%) [nested $H] | $H | 0:01:23/1:23 | -0:02:00/-2:00 | 0:03:23/3:23 | 75% | Test Song | file:///music/test.flac | 1024 kbps | 48 kHz | 1.00x"
        );
    }

    #[test]
    fn observer_subscription_tracks_referenced_variables() {
        let mut vt = VarText::new(true);
        vt.set("Time $t / $D - Vol $V");

        assert!(vt.is_observing(ObservedVar::Time));
        assert!(vt.is_observing(ObservedVar::Volume));
        assert!(!vt.is_observing(ObservedVar::HelpText));
        assert!(!vt.is_observing(ObservedVar::StreamName));

        // Re-setting replaces old observed variable set.
        vt.set("Now: $N ($B)");
        assert!(!vt.is_observing(ObservedVar::Time));
        assert!(!vt.is_observing(ObservedVar::Volume));
        assert!(vt.is_observing(ObservedVar::StreamName));
        assert!(vt.is_observing(ObservedVar::StreamBitRate));

        vt.del_observers();
        assert!(vt.observed_vars().is_empty());
    }

    #[test]
    fn set_and_on_update_deduplicate_notifications() {
        let mut ctx = sample_context();
        let mut vt = VarText::new(true);
        let events: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        let obs_id = vt.add_observer(move |snap| {
            events_clone
                .lock()
                .unwrap()
                .push((snap.raw_text.to_string(), snap.last_text.to_string()));
        });
        assert_eq!(vt.observer_count(), 1);

        // Setting the same empty string should be a no-op.
        vt.set("");
        assert_eq!(vt.notify_count(), 0);

        vt.set("$N ($V%)");
        assert_eq!(vt.notify_count(), 1);

        // Setting identical raw text does not re-notify.
        vt.set("$N ($V%)");
        assert_eq!(vt.notify_count(), 1);

        // First on_update computes expanded text != "" -> notifies.
        assert!(vt.on_update_percent(&ctx));
        assert_eq!(vt.last_text(), "Test Song (75%)");
        assert_eq!(vt.notify_count(), 2);

        // Unchanged context -> no notification.
        assert!(!vt.on_update_text(&ctx));
        assert_eq!(vt.notify_count(), 2);

        // Changed volume -> notifies with updated text.
        ctx.volume_percent = "90".to_string();
        assert!(vt.on_update_percent(&ctx));
        assert_eq!(vt.last_text(), "Test Song (90%)");
        assert_eq!(vt.notify_count(), 3);

        assert!(vt.del_observer(obs_id));
        assert_eq!(vt.observer_count(), 0);
        assert_eq!(events.lock().unwrap().len(), 3);
    }

    #[test]
    fn self_referential_metadata_does_not_loop() {
        let mut ctx = sample_context();
        ctx.stream_name = "Literal $N Token".to_string();

        let mut vt = VarText::new(true);
        vt.set("Song: $N / $N");
        assert_eq!(vt.get(&ctx), "Song: Literal $N Token / Literal $N Token");
    }
}
