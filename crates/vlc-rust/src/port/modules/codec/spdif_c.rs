//! Pure-Rust port of `videolan/vlc` `modules/codec/spdif.c` (S/PDIF pass-through decoder).
//!
//! Upstream source: `modules/codec/spdif.c` (~88 LOC)
//! Copyright (C) 2016 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Module description matching `set_description(N_("S/PDIF pass-through decoder"))`.
pub const MODULE_DESCRIPTION: &str = "S/PDIF pass-through decoder";
/// Module capability matching `set_capability("audio decoder", 120)`.
pub const MODULE_CAPABILITY: &str = "audio decoder";
/// Module priority score matching `set_capability("audio decoder", 120)`.
pub const MODULE_SCORE: i32 = 120;
/// Module subcategory identifier matching `SUBCAT_INPUT_ACODEC`.
pub const MODULE_SUBCATEGORY: &str = "input/acodec";

// Audio codec FourCCs from `include/vlc_fourcc.h` and `include/vlc_aout.h`.
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");

/// Decoder block return codes mirroring `VLCDEC_*` in `include/vlc_codec.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DecodeStatus {
    /// `VLCDEC_SUCCESS`: `pf_decode` can be called again.
    Success = 0,
    /// `VLCDEC_ECRITICAL`: critical error, stop calling `pf_decode`.
    Critical = -1,
    /// `VLCDEC_RELOAD`: request decoder module reload.
    Reload = -100,
}

/// Audio channel representation mirroring `audio_channel_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream format description mirroring `audio_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Elementary stream format description mirroring `es_format_t` fields used by `spdif.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_profile: i32,
    pub audio: AudioFormat,
}

/// Support classification for a codec in the S/PDIF pass-through decoder.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpdifCodecPolicy {
    /// `VLC_CODEC_MPGA`, `VLC_CODEC_MP2`, `VLC_CODEC_MP3`: disabled unless `obj.force` is true.
    ForceOnly,
    /// `A52`, `EAC3`, `MLP`, `TRUEHD`, `DTS`, `SPDIFL`, `SPDIFB`: enabled by default.
    EnabledByDefault,
    /// Any other codec: rejected (`VLC_EGENERIC`).
    Unsupported,
}

/// Classifies how `OpenDecoder` handles the given `fmt_in->i_codec`.
pub const fn spdif_codec_policy(codec: VlcFourcc) -> SpdifCodecPolicy {
    if codec.0 == VLC_CODEC_MPGA.0 || codec.0 == VLC_CODEC_MP2.0 || codec.0 == VLC_CODEC_MP3.0 {
        SpdifCodecPolicy::ForceOnly
    } else if codec.0 == VLC_CODEC_A52.0
        || codec.0 == VLC_CODEC_EAC3.0
        || codec.0 == VLC_CODEC_MLP.0
        || codec.0 == VLC_CODEC_TRUEHD.0
        || codec.0 == VLC_CODEC_DTS.0
        || codec.0 == VLC_CODEC_SPDIFL.0
        || codec.0 == VLC_CODEC_SPDIFB.0
    {
        SpdifCodecPolicy::EnabledByDefault
    } else {
        SpdifCodecPolicy::Unsupported
    }
}

/// Returns `true` if `OpenDecoder` accepts `codec` under the given `force` flag.
pub const fn is_spdif_codec_accepted(codec: VlcFourcc, force: bool) -> bool {
    match spdif_codec_policy(codec) {
        SpdifCodecPolicy::ForceOnly => force,
        SpdifCodecPolicy::EnabledByDefault => true,
        SpdifCodecPolicy::Unsupported => false,
    }
}

/// Owner callbacks invoked by `OpenDecoder` (`decoder_UpdateAudioFormat`)
/// and `DecodeBlock` (`decoder_QueueAudio`).
pub trait DecoderOwnerCallbacks {
    /// Mirrors `decoder_UpdateAudioFormat(p_dec)`. Returning `Err` aborts `OpenDecoder`.
    fn update_audio_format(&mut self, fmt_out: &EsFormat) -> VlcResult<()>;

    /// Mirrors `decoder_QueueAudio(p_dec, p_block)`.
    fn queue_audio(&mut self, frame: VlcFrame);
}

/// Simple in-memory owner sink for queued S/PDIF pass-through frames.
#[derive(Debug, Default)]
pub struct DefaultSpdifOwner {
    pub negotiated_format: Option<EsFormat>,
    pub queued_frames: Vec<VlcFrame>,
    pub fail_format_update: bool,
}

impl DecoderOwnerCallbacks for DefaultSpdifOwner {
    fn update_audio_format(&mut self, fmt_out: &EsFormat) -> VlcResult<()> {
        if self.fail_format_update {
            return Err(VlcError::Generic(
                "decoder_UpdateAudioFormat failed".to_owned(),
            ));
        }
        self.negotiated_format = Some(*fmt_out);
        Ok(())
    }

    fn queue_audio(&mut self, frame: VlcFrame) {
        self.queued_frames.push(frame);
    }
}

/// Opened S/PDIF pass-through decoder instance (`decoder_t` state from `OpenDecoder`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpdifDecoder {
    pub fmt_out: EsFormat,
    has_flush: bool,
}

impl SpdifDecoder {
    /// Opens the S/PDIF pass-through decoder (`OpenDecoder` in `modules/codec/spdif.c`).
    ///
    /// Checks `fmt_in.i_codec` (with `force` required for MPEG audio `MPGA`/`MP2`/`MP3`),
    /// populates `fmt_out` from `fmt_in`, sets `fmt_out.audio.i_format = fmt_out.i_codec`,
    /// calls `decoder_UpdateAudioFormat`, and wires `DecodeBlock` with `pf_flush = NULL`.
    pub fn open(
        fmt_in: &EsFormat,
        force: bool,
        owner: &mut dyn DecoderOwnerCallbacks,
    ) -> VlcResult<Self> {
        if !is_spdif_codec_accepted(fmt_in.i_codec, force) {
            return Err(VlcError::Generic(format!(
                "unsupported S/PDIF pass-through codec: {}",
                fmt_in.i_codec
            )));
        }

        // Set output properties
        let mut fmt_out = EsFormat {
            i_cat: EsCategory::Audio,
            i_codec: fmt_in.i_codec,
            i_profile: fmt_in.i_profile,
            audio: fmt_in.audio,
        };
        fmt_out.audio.i_format = fmt_out.i_codec;

        owner
            .update_audio_format(&fmt_out)
            .map_err(|_| VlcError::Generic("decoder_UpdateAudioFormat failed".to_owned()))?;

        Ok(Self {
            fmt_out,
            has_flush: false,
        })
    }

    /// Passes a compressed audio block directly to audio output (`DecodeBlock`).
    ///
    /// When `block` is `None` (drain request), nothing is queued and
    /// `DecodeStatus::Success` (`VLCDEC_SUCCESS`) is still returned.
    pub fn decode_block(
        &self,
        block: Option<VlcFrame>,
        owner: &mut dyn DecoderOwnerCallbacks,
    ) -> DecodeStatus {
        if let Some(frame) = block {
            owner.queue_audio(frame);
        }
        DecodeStatus::Success
    }

    /// Mirrors `p_dec->pf_flush = NULL;` in `OpenDecoder`.
    pub const fn has_flush(&self) -> bool {
        self.has_flush
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(codec: VlcFourcc) -> EsFormat {
        EsFormat {
            i_cat: EsCategory::Audio,
            i_codec: codec,
            i_profile: 2,
            audio: AudioFormat {
                i_format: VlcFourcc::default(),
                i_rate: 48_000,
                i_physical_channels: 0x003f,
                i_chan_mode: 0,
                channel_type: AudioChannelType::Bitmap,
                i_bytes_per_frame: 1536,
                i_frame_length: 1536,
                i_bitspersample: 16,
                i_blockalign: 4,
                i_channels: 6,
            },
        }
    }

    #[test]
    fn opens_default_enabled_spdif_codecs_and_sets_output_format() {
        let default_codecs = [
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_MLP,
            VLC_CODEC_TRUEHD,
            VLC_CODEC_DTS,
            VLC_CODEC_SPDIFL,
            VLC_CODEC_SPDIFB,
        ];

        for codec in default_codecs {
            let fmt_in = sample_format(codec);
            let mut owner = DefaultSpdifOwner::default();
            let dec = SpdifDecoder::open(&fmt_in, false, &mut owner)
                .expect("default S/PDIF codec should open without force");

            assert_eq!(dec.fmt_out.i_codec, codec);
            assert_eq!(dec.fmt_out.audio.i_format, codec);
            assert_eq!(dec.fmt_out.i_profile, fmt_in.i_profile);
            assert_eq!(dec.fmt_out.audio.i_rate, 48_000);
            assert_eq!(dec.fmt_out.audio.i_channels, 6);
            assert!(!dec.has_flush());
            assert_eq!(owner.negotiated_format, Some(dec.fmt_out));
        }
    }

    #[test]
    fn mpeg_audio_codecs_require_force_flag() {
        for codec in [VLC_CODEC_MPGA, VLC_CODEC_MP2, VLC_CODEC_MP3] {
            let fmt_in = sample_format(codec);
            let mut owner = DefaultSpdifOwner::default();

            let err = SpdifDecoder::open(&fmt_in, false, &mut owner)
                .expect_err("MPEG audio should be disabled by default");
            assert!(matches!(err, VlcError::Generic(_)));
            assert!(owner.negotiated_format.is_none());

            let dec = SpdifDecoder::open(&fmt_in, true, &mut owner)
                .expect("MPEG audio should open when force=true");
            assert_eq!(dec.fmt_out.i_codec, codec);
            assert_eq!(dec.fmt_out.audio.i_format, codec);
        }
    }

    #[test]
    fn rejects_unsupported_codec_and_format_update_failure() {
        let opus = VlcFourcc::from_bytes(*b"Opus");
        let mut owner = DefaultSpdifOwner::default();
        assert!(SpdifDecoder::open(&sample_format(opus), true, &mut owner).is_err());

        owner.fail_format_update = true;
        let err = SpdifDecoder::open(&sample_format(VLC_CODEC_A52), false, &mut owner)
            .expect_err("format update failure must return VLC_EGENERIC");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn decode_block_forwards_frames_and_handles_null_drain() {
        let fmt_in = sample_format(VLC_CODEC_EAC3);
        let mut owner = DefaultSpdifOwner::default();
        let dec = SpdifDecoder::open(&fmt_in, false, &mut owner).unwrap();

        assert_eq!(dec.decode_block(None, &mut owner), DecodeStatus::Success);
        assert!(owner.queued_frames.is_empty());

        let mut frame = VlcFrame::new(vec![0x0B, 0x77, 0x10, 0x20]);
        frame.pts = VLC_TICK_0 + vlc_tick_from_ms(32);
        frame.nb_samples = 1536;

        assert_eq!(
            dec.decode_block(Some(frame.clone()), &mut owner),
            DecodeStatus::Success
        );
        assert_eq!(owner.queued_frames, vec![frame]);
    }
}
