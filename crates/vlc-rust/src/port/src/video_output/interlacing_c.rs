//! Pure-Rust port of `videolan/vlc` `src/video_output/interlacing.c`.
//!
//! Upstream provenance:
//! - Source: `src/video_output/interlacing.c` (and `vout_interlacing_state_t`
//!   from `src/video_output/vout_private.h`)
//! - Copyright (C) 2010 Laurent Aimar (`fenrir _AT_ videolan _DOT_ org`)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Manages video-output deinterlacing configuration variables (`deinterlace`,
//! `deinterlace-mode`, `deinterlace-needed`, `sout-deinterlace-mode`), mode
//! validation, callback dispatch to `vout_ControlChangeInterlacing`, and the
//! 30-second progressive hysteresis timer for automatic interlacing detection.

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Duration in seconds to wait after the last interlaced frame before
/// leaving automatic deinterlacing mode (`VLC_TICK_FROM_SEC(30)`).
pub const DEINTERLACE_PROGRESSIVE_TIMEOUT_SEC: i64 = 30;

/// Tick duration corresponding to [`DEINTERLACE_PROGRESSIVE_TIMEOUT_SEC`].
pub const DEINTERLACE_PROGRESSIVE_TIMEOUT: VlcTick =
    vlc_tick_from_sec(DEINTERLACE_PROGRESSIVE_TIMEOUT_SEC);

/// Supported deinterlacing mode names (`deinterlace_modes` in `interlacing.c`).
pub const DEINTERLACE_MODES: [&str; 11] = [
    "auto",
    "discard",
    "blend",
    "mean",
    "bob",
    "linear",
    "x",
    "yadif",
    "yadif2x",
    "phosphor",
    "ivtc",
];

/// Variable names created and observed by vout interlacing support.
pub const VAR_DEINTERLACE: &str = "deinterlace";
pub const VAR_DEINTERLACE_MODE: &str = "deinterlace-mode";
pub const VAR_DEINTERLACE_NEEDED: &str = "deinterlace-needed";
pub const VAR_SOUT_DEINTERLACE_MODE: &str = "sout-deinterlace-mode";

/// Typed representation of the upstream `deinterlace_modes` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DeinterlaceMode {
    #[default]
    Auto,
    Discard,
    Blend,
    Mean,
    Bob,
    Linear,
    X,
    Yadif,
    Yadif2x,
    Phosphor,
    Ivtc,
}

impl DeinterlaceMode {
    /// Returns the canonical VLC mode string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Discard => "discard",
            Self::Blend => "blend",
            Self::Mean => "mean",
            Self::Bob => "bob",
            Self::Linear => "linear",
            Self::X => "x",
            Self::Yadif => "yadif",
            Self::Yadif2x => "yadif2x",
            Self::Phosphor => "phosphor",
            Self::Ivtc => "ivtc",
        }
    }
}

impl fmt::Display for DeinterlaceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DeinterlaceMode {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "auto" => Ok(Self::Auto),
            "discard" => Ok(Self::Discard),
            "blend" => Ok(Self::Blend),
            "mean" => Ok(Self::Mean),
            "bob" => Ok(Self::Bob),
            "linear" => Ok(Self::Linear),
            "x" => Ok(Self::X),
            "yadif" => Ok(Self::Yadif),
            "yadif2x" => Ok(Self::Yadif2x),
            "phosphor" => Ok(Self::Phosphor),
            "ivtc" => Ok(Self::Ivtc),
            _ => Err(VlcError::InvalidArg(format!("unknown deinterlace mode {s}"))),
        }
    }
}

/// Variable type tags corresponding to `VLC_VAR_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoutVarKind {
    Bool,
    Integer,
    String,
}

/// Configuration option descriptor mirroring `module_config_t` fields used
/// by `vout_InitInterlacingSupport`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeinterlaceConfigOption {
    pub default_value: VlcValue,
    pub choices: Vec<(VlcValue, String)>,
}

/// Log severity emitted by `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoutLogLevel {
    Debug,
    Error,
}

/// Captured diagnostic message from a vout host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutLogEntry {
    pub level: VoutLogLevel,
    pub message: String,
}

/// Per-vout interlacing runtime state (`vout_interlacing_state_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoutInterlacingState {
    pub is_interlaced: bool,
    pub has_deint: bool,
    pub date: VlcTick,
}

impl Default for VoutInterlacingState {
    fn default() -> Self {
        Self {
            is_interlaced: false,
            has_deint: false,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Host abstraction providing the VLC object variable store, module config
/// lookup, logging, and `vout_ControlChangeInterlacing` sink required by
/// `interlacing.c`.
pub trait VoutInterlacingHost {
    fn var_create(&mut self, name: &str, kind: VoutVarKind, do_inherit: bool);
    fn var_set_text(&mut self, name: &str, text: &str);
    fn var_clear_choices(&mut self, name: &str);
    fn var_add_choice(&mut self, name: &str, value: VlcValue, text: &str);
    fn var_set_value_quiet(&mut self, name: &str, value: VlcValue);
    fn var_add_deinterlace_callback(&mut self, name: &str);

    fn var_get_integer(&self, name: &str) -> i64;
    fn var_get_bool(&self, name: &str) -> bool;
    fn var_get_string(&self, name: &str) -> Option<String>;
    fn var_get_non_empty_string(&self, name: &str) -> Option<String>;

    fn var_set_integer(&mut self, name: &str, value: i64);
    fn var_set_bool(&mut self, name: &str, value: bool);
    fn var_set_string(&mut self, name: &str, value: &str) -> VlcResult<()>;

    fn config_find(&self, name: &str) -> Option<DeinterlaceConfigOption>;
    fn control_change_interlacing(&mut self, enabled: bool);
    fn log_dbg(&mut self, message: String);
    fn log_err(&mut self, message: String);
}

#[derive(Debug, Clone)]
struct StoredVar {
    kind: VoutVarKind,
    value: VlcValue,
    text: Option<String>,
    choices: Vec<(VlcValue, String)>,
    has_callback: bool,
}

/// Self-contained in-memory [`VoutInterlacingHost`] implementation modeling a
/// `vout_thread_t` variable/config/control environment.
#[derive(Debug, Clone)]
pub struct VoutInterlacingContext {
    vars: HashMap<String, StoredVar>,
    inherited: HashMap<String, VlcValue>,
    configs: HashMap<String, DeinterlaceConfigOption>,
    pub interlacing_enabled: bool,
    pub control_history: Vec<bool>,
    pub logs: Vec<VoutLogEntry>,
    pub last_callback_result: Option<VlcResult<()>>,
}

impl Default for VoutInterlacingContext {
    fn default() -> Self {
        Self::new()
    }
}

impl VoutInterlacingContext {
    /// Creates a new context seeded with VLC's default `deinterlace` and
    /// `deinterlace-mode` module configuration choices.
    pub fn new() -> Self {
        let mut configs = HashMap::new();
        configs.insert(
            VAR_DEINTERLACE.to_string(),
            DeinterlaceConfigOption {
                default_value: VlcValue::Int(-1),
                choices: vec![
                    (VlcValue::Int(0), "Off".to_string()),
                    (VlcValue::Int(-1), "Automatic".to_string()),
                    (VlcValue::Int(1), "On".to_string()),
                ],
            },
        );
        configs.insert(
            VAR_DEINTERLACE_MODE.to_string(),
            DeinterlaceConfigOption {
                default_value: VlcValue::String("auto".to_string()),
                choices: DEINTERLACE_MODES
                    .iter()
                    .map(|&m| (VlcValue::String(m.to_string()), m.to_string()))
                    .collect(),
            },
        );

        Self {
            vars: HashMap::new(),
            inherited: HashMap::new(),
            configs,
            interlacing_enabled: false,
            control_history: Vec::new(),
            logs: Vec::new(),
            last_callback_result: None,
        }
    }

    /// Sets an inherited default value (modeling `VLC_VAR_DOINHERIT`).
    pub fn set_inherited(&mut self, name: impl Into<String>, value: VlcValue) {
        self.inherited.insert(name.into(), value);
    }

    /// Inserts or replaces a module configuration descriptor.
    pub fn set_config(&mut self, name: impl Into<String>, config: DeinterlaceConfigOption) {
        self.configs.insert(name.into(), config);
    }

    /// Returns the registered choices for a variable, if any.
    pub fn choices(&self, name: &str) -> Option<&[(VlcValue, String)]> {
        self.vars.get(name).map(|v| v.choices.as_slice())
    }

    /// Returns the display text (`VLC_VAR_SETTEXT`) of a variable, if any.
    pub fn var_text(&self, name: &str) -> Option<&str> {
        self.vars.get(name).and_then(|v| v.text.as_deref())
    }

    fn default_value_for(kind: VoutVarKind) -> VlcValue {
        match kind {
            VoutVarKind::Bool => VlcValue::Bool(false),
            VoutVarKind::Integer => VlcValue::Int(0),
            VoutVarKind::String => VlcValue::String(String::new()),
        }
    }

    fn maybe_trigger_callback(&mut self, name: &str) {
        let should_fire = self.vars.get(name).is_some_and(|v| v.has_callback);
        if should_fire {
            let res = deinterlace_callback(self);
            self.last_callback_result = Some(res);
        }
    }
}

impl VoutInterlacingHost for VoutInterlacingContext {
    fn var_create(&mut self, name: &str, kind: VoutVarKind, do_inherit: bool) {
        if self.vars.contains_key(name) {
            return;
        }
        let initial = if do_inherit {
            self.inherited
                .get(name)
                .cloned()
                .or_else(|| self.configs.get(name).map(|c| c.default_value.clone()))
                .unwrap_or_else(|| Self::default_value_for(kind))
        } else {
            Self::default_value_for(kind)
        };
        self.vars.insert(
            name.to_string(),
            StoredVar {
                kind,
                value: initial,
                text: None,
                choices: Vec::new(),
                has_callback: false,
            },
        );
    }

    fn var_set_text(&mut self, name: &str, text: &str) {
        if let Some(var) = self.vars.get_mut(name) {
            var.text = Some(text.to_string());
        }
    }

    fn var_clear_choices(&mut self, name: &str) {
        if let Some(var) = self.vars.get_mut(name) {
            var.choices.clear();
        }
    }

    fn var_add_choice(&mut self, name: &str, value: VlcValue, text: &str) {
        if let Some(var) = self.vars.get_mut(name) {
            var.choices.push((value, text.to_string()));
        }
    }

    fn var_set_value_quiet(&mut self, name: &str, value: VlcValue) {
        if let Some(var) = self.vars.get_mut(name) {
            var.value = value;
        }
    }

    fn var_add_deinterlace_callback(&mut self, name: &str) {
        if let Some(var) = self.vars.get_mut(name) {
            var.has_callback = true;
        }
    }

    fn var_get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(StoredVar { value: VlcValue::Int(v), .. }) => *v,
            _ => 0,
        }
    }

    fn var_get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(StoredVar { value: VlcValue::Bool(v), .. }) => *v,
            _ => false,
        }
    }

    fn var_get_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(StoredVar { value: VlcValue::String(s), .. }) => Some(s.clone()),
            _ => None,
        }
    }

    fn var_get_non_empty_string(&self, name: &str) -> Option<String> {
        self.var_get_string(name).filter(|s| !s.is_empty())
    }

    fn var_set_integer(&mut self, name: &str, value: i64) {
        if let Some(var) = self.vars.get_mut(name)
            && var.kind == VoutVarKind::Integer
        {
            var.value = VlcValue::Int(value);
        }
        self.maybe_trigger_callback(name);
    }

    fn var_set_bool(&mut self, name: &str, value: bool) {
        if let Some(var) = self.vars.get_mut(name)
            && var.kind == VoutVarKind::Bool
        {
            var.value = VlcValue::Bool(value);
        }
        self.maybe_trigger_callback(name);
    }

    fn var_set_string(&mut self, name: &str, value: &str) -> VlcResult<()> {
        let var = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        if var.kind != VoutVarKind::String {
            return Err(VlcError::BadVar);
        }
        var.value = VlcValue::String(value.to_string());
        self.maybe_trigger_callback(name);
        Ok(())
    }

    fn config_find(&self, name: &str) -> Option<DeinterlaceConfigOption> {
        self.configs.get(name).cloned()
    }

    fn control_change_interlacing(&mut self, enabled: bool) {
        self.interlacing_enabled = enabled;
        self.control_history.push(enabled);
    }

    fn log_dbg(&mut self, message: String) {
        self.logs.push(VoutLogEntry {
            level: VoutLogLevel::Debug,
            message,
        });
    }

    fn log_err(&mut self, message: String) {
        self.logs.push(VoutLogEntry {
            level: VoutLogLevel::Error,
            message,
        });
    }
}

/// Checks whether `mode` is one of the valid VLC deinterlace modes
/// (`DeinterlaceIsModeValid`).
pub fn deinterlace_is_mode_valid(mode: &str) -> bool {
    DEINTERLACE_MODES.contains(&mode)
}

/// Computes whether deinterlacing should be enabled given the `"deinterlace"`
/// tristate integer (`0` = off, `< 0` = auto, `> 0` = forced on) and
/// `"deinterlace-needed"`.
pub const fn should_enable_deinterlacing(deinterlace_state: i64, is_needed: bool) -> bool {
    deinterlace_state != 0 && (is_needed || deinterlace_state >= 0)
}

/// Monotonic microsecond clock matching `vlc_tick_now()` (`>= VLC_TICK_0`).
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let elapsed = EPOCH.get_or_init(Instant::now).elapsed();
    let micros = elapsed
        .as_secs()
        .saturating_mul(CLOCK_FREQ as u64)
        .saturating_add(u64::from(elapsed.subsec_micros()));
    VLC_TICK_0.saturating_add(i64::try_from(micros).unwrap_or(i64::MAX))
}

/// Callback invoked whenever `"deinterlace"`, `"deinterlace-mode"`, or
/// `"deinterlace-needed"` changes (`DeinterlaceCallback`).
pub fn deinterlace_callback(vout: &mut dyn VoutInterlacingHost) -> VlcResult<()> {
    let deinterlace_state = vout.var_get_integer(VAR_DEINTERLACE);
    let mode = vout.var_get_string(VAR_DEINTERLACE_MODE);
    let is_needed = vout.var_get_bool(VAR_DEINTERLACE_NEEDED);

    let Some(mode) = mode.filter(|m| deinterlace_is_mode_valid(m)) else {
        let bad = vout.var_get_string(VAR_DEINTERLACE_MODE).unwrap_or_default();
        vout.log_err(format!("unknown deinterlace mode {bad}"));
        return Err(VlcError::InvalidArg(format!("unknown deinterlace mode {bad}")));
    };

    // In VLC, `sout-deinterlace-mode` may not yet exist during the initial
    // `var_SetInteger(vout, "deinterlace", ...)` inside `vout_InitInterlacingSupport`.
    let _ = vout.var_set_string(VAR_SOUT_DEINTERLACE_MODE, &mode);

    vout.log_dbg(format!(
        "deinterlace {deinterlace_state}, mode {mode}, is_needed {}",
        i32::from(is_needed)
    ));
    vout.control_change_interlacing(should_enable_deinterlacing(deinterlace_state, is_needed));

    Ok(())
}

/// Initializes vout interlacing support, registers configuration variables and
/// choices, and attaches `deinterlace_callback` (`vout_InitInterlacingSupport`).
pub fn vout_init_interlacing_support(
    vout: &mut dyn VoutInterlacingHost,
    sys: &mut VoutInterlacingState,
) -> VlcResult<()> {
    vout.log_dbg("Deinterlacing available".to_string());

    sys.has_deint = false;

    vout.var_create(VAR_DEINTERLACE, VoutVarKind::Integer, true);
    let deinterlace_state = vout.var_get_integer(VAR_DEINTERLACE);
    vout.var_set_text(VAR_DEINTERLACE, "Deinterlace");

    let optd = vout.config_find(VAR_DEINTERLACE);
    vout.var_clear_choices(VAR_DEINTERLACE);
    if let Some(optd) = optd {
        for (val, text) in optd.choices {
            if let VlcValue::Int(i) = val {
                vout.var_add_choice(VAR_DEINTERLACE, VlcValue::Int(i), &text);
            }
        }
    }
    vout.var_add_deinterlace_callback(VAR_DEINTERLACE);

    vout.var_create(VAR_DEINTERLACE_MODE, VoutVarKind::String, true);
    let deinterlace_mode = vout.var_get_non_empty_string(VAR_DEINTERLACE_MODE);
    vout.var_set_text(VAR_DEINTERLACE_MODE, "Deinterlace mode");

    let optm = vout.config_find(VAR_DEINTERLACE_MODE);
    vout.var_clear_choices(VAR_DEINTERLACE_MODE);
    let default_mode = optm
        .as_ref()
        .and_then(|o| match &o.default_value {
            VlcValue::String(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "auto".to_string());

    if let Some(optm) = optm {
        for (val, text) in optm.choices {
            if let VlcValue::String(s) = val
                && deinterlace_is_mode_valid(&s)
            {
                vout.var_add_choice(VAR_DEINTERLACE_MODE, VlcValue::String(s), &text);
            }
        }
    }
    vout.var_add_deinterlace_callback(VAR_DEINTERLACE_MODE);

    vout.var_create(VAR_DEINTERLACE_NEEDED, VoutVarKind::Bool, false);
    vout.var_add_deinterlace_callback(VAR_DEINTERLACE_NEEDED);

    let resolved_mode = deinterlace_mode.unwrap_or(default_mode);
    vout.var_set_value_quiet(VAR_DEINTERLACE_MODE, VlcValue::String(resolved_mode));

    vout.var_set_integer(VAR_DEINTERLACE, deinterlace_state);

    vout.var_create(VAR_SOUT_DEINTERLACE_MODE, VoutVarKind::String, false);

    sys.is_interlaced = false;
    Ok(())
}

/// Resets interlacing state for a reused vout (`vout_ReinitInterlacingSupport`).
pub fn vout_reinit_interlacing_support(
    vout: &mut dyn VoutInterlacingHost,
    sys: &mut VoutInterlacingState,
) {
    sys.is_interlaced = false;
    vout.var_set_bool(VAR_DEINTERLACE_NEEDED, false);
}

/// Updates interlacing detection state using an explicit timestamp `now`,
/// enforcing the 30-second deadline before switching back to progressive.
pub fn vout_set_interlacing_state_at(
    vout: &mut dyn VoutInterlacingHost,
    sys: &mut VoutInterlacingState,
    is_interlaced: bool,
    now: VlcTick,
) {
    let interlacing_change = is_interlaced != sys.is_interlaced;

    // Wait 30s before quitting interlacing mode
    let is_after_deadline = sys.date.saturating_add(DEINTERLACE_PROGRESSIVE_TIMEOUT) < now;

    if interlacing_change && (is_interlaced || is_after_deadline) {
        vout.log_dbg(format!(
            "Detected {} video",
            if is_interlaced {
                "interlaced"
            } else {
                "progressive"
            }
        ));
        vout.var_set_bool(VAR_DEINTERLACE_NEEDED, is_interlaced);
        sys.is_interlaced = is_interlaced;
    }
    if is_interlaced {
        sys.date = now;
    }
}

/// Updates interlacing detection state using `vlc_tick_now()`
/// (`vout_SetInterlacingState`).
pub fn vout_set_interlacing_state(
    vout: &mut dyn VoutInterlacingHost,
    sys: &mut VoutInterlacingState,
    is_interlaced: bool,
) {
    vout_set_interlacing_state_at(vout, sys, is_interlaced, vlc_tick_now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_all_eleven_deinterlace_modes() {
        assert_eq!(DEINTERLACE_MODES.len(), 11);
        for &mode in &DEINTERLACE_MODES {
            assert!(deinterlace_is_mode_valid(mode));
            let parsed = DeinterlaceMode::from_str(mode).expect("known mode must parse");
            assert_eq!(parsed.as_str(), mode);
        }
        assert!(!deinterlace_is_mode_valid(""));
        assert!(!deinterlace_is_mode_valid("bob2x"));
        assert!(DeinterlaceMode::from_str("unknown").is_err());
    }

    #[test]
    fn deinterlace_enable_truth_table_matches_vlc() {
        // Off (0): never enabled
        assert!(!should_enable_deinterlacing(0, false));
        assert!(!should_enable_deinterlacing(0, true));
        // Auto (-1): enabled only when needed
        assert!(!should_enable_deinterlacing(-1, false));
        assert!(should_enable_deinterlacing(-1, true));
        // Forced on (1): always enabled
        assert!(should_enable_deinterlacing(1, false));
        assert!(should_enable_deinterlacing(1, true));
    }

    #[test]
    fn init_filters_invalid_choices_and_reinit_resets_state() {
        let mut ctx = VoutInterlacingContext::new();
        ctx.set_config(
            VAR_DEINTERLACE_MODE,
            DeinterlaceConfigOption {
                default_value: VlcValue::String("blend".to_string()),
                choices: vec![
                    (VlcValue::String("blend".to_string()), "Blend".to_string()),
                    (VlcValue::String("invalid_mode".to_string()), "Bad".to_string()),
                    (VlcValue::String("yadif2x".to_string()), "Yadif (2x)".to_string()),
                ],
            },
        );
        let mut sys = VoutInterlacingState {
            is_interlaced: true,
            has_deint: true,
            date: VLC_TICK_0,
        };

        vout_init_interlacing_support(&mut ctx, &mut sys).unwrap();

        assert!(!sys.has_deint);
        assert!(!sys.is_interlaced);
        assert_eq!(ctx.var_text(VAR_DEINTERLACE), Some("Deinterlace"));
        assert_eq!(ctx.var_text(VAR_DEINTERLACE_MODE), Some("Deinterlace mode"));
        assert_eq!(ctx.var_get_string(VAR_DEINTERLACE_MODE).as_deref(), Some("blend"));
        assert!(!ctx.interlacing_enabled);

        let mode_choices = ctx.choices(VAR_DEINTERLACE_MODE).unwrap();
        assert_eq!(mode_choices.len(), 2);
        assert_eq!(mode_choices[0].0, VlcValue::String("blend".to_string()));
        assert_eq!(mode_choices[1].0, VlcValue::String("yadif2x".to_string()));

        // Trigger interlaced state, then reinit.
        vout_set_interlacing_state_at(&mut ctx, &mut sys, true, vlc_tick_from_sec(100));
        assert!(sys.is_interlaced);
        assert!(ctx.interlacing_enabled);
        assert_eq!(
            ctx.var_get_string(VAR_SOUT_DEINTERLACE_MODE).as_deref(),
            Some("blend")
        );

        vout_reinit_interlacing_support(&mut ctx, &mut sys);
        assert!(!sys.is_interlaced);
        assert!(!ctx.var_get_bool(VAR_DEINTERLACE_NEEDED));
        assert!(!ctx.interlacing_enabled);
    }

    #[test]
    fn progressive_switch_waits_for_thirty_second_deadline() {
        let mut ctx = VoutInterlacingContext::new();
        let mut sys = VoutInterlacingState::default();
        vout_init_interlacing_support(&mut ctx, &mut sys).unwrap();

        let t0 = vlc_tick_from_sec(10);
        vout_set_interlacing_state_at(&mut ctx, &mut sys, true, t0);
        assert!(sys.is_interlaced);
        assert_eq!(sys.date, t0);
        assert!(ctx.interlacing_enabled);

        // Exactly at +30s: `sys.date + 30s < now` is false, so stay interlaced.
        vout_set_interlacing_state_at(
            &mut ctx,
            &mut sys,
            false,
            t0 + DEINTERLACE_PROGRESSIVE_TIMEOUT,
        );
        assert!(sys.is_interlaced);
        assert!(ctx.interlacing_enabled);

        // Strictly past +30s: switch back to progressive.
        vout_set_interlacing_state_at(
            &mut ctx,
            &mut sys,
            false,
            t0 + DEINTERLACE_PROGRESSIVE_TIMEOUT + 1,
        );
        assert!(!sys.is_interlaced);
        assert!(!ctx.interlacing_enabled);
        assert!(!ctx.var_get_bool(VAR_DEINTERLACE_NEEDED));
    }

    #[test]
    fn callback_rejects_unknown_deinterlace_mode() {
        let mut ctx = VoutInterlacingContext::new();
        let mut sys = VoutInterlacingState::default();
        vout_init_interlacing_support(&mut ctx, &mut sys).unwrap();

        let res = ctx.var_set_string(VAR_DEINTERLACE_MODE, "not-a-mode");
        assert!(res.is_ok());
        assert!(matches!(ctx.last_callback_result, Some(Err(VlcError::InvalidArg(_)))));
        assert!(
            ctx.logs
                .iter()
                .any(|e| e.level == VoutLogLevel::Error && e.message.contains("not-a-mode"))
        );
    }
}
