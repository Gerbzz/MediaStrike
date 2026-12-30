//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_text.hpp`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Upstream provenance: `modules/gui/skins2/utils/var_text.hpp`
//! Licensed under GPL-2.0-or-later / LGPL-2.1-or-later (matching VideoLAN VLC).

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::rc::{Rc, Weak};

/// UTF-8 skin string type mirroring VLC skins2 `UString`.
pub type UString = String;

/// Variable type string for [`VarText`] (`VarText::m_type = "text"`).
pub const VAR_TEXT_TYPE: &str = "text";

/// Variable type string for [`VarPercent`] (`"percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Base trait for skins2 variable objects (`Variable` in `variable.hpp`).
pub trait Variable {
    /// Get the variable type identifier.
    fn get_type(&self) -> &str;
}

/// Observer interface in the Observer design pattern (`Observer<S, ARG = void>`).
pub trait Observer<S> {
    /// Method called when the observed subject is modified.
    fn on_update(&mut self, subject: &S);
}

/// Subject in the Observer design pattern (`Subject<S, ARG = void>`).
///
/// Uses `Weak<RefCell<dyn Observer<S>>>` keyed by observer allocation address
/// so adding or removing the same observer twice is idempotent and harmless,
/// matching `std::set<Observer<S, ARG>*>` semantics in upstream `observer.hpp`.
pub struct Subject<S> {
    observers: Vec<(usize, Weak<RefCell<dyn Observer<S>>>)>,
}

impl<S> Default for Subject<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for Subject<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subject")
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

impl<S> Subject<S> {
    /// Create a new empty subject.
    pub fn new() -> Self {
        Self {
            observers: Vec::new(),
        }
    }

    /// Add an observer to this subject. Adding the same observer twice is a no-op.
    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn Observer<S>>>) {
        let id = Rc::as_ptr(&observer) as *const () as usize;
        if !self.observers.iter().any(|(existing_id, _)| *existing_id == id) {
            self.observers.push((id, Rc::downgrade(&observer)));
        }
    }

    /// Remove an observer from this subject. Removing an absent observer is a no-op.
    pub fn del_observer(&mut self, observer: Rc<RefCell<dyn Observer<S>>>) {
        let id = Rc::as_ptr(&observer) as *const () as usize;
        self.observers.retain(|(existing_id, _)| *existing_id != id);
    }

    /// Remove all registered observers.
    pub fn clear_observers(&mut self) {
        self.observers.clear();
    }

    /// Number of currently live observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .iter()
            .filter(|(_, weak)| weak.strong_count() > 0)
            .count()
    }

    /// Notify all live observers that `subject` has changed.
    pub fn notify(&self, subject: &S) {
        let active: Vec<Rc<RefCell<dyn Observer<S>>>> = self
            .observers
            .iter()
            .filter_map(|(_, weak)| weak.upgrade())
            .collect();
        for observer in active {
            if let Ok(mut guard) = observer.try_borrow_mut() {
                guard.on_update(subject);
            }
        }
    }
}

/// Percentage variable (`VarPercent` in `var_percent.hpp`), clamped to `[0.0, 1.0]`.
#[derive(Debug, Default)]
pub struct VarPercent {
    value: f32,
    subject: Subject<VarPercent>,
}

impl VarPercent {
    /// Create a new percentage variable initialized to `0.0`.
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            subject: Subject::new(),
        }
    }

    /// Get the current normalized value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Set the normalized value (clamped to `[0.0, 1.0]`) and notify observers on change.
    pub fn set(&mut self, value: f32) {
        let clamped = value.clamp(0.0, 1.0);
        if (clamped - self.value).abs() > f32::EPSILON {
            self.value = clamped;
            self.notify();
        }
    }

    /// Register an observer for changes to this percentage variable.
    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn Observer<VarPercent>>>) {
        self.subject.add_observer(observer);
    }

    /// Unregister an observer from this percentage variable.
    pub fn del_observer(&mut self, observer: Rc<RefCell<dyn Observer<VarPercent>>>) {
        self.subject.del_observer(observer);
    }

    /// Notify all observers of this percentage variable.
    pub fn notify(&self) {
        self.subject.notify(self);
    }
}

impl Variable for VarPercent {
    fn get_type(&self) -> &str {
        VAR_PERCENT_TYPE
    }
}

/// Observed upstream variable categories tracked by [`VarText`] when `subst_vars` is enabled.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObservedVarKind {
    /// `$H` help text variable (`VarManager::getHelpText`).
    Help,
    /// `$T`, `$t`, `$L`, `$l`, `$D`, `$d` playback time variables (`VlcProc::getTimeVar`).
    Time,
    /// `$V` volume percentage variable (`VlcProc::getVolumeVar`).
    Volume,
    /// `$N` stream name variable (`VlcProc::getStreamNameVar`).
    StreamName,
    /// `$F` stream URI variable (`VlcProc::getStreamURIVar`).
    StreamUri,
    /// `$B` stream bitrate variable (`VlcProc::getStreamBitRateVar`).
    StreamBitRate,
    /// `$S` stream sample rate variable (`VlcProc::getStreamSampleRateVar`).
    StreamSampleRate,
    /// `$R` playback speed variable (`VlcProc::getSpeedVar`).
    Speed,
}

/// Substitution values for `$X` escape tokens supported by [`VarText`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VarTextValues {
    /// `$H` - Help text (substituted once first).
    pub help: UString,
    /// `$T` - Current playback time.
    pub time: UString,
    /// `$t` - Current playback time (short form).
    pub time_short: UString,
    /// `$L` - Remaining playback time.
    pub time_left: UString,
    /// `$l` - Remaining playback time (short form).
    pub time_left_short: UString,
    /// `$D` - Media duration.
    pub duration: UString,
    /// `$d` - Media duration (short form).
    pub duration_short: UString,
    /// `$V` - Volume percentage string.
    pub volume: UString,
    /// `$N` - Stream name.
    pub stream_name: UString,
    /// `$F` - Stream URI.
    pub stream_uri: UString,
    /// `$B` - Stream bitrate.
    pub stream_bitrate: UString,
    /// `$S` - Stream sample rate.
    pub stream_sample_rate: UString,
    /// `$R` - Playback speed.
    pub speed: UString,
}

impl VarTextValues {
    /// Look up the replacement string for a `$X` token.
    pub fn lookup(&self, token: &str) -> Option<&str> {
        match token {
            "$H" => Some(&self.help),
            "$T" => Some(&self.time),
            "$t" => Some(&self.time_short),
            "$L" => Some(&self.time_left),
            "$l" => Some(&self.time_left_short),
            "$D" => Some(&self.duration),
            "$d" => Some(&self.duration_short),
            "$V" => Some(&self.volume),
            "$N" => Some(&self.stream_name),
            "$F" => Some(&self.stream_uri),
            "$B" => Some(&self.stream_bitrate),
            "$S" => Some(&self.stream_sample_rate),
            "$R" => Some(&self.speed),
            _ => None,
        }
    }
}

/// String variable (`VarText` in `modules/gui/skins2/utils/var_text.hpp`).
///
/// Optionally substitutes `$X` escape variables (`$H`, `$T`, `$t`, `$L`, `$l`,
/// `$D`, `$d`, `$V`, `$N`, `$F`, `$B`, `$S`, `$R`), observes dependent variables,
/// and notifies downstream observers only when the evaluated text changes.
pub struct VarText {
    /// Subject dispatcher for observers of this `VarText`.
    subject: Subject<VarText>,
    /// The raw text template of the variable (`m_text`).
    text: UString,
    /// Actual text after replacing variables on the last update (`m_lastText`).
    last_text: UString,
    /// Flag to activate or deactivate `$X` variable substitution (`m_substVars`).
    subst_vars: bool,
    /// Variable categories currently observed by this instance.
    observed_vars: BTreeSet<ObservedVarKind>,
    /// Local substitution values used by [`VarText::get`].
    vars: VarTextValues,
}

impl Default for VarText {
    /// Creates a `VarText` with `subst_vars = true`, matching the C++ default argument.
    fn default() -> Self {
        Self::new(true)
    }
}

impl fmt::Debug for VarText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarText")
            .field("type", &Self::TYPE)
            .field("text", &self.text)
            .field("last_text", &self.last_text)
            .field("subst_vars", &self.subst_vars)
            .field("observed_vars", &self.observed_vars)
            .field("observer_count", &self.subject.observer_count())
            .finish()
    }
}

impl VarText {
    /// Static variable type name (`VarText::m_type = "text"`).
    pub const TYPE: &'static str = VAR_TEXT_TYPE;

    /// Construct a new `VarText`. Set `subst_vars` to `true` to replace `$X` variables.
    pub fn new(subst_vars: bool) -> Self {
        Self {
            subject: Subject::new(),
            text: UString::new(),
            last_text: UString::new(),
            subst_vars,
            observed_vars: BTreeSet::new(),
            vars: VarTextValues::default(),
        }
    }

    /// Get the variable type (`"text"`).
    pub fn get_type(&self) -> &str {
        Self::TYPE
    }

    /// Return whether `$X` variable substitution is enabled.
    pub fn subst_vars(&self) -> bool {
        self.subst_vars
    }

    /// Return the raw unexpanded template text (`m_text`).
    pub fn raw_text(&self) -> &str {
        &self.text
    }

    /// Return the last evaluated text recorded during an update (`m_lastText`).
    pub fn last_text(&self) -> &str {
        &self.last_text
    }

    /// Return the set of variable categories currently observed by this instance.
    pub fn observed_vars(&self) -> &BTreeSet<ObservedVarKind> {
        &self.observed_vars
    }

    /// Replace the substitution value table used by [`VarText::get`].
    pub fn set_var_values(&mut self, vars: VarTextValues) {
        self.vars = vars;
    }

    /// Borrow the substitution value table mutably.
    pub fn var_values_mut(&mut self) -> &mut VarTextValues {
        &mut self.vars
    }

    /// Register an observer to be notified when this `VarText` changes.
    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn Observer<VarText>>>) {
        self.subject.add_observer(observer);
    }

    /// Unregister an observer from this `VarText`.
    pub fn del_observer(&mut self, observer: Rc<RefCell<dyn Observer<VarText>>>) {
        self.subject.del_observer(observer);
    }

    /// Number of currently live observers watching this `VarText`.
    pub fn observer_count(&self) -> usize {
        self.subject.observer_count()
    }

    /// Notify all registered observers.
    pub fn notify(&self) {
        self.subject.notify(self);
    }

    /// Set the internal text value (`VarText::set`).
    ///
    /// Ignores identical values to prevent notification loops, updates the set
    /// of observed variable dependencies when `subst_vars` is `true`, and notifies
    /// observers.
    pub fn set(&mut self, text: impl Into<UString>) {
        let next = text.into();
        // Avoid an infinite loop
        if next == self.text {
            return;
        }

        self.text = next;

        if self.subst_vars {
            self.del_observers();

            if self.text.contains("$H") {
                self.observed_vars.insert(ObservedVarKind::Help);
            }
            if ["$T", "$t", "$L", "$l", "$D", "$d"]
                .iter()
                .any(|tok| self.text.contains(tok))
            {
                self.observed_vars.insert(ObservedVarKind::Time);
            }
            if self.text.contains("$V") {
                self.observed_vars.insert(ObservedVarKind::Volume);
            }
            if self.text.contains("$N") {
                self.observed_vars.insert(ObservedVarKind::StreamName);
            }
            if self.text.contains("$F") {
                self.observed_vars.insert(ObservedVarKind::StreamUri);
            }
            if self.text.contains("$B") {
                self.observed_vars.insert(ObservedVarKind::StreamBitRate);
            }
            if self.text.contains("$S") {
                self.observed_vars.insert(ObservedVarKind::StreamSampleRate);
            }
            if self.text.contains("$R") {
                self.observed_vars.insert(ObservedVarKind::Speed);
            }
        }

        self.notify();
    }

    /// Evaluate and return the text (`VarText::get`).
    ///
    /// When `subst_vars` is `false`, returns the raw text unchanged.
    /// When `subst_vars` is `true`, replaces `$H` once first (allowing help text
    /// to reference other variables without `$H` recursion), then substitutes
    /// `$T`, `$t`, `$L`, `$l`, `$D`, `$d`, `$V`, `$N`, `$F`, `$B`, `$S`, `$R`.
    pub fn get(&self) -> UString {
        self.get_with(|_| None)
    }

    /// Evaluate the text using a custom dynamic lookup before falling back to `self.vars`.
    pub fn get_with<F>(&self, lookup: F) -> UString
    where
        F: Fn(&str) -> Option<String>,
    {
        if !self.subst_vars {
            return self.text.clone();
        }

        let resolve = |tok: &str| -> String {
            lookup(tok)
                .or_else(|| self.vars.lookup(tok).map(str::to_owned))
                .unwrap_or_default()
        };

        let mut temp = self.text.clone();

        // $H is processed first, in case the help string contains other variables
        // to replace, and is replaced only once in case one of them is $H.
        if let Some(pos) = temp.find("$H") {
            let help = resolve("$H");
            temp.replace_range(pos..pos + 2, &help);
        }

        for tok in [
            "$T", "$t", "$L", "$l", "$D", "$d", "$V", "$N", "$F", "$B", "$S", "$R",
        ] {
            if temp.contains(tok) {
                let val = resolve(tok);
                temp = temp.replace(tok, &val);
            }
        }

        temp
    }

    /// Method called when an observed [`VarPercent`] variable is modified.
    pub fn on_update_percent(&mut self, _variable: &VarPercent) {
        self.refresh_and_notify();
    }

    /// Method called when an observed [`VarText`] variable is modified.
    pub fn on_update_text(&mut self, _variable: &VarText) {
        self.refresh_and_notify();
    }

    /// Re-evaluate text and notify observers only if the expanded text changed.
    fn refresh_and_notify(&mut self) {
        let new_text = self.get();
        if new_text != self.last_text {
            self.last_text = new_text;
            self.notify();
        }
    }

    /// Stop observing other variables (`VarText::delObservers`).
    fn del_observers(&mut self) {
        self.observed_vars.clear();
    }
}

impl Variable for VarText {
    fn get_type(&self) -> &str {
        Self::TYPE
    }
}

impl Observer<VarPercent> for VarText {
    fn on_update(&mut self, subject: &VarPercent) {
        self.on_update_percent(subject);
    }
}

impl Observer<VarText> for VarText {
    fn on_update(&mut self, subject: &VarText) {
        self.on_update_text(subject);
    }
}

impl Drop for VarText {
    fn drop(&mut self) {
        if self.subst_vars {
            self.del_observers();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingObserver {
        updates: Vec<String>,
    }

    impl RecordingObserver {
        fn new() -> Rc<RefCell<Self>> {
            Rc::new(RefCell::new(Self {
                updates: Vec::new(),
            }))
        }
    }

    impl Observer<VarText> for RecordingObserver {
        fn on_update(&mut self, subject: &VarText) {
            self.updates.push(subject.get());
        }
    }

    #[test]
    fn type_and_no_substitution_mode() {
        let mut vt = VarText::new(false);
        assert_eq!(vt.get_type(), "text");
        assert_eq!(Variable::get_type(&vt), VAR_TEXT_TYPE);
        assert!(!vt.subst_vars());

        let obs = RecordingObserver::new();
        vt.add_observer(obs.clone());

        vt.set("Track: $N ($T) $H");
        assert_eq!(vt.get(), "Track: $N ($T) $H");
        assert!(vt.observed_vars().is_empty());

        // Setting the exact same text must be a no-op (no duplicate notification).
        vt.set("Track: $N ($T) $H");
        assert_eq!(obs.borrow().updates.len(), 1);
    }

    #[test]
    fn variable_substitution_and_help_single_pass() {
        let mut vt = VarText::default();
        assert!(vt.subst_vars());

        vt.set_var_values(VarTextValues {
            help: "Vol=$V Time=$T Self=$H".to_string(),
            time: "01:23".to_string(),
            time_short: "1:23".to_string(),
            time_left: "-02:00".to_string(),
            time_left_short: "-2:00".to_string(),
            duration: "03:23".to_string(),
            duration_short: "3:23".to_string(),
            volume: "75%".to_string(),
            stream_name: "Demo".to_string(),
            stream_uri: "file:///demo.mp3".to_string(),
            stream_bitrate: "320".to_string(),
            stream_sample_rate: "44100".to_string(),
            speed: "1.00x".to_string(),
        });

        vt.set("$H | $H | $V $N $T/$t $L/$l $D/$d $F $B $S $R");
        let rendered = vt.get();
        // First $H expands once (expanding nested $V/$T, keeping literal Self=$H),
        // second $H remains untouched because $H is replaced only once.
        assert_eq!(
            rendered,
            "Vol=75% Time=01:23 Self=$H | $H | 75% Demo 01:23/1:23 -02:00/-2:00 03:23/3:23 file:///demo.mp3 320 44100 1.00x"
        );
        assert_eq!(vt.observed_vars().len(), 8);

        // Changing text resets previous observed vars via del_observers().
        vt.set("Only $V");
        assert_eq!(vt.observed_vars().len(), 1);
        assert!(vt.observed_vars().contains(&ObservedVarKind::Volume));
    }

    #[test]
    fn observer_dedup_and_removal() {
        let mut vt = VarText::new(true);
        let obs = RecordingObserver::new();

        // Adding the same observer twice is idempotent.
        vt.add_observer(obs.clone());
        vt.add_observer(obs.clone());
        assert_eq!(vt.observer_count(), 1);

        vt.set("Hello");
        assert_eq!(obs.borrow().updates, vec!["Hello".to_string()]);

        vt.del_observer(obs.clone());
        assert_eq!(vt.observer_count(), 0);
        vt.set("World");
        assert_eq!(obs.borrow().updates, vec!["Hello".to_string()]);
    }

    #[test]
    fn on_update_notifies_only_when_evaluated_text_changes() {
        let mut vt = VarText::new(true);
        vt.var_values_mut().volume = "50%".to_string();
        vt.set("Vol: $V");

        let obs = RecordingObserver::new();
        vt.add_observer(obs.clone());

        let percent = VarPercent::new(0.5);
        // First update changes last_text from "" to "Vol: 50%" -> notifies.
        Observer::<VarPercent>::on_update(&mut vt, &percent);
        assert_eq!(obs.borrow().updates, vec!["Vol: 50%".to_string()]);
        assert_eq!(vt.last_text(), "Vol: 50%");

        // Second update with unchanged evaluated output -> suppressed.
        let other_text = VarText::new(false);
        Observer::<VarText>::on_update(&mut vt, &other_text);
        assert_eq!(obs.borrow().updates.len(), 1);

        // Changing underlying variable value -> notifies again.
        vt.var_values_mut().volume = "80%".to_string();
        vt.on_update_percent(&percent);
        assert_eq!(
            obs.borrow().updates,
            vec!["Vol: 50%".to_string(), "Vol: 80%".to_string()]
        );
    }
}
