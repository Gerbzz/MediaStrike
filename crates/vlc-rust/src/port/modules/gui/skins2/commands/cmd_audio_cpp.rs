//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_audio.cpp`
//! (with declarations from `modules/gui/skins2/commands/cmd_audio.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream author: Cyril Deguet <asmax@via.ecp.fr>
//!
//! License: GPL-2.0-or-later (preserving upstream VideoLAN licensing).

use std::collections::BTreeMap;

use crate::prelude::{VlcError, VlcResult};

/// Filter identifier passed to `vlc_player_aout_EnableFilter` by `CmdSetEqualizer`.
pub const EQUALIZER_FILTER_NAME: &str = "equalizer";

/// Command type string returned by `CmdSetEqualizer::getType()`.
pub const CMD_SET_EQUALIZER_TYPE: &str = "set equalizer";

/// Player audio-output filter control interface mirroring `vlc_player_aout_EnableFilter`.
pub trait PlayerAudioFilterControl {
    /// Enable or disable a named audio output filter (`"equalizer"`, etc.).
    fn aout_enable_filter(&mut self, name: &str, enable: bool) -> VlcResult<()>;
}

/// Base trait mirroring skins2 `CmdGeneric`.
pub trait SkinCommand {
    /// Execute the command against the active player audio filter controller.
    fn execute(&mut self, player: &mut dyn PlayerAudioFilterControl) -> VlcResult<()>;

    /// Return the skins2 command type identifier.
    fn get_type(&self) -> &'static str;

    /// Queue-reduction hook mirroring `CmdGeneric::checkRemove`.
    fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
        true
    }
}

/// Pure-Rust representation of `vlc_player_t` audio filter state for skins2 commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFilterState {
    filters: BTreeMap<String, bool>,
}

impl AudioFilterState {
    /// Create an empty audio filter state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return whether the named audio filter is currently enabled.
    pub fn is_filter_enabled(&self, name: &str) -> bool {
        self.filters.get(name).copied().unwrap_or(false)
    }

    /// Return all currently enabled filter names in sorted order.
    pub fn enabled_filters(&self) -> Vec<&str> {
        self.filters
            .iter()
            .filter_map(|(name, &enabled)| if enabled { Some(name.as_str()) } else { None })
            .collect()
    }
}

impl PlayerAudioFilterControl for AudioFilterState {
    fn aout_enable_filter(&mut self, name: &str, enable: bool) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("audio filter name cannot be empty".into()));
        }
        self.filters.insert(name.to_owned(), enable);
        Ok(())
    }
}

/// Mirrors `vlc_player_aout_EnableFilter(player, name, enable)`.
pub fn vlc_player_aout_enable_filter(
    player: &mut dyn PlayerAudioFilterControl,
    name: &str,
    enable: bool,
) -> VlcResult<()> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("audio filter name cannot be empty".into()));
    }
    player.aout_enable_filter(name, enable)
}

/// Command to enable or disable the audio equalizer (`CmdSetEqualizer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CmdSetEqualizer {
    intf_id: usize,
    enable: bool,
}

impl CmdSetEqualizer {
    /// Construct a new `CmdSetEqualizer` command without an explicit interface handle.
    pub const fn new(enable: bool) -> Self {
        Self { intf_id: 0, enable }
    }

    /// Construct a new `CmdSetEqualizer` bound to a skins2 `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize, enable: bool) -> Self {
        Self { intf_id, enable }
    }

    /// Return whether this command enables (`true`) or disables (`false`) the equalizer.
    pub const fn is_enabled(&self) -> bool {
        self.enable
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"set equalizer"` (`CmdSetEqualizer::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_SET_EQUALIZER_TYPE
    }

    /// Execute `CmdSetEqualizer::execute()`, toggling `"equalizer"` on the player aout.
    pub fn execute(&self, player: &mut dyn PlayerAudioFilterControl) -> VlcResult<()> {
        vlc_player_aout_enable_filter(player, EQUALIZER_FILTER_NAME, self.enable)
    }
}

impl SkinCommand for CmdSetEqualizer {
    fn execute(&mut self, player: &mut dyn PlayerAudioFilterControl) -> VlcResult<()> {
        CmdSetEqualizer::execute(self, player)
    }

    fn get_type(&self) -> &'static str {
        CmdSetEqualizer::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_set_equalizer_metadata_matches_upstream() {
        let cmd_on = CmdSetEqualizer::new(true);
        let cmd_off = CmdSetEqualizer::with_intf(42, false);

        assert_eq!(cmd_on.get_type(), "set equalizer");
        assert!(cmd_on.is_enabled());
        assert_eq!(cmd_on.intf_id(), 0);

        assert_eq!(cmd_off.get_type(), "set equalizer");
        assert!(!cmd_off.is_enabled());
        assert_eq!(cmd_off.intf_id(), 42);
    }

    #[test]
    fn execute_toggles_equalizer_filter_state() {
        let mut player = AudioFilterState::new();
        assert!(!player.is_filter_enabled(EQUALIZER_FILTER_NAME));

        CmdSetEqualizer::new(true).execute(&mut player).unwrap();
        assert!(player.is_filter_enabled("equalizer"));
        assert_eq!(player.enabled_filters(), vec!["equalizer"]);

        CmdSetEqualizer::new(false).execute(&mut player).unwrap();
        assert!(!player.is_filter_enabled("equalizer"));
        assert!(player.enabled_filters().is_empty());
    }

    #[test]
    fn skin_command_trait_dispatch_and_validation() {
        let mut player = AudioFilterState::new();
        let mut enable_cmd = CmdSetEqualizer::new(true);
        let disable_cmd = CmdSetEqualizer::new(false);

        let cmd_trait: &mut dyn SkinCommand = &mut enable_cmd;
        assert_eq!(cmd_trait.get_type(), CMD_SET_EQUALIZER_TYPE);
        assert!(cmd_trait.check_remove(&disable_cmd));
        cmd_trait.execute(&mut player).unwrap();
        assert!(player.is_filter_enabled(EQUALIZER_FILTER_NAME));

        let err = vlc_player_aout_enable_filter(&mut player, "", true).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
