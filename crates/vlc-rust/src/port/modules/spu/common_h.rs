//! Pure-Rust port of `videolan/vlc` `modules/spu/common.h` — common SPU defines.
//!
//! Upstream provenance:
//! - File: `modules/spu/common.h`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides shared option labels, descriptions, and alignment/position tables
//! used by SPU subpicture filters and overlays.

use crate::prelude::*;

/// Subpicture horizontal alignment flag: align to left edge (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
/// Subpicture horizontal alignment flag: align to right edge (`SUBPICTURE_ALIGN_RIGHT`).
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
/// Subpicture vertical alignment flag: align to top edge (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
/// Subpicture vertical alignment flag: align to bottom edge (`SUBPICTURE_ALIGN_BOTTOM`).
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
/// Bitmask of all `SUBPICTURE_ALIGN_*` flags (`SUBPICTURE_ALIGN_MASK`).
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Short label for the SPU opacity option (`OPACITY_TEXT`).
pub const OPACITY_TEXT: &str = "Opacity";
/// Long help text for the SPU opacity option (`OPACITY_LONGTEXT`).
pub const OPACITY_LONGTEXT: &str =
    "Opacity (inverse of transparency), from 0 for fully transparent to 255 for fully opaque.";

/// Short label for the SPU X offset option (`POSX_TEXT`).
pub const POSX_TEXT: &str = "X offset";
/// Short label for the SPU Y offset option (`POSY_TEXT`).
pub const POSY_TEXT: &str = "Y offset";
/// Long help text for the SPU X offset option (`POSX_LONGTEXT`).
pub const POSX_LONGTEXT: &str = "X offset, from top-left, or from relative position.";
/// Long help text for the SPU Y offset option (`POSY_LONGTEXT`).
pub const POSY_LONGTEXT: &str = "Y offset, from top-left, or from relative position.";

/// Short label for the SPU position option (`POS_TEXT`).
pub const POS_TEXT: &str = "Position";
/// Long help text for the SPU position option (`POS_LONGTEXT`).
pub const POS_LONGTEXT: &str = "Set the position on the video \
(-1=absolute, 0=center, 1=left, 2=right, 4=top, 8=bottom; you can \
also use combinations of these values, e.g. 6 = top-right).";

/// Valid SPU position values (`pi_pos_values`).
///
/// Excluding `-1` (absolute), these values correspond to `SUBPICTURE_ALIGN_*` flags.
pub const PI_POS_VALUES: [i32; 10] = [
    -1,
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Human-readable descriptions matching `PI_POS_VALUES` (`ppsz_pos_descriptions`).
pub const PPSZ_POS_DESCRIPTIONS: [&str; 10] = [
    "Absolute",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Strongly typed SPU placement mode corresponding to `PI_POS_VALUES`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpuPosition {
    Absolute,
    #[default]
    Center,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl SpuPosition {
    /// All supported SPU positions in `PI_POS_VALUES` order.
    pub const ALL: [Self; 10] = [
        Self::Absolute,
        Self::Center,
        Self::Left,
        Self::Right,
        Self::Top,
        Self::Bottom,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// Parses an integer position option value from `PI_POS_VALUES`.
    pub fn from_vlc_value(value: i32) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::Absolute),
            0 => Ok(Self::Center),
            SUBPICTURE_ALIGN_LEFT => Ok(Self::Left),
            SUBPICTURE_ALIGN_RIGHT => Ok(Self::Right),
            SUBPICTURE_ALIGN_TOP => Ok(Self::Top),
            SUBPICTURE_ALIGN_BOTTOM => Ok(Self::Bottom),
            x if x == (SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT) => Ok(Self::TopLeft),
            x if x == (SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT) => Ok(Self::TopRight),
            x if x == (SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT) => Ok(Self::BottomLeft),
            x if x == (SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT) => Ok(Self::BottomRight),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid SPU position value: {value}"
            ))),
        }
    }

    /// Returns the integer value stored in `PI_POS_VALUES`.
    pub const fn to_vlc_value(self) -> i32 {
        match self {
            Self::Absolute => -1,
            Self::Center => 0,
            Self::Left => SUBPICTURE_ALIGN_LEFT,
            Self::Right => SUBPICTURE_ALIGN_RIGHT,
            Self::Top => SUBPICTURE_ALIGN_TOP,
            Self::Bottom => SUBPICTURE_ALIGN_BOTTOM,
            Self::TopLeft => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
            Self::TopRight => SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
            Self::BottomLeft => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
            Self::BottomRight => SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
        }
    }

    /// Returns the corresponding label from `PPSZ_POS_DESCRIPTIONS`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Absolute => PPSZ_POS_DESCRIPTIONS[0],
            Self::Center => PPSZ_POS_DESCRIPTIONS[1],
            Self::Left => PPSZ_POS_DESCRIPTIONS[2],
            Self::Right => PPSZ_POS_DESCRIPTIONS[3],
            Self::Top => PPSZ_POS_DESCRIPTIONS[4],
            Self::Bottom => PPSZ_POS_DESCRIPTIONS[5],
            Self::TopLeft => PPSZ_POS_DESCRIPTIONS[6],
            Self::TopRight => PPSZ_POS_DESCRIPTIONS[7],
            Self::BottomLeft => PPSZ_POS_DESCRIPTIONS[8],
            Self::BottomRight => PPSZ_POS_DESCRIPTIONS[9],
        }
    }

    /// Returns `true` when the position uses absolute pixel coordinates (`-1`).
    pub const fn is_absolute(self) -> bool {
        matches!(self, Self::Absolute)
    }

    /// Returns the `SUBPICTURE_ALIGN_*` bitmask (`0` for `Absolute` and `Center`).
    pub const fn align_flags(self) -> i32 {
        if self.is_absolute() {
            0
        } else {
            self.to_vlc_value()
        }
    }
}

/// Looks up the description string for a given `PI_POS_VALUES` integer.
pub fn pos_description(value: i32) -> Option<&'static str> {
    PI_POS_VALUES
        .iter()
        .position(|&v| v == value)
        .map(|idx| PPSZ_POS_DESCRIPTIONS[idx])
}

/// Iterates over `(value, description)` pairs in upstream option order.
pub fn pos_choices() -> impl Iterator<Item = (i32, &'static str)> {
    PI_POS_VALUES
        .iter()
        .copied()
        .zip(PPSZ_POS_DESCRIPTIONS.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pos_tables_match_upstream_values_and_labels() {
        assert_eq!(PI_POS_VALUES.len(), PPSZ_POS_DESCRIPTIONS.len());
        assert_eq!(PI_POS_VALUES, [-1, 0, 1, 2, 4, 8, 5, 6, 9, 10]);
        assert_eq!(pos_description(-1), Some("Absolute"));
        assert_eq!(pos_description(0), Some("Center"));
        assert_eq!(pos_description(6), Some("Top-Right"));
        assert_eq!(pos_description(10), Some("Bottom-Right"));
        assert_eq!(SUBPICTURE_ALIGN_MASK, 0xF);
    }

    #[test]
    fn spu_position_roundtrip_and_flags() {
        for ((pos, &val), &desc) in SpuPosition::ALL
            .iter()
            .zip(PI_POS_VALUES.iter())
            .zip(PPSZ_POS_DESCRIPTIONS.iter())
        {
            assert_eq!(pos.to_vlc_value(), val);
            assert_eq!(SpuPosition::from_vlc_value(val), Ok(*pos));
            assert_eq!(pos.description(), desc);
        }

        assert!(SpuPosition::Absolute.is_absolute());
        assert_eq!(SpuPosition::Absolute.align_flags(), 0);
        assert_eq!(SpuPosition::Center.align_flags(), 0);
        assert_eq!(
            SpuPosition::TopRight.align_flags(),
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT
        );
    }

    #[test]
    fn invalid_pos_values_are_rejected() {
        for invalid in [
            -2,
            SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT,
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM,
            15,
            99,
        ] {
            assert!(SpuPosition::from_vlc_value(invalid).is_err());
            assert_eq!(pos_description(invalid), None);
        }
    }

    #[test]
    fn option_text_constants_and_choices_iterator() {
        assert_eq!(OPACITY_TEXT, "Opacity");
        assert!(OPACITY_LONGTEXT.contains("0 for fully transparent to 255 for fully opaque"));
        assert_eq!(POSX_TEXT, "X offset");
        assert_eq!(POSY_TEXT, "Y offset");
        assert_eq!(POS_TEXT, "Position");
        assert!(POS_LONGTEXT.contains("6 = top-right"));

        let choices: Vec<_> = pos_choices().collect();
        assert_eq!(choices.len(), 10);
        assert_eq!(choices[0], (-1, "Absolute"));
        assert_eq!(choices[7], (6, "Top-Right"));
    }
}
