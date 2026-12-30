//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_vars.cpp`
//! (with declarations from `modules/gui/skins2/commands/cmd_vars.hpp`).
//!
//! Copyright (C) 2004 the VideoLAN team
//! Upstream authors: Cyril Deguet <asmax@via.ecp.fr>
//! License provenance: GPL-2.0-or-later (upstream skins2) / LGPL-2.1-or-later.
//!
//! Implements skins2 commands for notifying the playtree of item/playback
//! updates and for updating text and equalizer variables on the GUI thread.

#[allow(unused_imports)]
use crate::prelude::*;

use std::any::Any;
use std::sync::{Arc, Mutex};

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the upstream command type identifier string.
    fn get_type(&self) -> &'static str {
        ""
    }

    /// During command queue reductions, determines whether `queued` should be
    /// removed when coalescing commands.
    fn check_remove(&self, _queued: &dyn CmdGeneric) -> bool {
        true
    }

    /// Returns `self` as `&dyn Any` for safe downcasting.
    fn as_any(&self) -> &dyn Any;
}

/// Target interface for skins2 playtree notifications (`Playtree` in `vars/playtree.hpp`).
pub trait PlaytreeTarget: Send {
    /// Called to notify playlist item update at `pos`.
    fn on_update_item(&mut self, pos: i32);

    /// Called to notify about the currently playing item at `pos`.
    fn on_update_playing(&mut self, pos: i32);

    /// Called to notify playlist item append at `pos`.
    fn on_append(&mut self, pos: i32);

    /// Called to notify playlist item deletion at `pos`.
    fn on_delete(&mut self, pos: i32);
}

/// Provider interface mirroring `VlcProc::instance(getIntf())->getPlaytreeVar()`.
pub trait VlcProcTarget: Send + Sync {
    /// Returns the shared handle to the active playtree variable.
    fn playtree_var(&self) -> Arc<Mutex<dyn PlaytreeTarget>>;
}

/// Target interface for skins2 text variables (`VarText` in `utils/var_text.hpp`).
pub trait VarTextTarget: Send {
    /// Sets the text variable's value.
    fn set(&mut self, text: &str);
}

/// Target interface for skins2 equalizer bands (`EqualizerBands` in `vars/equalizer.hpp`).
pub trait EqualizerBandsTarget: Send {
    /// Sets the equalizer bands from a space-separated configuration string,
    /// e.g. `"1 5.2 -3.6 0 0 2.5 0 0 0 0"`.
    fn set(&mut self, bands: &str);
}

/// Target interface for skins2 equalizer preamp (`EqualizerPreamp` in `vars/equalizer.hpp`).
pub trait EqualizerPreampTarget: Send {
    /// Sets the preamp percentage and optionally propagates the update back to VLC.
    fn set(&mut self, percentage: f32, update_vlc: bool);
}

/// Playtree notification event recorded by [`PlaytreeVar`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaytreeEvent {
    UpdateItem(i32),
    UpdatePlaying(i32),
    Append(i32),
    Delete(i32),
}

/// Concrete in-memory [`PlaytreeTarget`] state for standalone skins2 dispatch.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlaytreeVar {
    events: Vec<PlaytreeEvent>,
    playing_pos: Option<i32>,
}

impl PlaytreeVar {
    /// Creates an empty [`PlaytreeVar`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all recorded playtree events in execution order.
    pub fn events(&self) -> &[PlaytreeEvent] {
        &self.events
    }

    /// Returns the most recently notified playing item position, if any.
    pub fn playing_pos(&self) -> Option<i32> {
        self.playing_pos
    }
}

impl PlaytreeTarget for PlaytreeVar {
    fn on_update_item(&mut self, pos: i32) {
        self.events.push(PlaytreeEvent::UpdateItem(pos));
    }

    fn on_update_playing(&mut self, pos: i32) {
        self.playing_pos = Some(pos);
        self.events.push(PlaytreeEvent::UpdatePlaying(pos));
    }

    fn on_append(&mut self, pos: i32) {
        self.events.push(PlaytreeEvent::Append(pos));
    }

    fn on_delete(&mut self, pos: i32) {
        self.events.push(PlaytreeEvent::Delete(pos));
    }
}

/// Concrete [`VlcProcTarget`] holding a shared playtree variable handle.
pub struct VlcProc {
    playtree: Arc<Mutex<dyn PlaytreeTarget>>,
}

impl VlcProc {
    /// Wraps a playtree target in a `VlcProc` provider.
    pub fn new(playtree: Arc<Mutex<dyn PlaytreeTarget>>) -> Self {
        Self { playtree }
    }
}

impl VlcProcTarget for VlcProc {
    fn playtree_var(&self) -> Arc<Mutex<dyn PlaytreeTarget>> {
        Arc::clone(&self.playtree)
    }
}

/// Concrete [`VarTextTarget`] holding a text variable string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarText {
    text: String,
    subst_vars: bool,
}

impl Default for VarText {
    fn default() -> Self {
        Self {
            text: String::new(),
            subst_vars: true,
        }
    }
}

impl VarText {
    /// Creates a new `VarText` (matching `VarText(pIntf, substVars = true)`).
    pub fn new(subst_vars: bool) -> Self {
        Self {
            text: String::new(),
            subst_vars,
        }
    }

    /// Returns the current text value.
    pub fn get(&self) -> &str {
        &self.text
    }

    /// Returns whether `$X` variable substitution is enabled.
    pub fn subst_vars(&self) -> bool {
        self.subst_vars
    }
}

impl VarTextTarget for VarText {
    fn set(&mut self, text: &str) {
        self.text.clear();
        self.text.push_str(text);
    }
}

/// Concrete [`EqualizerBandsTarget`] matching upstream `EqualizerBands`.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerBands {
    bands: [f32; Self::NB_BANDS],
    is_updating: bool,
}

impl EqualizerBands {
    /// Number of equalizer bands (`EqualizerBands::kNbBands = 10`).
    pub const NB_BANDS: usize = 10;

    /// Creates a new `EqualizerBands` with all bands initialized to `0.5` (0 dB).
    pub fn new() -> Self {
        Self {
            bands: [0.5; Self::NB_BANDS],
            is_updating: false,
        }
    }

    /// Returns the normalized `[0.0, 1.0]` percentage for `band`, if in range.
    pub fn band(&self, band: usize) -> Option<f32> {
        self.bands.get(band).copied()
    }

    /// Returns all normalized band percentages.
    pub fn bands(&self) -> &[f32; Self::NB_BANDS] {
        &self.bands
    }
}

impl Default for EqualizerBands {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerBandsTarget for EqualizerBands {
    fn set(&mut self, bands: &str) {
        self.is_updating = true;
        // Mirrors upstream `EqualizerBands::set`: parse up to `kNbBands` floats
        // and convert dB in [-20, 20] into percentage via `(val + 20) / 40`.
        // In C++, `std::stringstream >> val` retains the previous `val` if the
        // stream runs out of tokens or encounters a parse error.
        let mut val = 0.0_f32;
        let mut tokens = bands.split_whitespace();
        let mut failed = false;
        for slot in &mut self.bands {
            if !failed {
                match tokens.next().and_then(|tok| tok.parse::<f32>().ok()) {
                    Some(parsed) => val = parsed,
                    None => failed = true,
                }
            }
            *slot = (val + 20.0) / 40.0;
        }
        self.is_updating = false;
    }
}

/// Concrete [`EqualizerPreampTarget`] matching upstream `EqualizerPreamp`.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerPreamp {
    percentage: f32,
    last_update_vlc: Option<bool>,
}

impl EqualizerPreamp {
    /// Creates a new `EqualizerPreamp` initialized to `0.8` (matching upstream).
    pub fn new() -> Self {
        Self {
            percentage: 0.8,
            last_update_vlc: None,
        }
    }

    /// Returns the current normalized preamp percentage.
    pub fn get(&self) -> f32 {
        self.percentage
    }

    /// Returns the `update_vlc` flag from the most recent `set` call.
    pub fn last_update_vlc(&self) -> Option<bool> {
        self.last_update_vlc
    }
}

impl Default for EqualizerPreamp {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerPreampTarget for EqualizerPreamp {
    fn set(&mut self, percentage: f32, update_vlc: bool) {
        self.percentage = percentage;
        self.last_update_vlc = Some(update_vlc);
    }
}

/// Command to notify the playtree of an item update (`CmdItemUpdate`).
pub struct CmdItemUpdate {
    proc: Arc<dyn VlcProcTarget>,
    pos: i32,
}

impl CmdItemUpdate {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "playtree update";

    /// Creates a new `CmdItemUpdate` for item index `pos`.
    pub fn new(proc: Arc<dyn VlcProcTarget>, pos: i32) -> Self {
        Self { proc, pos }
    }

    /// Returns the target playtree position.
    pub fn pos(&self) -> i32 {
        self.pos
    }
}

impl CmdGeneric for CmdItemUpdate {
    fn execute(&mut self) {
        let playtree = self.proc.playtree_var();
        let mut guard = playtree.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_update_item(self.pos);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn check_remove(&self, queued: &dyn CmdGeneric) -> bool {
        // Upstream uses an unchecked C-style cast assuming matching command type;
        // safe downcasting preserves identical semantics for `CmdItemUpdate` while
        // returning `false` on mismatched command types.
        queued
            .as_any()
            .downcast_ref::<Self>()
            .is_some_and(|other| self.pos == other.pos)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of a change in the currently playing item (`CmdItemPlaying`).
pub struct CmdItemPlaying {
    proc: Arc<dyn VlcProcTarget>,
    pos: i32,
}

impl CmdItemPlaying {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "playtree playing";

    /// Creates a new `CmdItemPlaying` for item index `pos`.
    pub fn new(proc: Arc<dyn VlcProcTarget>, pos: i32) -> Self {
        Self { proc, pos }
    }

    /// Returns the playing item position.
    pub fn pos(&self) -> i32 {
        self.pos
    }
}

impl CmdGeneric for CmdItemPlaying {
    fn execute(&mut self) {
        let playtree = self.proc.playtree_var();
        let mut guard = playtree.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_update_playing(self.pos);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of an item append (`CmdPlaytreeAppend`).
pub struct CmdPlaytreeAppend {
    proc: Arc<dyn VlcProcTarget>,
    pos: i32,
}

impl CmdPlaytreeAppend {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "playtree append";

    /// Creates a new `CmdPlaytreeAppend` for item index `pos`.
    pub fn new(proc: Arc<dyn VlcProcTarget>, pos: i32) -> Self {
        Self { proc, pos }
    }

    /// Returns the appended item position.
    pub fn pos(&self) -> i32 {
        self.pos
    }
}

impl CmdGeneric for CmdPlaytreeAppend {
    fn execute(&mut self) {
        let playtree = self.proc.playtree_var();
        let mut guard = playtree.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_append(self.pos);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of an item deletion (`CmdPlaytreeDelete`).
pub struct CmdPlaytreeDelete {
    proc: Arc<dyn VlcProcTarget>,
    pos: i32,
}

impl CmdPlaytreeDelete {
    /// Command type string returned by `get_type`.
    ///
    /// Note: Upstream `cmd_vars.hpp` returns `"playtree append"` here.
    pub const TYPE: &'static str = "playtree append";

    /// Creates a new `CmdPlaytreeDelete` for item index `pos`.
    pub fn new(proc: Arc<dyn VlcProcTarget>, pos: i32) -> Self {
        Self { proc, pos }
    }

    /// Returns the deleted item position.
    pub fn pos(&self) -> i32 {
        self.pos
    }
}

impl CmdGeneric for CmdPlaytreeDelete {
    fn execute(&mut self) {
        let playtree = self.proc.playtree_var();
        let mut guard = playtree.lock().unwrap_or_else(|e| e.into_inner());
        guard.on_delete(self.pos);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set a text variable (`CmdSetText`).
pub struct CmdSetText {
    text_var: Arc<Mutex<dyn VarTextTarget>>,
    value: String,
}

impl CmdSetText {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "set text";

    /// Creates a new `CmdSetText` setting `text_var` to `value`.
    pub fn new(text_var: Arc<Mutex<dyn VarTextTarget>>, value: impl Into<String>) -> Self {
        Self {
            text_var,
            value: value.into(),
        }
    }

    /// Returns the text value to be applied.
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl CmdGeneric for CmdSetText {
    fn execute(&mut self) {
        let mut guard = self.text_var.lock().unwrap_or_else(|e| e.into_inner());
        guard.set(&self.value);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set the equalizer preamp (`CmdSetEqPreamp`).
pub struct CmdSetEqPreamp {
    preamp: Arc<Mutex<dyn EqualizerPreampTarget>>,
    value: f32,
}

impl CmdSetEqPreamp {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "set equalizer preamp";

    /// Creates a new `CmdSetEqPreamp` setting `preamp` to `value`.
    pub fn new(preamp: Arc<Mutex<dyn EqualizerPreampTarget>>, value: f32) -> Self {
        Self { preamp, value }
    }

    /// Returns the preamp percentage value to be applied.
    pub fn value(&self) -> f32 {
        self.value
    }
}

impl CmdGeneric for CmdSetEqPreamp {
    fn execute(&mut self) {
        let mut guard = self.preamp.lock().unwrap_or_else(|e| e.into_inner());
        // Upstream calls `m_rPreamp.set(m_value, false)` to avoid feedback loops.
        guard.set(self.value, false);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set the equalizer bands (`CmdSetEqBands`).
pub struct CmdSetEqBands {
    eq_bands: Arc<Mutex<dyn EqualizerBandsTarget>>,
    value: String,
}

impl CmdSetEqBands {
    /// Command type string returned by `get_type`.
    pub const TYPE: &'static str = "set equalizer bands";

    /// Creates a new `CmdSetEqBands` setting `eq_bands` to `value`.
    pub fn new(eq_bands: Arc<Mutex<dyn EqualizerBandsTarget>>, value: impl Into<String>) -> Self {
        Self {
            eq_bands,
            value: value.into(),
        }
    }

    /// Returns the bands configuration string to be applied.
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl CmdGeneric for CmdSetEqBands {
    fn execute(&mut self) {
        let mut guard = self.eq_bands.lock().unwrap_or_else(|e| e.into_inner());
        guard.set(&self.value);
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playtree_commands_dispatch_and_types() {
        let pt = Arc::new(Mutex::new(PlaytreeVar::new()));
        let proc: Arc<dyn VlcProcTarget> = Arc::new(VlcProc::new(pt.clone()));

        let mut c_update = CmdItemUpdate::new(Arc::clone(&proc), 3);
        let mut c_playing = CmdItemPlaying::new(Arc::clone(&proc), 1);
        let mut c_append = CmdPlaytreeAppend::new(Arc::clone(&proc), 7);
        let mut c_delete = CmdPlaytreeDelete::new(Arc::clone(&proc), 2);

        assert_eq!(c_update.get_type(), "playtree update");
        assert_eq!(c_playing.get_type(), "playtree playing");
        assert_eq!(c_append.get_type(), "playtree append");
        assert_eq!(c_delete.get_type(), "playtree append");

        c_update.execute();
        c_playing.execute();
        c_append.execute();
        c_delete.execute();

        let guard = pt.lock().unwrap();
        assert_eq!(guard.playing_pos(), Some(1));
        assert_eq!(
            guard.events(),
            &[
                PlaytreeEvent::UpdateItem(3),
                PlaytreeEvent::UpdatePlaying(1),
                PlaytreeEvent::Append(7),
                PlaytreeEvent::Delete(2),
            ]
        );
    }

    #[test]
    fn cmd_item_update_check_remove() {
        let pt = Arc::new(Mutex::new(PlaytreeVar::new()));
        let proc: Arc<dyn VlcProcTarget> = Arc::new(VlcProc::new(pt));

        let cmd_a = CmdItemUpdate::new(Arc::clone(&proc), 5);
        let cmd_same = CmdItemUpdate::new(Arc::clone(&proc), 5);
        let cmd_diff = CmdItemUpdate::new(Arc::clone(&proc), 6);
        let cmd_other = CmdItemPlaying::new(proc, 5);

        assert!(cmd_a.check_remove(&cmd_same));
        assert!(!cmd_a.check_remove(&cmd_diff));
        assert!(!cmd_a.check_remove(&cmd_other));
        assert!(cmd_other.check_remove(&cmd_a));
    }

    #[test]
    fn cmd_set_text_updates_var_text() {
        let var_text = Arc::new(Mutex::new(VarText::new(true)));
        let mut cmd = CmdSetText::new(var_text.clone(), "Track Title");

        assert_eq!(cmd.get_type(), "set text");
        assert_eq!(cmd.value(), "Track Title");

        cmd.execute();
        assert_eq!(var_text.lock().unwrap().get(), "Track Title");
    }

    #[test]
    fn cmd_set_equalizer_bands_and_preamp() {
        let preamp = Arc::new(Mutex::new(EqualizerPreamp::new()));
        let mut cmd_preamp = CmdSetEqPreamp::new(preamp.clone(), 0.65);
        assert_eq!(cmd_preamp.get_type(), "set equalizer preamp");
        cmd_preamp.execute();
        {
            let guard = preamp.lock().unwrap();
            assert!((guard.get() - 0.65).abs() < 1e-6);
            assert_eq!(guard.last_update_vlc(), Some(false));
        }

        let bands = Arc::new(Mutex::new(EqualizerBands::new()));
        let mut cmd_bands = CmdSetEqBands::new(bands.clone(), "1 5.2 -3.6 0 0 2.5 0 0 0 0");
        assert_eq!(cmd_bands.get_type(), "set equalizer bands");
        cmd_bands.execute();

        let guard = bands.lock().unwrap();
        let expected = [
            21.0 / 40.0,
            25.2 / 40.0,
            16.4 / 40.0,
            0.5,
            0.5,
            22.5 / 40.0,
            0.5,
            0.5,
            0.5,
            0.5,
        ];
        for (i, exp) in expected.iter().enumerate() {
            let actual = guard.band(i).unwrap();
            assert!(
                (actual - exp).abs() < 1e-5,
                "band {i}: got {actual}, expected {exp}"
            );
        }
    }
}
