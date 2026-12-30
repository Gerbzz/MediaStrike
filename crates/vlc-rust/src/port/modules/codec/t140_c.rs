//! Pure-Rust port of `videolan/vlc` `modules/codec/t140.c` — trivial T.140 text encoder.
//!
//! Upstream provenance:
//! - Source: `modules/codec/t140.c`
//! - Copyright © 2007 Rémi Denis-Courmont
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use crate::prelude::*;

/// Module description matching `set_description( N_("T.140 text encoder") )`.
pub const MODULE_DESCRIPTION: &str = "T.140 text encoder";

/// Module capability matching `set_capability( "spu encoder", 100 )`.
pub const MODULE_CAPABILITY: &str = "spu encoder";

/// Module capability priority score.
pub const MODULE_SCORE: i32 = 100;

/// Subtitle text codec FourCC (`VLC_CODEC_SUBT` = `'s','u','b','t'`).
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");

/// ITU-T T.140 real-time text codec FourCC (`VLC_CODEC_ITU_T140` = `'t','1','4','0'`).
pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");

/// Subtitle-specific output format fields (`es_format_t::subs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubtitleFormat {
    /// Character encoding name (`psz_encoding`), e.g. `"UTF-8"` or `"utf8"`.
    pub encoding: Option<String>,
}

/// Encoder output elementary-stream format descriptor (`encoder_t::fmt_out`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderOutputFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub subs: SubtitleFormat,
}

impl Default for EncoderOutputFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VLC_CODEC_ITU_T140,
            subs: SubtitleFormat::default(),
        }
    }
}

/// A single styled/plain text segment within a subpicture region (`text_segment_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextSegment {
    pub text: Option<String>,
}

impl TextSegment {
    /// Creates a segment containing UTF-8 text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
        }
    }

    /// Creates a segment with no text payload (`psz_text == NULL`).
    pub fn empty() -> Self {
        Self { text: None }
    }
}

/// A region inside a [`Subpicture`] (`subpicture_region_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubpictureRegion {
    /// Whether this region carries text (`subpicture_region_IsText`).
    pub is_text: bool,
    /// Ordered list of text segments (`p_text` linked list).
    /// `None` (or empty) corresponds to `p_region->p_text == NULL`.
    pub segments: Option<Vec<TextSegment>>,
}

impl SubpictureRegion {
    /// Constructs a text region from a list of segments.
    pub fn from_segments(segments: Vec<TextSegment>) -> Self {
        Self {
            is_text: true,
            segments: if segments.is_empty() {
                None
            } else {
                Some(segments)
            },
        }
    }

    /// Constructs a text region containing a single UTF-8 string segment.
    pub fn from_str(text: impl Into<String>) -> Self {
        Self::from_segments(vec![TextSegment::new(text)])
    }

    /// Constructs a non-text (e.g. graphic/bitmap) region, ignored by the T.140 encoder.
    pub fn non_text() -> Self {
        Self {
            is_text: false,
            segments: None,
        }
    }

    /// Returns `true` if this is a text region (`subpicture_region_IsText`).
    pub fn is_text(&self) -> bool {
        self.is_text
    }
}

/// Subpicture input passed to the SPU encoder (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
        }
    }
}

/// Trivial ITU-T T.140 text encoder ported from `modules/codec/t140.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct T140Encoder {
    fmt_out: EncoderOutputFormat,
}

impl T140Encoder {
    /// Opens and validates a T.140 text encoder (`Open` in `t140.c`).
    ///
    /// - `VLC_CODEC_SUBT`: accepted when `subs.encoding` is `None` or matches `"utf8"` / `"UTF-8"`
    ///   (ASCII case-insensitive); any other encoding returns `VlcError::Unsupported`.
    /// - `VLC_CODEC_ITU_T140`: accepted directly.
    /// - Any other codec: rejected unless `force` is `true`, in which case `fmt_out.codec` is
    ///   rewritten to `VLC_CODEC_ITU_T140`.
    pub fn open(mut fmt_out: EncoderOutputFormat, force: bool) -> VlcResult<Self> {
        if fmt_out.codec == VLC_CODEC_SUBT {
            if let Some(enc) = fmt_out.subs.encoding.as_deref() {
                if !enc.eq_ignore_ascii_case("utf8") && !enc.eq_ignore_ascii_case("UTF-8") {
                    return Err(VlcError::Unsupported(
                        "Only UTF-8 encoding supported".to_owned(),
                    ));
                }
            }
        } else if fmt_out.codec != VLC_CODEC_ITU_T140 {
            if !force {
                return Err(VlcError::Generic(format!(
                    "unsupported output codec: {}",
                    fmt_out.codec
                )));
            }
            fmt_out.codec = VLC_CODEC_ITU_T140;
        }

        Ok(Self { fmt_out })
    }

    /// Returns the configured output format (`fmt_out`).
    pub fn fmt_out(&self) -> &EncoderOutputFormat {
        &self.fmt_out
    }

    /// Encodes a subpicture into a UTF-8 T.140 [`VlcFrame`] (`Encode` in `t140.c`).
    pub fn encode(&mut self, spu: Option<&Subpicture>) -> Option<VlcFrame> {
        encode_subpicture(spu)
    }
}

/// Stateless T.140 subpicture encoding routine (`Encode` in `t140.c`).
///
/// Emits one `\n`-separated line per text region by concatenating each region's UTF-8 text
/// segments, sets `pts = dts = spu.start`, and sets `length = spu.stop - spu.start` when
/// `!spu.ephemer && spu.stop != VLC_TICK_INVALID && spu.stop > spu.start`.
pub fn encode_subpicture(spu: Option<&Subpicture>) -> Option<VlcFrame> {
    let spu = spu?;

    let mut total_len: usize = 0;
    let mut lines: usize = 0;

    // First pass: measure exact UTF-8 byte length across text regions (one line per region).
    for region in &spu.regions {
        let Some(segments) = region.segments.as_deref() else {
            continue;
        };
        if !region.is_text() || segments.is_empty() {
            continue;
        }
        if lines > 0 {
            total_len = total_len.saturating_add(1);
        }
        lines += 1;
        for segment in segments {
            if let Some(text) = segment.text.as_deref() {
                total_len = total_len.saturating_add(text.len());
            }
        }
    }

    if lines == 0 {
        return None;
    }

    // Second pass: copy segments into the output buffer (capacity matches `len + 1` in C).
    let mut data = Vec::with_capacity(total_len.saturating_add(1));
    let mut written_lines: usize = 0;

    for region in &spu.regions {
        let Some(segments) = region.segments.as_deref() else {
            continue;
        };
        if !region.is_text() || segments.is_empty() {
            continue;
        }
        if written_lines > 0 {
            data.push(b'\n');
        }
        written_lines += 1;
        for segment in segments {
            if let Some(text) = segment.text.as_deref() {
                data.extend_from_slice(text.as_bytes());
            }
        }
    }

    let mut frame = VlcFrame::new(data);
    frame.pts = spu.start;
    frame.dts = spu.start;
    if !spu.ephemer && spu.stop != VLC_TICK_INVALID && spu.stop > spu.start {
        frame.length = spu.stop - spu.start;
    }

    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_codec_encoding_and_force() {
        let subt_utf8 = EncoderOutputFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SUBT,
            subs: SubtitleFormat {
                encoding: Some("utf-8".to_owned()),
            },
        };
        let enc = T140Encoder::open(subt_utf8, false).expect("UTF-8 SUBT should open");
        assert_eq!(enc.fmt_out().codec, VLC_CODEC_SUBT);

        let subt_latin1 = EncoderOutputFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SUBT,
            subs: SubtitleFormat {
                encoding: Some("ISO-8859-1".to_owned()),
            },
        };
        assert!(matches!(
            T140Encoder::open(subt_latin1, false),
            Err(VlcError::Unsupported(_))
        ));

        let other = EncoderOutputFormat {
            category: EsCategory::Spu,
            codec: VlcFourcc::from_bytes(*b"tx3g"),
            subs: SubtitleFormat::default(),
        };
        assert!(T140Encoder::open(other.clone(), false).is_err());

        let forced = T140Encoder::open(other, true).expect("force=true should coerce to t140");
        assert_eq!(forced.fmt_out().codec, VLC_CODEC_ITU_T140);
    }

    #[test]
    fn encode_joins_text_regions_and_skips_non_text() {
        let fmt = EncoderOutputFormat::default();
        let mut enc = T140Encoder::open(fmt, false).expect("t140 open should succeed");

        let spu = Subpicture {
            regions: vec![
                SubpictureRegion::non_text(),
                SubpictureRegion::from_segments(vec![
                    TextSegment::new("Hello, "),
                    TextSegment::empty(),
                    TextSegment::new("T.140!"),
                ]),
                SubpictureRegion::from_str("Second line"),
            ],
            start: vlc_tick_from_ms(1_500),
            stop: vlc_tick_from_ms(4_000),
            ephemer: false,
        };

        let frame = enc.encode(Some(&spu)).expect("should produce a frame");
        assert_eq!(frame.data, b"Hello, T.140!\nSecond line");
        assert_eq!(frame.pts, vlc_tick_from_ms(1_500));
        assert_eq!(frame.dts, vlc_tick_from_ms(1_500));
        assert_eq!(frame.length, vlc_tick_from_ms(2_500));
    }

    #[test]
    fn encode_returns_none_for_missing_or_empty_spu_and_respects_ephemer() {
        assert!(encode_subpicture(None).is_none());

        let non_text_only = Subpicture {
            regions: vec![SubpictureRegion::non_text()],
            start: vlc_tick_from_sec(1),
            stop: vlc_tick_from_sec(2),
            ephemer: false,
        };
        assert!(encode_subpicture(Some(&non_text_only)).is_none());

        let ephemer_spu = Subpicture {
            regions: vec![SubpictureRegion::from_str("Live caption")],
            start: vlc_tick_from_sec(10),
            stop: vlc_tick_from_sec(15),
            ephemer: true,
        };
        let frame = encode_subpicture(Some(&ephemer_spu)).expect("ephemer SPU still emits text");
        assert_eq!(frame.data, b"Live caption");
        assert_eq!(frame.pts, vlc_tick_from_sec(10));
        assert_eq!(frame.dts, vlc_tick_from_sec(10));
        assert_eq!(frame.length, 0);
    }
}
