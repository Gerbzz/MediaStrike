//! Pure-Rust port of `videolan/vlc` `modules/demux/vobsub.h`.
//!
//! Copyright (C) 2009 VLC authors and VideoLAN
//! Upstream author: John Stebbins
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Number of CLUT entries in a DVD/VobSub SPU palette (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// SPU format fields populated by [`vobsub_extra_parse`], mirroring
/// `subs_format_t::spu` in VLC's `es_format.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VobsubSpuFormat {
    /// Original video frame width in pixels (`i_original_frame_width`).
    pub original_frame_width: u32,
    /// Original video frame height in pixels (`i_original_frame_height`).
    pub original_frame_height: u32,
    /// 16-entry AYVU palette (`palette`).
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    /// Whether `palette` has been initialized (`b_palette`).
    pub has_palette: bool,
}

impl Default for VobsubSpuFormat {
    fn default() -> Self {
        Self {
            original_frame_width: 0,
            original_frame_height: 0,
            palette: [0; VIDEO_PALETTE_CLUT_COUNT],
            has_palette: false,
        }
    }
}

/// Subtitle format container mirroring `subs_format_t` fields used by VobSub.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VobsubSubsFormat {
    /// SPU-specific metadata (`subs->spu`).
    pub spu: VobsubSpuFormat,
}

/// Diagnostic outcome returned by [`vobsub_extra_parse`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VobsubExtraParseReport {
    /// `true` if `size: WxH` was parsed successfully.
    pub size_parsed: bool,
    /// `true` if `palette: ...` (16 hex colors) was parsed successfully.
    pub palette_parsed: bool,
    /// Human-readable diagnostic messages corresponding to VLC `msg_Dbg`/`msg_Warn`.
    pub diagnostics: Vec<String>,
}

/// Converts a 16-entry 0x00RRGGBB (`ARGB`) palette into packed `AYVU` entries
/// (`(y << 16) | (v << 8) | u`), matching `vobsub_palette_argb2ayvu`.
pub fn vobsub_palette_argb2ayvu(
    src: &[u32; VIDEO_PALETTE_CLUT_COUNT],
    dst: &mut [u32; VIDEO_PALETTE_CLUT_COUNT],
) {
    for i in 0..VIDEO_PALETTE_CLUT_COUNT {
        let r = ((src[i] >> 16) & 0xff) as i32;
        let g = ((src[i] >> 8) & 0xff) as i32;
        let b = (src[i] & 0xff) as i32;

        let y = ((r * 2104 + g * 4130 + b * 802 + 4096 + 131072).abs() >> 13).min(235) as u32;
        let u =
            ((r * -1214 + g * -2384 + b * 3598 + 4096 + 1048576).abs() >> 13).min(240) as u32;
        let v =
            ((r * 3598 + g * -3013 + b * -585 + 4096 + 1048576).abs() >> 13).min(240) as u32;

        dst[i] = ((y & 0xff) << 16) | ((v & 0xff) << 8) | (u & 0xff);
    }
}

/// Parses a `"palette: <hex0>, ..., <hex15>"` string and converts the 16 ARGB
/// entries into AYVU format in `palette`, matching `vobsub_palette_parse`.
pub fn vobsub_palette_parse(
    buf: &str,
    palette: &mut [u32; VIDEO_PALETTE_CLUT_COUNT],
) -> VlcResult<()> {
    let mut rest = buf
        .strip_prefix("palette:")
        .ok_or_else(|| VlcError::Generic("missing 'palette:' prefix".to_string()))?;

    let mut raw = [0u32; VIDEO_PALETTE_CLUT_COUNT];
    for (idx, slot) in raw.iter_mut().enumerate() {
        if idx > 0 {
            rest = rest
                .strip_prefix(',')
                .ok_or_else(|| VlcError::Generic("expected ',' between palette entries".to_string()))?;
        }
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());

        let (value, after) = parse_hex_u32(rest)?;
        *slot = value;
        rest = after;
    }

    vobsub_palette_argb2ayvu(&raw, palette);
    Ok(())
}

/// Parses a `"size: <width>x<height>"` string, matching `vobsub_size_parse`.
pub fn vobsub_size_parse(buf: &str) -> VlcResult<(u32, u32)> {
    let rest = buf
        .strip_prefix("size:")
        .ok_or_else(|| VlcError::Generic("missing 'size:' prefix".to_string()))?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());

    let (width, rest) = parse_dec_u32(rest)?;
    let rest = rest
        .strip_prefix('x')
        .ok_or_else(|| VlcError::Generic("expected 'x' in size specification".to_string()))?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (height, _) = parse_dec_u32(rest)?;

    Ok((width, height))
}

/// Parses VobSub `.idx`-style extradata (`size:` and `palette:`) into `subs`,
/// matching `vobsub_extra_parse`.
pub fn vobsub_extra_parse(subs: &mut VobsubSubsFormat, buf: &[u8]) -> VobsubExtraParseReport {
    let mut report = VobsubExtraParseReport::default();

    if buf.len().checked_add(1).is_none() {
        report
            .diagnostics
            .push(format!("VobSub extra data too large {}", buf.len()));
        return report;
    }

    // Match C string termination at the first NUL byte if present.
    let raw = buf.split(|&b| b == 0).next().unwrap_or(buf);
    let text = String::from_utf8_lossy(raw);

    if let Some((w, h)) = text
        .find("size:")
        .and_then(|pos| vobsub_size_parse(&text[pos..]).ok())
    {
        subs.spu.original_frame_width = w;
        subs.spu.original_frame_height = h;
        report.size_parsed = true;
        report
            .diagnostics
            .push(format!("original frame size: {w}x{h}"));
    } else {
        report
            .diagnostics
            .push("reading original frame size failed".to_string());
    }

    if text
        .find("palette:")
        .is_some_and(|pos| vobsub_palette_parse(&text[pos..], &mut subs.spu.palette).is_ok())
    {
        subs.spu.has_palette = true;
        report.palette_parsed = true;
        report.diagnostics.push("vobsub palette read".to_string());
    } else {
        report
            .diagnostics
            .push("reading original palette failed".to_string());
    }

    report
}

fn parse_hex_u32(input: &str) -> VlcResult<(u32, &str)> {
    let s = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    let len = s
        .as_bytes()
        .iter()
        .take_while(|b| b.is_ascii_hexdigit())
        .count();
    if len == 0 {
        return Err(VlcError::Generic("expected hexadecimal palette value".to_string()));
    }
    let val = u32::from_str_radix(&s[..len], 16)
        .map_err(|_| VlcError::Generic("hexadecimal palette value overflow".to_string()))?;
    Ok((val, &s[len..]))
}

fn parse_dec_u32(input: &str) -> VlcResult<(u32, &str)> {
    let len = input
        .as_bytes()
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if len == 0 {
        return Err(VlcError::Generic("expected unsigned integer".to_string()));
    }
    let val = input[..len]
        .parse::<u32>()
        .map_err(|_| VlcError::Generic("unsigned integer overflow".to_string()))?;
    Ok((val, &input[len..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_argb2ayvu_black_and_white() {
        let mut src = [0u32; VIDEO_PALETTE_CLUT_COUNT];
        src[0] = 0x000000;
        src[1] = 0xffffff;
        let mut dst = [0u32; VIDEO_PALETTE_CLUT_COUNT];

        vobsub_palette_argb2ayvu(&src, &mut dst);

        // Pure black: Y=16, U=128, V=128 -> 0x00108080
        assert_eq!(dst[0], 0x0010_8080);
        // Pure white: Y=235, U=128, V=128 -> 0x00eb8080
        assert_eq!(dst[1], 0x00eb_8080);
    }

    #[test]
    fn palette_parse_valid_and_invalid() {
        let input = "palette: 000000, ffffff, 101010, 202020, 303030, 404040, 505050, 606060, \
                     707070, 808080, 909090, a0a0a0, b0b0b0, c0c0c0, d0d0d0, e0e0e0";
        let mut pal = [0u32; VIDEO_PALETTE_CLUT_COUNT];
        assert!(vobsub_palette_parse(input, &mut pal).is_ok());
        assert_eq!(pal[0], 0x0010_8080);
        assert_eq!(pal[1], 0x00eb_8080);

        let truncated = "palette: 000000, ffffff";
        assert!(vobsub_palette_parse(truncated, &mut pal).is_err());
    }

    #[test]
    fn size_parse_valid_and_invalid() {
        assert_eq!(vobsub_size_parse("size: 720x480"), Ok((720, 480)));
        assert_eq!(vobsub_size_parse("size:   1920x1080\n"), Ok((1920, 1080)));
        assert!(vobsub_size_parse("720x480").is_err());
        assert!(vobsub_size_parse("size: 720-480").is_err());
    }

    #[test]
    fn extra_parse_extracts_size_and_palette() {
        let extra = b"# VobSub index file\nsize: 720x576\n\
            palette: 000000, ffffff, 111111, 222222, 333333, 444444, 555555, 666666, \
            777777, 888888, 999999, aaaaaa, bbbbbb, cccccc, dddddd, eeeeee\n\0ignored";
        let mut subs = VobsubSubsFormat::default();
        let report = vobsub_extra_parse(&mut subs, extra);

        assert!(report.size_parsed);
        assert!(report.palette_parsed);
        assert_eq!(subs.spu.original_frame_width, 720);
        assert_eq!(subs.spu.original_frame_height, 576);
        assert!(subs.spu.has_palette);
        assert_eq!(subs.spu.palette[0], 0x0010_8080);
        assert_eq!(subs.spu.palette[1], 0x00eb_8080);
    }
}
