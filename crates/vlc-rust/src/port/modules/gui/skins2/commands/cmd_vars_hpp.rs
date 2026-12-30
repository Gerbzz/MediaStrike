//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_vars.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_vars.hpp` (and `cmd_vars.cpp` / `cmd_generic.hpp` contracts)
//! - Copyright (C) 2004 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (within VideoLAN VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type string for `CmdItemUpdate::getType()`.
pub const CMD_TYPE_PLAYTREE_UPDATE: &str = "playtree update";
/// Command type string for `CmdItemPlaying::getType()`.
pub const CMD_TYPE_PLAYTREE_PLAYING: &str = "playtree playing";
/// Command type string for `CmdPlaytreeAppend::getType()`.
pub const CMD_TYPE_PLAYTREE_APPEND: &str = "playtree append";
/// Command type string for `CmdPlaytreeDelete::getType()`.
///
/// Note: upstream `cmd_vars.hpp` line 91 literally returns `"playtree append"`.
pub const CMD_TYPE_PLAYTREE_DELETE: &str = "playtree append";
/// Command type string for `CmdSetText::getType()`.
pub const CMD_TYPE_SET_TEXT: &str = "set text";
/// Command type string for `CmdSetEqPreamp::getType()`.
pub const CMD_TYPE_SET_EQ_PREAMP: &str = "set equalizer preamp";
/// Command type string for `CmdSetEqBands::getType()`.
pub const CMD_TYPE_SET_EQ_BANDS: &str = "set equalizer bands";

/// Base trait for skins2 commands, mirroring `CmdGeneric` in `cmd_generic.hpp`.
pub trait CmdGeneric: fmt::Debug {
    /// Execute the command.
    fn execute(&mut self) -> VlcResult<()>;

    /// Return the command type identifier string (`getType()`).
    fn get_type(&self) -> &str;

    /// During queue reductions, check whether a queued command should be removed
    /// (`checkRemove()`). Defaults to `true`.
    fn check_remove(&self, _queued: &dyn CmdGeneric) -> bool {
        true
    }

    /// Downcast handle for safe runtime type checks in `check_remove`.
    fn as_any(&self) -> &dyn Any;
}

/// Unicode string wrapper mirroring `UString` from `modules/gui/skins2/utils/ustring.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct UString(String);

impl UString {
    /// Create an empty `UString`.
    pub fn new() -> Self {
        Self(String::new())
    }

    /// Borrow the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume and return the inner `String`.
    pub fn into_string(self) -> String {
        self.0
    }

    /// Byte length of the string.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the string is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for UString {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl From<String> for UString {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl AsRef<str> for UString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Playtree notifications emitted by playtree variable commands.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum PlaytreeEvent {
    UpdateItem(i32),
    UpdatePlaying(i32),
    Append(i32),
    Delete(i32),
}

#[derive(Debug, Default)]
struct PlaytreeVarState {
    playing_pos: Option<i32>,
    events: Vec<PlaytreeEvent>,
}

/// Thread-safe handle to the skins2 playtree variable (`VarTree` / `getPlaytreeVar()`).
#[derive(Debug, Clone, Default)]
pub struct PlaytreeVar {
    inner: Arc<Mutex<PlaytreeVarState>>,
}

impl PlaytreeVar {
    /// Create a new empty playtree variable handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Notify that the item at `pos` was updated (`onUpdateItem`).
    pub fn on_update_item(&self, pos: i32) -> VlcResult<()> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        state.events.push(PlaytreeEvent::UpdateItem(pos));
        Ok(())
    }

    /// Notify that the currently playing item changed to `pos` (`onUpdatePlaying`).
    pub fn on_update_playing(&self, pos: i32) -> VlcResult<()> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        state.playing_pos = Some(pos);
        state.events.push(PlaytreeEvent::UpdatePlaying(pos));
        Ok(())
    }

    /// Notify that an item was appended at `pos` (`onAppend`).
    pub fn on_append(&self, pos: i32) -> VlcResult<()> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        state.events.push(PlaytreeEvent::Append(pos));
        Ok(())
    }

    /// Notify that an item was deleted at `pos` (`onDelete`).
    pub fn on_delete(&self, pos: i32) -> VlcResult<()> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        if state.playing_pos == Some(pos) {
            state.playing_pos = None;
        }
        state.events.push(PlaytreeEvent::Delete(pos));
        Ok(())
    }

    /// Return the currently recorded playing item position, if any.
    pub fn playing_pos(&self) -> VlcResult<Option<i32>> {
        let state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        Ok(state.playing_pos)
    }

    /// Snapshot the recorded playtree events.
    pub fn events(&self) -> VlcResult<Vec<PlaytreeEvent>> {
        let state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        Ok(state.events.clone())
    }

    /// Clear recorded playtree events.
    pub fn clear_events(&self) -> VlcResult<()> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playtree state lock poisoned".to_owned()))?;
        state.events.clear();
        Ok(())
    }
}

/// Handle representing `intf_thread_t *pIntf` for skins2 commands.
#[derive(Debug, Clone, Default)]
pub struct SkinsIntf {
    id: usize,
    playtree: PlaytreeVar,
}

impl SkinsIntf {
    /// Create a new skins2 interface handle with a fresh `PlaytreeVar`.
    pub fn new(id: usize) -> Self {
        Self {
            id,
            playtree: PlaytreeVar::new(),
        }
    }

    /// Create a skins2 interface handle bound to an existing `PlaytreeVar`.
    pub fn with_playtree(id: usize, playtree: PlaytreeVar) -> Self {
        Self { id, playtree }
    }

    /// Return the interface identifier.
    pub fn id(&self) -> usize {
        self.id
    }

    /// Access the associated playtree variable.
    pub fn playtree(&self) -> &PlaytreeVar {
        &self.playtree
    }
}

/// Thread-safe skins2 text variable (`VarText`).
#[derive(Debug, Clone, Default)]
pub struct VarText {
    inner: Arc<Mutex<UString>>,
}

impl VarText {
    /// Create a `VarText` initialized with `initial`.
    pub fn new(initial: impl Into<UString>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(initial.into())),
        }
    }

    /// Update the stored text (`VarText::set`).
    pub fn set(&self, value: &UString) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("VarText lock poisoned".to_owned()))?;
        *guard = value.clone();
        Ok(())
    }

    /// Read the current text value.
    pub fn get(&self) -> VlcResult<UString> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("VarText lock poisoned".to_owned()))?;
        Ok(guard.clone())
    }
}

#[derive(Debug, Default)]
struct EqualizerPreampState {
    value: f32,
    last_update_vlc: bool,
}

/// Thread-safe skins2 equalizer preamp variable (`EqualizerPreamp`).
#[derive(Debug, Clone, Default)]
pub struct EqualizerPreamp {
    inner: Arc<Mutex<EqualizerPreampState>>,
}

impl EqualizerPreamp {
    /// Create an `EqualizerPreamp` initialized with `initial`.
    pub fn new(initial: f32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(EqualizerPreampState {
                value: initial,
                last_update_vlc: false,
            })),
        }
    }

    /// Set the preamp gain and whether to propagate back to VLC core (`set(val, updateVLC)`).
    pub fn set(&self, value: f32, update_vlc: bool) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "equalizer preamp must be finite".to_owned(),
            ));
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("EqualizerPreamp lock poisoned".to_owned()))?;
        guard.value = value;
        guard.last_update_vlc = update_vlc;
        Ok(())
    }

    /// Read the current preamp value.
    pub fn get(&self) -> VlcResult<f32> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("EqualizerPreamp lock poisoned".to_owned()))?;
        Ok(guard.value)
    }

    /// Read the `update_vlc` flag passed to the most recent `set` call.
    pub fn last_update_vlc(&self) -> VlcResult<bool> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("EqualizerPreamp lock poisoned".to_owned()))?;
        Ok(guard.last_update_vlc)
    }
}

/// Thread-safe skins2 equalizer bands variable (`EqualizerBands`).
#[derive(Debug, Clone, Default)]
pub struct EqualizerBands {
    inner: Arc<Mutex<String>>,
}

impl EqualizerBands {
    /// Create an `EqualizerBands` variable initialized with `initial`.
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(initial.into())),
        }
    }

    /// Update the bands string (`EqualizerBands::set`).
    pub fn set(&self, value: &str) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("EqualizerBands lock poisoned".to_owned()))?;
        guard.clear();
        guard.push_str(value);
        Ok(())
    }

    /// Read the current bands string.
    pub fn get(&self) -> VlcResult<String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("EqualizerBands lock poisoned".to_owned()))?;
        Ok(guard.clone())
    }
}

/// Command to notify the playtree of an item update (`CmdItemUpdate`).
#[derive(Debug, Clone)]
pub struct CmdItemUpdate {
    intf: SkinsIntf,
    pos: i32,
}

impl CmdItemUpdate {
    /// Construct a new `CmdItemUpdate` for item index `pos`.
    pub fn new(intf: SkinsIntf, pos: i32) -> Self {
        Self { intf, pos }
    }

    /// Return the playtree item position (`m_pos`).
    pub fn pos(&self) -> i32 {
        self.pos
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }
}

impl CmdGeneric for CmdItemUpdate {
    fn execute(&mut self) -> VlcResult<()> {
        self.intf.playtree().on_update_item(self.pos)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_PLAYTREE_UPDATE
    }

    /// Only accept removal of command if they concern the same item.
    fn check_remove(&self, queued: &dyn CmdGeneric) -> bool {
        queued
            .as_any()
            .downcast_ref::<CmdItemUpdate>()
            .is_some_and(|other| self.pos == other.pos)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of a change in item playing (`CmdItemPlaying`).
#[derive(Debug, Clone)]
pub struct CmdItemPlaying {
    intf: SkinsIntf,
    pos: i32,
}

impl CmdItemPlaying {
    /// Construct a new `CmdItemPlaying` for item index `pos`.
    pub fn new(intf: SkinsIntf, pos: i32) -> Self {
        Self { intf, pos }
    }

    /// Return the playtree item position (`m_pos`).
    pub fn pos(&self) -> i32 {
        self.pos
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }
}

impl CmdGeneric for CmdItemPlaying {
    fn execute(&mut self) -> VlcResult<()> {
        self.intf.playtree().on_update_playing(self.pos)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_PLAYTREE_PLAYING
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of an item append (`CmdPlaytreeAppend`).
#[derive(Debug, Clone)]
pub struct CmdPlaytreeAppend {
    intf: SkinsIntf,
    pos: i32,
}

impl CmdPlaytreeAppend {
    /// Construct a new `CmdPlaytreeAppend` for item index `pos`.
    pub fn new(intf: SkinsIntf, pos: i32) -> Self {
        Self { intf, pos }
    }

    /// Return the playtree item position (`m_pos`).
    pub fn pos(&self) -> i32 {
        self.pos
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }
}

impl CmdGeneric for CmdPlaytreeAppend {
    fn execute(&mut self) -> VlcResult<()> {
        self.intf.playtree().on_append(self.pos)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_PLAYTREE_APPEND
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to notify the playtree of an item deletion (`CmdPlaytreeDelete`).
#[derive(Debug, Clone)]
pub struct CmdPlaytreeDelete {
    intf: SkinsIntf,
    pos: i32,
}

impl CmdPlaytreeDelete {
    /// Construct a new `CmdPlaytreeDelete` for item index `pos`.
    pub fn new(intf: SkinsIntf, pos: i32) -> Self {
        Self { intf, pos }
    }

    /// Return the playtree item position (`m_pos`).
    pub fn pos(&self) -> i32 {
        self.pos
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }
}

impl CmdGeneric for CmdPlaytreeDelete {
    fn execute(&mut self) -> VlcResult<()> {
        self.intf.playtree().on_delete(self.pos)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_PLAYTREE_DELETE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set a text variable (`CmdSetText`).
#[derive(Debug, Clone)]
pub struct CmdSetText {
    intf: SkinsIntf,
    text: VarText,
    value: UString,
}

impl CmdSetText {
    /// Construct a new `CmdSetText` targeting `text` with `value`.
    pub fn new(intf: SkinsIntf, text: VarText, value: impl Into<UString>) -> Self {
        Self {
            intf,
            text,
            value: value.into(),
        }
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }

    /// Return the target text variable (`m_rText`).
    pub fn text(&self) -> &VarText {
        &self.text
    }

    /// Return the text value to assign (`m_value`).
    pub fn value(&self) -> &UString {
        &self.value
    }
}

impl CmdGeneric for CmdSetText {
    fn execute(&mut self) -> VlcResult<()> {
        self.text.set(&self.value)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_SET_TEXT
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set the equalizer preamp (`CmdSetEqPreamp`).
#[derive(Debug, Clone)]
pub struct CmdSetEqPreamp {
    intf: SkinsIntf,
    preamp: EqualizerPreamp,
    value: f32,
}

impl CmdSetEqPreamp {
    /// Construct a new `CmdSetEqPreamp` targeting `preamp` with `value`.
    pub fn new(intf: SkinsIntf, preamp: EqualizerPreamp, value: f32) -> Self {
        Self {
            intf,
            preamp,
            value,
        }
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }

    /// Return the target preamp variable (`m_rPreamp`).
    pub fn preamp(&self) -> &EqualizerPreamp {
        &self.preamp
    }

    /// Return the preamp value to assign (`m_value`).
    pub fn value(&self) -> f32 {
        self.value
    }
}

impl CmdGeneric for CmdSetEqPreamp {
    fn execute(&mut self) -> VlcResult<()> {
        self.preamp.set(self.value, false)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_SET_EQ_PREAMP
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to set the equalizer bands (`CmdSetEqBands`).
#[derive(Debug, Clone)]
pub struct CmdSetEqBands {
    intf: SkinsIntf,
    eq_bands: EqualizerBands,
    value: String,
}

impl CmdSetEqBands {
    /// Construct a new `CmdSetEqBands` targeting `eq_bands` with `value`.
    pub fn new(intf: SkinsIntf, eq_bands: EqualizerBands, value: impl Into<String>) -> Self {
        Self {
            intf,
            eq_bands,
            value: value.into(),
        }
    }

    /// Return the associated interface handle.
    pub fn intf(&self) -> &SkinsIntf {
        &self.intf
    }

    /// Return the target equalizer bands variable (`m_rEqBands`).
    pub fn eq_bands(&self) -> &EqualizerBands {
        &self.eq_bands
    }

    /// Return the bands string value to assign (`m_value`).
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl CmdGeneric for CmdSetEqBands {
    fn execute(&mut self) -> VlcResult<()> {
        self.eq_bands.set(&self.value)
    }

    fn get_type(&self) -> &str {
        CMD_TYPE_SET_EQ_BANDS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_strings_match_upstream() {
        let intf = SkinsIntf::new(1);
        let item_update = CmdItemUpdate::new(intf.clone(), 0);
        let item_playing = CmdItemPlaying::new(intf.clone(), 0);
        let append = CmdPlaytreeAppend::new(intf.clone(), 0);
        let delete = CmdPlaytreeDelete::new(intf.clone(), 0);
        let set_text = CmdSetText::new(intf.clone(), VarText::default(), "hello");
        let set_preamp = CmdSetEqPreamp::new(intf.clone(), EqualizerPreamp::default(), 0.0);
        let set_bands = CmdSetEqBands::new(intf, EqualizerBands::default(), "0 0");

        assert_eq!(item_update.get_type(), "playtree update");
        assert_eq!(item_playing.get_type(), "playtree playing");
        assert_eq!(append.get_type(), "playtree append");
        assert_eq!(delete.get_type(), "playtree append");
        assert_eq!(set_text.get_type(), "set text");
        assert_eq!(set_preamp.get_type(), "set equalizer preamp");
        assert_eq!(set_bands.get_type(), "set equalizer bands");
    }

    #[test]
    fn item_update_check_remove_matches_position_only() {
        let intf = SkinsIntf::new(2);
        let update_pos_3 = CmdItemUpdate::new(intf.clone(), 3);
        let queued_same = CmdItemUpdate::new(intf.clone(), 3);
        let queued_diff = CmdItemUpdate::new(intf.clone(), 7);
        let queued_other = CmdItemPlaying::new(intf, 3);

        assert!(update_pos_3.check_remove(&queued_same));
        assert!(!update_pos_3.check_remove(&queued_diff));
        assert!(!update_pos_3.check_remove(&queued_other));
        assert!(queued_other.check_remove(&queued_same));
    }

    #[test]
    fn playtree_commands_dispatch_events_and_playing_state() {
        let playtree = PlaytreeVar::new();
        let intf = SkinsIntf::with_playtree(10, playtree.clone());

        let mut cmds: Vec<Box<dyn CmdGeneric>> = vec![
            Box::new(CmdPlaytreeAppend::new(intf.clone(), 0)),
            Box::new(CmdItemUpdate::new(intf.clone(), 0)),
            Box::new(CmdItemPlaying::new(intf.clone(), 0)),
            Box::new(CmdPlaytreeDelete::new(intf, 0)),
        ];

        for cmd in &mut cmds {
            cmd.execute().expect("playtree command should succeed");
        }

        assert_eq!(playtree.playing_pos().unwrap(), None);
        assert_eq!(
            playtree.events().unwrap(),
            vec![
                PlaytreeEvent::Append(0),
                PlaytreeEvent::UpdateItem(0),
                PlaytreeEvent::UpdatePlaying(0),
                PlaytreeEvent::Delete(0),
            ]
        );
    }

    #[test]
    fn variable_set_commands_update_targets_and_reject_nan_preamp() {
        let intf = SkinsIntf::new(3);
        let text = VarText::new("old");
        let preamp = EqualizerPreamp::new(1.0);
        let bands = EqualizerBands::new("0 0 0");

        let mut cmd_text = CmdSetText::new(intf.clone(), text.clone(), "VLC Skins2");
        let mut cmd_preamp = CmdSetEqPreamp::new(intf.clone(), preamp.clone(), 6.5);
        let mut cmd_bands = CmdSetEqBands::new(intf.clone(), bands.clone(), "1.5 -2.0 3.0");

        cmd_text.execute().unwrap();
        cmd_preamp.execute().unwrap();
        cmd_bands.execute().unwrap();

        assert_eq!(text.get().unwrap().as_str(), "VLC Skins2");
        assert!((preamp.get().unwrap() - 6.5).abs() < f32::EPSILON);
        assert!(!preamp.last_update_vlc().unwrap());
        assert_eq!(bands.get().unwrap(), "1.5 -2.0 3.0");

        let mut invalid_preamp = CmdSetEqPreamp::new(intf, preamp, f32::NAN);
        assert!(matches!(
            invalid_preamp.execute(),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
