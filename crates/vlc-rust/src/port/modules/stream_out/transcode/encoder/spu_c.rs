//! Pure-Rust port of `videolan/vlc` (`modules/stream_out/transcode/encoder/spu.c`).
//!
//! Upstream provenance:
//! - Original file: `modules/stream_out/transcode/encoder/spu.c` (transcoding SPU encoder)
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN; 2018 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// VLC module capability string requested by `transcode_encoder_spu_open`.
pub const SPU_ENCODER_CAPABILITY: &str = "spu encoder";

/// Configuration chain entry (`config_chain_t` key/value pair).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: VlcValue,
}

impl ConfigChainEntry {
    pub fn new(name: impl Into<String>, value: VlcValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t` subset needed by SPU transcoding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub language: Option<String>,
}

impl EsFormat {
    pub fn new(i_cat: EsCategory, i_codec: VlcFourcc) -> Self {
        Self {
            i_cat,
            i_codec,
            language: None,
        }
    }
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

/// SPU-specific geometry configuration (`transcode_encoder_config_t::spu`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SpuConfig {
    /// Render width in pixels.
    pub i_width: u32,
    /// Render height in pixels.
    pub i_height: u32,
}

/// Transcode encoder configuration (`transcode_encoder_config_t` for SPU).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscodeEncoderConfig {
    /// Target codec fourcc (`0` if passthrough / no transcode).
    pub i_codec: VlcFourcc,
    /// Requested encoder module name (`psz_name`), or `None` for any matching module.
    pub name: Option<String>,
    /// Optional target language (`psz_lang`).
    pub lang: Option<String>,
    /// Module configuration chain (`p_config_chain`).
    pub config_chain: Vec<ConfigChainEntry>,
    /// SPU render dimensions.
    pub spu: SpuConfig,
}

/// Subpicture unit passed to the SPU encoder (`subpicture_t` core fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub ephemer: bool,
    pub fade: bool,
    pub data: Vec<u8>,
}

impl Subpicture {
    pub fn new(start: VlcTick, stop: VlcTick, data: Vec<u8>) -> Self {
        Self {
            start,
            stop,
            original_picture_width: 0,
            original_picture_height: 0,
            ephemer: false,
            fade: false,
            data,
        }
    }
}

impl Default for Subpicture {
    fn default() -> Self {
        Self::new(VLC_TICK_INVALID, VLC_TICK_INVALID, Vec::new())
    }
}

/// Encoder operations vtable (`struct vlc_encoder_operations` for SPU).
pub trait SpuEncoderOps: Send + Sync {
    /// Encode a single subpicture into an output elementary stream frame (`encode_sub`).
    fn encode_sub(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &EsFormat,
        spu: &Subpicture,
    ) -> VlcResult<Option<VlcFrame>>;

    /// Optional teardown hook (`close`).
    fn close(&mut self) {}
}

/// VLC encoder instance (`encoder_t`).
pub struct Encoder {
    pub module_name: Option<String>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub cfg: Vec<ConfigChainEntry>,
    pub ops: Option<Box<dyn SpuEncoderOps>>,
}

impl Encoder {
    pub fn new(fmt_in: EsFormat, fmt_out: EsFormat) -> Self {
        Self {
            module_name: None,
            fmt_in,
            fmt_out,
            cfg: Vec::new(),
            ops: None,
        }
    }
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new(
            EsFormat::new(EsCategory::Spu, VlcFourcc::default()),
            EsFormat::new(EsCategory::Spu, VlcFourcc::default()),
        )
    }
}

impl fmt::Debug for Encoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Encoder")
            .field("module_name", &self.module_name)
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("cfg", &self.cfg)
            .field("has_ops", &self.ops.is_some())
            .finish()
    }
}

/// Transcode encoder wrapper (`struct transcode_encoder_t`).
#[derive(Debug, Default)]
pub struct TranscodeEncoder {
    pub encoder: Encoder,
    pub abort: bool,
    pub threaded: bool,
}

impl TranscodeEncoder {
    pub fn new(encoder: Encoder) -> Self {
        Self {
            encoder,
            abort: false,
            threaded: false,
        }
    }

    /// Returns `true` when an encoder module and its operations table are bound.
    pub fn is_opened(&self) -> bool {
        self.encoder.module_name.is_some() && self.encoder.ops.is_some()
    }

    /// Closes the active encoder ops and detaches the module.
    pub fn close(&mut self) {
        if let Some(mut ops) = self.encoder.ops.take() {
            ops.close();
        }
        self.encoder.module_name = None;
    }
}

/// Callback type used to instantiate an SPU encoder module (`module_need` probe).
pub type SpuModuleOpenFn = fn(&mut Encoder) -> VlcResult<Box<dyn SpuEncoderOps>>;

/// Registered SPU encoder module descriptor for `module_need` resolution.
#[derive(Clone)]
pub struct SpuModuleEntry {
    pub name: String,
    pub capability: String,
    pub score: i32,
    pub supported_codecs: Vec<VlcFourcc>,
    pub open: SpuModuleOpenFn,
}

impl fmt::Debug for SpuModuleEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpuModuleEntry")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("supported_codecs", &self.supported_codecs)
            .finish()
    }
}

/// In-memory module bank mirroring VLC's `module_need(..., "spu encoder", name, strict)`.
#[derive(Debug, Default, Clone)]
pub struct SpuModuleRegistry {
    entries: Vec<SpuModuleEntry>,
}

impl SpuModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entry: SpuModuleEntry) {
        self.entries.push(entry);
    }

    /// Resolves and opens the highest-priority matching module, replicating `module_need`.
    pub fn module_need(
        &self,
        encoder: &mut Encoder,
        capability: &str,
        name: Option<&str>,
        strict: bool,
    ) -> bool {
        let requested_name = name.filter(|n| !n.is_empty() && *n != "any");

        let mut candidates: Vec<&SpuModuleEntry> = self
            .entries
            .iter()
            .filter(|entry| entry.capability == capability)
            .filter(|entry| match requested_name {
                Some(req) if strict => entry.name == req,
                _ => true,
            })
            .collect();

        candidates.sort_by(|a, b| {
            let a_exact = requested_name.is_some_and(|req| a.name == req);
            let b_exact = requested_name.is_some_and(|req| b.name == req);
            b_exact.cmp(&a_exact).then_with(|| b.score.cmp(&a.score))
        });

        for entry in candidates {
            if !entry.supported_codecs.is_empty()
                && !entry.supported_codecs.contains(&encoder.fmt_out.i_codec)
            {
                continue;
            }

            if let Ok(ops) = (entry.open)(encoder) {
                encoder.ops = Some(ops);
                encoder.module_name = Some(entry.name.clone());
                return true;
            }
        }

        encoder.ops = None;
        encoder.module_name = None;
        false
    }
}

/// Opens a transcoding SPU encoder module (`transcode_encoder_spu_open`).
///
/// Copies `cfg.config_chain` into `enc.encoder.cfg`, clears `enc.encoder.ops`,
/// sets `enc.encoder.fmt_out.i_codec = cfg.i_codec`, and probes `registry` with
/// capability `"spu encoder"` and `strict = true`.
pub fn transcode_encoder_spu_open(
    enc: &mut TranscodeEncoder,
    cfg: &TranscodeEncoderConfig,
    registry: &SpuModuleRegistry,
) -> VlcResult<()> {
    enc.encoder.cfg = cfg.config_chain.clone();
    enc.encoder.ops = None;
    enc.encoder.module_name = None;
    enc.encoder.fmt_out.i_codec = cfg.i_codec;

    let loaded = registry.module_need(
        &mut enc.encoder,
        SPU_ENCODER_CAPABILITY,
        cfg.name.as_deref(),
        true,
    );

    assert!(
        enc.encoder.module_name.is_none() || enc.encoder.ops.is_some(),
        "loaded SPU encoder module must provide valid encoder ops"
    );

    if loaded && enc.encoder.module_name.is_some() {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "failed to open spu encoder {:?} for codec {}",
            cfg.name, cfg.i_codec
        )))
    }
}

/// Invokes the underlying `encode_sub` operation (`vlc_encoder_EncodeSub`).
pub fn vlc_encoder_encode_sub(
    encoder: &mut Encoder,
    spu: &Subpicture,
) -> VlcResult<Option<VlcFrame>> {
    if encoder.fmt_in.i_cat != EsCategory::Spu {
        return Err(VlcError::InvalidArg(format!(
            "vlc_encoder_encode_sub requires SPU_ES, got {:?}",
            encoder.fmt_in.i_cat
        )));
    }

    let fmt_in = &encoder.fmt_in;
    let fmt_out = &encoder.fmt_out;
    let ops = encoder
        .ops
        .as_mut()
        .ok_or_else(|| VlcError::Generic("spu encoder has no active ops".to_string()))?;

    ops.encode_sub(fmt_in, fmt_out, spu)
}

/// Encodes a subpicture frame using an opened transcoding SPU encoder (`transcode_encoder_spu_encode`).
pub fn transcode_encoder_spu_encode(
    enc: &mut TranscodeEncoder,
    spu: &Subpicture,
) -> VlcResult<Option<VlcFrame>> {
    vlc_encoder_encode_sub(&mut enc.encoder, spu)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestSubEncoder {
        prefix: Vec<u8>,
        closed: bool,
    }

    impl SpuEncoderOps for TestSubEncoder {
        fn encode_sub(
            &mut self,
            _fmt_in: &EsFormat,
            fmt_out: &EsFormat,
            spu: &Subpicture,
        ) -> VlcResult<Option<VlcFrame>> {
            let mut payload = self.prefix.clone();
            payload.extend_from_slice(&fmt_out.i_codec.to_bytes());
            payload.extend_from_slice(&spu.data);

            let mut frame = VlcFrame::new(payload);
            frame.pts = spu.start;
            frame.dts = spu.start;
            frame.length = if spu.stop > spu.start {
                spu.stop - spu.start
            } else {
                0
            };
            Ok(Some(frame))
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    fn open_dvbsub(enc: &mut Encoder) -> VlcResult<Box<dyn SpuEncoderOps>> {
        let tag = enc
            .cfg
            .iter()
            .find(|c| c.name == "tag")
            .and_then(|c| match &c.value {
                VlcValue::String(s) => Some(s.as_bytes().to_vec()),
                _ => None,
            })
            .unwrap_or_else(|| b"DVB:".to_vec());

        Ok(Box::new(TestSubEncoder {
            prefix: tag,
            closed: false,
        }))
    }

    fn sample_registry() -> SpuModuleRegistry {
        let mut reg = SpuModuleRegistry::new();
        reg.register(SpuModuleEntry {
            name: "dvbsub".to_string(),
            capability: SPU_ENCODER_CAPABILITY.to_string(),
            score: 100,
            supported_codecs: vec![VlcFourcc::from_bytes(*b"dvbs")],
            open: open_dvbsub,
        });
        reg.register(SpuModuleEntry {
            name: "svcdsub".to_string(),
            capability: SPU_ENCODER_CAPABILITY.to_string(),
            score: 50,
            supported_codecs: vec![VlcFourcc::from_bytes(*b"ogt ")],
            open: open_dvbsub,
        });
        reg
    }

    #[test]
    fn open_and_encode_spu_propagates_config_codec_and_timing() {
        let registry = sample_registry();
        let codec = VlcFourcc::from_bytes(*b"dvbs");
        let cfg = TranscodeEncoderConfig {
            i_codec: codec,
            name: Some("dvbsub".to_string()),
            lang: Some("eng".to_string()),
            config_chain: vec![ConfigChainEntry::new(
                "tag",
                VlcValue::String("ENC:".to_string()),
            )],
            spu: SpuConfig {
                i_width: 720,
                i_height: 576,
            },
        };

        let mut enc = TranscodeEncoder::new(Encoder::new(
            EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")),
            EsFormat::new(EsCategory::Spu, VlcFourcc::default()),
        ));

        transcode_encoder_spu_open(&mut enc, &cfg, &registry).expect("open should succeed");
        assert!(enc.is_opened());
        assert_eq!(enc.encoder.module_name.as_deref(), Some("dvbsub"));
        assert_eq!(enc.encoder.fmt_out.i_codec, codec);
        assert_eq!(enc.encoder.cfg.len(), 1);

        let spu = Subpicture::new(
            vlc_tick_from_sec(1),
            vlc_tick_from_sec(3),
            b"hello".to_vec(),
        );
        let frame = transcode_encoder_spu_encode(&mut enc, &spu)
            .expect("encode should succeed")
            .expect("should produce a frame");

        assert_eq!(frame.data, b"ENC:dvbshello");
        assert_eq!(frame.pts, vlc_tick_from_sec(1));
        assert_eq!(frame.length, vlc_tick_from_sec(2));

        enc.close();
        assert!(!enc.is_opened());
    }

    #[test]
    fn open_uses_strict_module_matching_and_clears_stale_ops() {
        let registry = sample_registry();
        let mut enc = TranscodeEncoder::default();

        // First open succeeds with "dvbsub".
        let ok_cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            name: Some("dvbsub".to_string()),
            ..Default::default()
        };
        transcode_encoder_spu_open(&mut enc, &ok_cfg, &registry).unwrap();
        assert!(enc.is_opened());

        // Strict lookup for unknown module must fail and clear prior ops/module.
        let missing_cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            name: Some("nonexistent".to_string()),
            ..Default::default()
        };
        let err = transcode_encoder_spu_open(&mut enc, &missing_cfg, &registry).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!enc.is_opened());
        assert!(enc.encoder.ops.is_none());
        assert!(enc.encoder.module_name.is_none());
    }

    #[test]
    fn encode_rejects_non_spu_input_and_unopened_encoder() {
        let registry = sample_registry();
        let mut enc = TranscodeEncoder::default();
        let spu = Subpicture::default();

        // Unopened encoder fails cleanly.
        assert!(transcode_encoder_spu_encode(&mut enc, &spu).is_err());

        // Wrong ES category fails cleanly even when opened.
        let cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            name: None,
            ..Default::default()
        };
        transcode_encoder_spu_open(&mut enc, &cfg, &registry).unwrap();
        enc.encoder.fmt_in.i_cat = EsCategory::Video;

        let err = transcode_encoder_spu_encode(&mut enc, &spu).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
