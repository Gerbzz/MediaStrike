//! Pure-Rust port of `videolan/vlc` `src/misc/probe.c` (and `include/vlc_probe.h` contract).
//!
//! Run-time service listing / module probing.
//!
//! Upstream provenance:
//! - Original file: `src/misc/probe.c` (`videolan/vlc`)
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::{VlcError, VlcResult};

/// Continue probing subsequent modules (`VLC_PROBE_CONTINUE`, aliases `VLC_EGENERIC` in C).
pub const VLC_PROBE_CONTINUE: i32 = -1;

/// Halt probing immediately (`VLC_PROBE_STOP`, aliases `VLC_SUCCESS` in C).
pub const VLC_PROBE_STOP: i32 = 0;

/// Result returned by a probe module activation callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProbeStatus {
    /// Module did not claim exclusive ownership; continue probing remaining modules.
    #[default]
    Continue,
    /// Module requested probing to stop (`VLC_PROBE_STOP` / `VLC_SUCCESS`).
    Stop,
}

impl ProbeStatus {
    /// Converts a C-style VLC status code into a [`ProbeStatus`].
    ///
    /// In upstream VLC, `VLC_SUCCESS` (`0`) halts probing (`VLC_PROBE_STOP`),
    /// while `VLC_EGENERIC` (non-zero) continues probing (`VLC_PROBE_CONTINUE`).
    pub const fn from_vlc_code(code: i32) -> Self {
        if code == VLC_PROBE_STOP {
            Self::Stop
        } else {
            Self::Continue
        }
    }

    /// Converts this [`ProbeStatus`] back to its upstream C-style constant.
    pub const fn to_vlc_code(self) -> i32 {
        match self {
            Self::Continue => VLC_PROBE_CONTINUE,
            Self::Stop => VLC_PROBE_STOP,
        }
    }
}

/// Run-time probe collector object (`vlc_probe_t`).
///
/// Mirrors `struct vlc_probe_t` from `include/vlc_probe.h` and its lifecycle in
/// `src/misc/probe.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcProbe<T> {
    capability: String,
    list: Vec<T>,
    halted: bool,
    halted_by: Option<String>,
    warnings: Vec<String>,
}

impl<T> VlcProbe<T> {
    /// Creates a new probe state for the given module `capability`.
    pub fn new(capability: impl Into<String>) -> Self {
        Self {
            capability: capability.into(),
            list: Vec::new(),
            halted: false,
            halted_by: None,
            warnings: Vec::new(),
        }
    }

    /// Returns the capability string being probed.
    pub fn capability(&self) -> &str {
        &self.capability
    }

    /// Appends one discovered service/item to the probe list (`vlc_probe_add`).
    ///
    /// Uses fallible reservation so allocation failure maps to [`VlcError::NoMem`],
    /// matching `realloc` -> `VLC_ENOMEM` in `vlc_probe_add`.
    pub fn add(&mut self, item: T) -> VlcResult<()> {
        self.list.try_reserve(1).map_err(|_| VlcError::NoMem)?;
        self.list.push(item);
        Ok(())
    }

    /// Appends multiple discovered items to the probe list.
    pub fn extend<I>(&mut self, items: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = T>,
    {
        for item in items {
            self.add(item)?;
        }
        Ok(())
    }

    /// Returns the number of collected items (`probe->count`).
    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// Returns a slice of items collected so far.
    pub fn items(&self) -> &[T] {
        &self.list
    }

    /// Consumes the probe object and returns the collected items (`probe->list`).
    pub fn into_items(self) -> Vec<T> {
        self.list
    }

    /// Returns `true` if a module returned [`ProbeStatus::Stop`] and halted probing.
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    /// Returns the name of the module that halted probing, if any.
    pub fn halted_by(&self) -> Option<&str> {
        self.halted_by.as_deref()
    }

    /// Returns diagnostic warnings emitted during probing (e.g., `"probing halted"`).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

/// A probeable module participating in `vlc_probe` (`module_t`).
pub trait ProbeModule<T> {
    /// Human-readable module name.
    fn name(&self) -> &str;

    /// Capability advertised by this module (matched against `vlc_probe` capability).
    fn capability(&self) -> &str;

    /// Activation / probing entrypoint (`module_need` callback).
    ///
    /// Modules normally populate `probe` via [`VlcProbe::add`] and return
    /// [`ProbeStatus::Continue`]. Returning [`ProbeStatus::Stop`] signals
    /// `vlc_probe` to log `"probing halted"`, call [`ProbeModule::unneed`],
    /// and stop probing further modules.
    fn probe(&self, probe: &mut VlcProbe<T>) -> ProbeStatus;

    /// Deactivation hook invoked if [`ProbeModule::probe`] returned [`ProbeStatus::Stop`]
    /// (`module_unneed`).
    fn unneed(&self, _probe: &mut VlcProbe<T>) {}
}

/// Closure-backed [`ProbeModule`] adapter for lightweight service probes.
pub struct FnProbeModule<T, F> {
    name: String,
    capability: String,
    callback: F,
    _marker: std::marker::PhantomData<fn(&mut VlcProbe<T>) -> ProbeStatus>,
}

impl<T, F> FnProbeModule<T, F>
where
    F: Fn(&mut VlcProbe<T>) -> ProbeStatus,
{
    /// Creates a new closure-backed probe module.
    pub fn new(
        name: impl Into<String>,
        capability: impl Into<String>,
        callback: F,
    ) -> Self {
        Self {
            name: name.into(),
            capability: capability.into(),
            callback,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<T, F> ProbeModule<T> for FnProbeModule<T, F>
where
    F: Fn(&mut VlcProbe<T>) -> ProbeStatus,
{
    fn name(&self) -> &str {
        &self.name
    }

    fn capability(&self) -> &str {
        &self.capability
    }

    fn probe(&self, probe: &mut VlcProbe<T>) -> ProbeStatus {
        (self.callback)(probe)
    }
}

/// Completed output from [`vlc_probe`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcProbeReport<T> {
    /// Collected entries (`probe->list`).
    pub items: Vec<T>,
    /// Number of collected entries (`*pcount = probe->count`).
    pub count: usize,
    /// Whether a module stopped probing early (`mod != NULL`).
    pub halted: bool,
    /// Name of the module that stopped probing, if any.
    pub halted_by: Option<String>,
    /// Diagnostic warnings emitted during probing.
    pub warnings: Vec<String>,
}

impl<T> VlcProbeReport<T> {
    /// Consumes the report and returns `(items, count)`.
    pub fn into_parts(self) -> (Vec<T>, usize) {
        (self.items, self.count)
    }
}

/// Probes all modules matching `capability` and collects their reported services.
///
/// Faithfully mirrors `vlc_probe(obj, capability, pcount)` in `src/misc/probe.c`:
/// 1. Allocates and initializes a [`VlcProbe`] (`list` empty, `count = 0`).
/// 2. Scans `modules` matching `capability` in order (`module_need(..., false)`).
/// 3. If any module returns [`ProbeStatus::Stop`] (`VLC_PROBE_STOP` / non-NULL `mod`),
///    records the `"probing halted"` warning (`msg_Warn`), calls
///    [`ProbeModule::unneed`] (`module_unneed`), and stops scanning further modules.
/// 4. Returns the collected items and final item count (`*pcount = probe->count`).
pub fn vlc_probe<'a, T, I>(capability: &str, modules: I) -> VlcProbeReport<T>
where
    T: 'a,
    I: IntoIterator<Item = &'a dyn ProbeModule<T>>,
{
    let mut probe = VlcProbe::new(capability);

    for module in modules {
        if module.capability() != capability {
            continue;
        }
        if module.probe(&mut probe) == ProbeStatus::Stop {
            probe.halted = true;
            probe.halted_by = Some(module.name().to_owned());
            probe.warnings.push("probing halted".to_owned());
            module.unneed(&mut probe);
            break;
        }
    }

    let count = probe.count();
    let halted = probe.halted;
    let halted_by = probe.halted_by.take();
    let warnings = std::mem::take(&mut probe.warnings);
    let items = probe.into_items();

    VlcProbeReport {
        items,
        count,
        halted,
        halted_by,
        warnings,
    }
}

/// Convenience wrapper matching the C return signature `(list, count)` of `vlc_probe`.
pub fn vlc_probe_list<'a, T, I>(capability: &str, modules: I) -> (Vec<T>, usize)
where
    T: 'a,
    I: IntoIterator<Item = &'a dyn ProbeModule<T>>,
{
    vlc_probe(capability, modules).into_parts()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct TrackingStopModule {
        name: &'static str,
        capability: &'static str,
        unneeded: Cell<bool>,
    }

    impl ProbeModule<&'static str> for TrackingStopModule {
        fn name(&self) -> &str {
            self.name
        }

        fn capability(&self) -> &str {
            self.capability
        }

        fn probe(&self, probe: &mut VlcProbe<&'static str>) -> ProbeStatus {
            let _ = probe.add("stopped_entry");
            ProbeStatus::Stop
        }

        fn unneed(&self, _probe: &mut VlcProbe<&'static str>) {
            self.unneeded.set(true);
        }
    }

    #[test]
    fn probe_collects_across_multiple_matching_modules() {
        let m1 = FnProbeModule::new("alsa", "audio_probe", |p: &mut VlcProbe<String>| {
            p.add("hw:0,0".to_owned()).expect("add");
            p.add("hw:1,0".to_owned()).expect("add");
            ProbeStatus::Continue
        });
        let m_other = FnProbeModule::new("v4l2", "video_probe", |p: &mut VlcProbe<String>| {
            p.add("/dev/video0".to_owned()).expect("add");
            ProbeStatus::Continue
        });
        let m2 = FnProbeModule::new("pulse", "audio_probe", |p: &mut VlcProbe<String>| {
            p.add("pulse:default".to_owned()).expect("add");
            ProbeStatus::Continue
        });

        let modules: [&dyn ProbeModule<String>; 3] = [&m1, &m_other, &m2];
        let report = vlc_probe("audio_probe", modules);

        assert_eq!(
            report.items,
            vec![
                "hw:0,0".to_owned(),
                "hw:1,0".to_owned(),
                "pulse:default".to_owned()
            ]
        );
        assert_eq!(report.count, 3);
        assert!(!report.halted);
        assert_eq!(report.halted_by, None);
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn probe_halts_on_stop_warns_and_calls_unneed() {
        let m1 = FnProbeModule::new("first", "services_probe", |p: &mut VlcProbe<&'static str>| {
            p.add("svc_a").expect("add");
            ProbeStatus::Continue
        });
        let stopper = TrackingStopModule {
            name: "stopper",
            capability: "services_probe",
            unneeded: Cell::new(false),
        };
        let m3 = FnProbeModule::new("after", "services_probe", |p: &mut VlcProbe<&'static str>| {
            p.add("should_not_run").expect("add");
            ProbeStatus::Continue
        });

        let modules: [&dyn ProbeModule<&'static str>; 3] = [&m1, &stopper, &m3];
        let report = vlc_probe("services_probe", modules);

        assert!(stopper.unneeded.get());
        assert!(report.halted);
        assert_eq!(report.halted_by.as_deref(), Some("stopper"));
        assert_eq!(report.warnings, vec!["probing halted".to_owned()]);
        assert_eq!(report.items, vec!["svc_a", "stopped_entry"]);
        assert_eq!(report.count, 2);
    }

    #[test]
    fn probe_empty_when_no_module_matches() {
        let m1 = FnProbeModule::new("alsa", "audio_probe", |p: &mut VlcProbe<u32>| {
            p.add(42).expect("add");
            ProbeStatus::Continue
        });
        let modules: [&dyn ProbeModule<u32>; 1] = [&m1];
        let (items, count) = vlc_probe_list("services_probe", modules);

        assert!(items.is_empty());
        assert_eq!(count, 0);
    }

    #[test]
    fn status_code_round_trip() {
        assert_eq!(ProbeStatus::from_vlc_code(VLC_PROBE_STOP), ProbeStatus::Stop);
        assert_eq!(
            ProbeStatus::from_vlc_code(VLC_PROBE_CONTINUE),
            ProbeStatus::Continue
        );
        assert_eq!(ProbeStatus::Stop.to_vlc_code(), VLC_PROBE_STOP);
        assert_eq!(ProbeStatus::Continue.to_vlc_code(), VLC_PROBE_CONTINUE);
    }
}
