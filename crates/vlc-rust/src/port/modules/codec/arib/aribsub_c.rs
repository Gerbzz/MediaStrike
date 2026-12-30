//! Pure-Rust port of `videolan/vlc` `modules/codec/arib/aribsub.c`.
//!
//! Original C module:
//! - Upstream path: `modules/codec/arib/aribsub.c` (with region types from `substext.h`)
//! - Copyright (C) 2012 Naohiro KORIYAMA <nkoriyama@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Decodes ARIB STD-B24 subtitles (Profile A and Profile C) from PES packets
//! into positioned text subpicture regions.

use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// Configuration prefix for module options (`ARIBSUB_CFG_PREFIX`).
pub const ARIBSUB_CFG_PREFIX: &str = "aribsub-";

/// Option key for ignoring furigana/ruby regions.
pub const CFG_IGNORE_RUBY: &str = "aribsub-ignore-ruby";
/// Option key for enabling Core Text renderer workarounds.
pub const CFG_USE_CORETEXT: &str = "aribsub-use-coretext";

pub const IGNORE_RUBY_TEXT: &str = "Ignore ruby (furigana)";
pub const IGNORE_RUBY_LONGTEXT: &str = "Ignore ruby (furigana) in the subtitle.";
pub const USE_CORETEXT_TEXT: &str = "Use Core Text renderer";
pub const USE_CORETEXT_LONGTEXT: &str = "Use Core Text renderer in the subtitle.";

pub const MODULE_DESCRIPTION: &str = "ARIB subtitles decoder";
pub const MODULE_SHORTNAME: &str = "ARIB subtitles";
pub const MODULE_CAPABILITY: &str = "spu decoder";
pub const MODULE_SCORE: i32 = 50;

/// FourCC for ARIB Profile A (`VLC_CODEC_ARIB_A`).
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");
/// FourCC for ARIB Profile C (`VLC_CODEC_ARIB_C`).
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");

/// Corrupted block flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Font height (in pixels) used by `libaribb24` for ruby/furigana text.
pub const ARIB_RUBY_FONT_HEIGHT: i32 = 18;

/// Converts microseconds to `VlcTick` (`VLC_TICK_FROM_US`).
#[inline]
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// ARIB STD-B24 broadcast profile.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AribProfile {
    /// Profile A (`VLC_CODEC_ARIB_A`, fixed/HD receivers).
    ProfileA,
    /// Profile C (`VLC_CODEC_ARIB_C`, mobile / 1seg receivers).
    ProfileC,
}

/// Module configuration inherited via `var_InheritBool` / `config_GetUserDir`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AribSubConfig {
    pub ignore_ruby: bool,
    pub use_coretext: bool,
    pub user_data_dir: Option<String>,
}

/// Decoded buffer region produced by the ARIB decoder (`arib_buf_region_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AribBufRegion {
    pub text: String,
    pub foreground_color: i32,
    pub planewidth: i32,
    pub planeheight: i32,
    pub fontwidth: i32,
    pub fontheight: i32,
    pub verint: i32,
    pub horint: i32,
    pub charleft: i32,
    pub charbottom: i32,
    pub horadj: i32,
    pub veradj: i32,
}

/// Output text region attached to a subpicture (`arib_text_region_t` in `substext.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AribTextRegion {
    pub text: String,
    pub fontname: Option<String>,
    pub font_color: i32,
    pub planewidth: i32,
    pub planeheight: i32,
    pub fontwidth: i32,
    pub fontheight: i32,
    pub verint: i32,
    pub horint: i32,
    pub charleft: i32,
    pub charbottom: i32,
    pub charleft_adj: i32,
    pub charbottom_adj: i32,
}

/// Rendered ARIB subpicture (`subpicture_t` + `arib_spu_updater_sys_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AribSubpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemeral: bool,
    pub regions: Vec<AribTextRegion>,
    pub first: bool,
}

/// Shared instance configuration and log state (`arib_instance_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AribInstanceState {
    pub use_private_conv: bool,
    pub replace_ellipsis: bool,
    pub base_path: Option<String>,
    pub messages: Vec<String>,
}

/// Abstraction over `libaribb24` parser + decoder instance operations.
pub trait AribB24Backend {
    /// Returns a mutable reference to the shared instance state.
    fn instance_state_mut(&mut self) -> &mut AribInstanceState;

    /// Returns a shared reference to the shared instance state.
    fn instance_state(&self) -> &AribInstanceState;

    /// Sets the base directory path (`arib_set_base_path`).
    fn set_base_path(&mut self, base_path: Option<&str>) {
        self.instance_state_mut().base_path = base_path.map(str::to_owned);
    }

    /// Emits a diagnostic message (`messages_callback_handler`).
    fn log_message(&mut self, message: &str) {
        self.instance_state_mut().messages.push(message.to_owned());
    }

    /// Parses a PES packet into caption statement bytes (`arib_parse_pes`).
    fn parse_pes(&mut self, data: &[u8]);

    /// Returns the parsed caption statement bytes (`arib_parser_get_data`).
    fn parser_get_data(&self) -> Option<&[u8]>;

    /// Initializes the decoder for Profile A (`arib_initialize_decoder_a_profile`).
    fn initialize_decoder_a_profile(&mut self);

    /// Initializes the decoder for Profile C (`arib_initialize_decoder_c_profile`).
    fn initialize_decoder_c_profile(&mut self);

    /// Decodes caption statement bytes into `subtitle_out` and internal regions (`arib_decode_buffer`).
    fn decode_buffer(&mut self, data: &[u8], subtitle_out: &mut Vec<u8>) -> usize;

    /// Returns the subtitle display duration in microseconds (`arib_decoder_get_time`).
    fn decoder_get_time_us(&self) -> i64;

    /// Returns the decoded buffer regions (`arib_decoder_get_regions`).
    fn decoder_get_regions(&self) -> &[AribBufRegion];

    /// Finalizes per-frame decoder state (`arib_finalize_decoder`).
    fn finalize_decoder(&mut self);
}

/// Pure-Rust implementation of the ARIB STD-B24 PES parser and caption decoder.
#[derive(Debug, Clone, Default)]
pub struct BuiltinAribB24Backend {
    pub instance: AribInstanceState,
    parsed_data: Vec<u8>,
    regions: Vec<AribBufRegion>,
    duration_us: i64,
    profile: Option<AribProfile>,
}

impl BuiltinAribB24Backend {
    pub fn new() -> Self {
        Self::default()
    }

    fn default_geometry(&self) -> (i32, i32, i32, i32, i32, i32) {
        match self.profile.unwrap_or(AribProfile::ProfileA) {
            // 960x540 logical plane, 36x36 default characters
            AribProfile::ProfileA => (960, 540, 36, 36, 4, 24),
            // 320x180 1seg mobile plane, 16x16 default characters
            AribProfile::ProfileC => (320, 180, 16, 16, 2, 4),
        }
    }

    fn parse_data_units(src: &[u8], out: &mut Vec<u8>) {
        let mut idx = 0;
        while idx + 5 <= src.len() {
            if src[idx] != 0x1F {
                break;
            }
            let unit_param = src[idx + 1];
            let unit_size =
                ((src[idx + 2] as usize) << 16) | ((src[idx + 3] as usize) << 8) | (src[idx + 4] as usize);
            idx += 5;
            let end = idx.saturating_add(unit_size).min(src.len());
            if unit_param == 0x20 {
                out.extend_from_slice(&src[idx..end]);
            }
            idx = end;
        }
    }
}

impl AribB24Backend for BuiltinAribB24Backend {
    fn instance_state_mut(&mut self) -> &mut AribInstanceState {
        &mut self.instance
    }

    fn instance_state(&self) -> &AribInstanceState {
        &self.instance
    }

    fn parse_pes(&mut self, data: &[u8]) {
        self.parsed_data.clear();
        if data.is_empty() {
            return;
        }

        // Synchronized/async ARIB PES independent packet: data_identifier (0x80/0x81),
        // private_stream_id (0xFF), reserved + PES_data_packet_header_length (low nibble).
        if data.len() >= 3 && (data[0] == 0x80 || data[0] == 0x81) && data[1] == 0xFF {
            let hdr_len = (data[2] & 0x0F) as usize;
            let group_hdr = 3 + hdr_len;
            if group_hdr + 5 > data.len() {
                return;
            }

            let data_group_id = data[group_hdr] >> 2;
            let data_group_size =
                u16::from_be_bytes([data[group_hdr + 3], data[group_hdr + 4]]) as usize;
            let body_start = group_hdr + 5;
            let body_end = body_start.saturating_add(data_group_size).min(data.len());
            if body_start >= body_end {
                return;
            }

            let body = &data[body_start..body_end];
            let tmd = body[0] >> 6;
            let mut pos = 1usize;
            if tmd == 0x01 || tmd == 0x02 {
                // 40-bit STM (5 bytes)
                pos = pos.saturating_add(5);
            }

            if (data_group_id & 0x0F) == 0 {
                // Caption management data: skip language loop
                if pos >= body.len() {
                    return;
                }
                let num_langs = body[pos] as usize;
                pos += 1;
                for _ in 0..num_langs {
                    if pos >= body.len() {
                        return;
                    }
                    let dmf = body[pos] & 0x0F;
                    let extra = if matches!(dmf, 0b1100..=0b1110) { 1 } else { 0 };
                    pos = pos.saturating_add(5 + extra);
                }
            }

            if pos + 3 > body.len() {
                return;
            }
            let loop_len =
                ((body[pos] as usize) << 16) | ((body[pos + 1] as usize) << 8) | (body[pos + 2] as usize);
            pos += 3;
            let units_end = pos.saturating_add(loop_len).min(body.len());
            Self::parse_data_units(&body[pos..units_end], &mut self.parsed_data);
            return;
        }

        // Direct data_unit stream fallback
        if data[0] == 0x1F {
            Self::parse_data_units(data, &mut self.parsed_data);
            return;
        }

        // Raw ARIB statement bytes fallback
        self.parsed_data.extend_from_slice(data);
    }

    fn parser_get_data(&self) -> Option<&[u8]> {
        if self.parsed_data.is_empty() {
            None
        } else {
            Some(&self.parsed_data)
        }
    }

    fn initialize_decoder_a_profile(&mut self) {
        self.profile = Some(AribProfile::ProfileA);
        self.regions.clear();
        self.duration_us = 0;
    }

    fn initialize_decoder_c_profile(&mut self) {
        self.profile = Some(AribProfile::ProfileC);
        self.regions.clear();
        self.duration_us = 0;
    }

    fn decode_buffer(&mut self, data: &[u8], subtitle_out: &mut Vec<u8>) -> usize {
        self.regions.clear();
        self.duration_us = 0;
        subtitle_out.clear();

        let (planewidth, planeheight, def_fw, def_fh, horint, verint) = self.default_geometry();
        let mut fontwidth = def_fw;
        let mut fontheight = def_fh;
        let mut fg_color: i32 = 0x00FF_FFFF;
        let mut charleft: i32 = def_fw;
        let mut charbottom: i32 = def_fh + verint;
        let mut current = String::new();

        let flush_region = |regions: &mut Vec<AribBufRegion>,
                            buf: &mut String,
                            fw: i32,
                            fh: i32,
                            fg: i32,
                            cl: i32,
                            cb: i32| {
            if buf.is_empty() {
                return;
            }
            regions.push(AribBufRegion {
                text: std::mem::take(buf),
                foreground_color: fg,
                planewidth,
                planeheight,
                fontwidth: fw,
                fontheight: fh,
                verint,
                horint,
                charleft: cl,
                charbottom: cb,
                horadj: 0,
                veradj: 0,
            });
        };

        // ARIB 8-color palette for C1 foreground codes 0x80..=0x87
        const PALETTE: [i32; 8] = [
            0x0000_0000, // 0x80 Black (BKF)
            0x00FF_0000, // 0x81 Red (RDF)
            0x0000_FF00, // 0x82 Green (GRF)
            0x00FF_FF00, // 0x83 Yellow (YLF)
            0x0000_00FF, // 0x84 Blue (BLF)
            0x00FF_00FF, // 0x85 Magenta (MGF)
            0x0000_FFFF, // 0x86 Cyan (CNF)
            0x00FF_FFFF, // 0x87 White (WHF)
        ];

        let mut i = 0;
        while i < data.len() {
            let b = data[i];
            match b {
                // CS (Clear Screen)
                0x0C => {
                    current.clear();
                    self.regions.clear();
                    charleft = def_fw;
                    charbottom = def_fh + verint;
                    i += 1;
                }
                // APR (Active Position Return / newline)
                0x0D => {
                    flush_region(
                        &mut self.regions,
                        &mut current,
                        fontwidth,
                        fontheight,
                        fg_color,
                        charleft,
                        charbottom,
                    );
                    charleft = def_fw;
                    charbottom = charbottom.saturating_add(fontheight + verint);
                    subtitle_out.push(b'\n');
                    i += 1;
                }
                // C1 foreground colors (BKF..WHF)
                0x80..=0x87 => {
                    flush_region(
                        &mut self.regions,
                        &mut current,
                        fontwidth,
                        fontheight,
                        fg_color,
                        charleft,
                        charbottom,
                    );
                    fg_color = PALETTE[(b - 0x80) as usize];
                    i += 1;
                }
                // SSZ (Small Size — ruby height = 18 in Profile A)
                0x88 => {
                    flush_region(
                        &mut self.regions,
                        &mut current,
                        fontwidth,
                        fontheight,
                        fg_color,
                        charleft,
                        charbottom,
                    );
                    fontwidth = ARIB_RUBY_FONT_HEIGHT;
                    fontheight = ARIB_RUBY_FONT_HEIGHT;
                    i += 1;
                }
                // MSZ (Middle Size — half width)
                0x89 => {
                    flush_region(
                        &mut self.regions,
                        &mut current,
                        fontwidth,
                        fontheight,
                        fg_color,
                        charleft,
                        charbottom,
                    );
                    fontwidth = def_fw / 2;
                    fontheight = def_fh;
                    i += 1;
                }
                // NSZ (Normal Size)
                0x8A => {
                    flush_region(
                        &mut self.regions,
                        &mut current,
                        fontwidth,
                        fontheight,
                        fg_color,
                        charleft,
                        charbottom,
                    );
                    fontwidth = def_fw;
                    fontheight = def_fh;
                    i += 1;
                }
                // TIME (0x9D 0x20 <units_100ms | 0x40>)
                0x9D => {
                    if i + 2 < data.len() && data[i + 1] == 0x20 {
                        let tenths = i64::from(data[i + 2] & 0x3F);
                        self.duration_us = tenths.saturating_mul(100_000);
                        i += 3;
                    } else {
                        i += 1;
                    }
                }
                // Printable ASCII or valid UTF-8 sequence
                0x20..=0x7E => {
                    let ch = b as char;
                    current.push(ch);
                    subtitle_out.push(b);
                    charleft = charleft.saturating_add(fontwidth + horint);
                    i += 1;
                }
                _ if b >= 0xC2 => {
                    if let Ok(s) = std::str::from_utf8(&data[i..]) {
                        if let Some(ch) = s.chars().next() {
                            let len = ch.len_utf8();
                            current.push(ch);
                            subtitle_out.extend_from_slice(&data[i..i + len]);
                            charleft = charleft.saturating_add(fontwidth + horint);
                            i += len;
                        } else {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
                _ => {
                    i += 1;
                }
            }
        }

        flush_region(
            &mut self.regions,
            &mut current,
            fontwidth,
            fontheight,
            fg_color,
            charleft,
            charbottom,
        );
        subtitle_out.len()
    }

    fn decoder_get_time_us(&self) -> i64 {
        self.duration_us
    }

    fn decoder_get_regions(&self) -> &[AribBufRegion] {
        &self.regions
    }

    fn finalize_decoder(&mut self) {
        self.regions.clear();
        self.duration_us = 0;
    }
}

/// Computes `<user_data_dir><DIR_SEP>arib` (`get_arib_base_dir` in `aribsub.c`).
pub fn get_arib_base_dir(user_data_dir: Option<&str>) -> Option<String> {
    let data_dir = user_data_dir?;
    Some(format!("{data_dir}{MAIN_SEPARATOR}arib"))
}

/// Formats raw subtitle bytes as space-separated lowercase hex (`DEBUG_ARIBSUB`).
pub fn format_hex_dump(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 3);
    for &b in data {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x} ");
    }
    out
}

/// Port of `decoder_sys_t` and `Open` / `Close` / `Decode` / `render` from `aribsub.c`.
#[derive(Debug)]
pub struct AribSubDecoder<B: AribB24Backend = BuiltinAribB24Backend> {
    pub profile: AribProfile,
    pub b_a_profile: bool,
    pub b_ignore_ruby: bool,
    pub b_use_coretext: bool,
    pub b_ignore_position_adjustment: bool,
    pub arib_base_dir: Option<String>,
    pub backend: B,
}

impl AribSubDecoder<BuiltinAribB24Backend> {
    /// Opens the decoder with the built-in pure-Rust ARIB STD-B24 backend (`Open`).
    pub fn open(fmt_in_codec: VlcFourcc, config: &AribSubConfig) -> VlcResult<Self> {
        Self::open_with_backend(fmt_in_codec, config, BuiltinAribB24Backend::new())
    }
}

impl<B: AribB24Backend> AribSubDecoder<B> {
    /// Opens the decoder (`Open` in `aribsub.c`) with a caller-supplied backend.
    pub fn open_with_backend(
        fmt_in_codec: VlcFourcc,
        config: &AribSubConfig,
        mut backend: B,
    ) -> VlcResult<Self> {
        let profile = if fmt_in_codec == VLC_CODEC_ARIB_A {
            AribProfile::ProfileA
        } else if fmt_in_codec == VLC_CODEC_ARIB_C {
            AribProfile::ProfileC
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {fmt_in_codec} for ARIB subtitles decoder"
            )));
        };

        let b_a_profile = profile == AribProfile::ProfileA;
        let b_ignore_ruby = config.ignore_ruby;
        let b_use_coretext = config.use_coretext;
        let b_ignore_position_adjustment = b_use_coretext;

        {
            let inst = backend.instance_state_mut();
            inst.use_private_conv = b_use_coretext;
            inst.replace_ellipsis = b_use_coretext;
        }

        let arib_base_dir = get_arib_base_dir(config.user_data_dir.as_deref());
        backend.set_base_path(arib_base_dir.as_deref());

        Ok(Self {
            profile,
            b_a_profile,
            b_ignore_ruby,
            b_use_coretext,
            b_ignore_position_adjustment,
            arib_base_dir,
            backend,
        })
    }

    /// Message callback entrypoint (`messages_callback_handler`).
    pub fn messages_callback_handler(&mut self, message: &str) {
        self.backend.log_message(message);
    }

    /// Decodes a single input block (`Decode` in `aribsub.c`).
    ///
    /// Returns `Ok(None)` for drain (`None`) or corrupted blocks (`BLOCK_FLAG_CORRUPTED`).
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<AribSubpicture>> {
        let Some(frame) = block else {
            return Ok(None);
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        self.backend.parse_pes(&frame.data);
        Ok(self.render(frame))
    }

    /// Closes the decoder and releases resources (`Close` in `aribsub.c`).
    pub fn close(mut self) {
        self.arib_base_dir = None;
        self.backend.finalize_decoder();
    }

    /// Renders parsed PES data into an `AribSubpicture` (`render` in `aribsub.c`).
    fn render(&mut self, block: &VlcFrame) -> Option<AribSubpicture> {
        let data = self.backend.parser_get_data()?.to_vec();
        if data.is_empty() {
            return None;
        }

        let mut subtitle_buf = Vec::with_capacity(data.len().saturating_mul(4));
        if self.b_a_profile {
            self.backend.initialize_decoder_a_profile();
        } else {
            self.backend.initialize_decoder_c_profile();
        }

        let _decoded_len = self.backend.decode_buffer(&data, &mut subtitle_buf);

        let duration = vlc_tick_from_us(self.backend.decoder_get_time_us());
        let start = block.pts;
        let stop = if duration != 0 {
            block.pts.saturating_add(duration)
        } else {
            VLC_TICK_INVALID
        };
        let ephemeral = duration == 0;

        let mut regions = Vec::new();
        for buf_region in self.backend.decoder_get_regions() {
            if self.b_ignore_ruby && buf_region.fontheight == ARIB_RUBY_FONT_HEIGHT {
                continue;
            }

            let (charleft_adj, charbottom_adj) = if !self.b_ignore_position_adjustment {
                (buf_region.horadj, buf_region.veradj)
            } else {
                (0, 0)
            };

            regions.push(AribTextRegion {
                text: buf_region.text.clone(),
                fontname: None,
                font_color: buf_region.foreground_color,
                planewidth: buf_region.planewidth,
                planeheight: buf_region.planeheight,
                fontwidth: buf_region.fontwidth,
                fontheight: buf_region.fontheight,
                verint: buf_region.verint,
                horint: buf_region.horint,
                charleft: buf_region.charleft,
                charbottom: buf_region.charbottom,
                charleft_adj,
                charbottom_adj,
            });
        }

        self.backend.finalize_decoder();

        Some(AribSubpicture {
            start,
            stop,
            ephemeral,
            regions,
            first: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_arib_pes(statement: &[u8]) -> Vec<u8> {
        let unit_len = statement.len();
        let data_unit_total = 5 + unit_len;
        let caption_body_len = 1 + 3 + data_unit_total;

        let mut pes = Vec::new();
        // PES independent data packet header: data_identifier=0x80, private_stream_id=0xFF, hdr_len=0
        pes.extend_from_slice(&[0x80, 0xFF, 0xF0]);
        // data_group_id = 1 (caption statement), version = 0 -> (1 << 2) = 0x04
        pes.push(0x04);
        pes.push(0x00); // data_group_link_number
        pes.push(0x00); // last_data_group_link_number
        pes.extend_from_slice(&(caption_body_len as u16).to_be_bytes());
        // TMD = 0 (free)
        pes.push(0x00);
        // data_unit_loop_length (24-bit BE)
        pes.push(((data_unit_total >> 16) & 0xFF) as u8);
        pes.push(((data_unit_total >> 8) & 0xFF) as u8);
        pes.push((data_unit_total & 0xFF) as u8);
        // data_unit: separator 0x1F, parameter 0x20 (statement body), 24-bit BE size
        pes.push(0x1F);
        pes.push(0x20);
        pes.push(((unit_len >> 16) & 0xFF) as u8);
        pes.push(((unit_len >> 8) & 0xFF) as u8);
        pes.push((unit_len & 0xFF) as u8);
        pes.extend_from_slice(statement);
        pes
    }

    #[test]
    fn test_open_codec_validation_and_config_propagation() {
        let bad_codec = VlcFourcc::from_bytes(*b"subt");
        let cfg = AribSubConfig {
            ignore_ruby: true,
            use_coretext: true,
            user_data_dir: Some("/home/user/.local/share/vlc".to_owned()),
        };
        assert!(matches!(
            AribSubDecoder::open(bad_codec, &cfg),
            Err(VlcError::Unsupported(_))
        ));

        let dec_a = AribSubDecoder::open(VLC_CODEC_ARIB_A, &cfg).expect("Profile A should open");
        assert!(dec_a.b_a_profile);
        assert!(dec_a.b_ignore_ruby);
        assert!(dec_a.b_use_coretext);
        assert!(dec_a.b_ignore_position_adjustment);
        assert!(dec_a.backend.instance_state().use_private_conv);
        assert!(dec_a.backend.instance_state().replace_ellipsis);
        let expected_dir = format!("/home/user/.local/share/vlc{MAIN_SEPARATOR}arib");
        assert_eq!(dec_a.arib_base_dir.as_deref(), Some(expected_dir.as_str()));
        assert_eq!(
            dec_a.backend.instance_state().base_path.as_deref(),
            Some(expected_dir.as_str())
        );

        let dec_c = AribSubDecoder::open(VLC_CODEC_ARIB_C, &AribSubConfig::default())
            .expect("Profile C should open");
        assert!(!dec_c.b_a_profile);
        assert_eq!(dec_c.profile, AribProfile::ProfileC);
        assert_eq!(get_arib_base_dir(None), None);
    }

    #[test]
    fn test_decode_ignores_none_and_corrupted_blocks() {
        let mut dec = AribSubDecoder::open(VLC_CODEC_ARIB_A, &AribSubConfig::default()).unwrap();
        assert_eq!(dec.decode(None).unwrap(), None);

        let mut frame = VlcFrame::new(build_arib_pes(b"Hello"));
        frame.pts = 10_000;
        frame.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(&frame)).unwrap(), None);
    }

    #[test]
    fn test_render_pes_ruby_filtering_and_duration() {
        // SSZ (0x88) "ruby" -> NSZ (0x8A) + Yellow (0x83) "Main" + TIME wait 1.0s (0x9D 0x20 0x4A)
        let mut statement = Vec::new();
        statement.push(0x88);
        statement.extend_from_slice(b"ruby");
        statement.push(0x8A);
        statement.push(0x83);
        statement.extend_from_slice(b"Main");
        statement.extend_from_slice(&[0x9D, 0x20, 0x4A]);

        let mut frame = VlcFrame::new(build_arib_pes(&statement));
        frame.pts = 500_000;

        let mut dec_keep = AribSubDecoder::open(
            VLC_CODEC_ARIB_A,
            &AribSubConfig {
                ignore_ruby: false,
                ..Default::default()
            },
        )
        .unwrap();
        let spu = dec_keep.decode(Some(&frame)).unwrap().expect("expected subpicture");
        assert_eq!(spu.start, 500_000);
        assert_eq!(spu.stop, 500_000 + CLOCK_FREQ);
        assert!(!spu.ephemeral);
        assert_eq!(spu.regions.len(), 2);
        assert_eq!(spu.regions[0].text, "ruby");
        assert_eq!(spu.regions[0].fontheight, ARIB_RUBY_FONT_HEIGHT);
        assert_eq!(spu.regions[1].text, "Main");
        assert_eq!(spu.regions[1].font_color, 0x00FF_FF00);
        assert_eq!(spu.regions[1].planewidth, 960);

        let mut dec_skip = AribSubDecoder::open(
            VLC_CODEC_ARIB_A,
            &AribSubConfig {
                ignore_ruby: true,
                ..Default::default()
            },
        )
        .unwrap();
        let spu_filtered = dec_skip.decode(Some(&frame)).unwrap().expect("expected subpicture");
        assert_eq!(spu_filtered.regions.len(), 1);
        assert_eq!(spu_filtered.regions[0].text, "Main");
    }

    #[test]
    fn test_ephemeral_subpicture_position_adjustment_and_logging() {
        #[derive(Default)]
        struct AdjBackend {
            inst: AribInstanceState,
            data: Vec<u8>,
            regions: Vec<AribBufRegion>,
        }
        impl AribB24Backend for AdjBackend {
            fn instance_state_mut(&mut self) -> &mut AribInstanceState {
                &mut self.inst
            }
            fn instance_state(&self) -> &AribInstanceState {
                &self.inst
            }
            fn parse_pes(&mut self, data: &[u8]) {
                self.data = data.to_vec();
            }
            fn parser_get_data(&self) -> Option<&[u8]> {
                (!self.data.is_empty()).then_some(self.data.as_slice())
            }
            fn initialize_decoder_a_profile(&mut self) {}
            fn initialize_decoder_c_profile(&mut self) {}
            fn decode_buffer(&mut self, _data: &[u8], subtitle_out: &mut Vec<u8>) -> usize {
                subtitle_out.extend_from_slice(b"OK");
                self.regions = vec![AribBufRegion {
                    text: "OK".to_owned(),
                    horadj: 12,
                    veradj: -8,
                    fontheight: 36,
                    ..Default::default()
                }];
                2
            }
            fn decoder_get_time_us(&self) -> i64 {
                0
            }
            fn decoder_get_regions(&self) -> &[AribBufRegion] {
                &self.regions
            }
            fn finalize_decoder(&mut self) {
                self.regions.clear();
            }
        }

        let mut frame = VlcFrame::new(vec![0x4F, 0x4B]);
        frame.pts = 250_000;

        let mut dec_normal = AribSubDecoder::open_with_backend(
            VLC_CODEC_ARIB_C,
            &AribSubConfig {
                use_coretext: false,
                ..Default::default()
            },
            AdjBackend::default(),
        )
        .unwrap();
        let spu_normal = dec_normal.decode(Some(&frame)).unwrap().unwrap();
        assert_eq!(spu_normal.stop, VLC_TICK_INVALID);
        assert!(spu_normal.ephemeral);
        assert_eq!(spu_normal.regions[0].charleft_adj, 12);
        assert_eq!(spu_normal.regions[0].charbottom_adj, -8);

        let mut dec_ct = AribSubDecoder::open_with_backend(
            VLC_CODEC_ARIB_C,
            &AribSubConfig {
                use_coretext: true,
                ..Default::default()
            },
            AdjBackend::default(),
        )
        .unwrap();
        dec_ct.messages_callback_handler("test log");
        let spu_ct = dec_ct.decode(Some(&frame)).unwrap().unwrap();
        assert_eq!(spu_ct.regions[0].charleft_adj, 0);
        assert_eq!(spu_ct.regions[0].charbottom_adj, 0);
        assert_eq!(dec_ct.backend.instance_state().messages, vec!["test log"]);
        assert_eq!(format_hex_dump(&[0x0a, 0xff]), "0a ff ");
        dec_ct.close();
    }
}
