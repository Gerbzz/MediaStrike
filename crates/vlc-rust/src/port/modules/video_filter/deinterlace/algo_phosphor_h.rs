//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/algo_phosphor.h`.
//!
//! "Phosphor" algorithm for the VLC deinterlacer: framerate-doubling CRT TV
//! simulator header definitions, configuration tables, state structure, and
//! render contract.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/deinterlace/algo_phosphor.h`
//! - Copyright (C) 2011 VLC authors and VideoLAN
//! - Author: Juha Jeronen <juha.jeronen@jyu.fi>
//! - License: LGPL-2.1-or-later (per upstream VLC header)

use std::fmt;

use crate::prelude::*;

/// Reserved config value indicating an error from `var_GetInteger()` in VLC.
pub const PHOSPHOR_CONFIG_ERROR: i32 = 0;

/// Valid Phosphor 4:2:0 chroma handling mode constant: use chroma from latest frame.
pub const PC_LATEST: i32 = 1;
/// Valid Phosphor 4:2:0 chroma handling mode constant: alternate chroma lines by field.
pub const PC_ALTLINE: i32 = 2;
/// Valid Phosphor 4:2:0 chroma handling mode constant: blend chroma of both fields.
pub const PC_BLEND: i32 = 3;
/// Valid Phosphor 4:2:0 chroma handling mode constant: upconvert 4:2:0 chroma to 4:2:2.
pub const PC_UPCONVERT: i32 = 4;

/// Valid Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_t`).
///
/// The numeric values and order match [`phosphor_chroma_list`] and
/// [`phosphor_chroma_list_text`]. The value `0` is reserved because
/// `var_GetInteger()` returns `0` in case of error.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum phosphor_chroma_t {
    /// Take chroma from the latest input field. Recommended for true interlaced video.
    PC_LATEST = PC_LATEST,
    /// Alternate chroma lines between fields. Recommended for telecined input (e.g. NTSC anime DVDs).
    #[default]
    PC_ALTLINE = PC_ALTLINE,
    /// Blend (merge) chroma between fields as a compromise.
    PC_BLEND = PC_BLEND,
    /// Upconvert chroma to 4:2:2 for the most accurate CRT simulation.
    PC_UPCONVERT = PC_UPCONVERT,
}

impl phosphor_chroma_t {
    /// All valid 4:2:0 chroma modes in upstream configuration list order.
    pub const ALL: [Self; 4] = [
        Self::PC_LATEST,
        Self::PC_ALTLINE,
        Self::PC_BLEND,
        Self::PC_UPCONVERT,
    ];

    /// Converts an upstream integer config value (`1..=4`) into [`phosphor_chroma_t`].
    ///
    /// Returns `None` for `0` (reserved config error value) or any out-of-range integer.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            PC_LATEST => Some(Self::PC_LATEST),
            PC_ALTLINE => Some(Self::PC_ALTLINE),
            PC_BLEND => Some(Self::PC_BLEND),
            PC_UPCONVERT => Some(Self::PC_UPCONVERT),
            _ => None,
        }
    }

    /// Returns the integer representation matching the C enum value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the untranslated upstream user label (`N_(...)`) for this mode.
    pub const fn label(self) -> &'static str {
        match self {
            Self::PC_LATEST => phosphor_chroma_list_text[0],
            Self::PC_ALTLINE => phosphor_chroma_list_text[1],
            Self::PC_BLEND => phosphor_chroma_list_text[2],
            Self::PC_UPCONVERT => phosphor_chroma_list_text[3],
        }
    }
}

impl TryFrom<i32> for phosphor_chroma_t {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid phosphor_chroma_t value {value} (expected 1..=4; 0 is reserved)"
            ))
        })
    }
}

impl fmt::Display for phosphor_chroma_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_list[]`).
pub const phosphor_chroma_list: [i32; 4] = [PC_LATEST, PC_ALTLINE, PC_BLEND, PC_UPCONVERT];

/// User labels for Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_list_text[]`).
pub const phosphor_chroma_list_text: [&str; 4] = ["Latest", "AltLine", "Blend", "Upconvert"];

/// Phosphor dimmer strengths (`phosphor_dimmer_list[]`).
///
/// Same order as [`phosphor_dimmer_list_text`]; `0` is reserved for config error.
pub const phosphor_dimmer_list: [i32; 4] = [1, 2, 3, 4];

/// User labels for Phosphor dimmer strengths (`phosphor_dimmer_list_text[]`).
pub const phosphor_dimmer_list_text: [&str; 4] = ["Off", "Low", "Medium", "High"];

/// Typed representation of the Phosphor dimmer configuration item values (`1..=4`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum PhosphorDimmerConfig {
    /// Dimmer disabled (`1` in config, internal strength `0`).
    Off = 1,
    /// Low dimmer (`2` in config, internal strength `1`, ~25% darker average).
    #[default]
    Low = 2,
    /// Medium dimmer (`3` in config, internal strength `2`, ~38% darker average).
    Medium = 3,
    /// High dimmer (`4` in config, internal strength `3`, ~44% darker average).
    High = 4,
}

impl PhosphorDimmerConfig {
    /// Converts an upstream config integer (`1..=4`) into [`PhosphorDimmerConfig`].
    ///
    /// Returns `None` for `0` (reserved config error value) or out-of-range values.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Off),
            2 => Some(Self::Low),
            3 => Some(Self::Medium),
            4 => Some(Self::High),
            _ => None,
        }
    }

    /// Returns the config integer value (`1..=4`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the internal dimmer shift strength (`0..=3`) stored in `phosphor_sys_t::i_dimmer_strength`.
    pub const fn internal_strength(self) -> i32 {
        (self as i32) - 1
    }

    /// Returns the untranslated upstream user label (`"Off"`, `"Low"`, `"Medium"`, `"High"`).
    pub const fn label(self) -> &'static str {
        phosphor_dimmer_list_text[(self as usize) - 1]
    }
}

impl TryFrom<i32> for PhosphorDimmerConfig {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid phosphor dimmer config value {value} (expected 1..=4; 0 is reserved)"
            ))
        })
    }
}

impl fmt::Display for PhosphorDimmerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Returns the user-facing label for an integer entry in [`phosphor_chroma_list`].
pub const fn phosphor_chroma_label(mode: i32) -> Option<&'static str> {
    match phosphor_chroma_t::from_i32(mode) {
        Some(m) => Some(m.label()),
        None => None,
    }
}

/// Returns the user-facing label for an integer entry in [`phosphor_dimmer_list`].
pub const fn phosphor_dimmer_label(strength_cfg: i32) -> Option<&'static str> {
    match PhosphorDimmerConfig::from_i32(strength_cfg) {
        Some(s) => Some(s.label()),
        None => None,
    }
}

/// Algorithm-specific state for Phosphor (`phosphor_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct phosphor_sys_t {
    /// 4:2:0 chroma handling mode across temporal field boundaries.
    pub i_chroma_for_420: phosphor_chroma_t,
    /// Internal dimmer decay shift strength (`0` = off, `1..=3` = divide faded field by `2^n`).
    pub i_dimmer_strength: i32,
}

impl Default for phosphor_sys_t {
    fn default() -> Self {
        Self {
            i_chroma_for_420: phosphor_chroma_t::PC_ALTLINE,
            i_dimmer_strength: PhosphorDimmerConfig::Low.internal_strength(),
        }
    }
}

impl phosphor_sys_t {
    /// Creates a new `phosphor_sys_t` state from explicit enum and internal strength values.
    pub const fn new(i_chroma_for_420: phosphor_chroma_t, i_dimmer_strength: i32) -> Self {
        Self {
            i_chroma_for_420,
            i_dimmer_strength,
        }
    }

    /// Constructs [`phosphor_sys_t`] from VLC integer configuration values
    /// (`phosphor-chroma` in `1..=4` and `phosphor-dimmer` in `1..=4`).
    pub fn from_config(chroma_cfg: i32, dimmer_cfg: i32) -> VlcResult<Self> {
        let i_chroma_for_420 = phosphor_chroma_t::try_from(chroma_cfg)?;
        let dimmer = PhosphorDimmerConfig::try_from(dimmer_cfg)?;
        Ok(Self {
            i_chroma_for_420,
            i_dimmer_strength: dimmer.internal_strength(),
        })
    }

    /// Returns `true` when phosphor decay dimming is enabled (`i_dimmer_strength > 0`).
    pub const fn is_dimmer_active(&self) -> bool {
        self.i_dimmer_strength > 0
    }

    /// Returns `true` when `i_dimmer_strength` is within the supported internal range (`0..=3`).
    pub const fn is_valid_dimmer_strength(&self) -> bool {
        self.i_dimmer_strength >= 0 && self.i_dimmer_strength <= 3
    }
}

/// Target output field selector passed as `i_field` to [`RenderPhosphor::render_phosphor`].
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PhosphorField {
    /// Top field (`i_field == 0`).
    Top = 0,
    /// Bottom field (`i_field == 1`).
    Bottom = 1,
}

impl PhosphorField {
    /// Parses an `i_field` integer (`0` = top, `1` = bottom).
    pub const fn from_i32(i_field: i32) -> Option<Self> {
        match i_field {
            0 => Some(Self::Top),
            1 => Some(Self::Bottom),
            _ => None,
        }
    }

    /// Returns the opposite ("old") field that receives simulated phosphor decay.
    pub const fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

/// Temporal field order within one input picture (`i_order` parameter of `RenderPhosphor`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PhosphorTemporalOrder {
    /// First output field of the input frame (`i_order == 0`). Old field comes from the previous input frame.
    First = 0,
    /// Second output field of the input frame (`i_order == 1`). Both fields come from the current input frame.
    Second = 1,
    /// Repeated first field (`i_order == 2`, soft field repeat / `i_nb_fields == 3`).
    RepeatedFirst = 2,
}

impl PhosphorTemporalOrder {
    /// Parses an `i_order` integer (`0..=2`).
    pub const fn from_i32(i_order: i32) -> Option<Self> {
        match i_order {
            0 => Some(Self::First),
            1 => Some(Self::Second),
            2 => Some(Self::RepeatedFirst),
            _ => None,
        }
    }
}

/// Validates `(i_order, i_field)` parameters according to the `RenderPhosphor` contract.
pub fn validate_render_phosphor_args(
    i_order: i32,
    i_field: i32,
) -> VlcResult<(PhosphorTemporalOrder, PhosphorField)> {
    let order = PhosphorTemporalOrder::from_i32(i_order).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "invalid Phosphor i_order {i_order} (expected 0, 1, or 2)"
        ))
    })?;
    let field = PhosphorField::from_i32(i_field).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "invalid Phosphor i_field {i_field} (expected 0 = top or 1 = bottom)"
        ))
    })?;
    Ok((order, field))
}

/// Header contract for `RenderPhosphor(filter_t *p_filter, picture_t *p_dst, picture_t *p_pic, int i_order, int i_field)`.
///
/// "Phosphor" deinterlace algorithm: framerate-doubling CRT TV simulator.
///
/// - Only framerate doubling is supported (there is no 1x mode).
/// - Input frames are sourced from the filter's history buffer rather than `p_pic`.
/// - Soft field repeat (`i_order == 2`) is supported; the repeated picture remains
///   unique because of simulated light decay on the opposite ("old") field.
/// - Returns `Ok(())` (`VLC_SUCCESS`) on success, or `Err(VlcError::Generic(_))`
///   (`VLC_EGENERIC`) when no pictures are available in the history buffer.
pub trait RenderPhosphor<Filter, Picture> {
    /// Renders one temporal field (`i_order` in `0..=2`, `i_field` in `0..=1`) into `p_dst`.
    fn render_phosphor(
        &mut self,
        p_filter: &mut Filter,
        p_dst: &mut Picture,
        p_pic: Option<&Picture>,
        i_order: i32,
        i_field: i32,
    ) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chroma_enum_and_config_tables_match() {
        assert_eq!(phosphor_chroma_list, [1, 2, 3, 4]);
        assert_eq!(
            phosphor_chroma_list_text,
            ["Latest", "AltLine", "Blend", "Upconvert"]
        );
        for (&val, &expected_text) in phosphor_chroma_list
            .iter()
            .zip(phosphor_chroma_list_text.iter())
        {
            let mode = phosphor_chroma_t::from_i32(val).expect("valid chroma mode");
            assert_eq!(mode.as_i32(), val);
            assert_eq!(mode.label(), expected_text);
            assert_eq!(phosphor_chroma_label(val), Some(expected_text));
        }
        assert_eq!(phosphor_chroma_t::from_i32(PHOSPHOR_CONFIG_ERROR), None);
        assert!(phosphor_chroma_t::try_from(0).is_err());
        assert!(phosphor_chroma_t::try_from(5).is_err());
    }

    #[test]
    fn dimmer_tables_and_internal_strength_mapping() {
        assert_eq!(phosphor_dimmer_list, [1, 2, 3, 4]);
        assert_eq!(
            phosphor_dimmer_list_text,
            ["Off", "Low", "Medium", "High"]
        );
        for (idx, (&val, &expected_text)) in phosphor_dimmer_list
            .iter()
            .zip(phosphor_dimmer_list_text.iter())
            .enumerate()
        {
            let cfg = PhosphorDimmerConfig::from_i32(val).expect("valid dimmer config");
            assert_eq!(cfg.label(), expected_text);
            assert_eq!(cfg.internal_strength(), idx as i32);
            assert_eq!(phosphor_dimmer_label(val), Some(expected_text));
        }
        assert_eq!(PhosphorDimmerConfig::from_i32(0), None);
        assert!(PhosphorDimmerConfig::try_from(5).is_err());
    }

    #[test]
    fn phosphor_sys_state_from_config() {
        let off = phosphor_sys_t::from_config(PC_ALTLINE, 1).expect("valid config");
        assert_eq!(off.i_chroma_for_420, phosphor_chroma_t::PC_ALTLINE);
        assert_eq!(off.i_dimmer_strength, 0);
        assert!(!off.is_dimmer_active());
        assert!(off.is_valid_dimmer_strength());

        let high = phosphor_sys_t::from_config(PC_UPCONVERT, 4).expect("valid config");
        assert_eq!(high.i_chroma_for_420, phosphor_chroma_t::PC_UPCONVERT);
        assert_eq!(high.i_dimmer_strength, 3);
        assert!(high.is_dimmer_active());
        assert!(high.is_valid_dimmer_strength());

        assert!(phosphor_sys_t::from_config(0, 2).is_err());
        assert!(phosphor_sys_t::from_config(PC_BLEND, 0).is_err());
    }

    #[test]
    fn validate_render_args_and_field_polarity() {
        assert_eq!(
            validate_render_phosphor_args(0, 0),
            Ok((PhosphorTemporalOrder::First, PhosphorField::Top))
        );
        assert_eq!(
            validate_render_phosphor_args(1, 1),
            Ok((PhosphorTemporalOrder::Second, PhosphorField::Bottom))
        );
        assert_eq!(
            validate_render_phosphor_args(2, 0),
            Ok((PhosphorTemporalOrder::RepeatedFirst, PhosphorField::Top))
        );
        assert_eq!(PhosphorField::Top.opposite(), PhosphorField::Bottom);
        assert_eq!(PhosphorField::Bottom.opposite(), PhosphorField::Top);
        assert!(validate_render_phosphor_args(3, 0).is_err());
        assert!(validate_render_phosphor_args(0, 2).is_err());
    }
}
