//! Builtin HLSL shader functions for the Windows Direct3D video output module.
//!
//! Ported from `videolan/vlc` upstream file:
//! `modules/video_output/win32/builtin_shaders.h`
//!
//! Upstream provenance:
//! Copyright (C) 2014 the VideoLAN team
//! Authors: Sasha Koruga, Felix Abecassis
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

use crate::prelude::{VlcError, VlcResult};

/// Passthrough shader that clamps sampled color components to `[0.0, 1.0]`.
pub const SHADER_DISABLED_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR\n",
    "{\n",
    "    return saturate(tex2D(screen, screenCoords.xy));\n",
    "}\n",
);

/// Color inversion shader (`1.0 - rgb`, preserving alpha).
pub const SHADER_INVERT_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR\n",
    "{\n",
    "    float4 color = tex2D(screen, screenCoords.xy);\n",
    "    color.r = 1.0 - color.r;\n",
    "    color.g = 1.0 - color.g;\n",
    "    color.b = 1.0 - color.b;\n",
    "    return color;\n",
    "}\n",
);

/// Grayscale conversion shader using Rec. 601 luminance weights.
pub const SHADER_GRAYSCALE_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D(screen, screenCoords.xy);\n",
    "    float gray = 0.2989 * color.r + 0.5870 * color.g + 0.1140 * color.b;\n",
    "    color.r = color.g = color.b = gray;\n",
    "    return color;\n",
    "}\n",
);

/// Colorimetric conversion shader from ITU-R BT.601 RGB/YUV to BT.709 RGB.
pub const SHADER_CONVERT601TO709_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 rgb_to_yuv601(float4 RGB)\n",
    "{\n",
    "    float Kr = 0.299;\n",
    "    float Kg = 0.587;\n",
    "    float Kb = 0.114;\n",
    "    float Y = Kr*RGB.r + Kg*RGB.g + Kb*RGB.b;\n",
    "    float V = (RGB.r-Y)/(1-Kr);\n",
    "    float U = (RGB.b-Y)/(1-Kb);\n",
    "    return float4(Y,U,V,1);\n",
    "}\n",
    "float4 yuv709_to_rgb(float4 YUV)\n",
    "{\n",
    "    float Kr = 0.2126;\n",
    "    float Kg = 0.7152;\n",
    "    float Kb = 0.0722;\n",
    "    float Y = YUV.x;\n",
    "    float U = YUV.y;\n",
    "    float V = YUV.z;\n",
    "    float R = Y + V*(1-Kr);\n",
    "    float G = Y - U*(1-Kb)*Kb/Kg - V*(1-Kr)*Kr/Kg;\n",
    "    float B = Y + U*(1-Kb);\n",
    "    return float4(R,G,B,1);\n",
    "}\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D(screen, screenCoords.xy);\n",
    "    return yuv709_to_rgb(rgb_to_yuv601(color));\n",
    "}\n",
);

/// Gamma correction shader with exponent `1.0 / 1.8`.
pub const SHADER_GAMMACORRECTION18_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D( screen, screenCoords.xy);\n",
    "    color = pow(color,1.0/1.8);\n",
    "    return color;\n",
    "}\n",
);

/// Gamma correction shader with exponent `1.0 / 2.2`.
pub const SHADER_GAMMACORRECTION22_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D( screen, screenCoords.xy);\n",
    "    color = pow(color,1.0/2.2);\n",
    "    return color;\n",
    "}\n",
);

/// ITU-R BT.709 transfer function gamma correction shader.
pub const SHADER_GAMMACORRECTIONBT709_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D(screen, screenCoords.xy);\n",
    "    if(color.r > 0.018)\n",
    "        color.r = 1.099 * pow(color.r,0.45) - 0.099;\n",
    "    else\n",
    "        color.r = 4.5138 * color.r;\n",
    "    if(color.g > 0.018)\n",
    "        color.g = 1.099 * pow(color.g,0.45) - 0.099;\n",
    "    else\n",
    "        color.g = 4.5138 * color.g;\n",
    "    if(color.b > 0.018)\n",
    "        color.b = 1.099 * pow(color.b,0.45) - 0.099;\n",
    "    else\n",
    "        color.b = 4.5138 * color.b;\n",
    "    return color;\n",
    "}\n",
);

/// Studio-to-full-range color space expansion shader (`[16/255, 235/255]` to `[0, 1]`).
pub const SHADER_WIDENCOLORSPACE_SOURCE: &str = concat!(
    "sampler2D screen;\n",
    "float4 main(float2 screenCoords : TEXCOORD0) : COLOR0\n",
    "{\n",
    "    float4 color = tex2D(screen, screenCoords.xy);\n",
    "    color.r = max(color.r - 0.0627450980392157,0) * 1.164383561643836;\n",
    "    color.g = max(color.g - 0.0627450980392157,0) * 1.164383561643836;\n",
    "    color.b = max(color.b - 0.0627450980392157,0) * 1.164383561643836;\n",
    "    return saturate(color);\n",
    "}\n",
);

/// Built-in shader descriptor (`builtin_shader_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BuiltinShader {
    pub name: &'static str,
    pub code: &'static str,
}

/// Typed identifier for each built-in Win32 HLSL shader preset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BuiltinShaderKind {
    Disabled,
    Invert,
    Grayscale,
    Convert601to709,
    GammaCorrection18,
    GammaCorrection22,
    GammaCorrectionBT709,
    WidenColorSpace,
}

impl BuiltinShaderKind {
    /// Returns the canonical VLC shader name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Invert => "Invert",
            Self::Grayscale => "Grayscale",
            Self::Convert601to709 => "Convert601to709",
            Self::GammaCorrection18 => "GammaCorrection18",
            Self::GammaCorrection22 => "GammaCorrection22",
            Self::GammaCorrectionBT709 => "GammaCorrectionBT709",
            Self::WidenColorSpace => "WidenColorSpace",
        }
    }

    /// Returns the HLSL source code for this shader preset.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Disabled => SHADER_DISABLED_SOURCE,
            Self::Invert => SHADER_INVERT_SOURCE,
            Self::Grayscale => SHADER_GRAYSCALE_SOURCE,
            Self::Convert601to709 => SHADER_CONVERT601TO709_SOURCE,
            Self::GammaCorrection18 => SHADER_GAMMACORRECTION18_SOURCE,
            Self::GammaCorrection22 => SHADER_GAMMACORRECTION22_SOURCE,
            Self::GammaCorrectionBT709 => SHADER_GAMMACORRECTIONBT709_SOURCE,
            Self::WidenColorSpace => SHADER_WIDENCOLORSPACE_SOURCE,
        }
    }

    /// Parses a built-in shader name into a [`BuiltinShaderKind`].
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Disabled" => Some(Self::Disabled),
            "Invert" => Some(Self::Invert),
            "Grayscale" => Some(Self::Grayscale),
            "Convert601to709" => Some(Self::Convert601to709),
            "GammaCorrection18" => Some(Self::GammaCorrection18),
            "GammaCorrection22" => Some(Self::GammaCorrection22),
            "GammaCorrectionBT709" => Some(Self::GammaCorrectionBT709),
            "WidenColorSpace" => Some(Self::WidenColorSpace),
            _ => None,
        }
    }

    /// Applies the equivalent per-pixel RGBA transformation in pure Rust.
    pub fn apply_rgba(self, color: [f32; 4]) -> [f32; 4] {
        let [r, g, b, a] = color;
        match self {
            Self::Disabled => [
                r.clamp(0.0, 1.0),
                g.clamp(0.0, 1.0),
                b.clamp(0.0, 1.0),
                a.clamp(0.0, 1.0),
            ],
            Self::Invert => [1.0 - r, 1.0 - g, 1.0 - b, a],
            Self::Grayscale => {
                let gray = 0.2989 * r + 0.5870 * g + 0.1140 * b;
                [gray, gray, gray, a]
            }
            Self::Convert601to709 => yuv709_to_rgb(rgb_to_yuv601(color)),
            Self::GammaCorrection18 => {
                let exp = 1.0 / 1.8;
                [r.powf(exp), g.powf(exp), b.powf(exp), a.powf(exp)]
            }
            Self::GammaCorrection22 => {
                let exp = 1.0 / 2.2;
                [r.powf(exp), g.powf(exp), b.powf(exp), a.powf(exp)]
            }
            Self::GammaCorrectionBT709 => {
                let transfer = |c: f32| -> f32 {
                    if c > 0.018 {
                        1.099 * c.powf(0.45) - 0.099
                    } else {
                        4.5138 * c
                    }
                };
                [transfer(r), transfer(g), transfer(b), a]
            }
            Self::WidenColorSpace => {
                const OFFSET: f32 = 0.0627450980392157;
                const SCALE: f32 = 1.164383561643836;
                let widen = |c: f32| -> f32 { ((c - OFFSET).max(0.0) * SCALE).clamp(0.0, 1.0) };
                [widen(r), widen(g), widen(b), a.clamp(0.0, 1.0)]
            }
        }
    }
}

/// Converts normalized RGBA to BT.601 YUV (`[Y, U, V, 1.0]`), matching `rgb_to_yuv601`.
#[inline]
pub fn rgb_to_yuv601(rgb: [f32; 4]) -> [f32; 4] {
    let kr = 0.299_f32;
    let kg = 0.587_f32;
    let kb = 0.114_f32;
    let y = kr * rgb[0] + kg * rgb[1] + kb * rgb[2];
    let v = (rgb[0] - y) / (1.0 - kr);
    let u = (rgb[2] - y) / (1.0 - kb);
    [y, u, v, 1.0]
}

/// Converts BT.709 YUV to normalized RGBA (`[R, G, B, 1.0]`), matching `yuv709_to_rgb`.
#[inline]
pub fn yuv709_to_rgb(yuv: [f32; 4]) -> [f32; 4] {
    let kr = 0.2126_f32;
    let kg = 0.7152_f32;
    let kb = 0.0722_f32;
    let y = yuv[0];
    let u = yuv[1];
    let v = yuv[2];
    let r = y + v * (1.0 - kr);
    let g = y - u * (1.0 - kb) * kb / kg - v * (1.0 - kr) * kr / kg;
    let b = y + u * (1.0 - kb);
    [r, g, b, 1.0]
}

/// Registry of all built-in HLSL shaders (`builtin_shaders[]`).
pub const BUILTIN_SHADERS: [BuiltinShader; 8] = [
    BuiltinShader {
        name: "Disabled",
        code: SHADER_DISABLED_SOURCE,
    },
    BuiltinShader {
        name: "Invert",
        code: SHADER_INVERT_SOURCE,
    },
    BuiltinShader {
        name: "Grayscale",
        code: SHADER_GRAYSCALE_SOURCE,
    },
    BuiltinShader {
        name: "Convert601to709",
        code: SHADER_CONVERT601TO709_SOURCE,
    },
    BuiltinShader {
        name: "GammaCorrection18",
        code: SHADER_GAMMACORRECTION18_SOURCE,
    },
    BuiltinShader {
        name: "GammaCorrection22",
        code: SHADER_GAMMACORRECTION22_SOURCE,
    },
    BuiltinShader {
        name: "GammaCorrectionBT709",
        code: SHADER_GAMMACORRECTIONBT709_SOURCE,
    },
    BuiltinShader {
        name: "WidenColorSpace",
        code: SHADER_WIDENCOLORSPACE_SOURCE,
    },
];

/// Number of built-in HLSL shaders (`BUILTIN_SHADERS_COUNT`).
pub const BUILTIN_SHADERS_COUNT: usize = BUILTIN_SHADERS.len();

/// Looks up a built-in shader entry by exact name.
pub fn find_builtin_shader(name: &str) -> Option<&'static BuiltinShader> {
    BUILTIN_SHADERS.iter().find(|shader| shader.name == name)
}

/// Returns the HLSL source code for a built-in shader name, or `VlcError::NotFound`.
pub fn get_builtin_shader_code(name: &str) -> VlcResult<&'static str> {
    find_builtin_shader(name)
        .map(|shader| shader.code)
        .ok_or_else(|| VlcError::NotFound(format!("unknown builtin shader: {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_count_and_names_match_upstream() {
        assert_eq!(BUILTIN_SHADERS_COUNT, 8);
        assert_eq!(BUILTIN_SHADERS.len(), BUILTIN_SHADERS_COUNT);

        let expected_names = [
            "Disabled",
            "Invert",
            "Grayscale",
            "Convert601to709",
            "GammaCorrection18",
            "GammaCorrection22",
            "GammaCorrectionBT709",
            "WidenColorSpace",
        ];
        let actual_names: Vec<&str> = BUILTIN_SHADERS.iter().map(|s| s.name).collect();
        assert_eq!(actual_names, expected_names);
    }

    #[test]
    fn shader_sources_contain_hlsl_sampler_and_entrypoint() {
        for shader in &BUILTIN_SHADERS {
            assert!(!shader.code.is_empty(), "empty shader {}", shader.name);
            assert!(
                shader.code.contains("sampler2D screen;"),
                "missing sampler in {}",
                shader.name
            );
            assert!(
                shader.code.contains("float4 main(float2 screenCoords : TEXCOORD0)"),
                "missing main entrypoint in {}",
                shader.name
            );
        }
    }

    #[test]
    fn lookup_and_kind_roundtrip() {
        for shader in &BUILTIN_SHADERS {
            let found = find_builtin_shader(shader.name).expect("shader must exist");
            assert_eq!(found, shader);
            assert_eq!(get_builtin_shader_code(shader.name).unwrap(), shader.code);

            let kind = BuiltinShaderKind::from_name(shader.name).expect("kind must exist");
            assert_eq!(kind.name(), shader.name);
            assert_eq!(kind.code(), shader.code);
        }

        assert!(find_builtin_shader("NonExistent").is_none());
        assert_eq!(
            get_builtin_shader_code("NonExistent"),
            Err(VlcError::NotFound(
                "unknown builtin shader: NonExistent".to_string()
            ))
        );
    }

    #[test]
    fn color_transform_semantics() {
        // Disabled clamps to [0, 1]
        assert_eq!(
            BuiltinShaderKind::Disabled.apply_rgba([-0.2, 0.5, 1.4, 2.0]),
            [0.0, 0.5, 1.0, 1.0]
        );

        // Invert flips RGB and preserves alpha
        assert_eq!(
            BuiltinShaderKind::Invert.apply_rgba([0.25, 0.5, 1.0, 0.75]),
            [0.75, 0.5, 0.0, 0.75]
        );

        // Grayscale uses Rec. 601 coefficients
        let gray = BuiltinShaderKind::Grayscale.apply_rgba([1.0, 0.0, 0.0, 0.8]);
        assert!((gray[0] - 0.2989).abs() < 1e-6);
        assert_eq!(gray[0], gray[1]);
        assert_eq!(gray[1], gray[2]);
        assert_eq!(gray[3], 0.8);

        // Convert601to709 preserves neutral gray
        let neutral = BuiltinShaderKind::Convert601to709.apply_rgba([0.5, 0.5, 0.5, 0.2]);
        assert!((neutral[0] - 0.5).abs() < 1e-6);
        assert!((neutral[1] - 0.5).abs() < 1e-6);
        assert!((neutral[2] - 0.5).abs() < 1e-6);
        assert_eq!(neutral[3], 1.0);

        // BT.709 transfer branches below and above 0.018
        let bt709_low = BuiltinShaderKind::GammaCorrectionBT709.apply_rgba([0.01, 0.0, 0.0, 1.0]);
        assert!((bt709_low[0] - 0.045138).abs() < 1e-6);
        let bt709_high = BuiltinShaderKind::GammaCorrectionBT709.apply_rgba([1.0, 0.0, 0.0, 1.0]);
        assert!((bt709_high[0] - 1.0).abs() < 1e-6);

        // WidenColorSpace maps studio black (16/255) -> 0.0 and studio white (235/255) -> 1.0
        let widened = BuiltinShaderKind::WidenColorSpace.apply_rgba([
            16.0 / 255.0,
            235.0 / 255.0,
            128.0 / 255.0,
            1.0,
        ]);
        assert!(widened[0].abs() < 1e-6);
        assert!((widened[1] - 1.0).abs() < 1e-6);
        assert!((widened[2] - (112.0_f32 / 219.0_f32)).abs() < 1e-4);
    }
}
