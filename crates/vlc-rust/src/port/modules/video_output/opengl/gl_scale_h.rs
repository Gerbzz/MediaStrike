//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_scale.h`.
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// OpenGL scaling filter algorithm (`enum vlc_gl_scale`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcGlScale {
    #[default]
    Builtin = 0,
    Spline16 = 1,
    Spline36 = 2,
    Spline64 = 3,
    Mitchell = 4,
    Bicubic = 5,
    EwaLanczos = 6,
    Nearest = 7,
    Bilinear = 8,
    Gaussian = 9,
    Lanczos = 10,
    Ginseng = 11,
    EwaGinseng = 12,
    EwaHann = 13,
    CatmullRom = 14,
    Robidoux = 15,
    RobidouxSharp = 16,
    EwaRobidoux = 17,
    EwaRobidouxSharp = 18,
    Sinc = 19,
    EwaJinc = 20,
}

pub const VLC_GLSCALE_BUILTIN: i32 = VlcGlScale::Builtin as i32;
pub const VLC_GLSCALE_SPLINE16: i32 = VlcGlScale::Spline16 as i32;
pub const VLC_GLSCALE_SPLINE36: i32 = VlcGlScale::Spline36 as i32;
pub const VLC_GLSCALE_SPLINE64: i32 = VlcGlScale::Spline64 as i32;
pub const VLC_GLSCALE_MITCHELL: i32 = VlcGlScale::Mitchell as i32;
pub const VLC_GLSCALE_BICUBIC: i32 = VlcGlScale::Bicubic as i32;
pub const VLC_GLSCALE_EWA_LANCZOS: i32 = VlcGlScale::EwaLanczos as i32;
pub const VLC_GLSCALE_NEAREST: i32 = VlcGlScale::Nearest as i32;
pub const VLC_GLSCALE_BILINEAR: i32 = VlcGlScale::Bilinear as i32;
pub const VLC_GLSCALE_GAUSSIAN: i32 = VlcGlScale::Gaussian as i32;
pub const VLC_GLSCALE_LANCZOS: i32 = VlcGlScale::Lanczos as i32;
pub const VLC_GLSCALE_GINSENG: i32 = VlcGlScale::Ginseng as i32;
pub const VLC_GLSCALE_EWA_GINSENG: i32 = VlcGlScale::EwaGinseng as i32;
pub const VLC_GLSCALE_EWA_HANN: i32 = VlcGlScale::EwaHann as i32;
pub const VLC_GLSCALE_CATMULL_ROM: i32 = VlcGlScale::CatmullRom as i32;
pub const VLC_GLSCALE_ROBIDOUX: i32 = VlcGlScale::Robidoux as i32;
pub const VLC_GLSCALE_ROBIDOUXSHARP: i32 = VlcGlScale::RobidouxSharp as i32;
pub const VLC_GLSCALE_EWA_ROBIDOUX: i32 = VlcGlScale::EwaRobidoux as i32;
pub const VLC_GLSCALE_EWA_ROBIDOUXSHARP: i32 = VlcGlScale::EwaRobidouxSharp as i32;
pub const VLC_GLSCALE_SINC: i32 = VlcGlScale::Sinc as i32;
pub const VLC_GLSCALE_EWA_JINC: i32 = VlcGlScale::EwaJinc as i32;

/// Ordered list of all `VlcGlScale` variants.
pub const VLC_GLSCALE_VARIANTS: [VlcGlScale; 21] = [
    VlcGlScale::Builtin,
    VlcGlScale::Spline16,
    VlcGlScale::Spline36,
    VlcGlScale::Spline64,
    VlcGlScale::Mitchell,
    VlcGlScale::Bicubic,
    VlcGlScale::EwaLanczos,
    VlcGlScale::Nearest,
    VlcGlScale::Bilinear,
    VlcGlScale::Gaussian,
    VlcGlScale::Lanczos,
    VlcGlScale::Ginseng,
    VlcGlScale::EwaGinseng,
    VlcGlScale::EwaHann,
    VlcGlScale::CatmullRom,
    VlcGlScale::Robidoux,
    VlcGlScale::RobidouxSharp,
    VlcGlScale::EwaRobidoux,
    VlcGlScale::EwaRobidouxSharp,
    VlcGlScale::Sinc,
    VlcGlScale::EwaJinc,
];

/// Integer option values matching `vlc_glscale_values[]`.
pub const VLC_GLSCALE_VALUES: [i32; 21] = [
    VLC_GLSCALE_BUILTIN,
    VLC_GLSCALE_SPLINE16,
    VLC_GLSCALE_SPLINE36,
    VLC_GLSCALE_SPLINE64,
    VLC_GLSCALE_MITCHELL,
    VLC_GLSCALE_BICUBIC,
    VLC_GLSCALE_EWA_LANCZOS,
    VLC_GLSCALE_NEAREST,
    VLC_GLSCALE_BILINEAR,
    VLC_GLSCALE_GAUSSIAN,
    VLC_GLSCALE_LANCZOS,
    VLC_GLSCALE_GINSENG,
    VLC_GLSCALE_EWA_GINSENG,
    VLC_GLSCALE_EWA_HANN,
    VLC_GLSCALE_CATMULL_ROM,
    VLC_GLSCALE_ROBIDOUX,
    VLC_GLSCALE_ROBIDOUXSHARP,
    VLC_GLSCALE_EWA_ROBIDOUX,
    VLC_GLSCALE_EWA_ROBIDOUXSHARP,
    VLC_GLSCALE_SINC,
    VLC_GLSCALE_EWA_JINC,
];

/// Human-readable option labels matching `vlc_glscale_text[]`.
pub const VLC_GLSCALE_TEXT: [&str; 21] = [
    "Built-in / fixed function (fast)",
    "Spline 2 taps",
    "Spline 3 taps (recommended upscaler)",
    "Spline 4 taps",
    "Mitchell-Netravali (recommended downscaler)",
    "Bicubic",
    "Jinc / EWA Lanczos 3 taps (high quality, slow)",
    "Nearest neighbor",
    "Bilinear",
    "Gaussian",
    "Lanczos 3 taps",
    "Ginseng 3 taps",
    "EWA Ginseng",
    "EWA Hann",
    "Catmull-Rom",
    "Robidoux",
    "RobidouxSharp",
    "EWA Robidoux",
    "EWA RobidouxSharp",
    "Unwindowed sinc (clipped)",
    "Unwindowed EWA Jinc (clipped)",
];

pub const VLC_GL_SCALING_SECTION: &str = "Scaling";

pub const VLC_GL_UPSCALER_OPT: &str = "gl-upscaler";
pub const VLC_GL_UPSCALER_TEXT: &str = "OpenGL upscaler";
pub const VLC_GL_UPSCALER_LONGTEXT: &str = "Upscaler filter to apply during rendering";

pub const VLC_GL_DOWNSCALER_OPT: &str = "gl-downscaler";
pub const VLC_GL_DOWNSCALER_TEXT: &str = "OpenGL downscaler";
pub const VLC_GL_DOWNSCALER_LONGTEXT: &str = "Downscaler filter to apply during rendering";

impl VlcGlScale {
    /// All supported OpenGL scaling variants in upstream declaration order.
    pub const ALL: [Self; 21] = VLC_GLSCALE_VARIANTS;

    /// Returns the integer discriminant matching `enum vlc_gl_scale`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts an upstream `int` value into `VlcGlScale`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Builtin),
            1 => Some(Self::Spline16),
            2 => Some(Self::Spline36),
            3 => Some(Self::Spline64),
            4 => Some(Self::Mitchell),
            5 => Some(Self::Bicubic),
            6 => Some(Self::EwaLanczos),
            7 => Some(Self::Nearest),
            8 => Some(Self::Bilinear),
            9 => Some(Self::Gaussian),
            10 => Some(Self::Lanczos),
            11 => Some(Self::Ginseng),
            12 => Some(Self::EwaGinseng),
            13 => Some(Self::EwaHann),
            14 => Some(Self::CatmullRom),
            15 => Some(Self::Robidoux),
            16 => Some(Self::RobidouxSharp),
            17 => Some(Self::EwaRobidoux),
            18 => Some(Self::EwaRobidouxSharp),
            19 => Some(Self::Sinc),
            20 => Some(Self::EwaJinc),
            _ => None,
        }
    }

    /// Fallible conversion returning `VlcError::InvalidArg` for out-of-range discriminants.
    pub fn try_from_i32(value: i32) -> VlcResult<Self> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown vlc_gl_scale value: {value}"))
        })
    }

    /// Returns the upstream human-readable label from `vlc_glscale_text[]`.
    pub const fn description(self) -> &'static str {
        VLC_GLSCALE_TEXT[self as usize]
    }

    /// Returns `true` if this filter uses Elliptical Weighted Averaging (EWA).
    pub const fn is_ewa(self) -> bool {
        matches!(
            self,
            Self::EwaLanczos
                | Self::EwaGinseng
                | Self::EwaHann
                | Self::EwaRobidoux
                | Self::EwaRobidouxSharp
                | Self::EwaJinc
        )
    }
}

impl fmt::Display for VlcGlScale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

impl From<VlcGlScale> for i32 {
    fn from(scale: VlcGlScale) -> Self {
        scale.as_i32()
    }
}

impl TryFrom<i32> for VlcGlScale {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::try_from_i32(value)
    }
}

impl From<VlcGlScale> for VlcValue {
    fn from(scale: VlcGlScale) -> Self {
        Self::Int(i64::from(scale.as_i32()))
    }
}

impl TryFrom<&VlcValue> for VlcGlScale {
    type Error = VlcError;

    fn try_from(value: &VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Int(v) => i32::try_from(*v)
                .map_err(|_| VlcError::InvalidArg(format!("vlc_gl_scale out of i32 range: {v}")))
                .and_then(Self::try_from_i32),
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Pair of option value and label from `change_integer_list(vlc_glscale_values, vlc_glscale_text)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlScaleOptionChoice {
    pub value: i32,
    pub scale: VlcGlScale,
    pub label: &'static str,
}

const fn make_choice(scale: VlcGlScale) -> GlScaleOptionChoice {
    GlScaleOptionChoice {
        value: scale.as_i32(),
        scale,
        label: scale.description(),
    }
}

/// Static list of `(value, scale, label)` entries for `gl-upscaler` and `gl-downscaler`.
pub const VLC_GLSCALE_CHOICES: [GlScaleOptionChoice; 21] = [
    make_choice(VlcGlScale::Builtin),
    make_choice(VlcGlScale::Spline16),
    make_choice(VlcGlScale::Spline36),
    make_choice(VlcGlScale::Spline64),
    make_choice(VlcGlScale::Mitchell),
    make_choice(VlcGlScale::Bicubic),
    make_choice(VlcGlScale::EwaLanczos),
    make_choice(VlcGlScale::Nearest),
    make_choice(VlcGlScale::Bilinear),
    make_choice(VlcGlScale::Gaussian),
    make_choice(VlcGlScale::Lanczos),
    make_choice(VlcGlScale::Ginseng),
    make_choice(VlcGlScale::EwaGinseng),
    make_choice(VlcGlScale::EwaHann),
    make_choice(VlcGlScale::CatmullRom),
    make_choice(VlcGlScale::Robidoux),
    make_choice(VlcGlScale::RobidouxSharp),
    make_choice(VlcGlScale::EwaRobidoux),
    make_choice(VlcGlScale::EwaRobidouxSharp),
    make_choice(VlcGlScale::Sinc),
    make_choice(VlcGlScale::EwaJinc),
];

/// Descriptor for an integer VLC module option declared by `add_glscale_opts()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlScaleOptionSpec {
    pub section: &'static str,
    pub name: &'static str,
    pub default_value: VlcGlScale,
    pub text: &'static str,
    pub longtext: &'static str,
    pub choices: &'static [GlScaleOptionChoice],
}

pub const VLC_GL_UPSCALER_SPEC: GlScaleOptionSpec = GlScaleOptionSpec {
    section: VLC_GL_SCALING_SECTION,
    name: VLC_GL_UPSCALER_OPT,
    default_value: VlcGlScale::Builtin,
    text: VLC_GL_UPSCALER_TEXT,
    longtext: VLC_GL_UPSCALER_LONGTEXT,
    choices: &VLC_GLSCALE_CHOICES,
};

pub const VLC_GL_DOWNSCALER_SPEC: GlScaleOptionSpec = GlScaleOptionSpec {
    section: VLC_GL_SCALING_SECTION,
    name: VLC_GL_DOWNSCALER_OPT,
    default_value: VlcGlScale::Builtin,
    text: VLC_GL_DOWNSCALER_TEXT,
    longtext: VLC_GL_DOWNSCALER_LONGTEXT,
    choices: &VLC_GLSCALE_CHOICES,
};

/// Returns the two module option specifications registered by upstream `add_glscale_opts()`.
pub const fn add_glscale_opts() -> [GlScaleOptionSpec; 2] {
    [VLC_GL_UPSCALER_SPEC, VLC_GL_DOWNSCALER_SPEC]
}

/// Active upscaler / downscaler configuration pair for an OpenGL renderer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlScaleConfig {
    pub upscaler: VlcGlScale,
    pub downscaler: VlcGlScale,
}

impl GlScaleConfig {
    /// Creates a new configuration using the upstream `VLC_GLSCALE_BUILTIN` defaults.
    pub const fn new() -> Self {
        Self {
            upscaler: VlcGlScale::Builtin,
            downscaler: VlcGlScale::Builtin,
        }
    }

    /// Parses upscaler and downscaler options from `VlcValue` integer variables.
    pub fn from_values(upscaler: &VlcValue, downscaler: &VlcValue) -> VlcResult<Self> {
        Ok(Self {
            upscaler: VlcGlScale::try_from(upscaler)?,
            downscaler: VlcGlScale::try_from(downscaler)?,
        })
    }

    /// Sets an option by its upstream VLC option name (`"gl-upscaler"` or `"gl-downscaler"`).
    pub fn set_option(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        let scale = VlcGlScale::try_from(value)?;
        match name {
            VLC_GL_UPSCALER_OPT => {
                self.upscaler = scale;
                Ok(())
            }
            VLC_GL_DOWNSCALER_OPT => {
                self.downscaler = scale;
                Ok(())
            }
            _ => Err(VlcError::NoVar),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_tables_align_and_round_trip() {
        assert_eq!(VLC_GLSCALE_VALUES.len(), 21);
        assert_eq!(VLC_GLSCALE_TEXT.len(), 21);
        assert_eq!(VLC_GLSCALE_CHOICES.len(), 21);

        for (idx, (&val, &variant)) in VLC_GLSCALE_VALUES
            .iter()
            .zip(VlcGlScale::ALL.iter())
            .enumerate()
        {
            assert_eq!(idx as i32, val);
            assert_eq!(variant.as_i32(), val);
            assert_eq!(VlcGlScale::from_i32(val), Some(variant));
            assert_eq!(VLC_GLSCALE_CHOICES[idx].value, val);
            assert_eq!(VLC_GLSCALE_CHOICES[idx].scale, variant);
            assert_eq!(VLC_GLSCALE_CHOICES[idx].label, VLC_GLSCALE_TEXT[idx]);
            assert_eq!(variant.to_string(), VLC_GLSCALE_TEXT[idx]);
        }

        assert_eq!(VlcGlScale::from_i32(-1), None);
        assert_eq!(VlcGlScale::from_i32(21), None);
    }

    #[test]
    fn scale_option_specs_match_upstream_macro() {
        let opts = add_glscale_opts();
        assert_eq!(opts[0].section, "Scaling");
        assert_eq!(opts[0].name, "gl-upscaler");
        assert_eq!(opts[0].default_value, VlcGlScale::Builtin);
        assert_eq!(opts[0].text, "OpenGL upscaler");
        assert_eq!(opts[0].longtext, "Upscaler filter to apply during rendering");
        assert_eq!(opts[0].choices.len(), 21);

        assert_eq!(opts[1].section, "Scaling");
        assert_eq!(opts[1].name, "gl-downscaler");
        assert_eq!(opts[1].default_value, VlcGlScale::Builtin);
        assert_eq!(opts[1].text, "OpenGL downscaler");
        assert_eq!(opts[1].longtext, "Downscaler filter to apply during rendering");
        assert_eq!(opts[1].choices.len(), 21);
    }

    #[test]
    fn scale_vlc_value_and_config_validation() {
        let mut cfg = GlScaleConfig::new();
        assert_eq!(cfg.upscaler, VlcGlScale::Builtin);
        assert_eq!(cfg.downscaler, VlcGlScale::Builtin);

        let up_val = VlcValue::from(VlcGlScale::Spline36);
        let down_val = VlcValue::from(VlcGlScale::Mitchell);
        cfg.set_option(VLC_GL_UPSCALER_OPT, &up_val).unwrap();
        cfg.set_option(VLC_GL_DOWNSCALER_OPT, &down_val).unwrap();
        assert_eq!(cfg.upscaler, VlcGlScale::Spline36);
        assert_eq!(cfg.downscaler, VlcGlScale::Mitchell);

        let parsed = GlScaleConfig::from_values(&up_val, &down_val).unwrap();
        assert_eq!(parsed, cfg);

        assert_eq!(
            VlcGlScale::try_from(&VlcValue::String("bicubic".into())),
            Err(VlcError::BadVar)
        );
        assert!(matches!(
            VlcGlScale::try_from(&VlcValue::Int(99)),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            cfg.set_option("unknown-opt", &up_val),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn ewa_classification() {
        assert!(VlcGlScale::EwaLanczos.is_ewa());
        assert!(VlcGlScale::EwaGinseng.is_ewa());
        assert!(VlcGlScale::EwaHann.is_ewa());
        assert!(VlcGlScale::EwaRobidoux.is_ewa());
        assert!(VlcGlScale::EwaRobidouxSharp.is_ewa());
        assert!(VlcGlScale::EwaJinc.is_ewa());
        assert!(!VlcGlScale::Builtin.is_ewa());
        assert!(!VlcGlScale::Spline36.is_ewa());
        assert!(!VlcGlScale::Lanczos.is_ewa());
    }
}
