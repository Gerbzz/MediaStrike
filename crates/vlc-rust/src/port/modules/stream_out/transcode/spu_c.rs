//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/spu.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/stream_out/transcode/spu.c`
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the subtitle/SPU (Sub-Picture Unit) transcode stream-output
//! pipeline: decoder module initialization with SPU FIFO callbacks, optional
//! SPU encoder and downstream setup (or overlay passthrough when target codec
//! is `0`), master clock drift compensation, output video dimension probing,
//! subpicture rendering/update, and encoded block emission.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Decoder return status indicating success (`VLCDEC_SUCCESS`).
pub const VLCDEC_SUCCESS: i32 = 0;
/// Decoder return status indicating a critical failure (`VLCDEC_ECRITICAL`).
pub const VLCDEC_ECRITICAL: i32 = -1;
/// Decoder return status requesting module reload (`VLCDEC_RELOAD`).
pub const VLCDEC_RELOAD: i32 = -2;

/// Opaque downstream stream identifier returned by `pf_transcode_downstream_add`.
pub type DownstreamId = u64;

/// Video geometry & sample aspect ratio format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub video: VideoFormat,
    pub i_group: i32,
    pub i_id: i32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
}

/// Initializes an `EsFormat` (`es_format_Init`).
pub fn es_format_init(cat: EsCategory, codec: VlcFourcc) -> EsFormat {
    EsFormat {
        i_cat: cat,
        i_codec: codec,
        video: VideoFormat::default(),
        i_group: 0,
        i_id: 0,
        psz_language: None,
        psz_description: None,
    }
}

/// Releases heap-owned metadata fields of an `EsFormat` (`es_format_Clean`).
pub fn es_format_clean(fmt: &mut EsFormat) {
    fmt.psz_language = None;
    fmt.psz_description = None;
    *fmt = EsFormat::default();
}

/// Rendered region inside a [`Subpicture`] (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub alpha: u8,
    pub text: Option<String>,
}

/// Dynamic subpicture updater callback contract (`subpicture_updater_t`).
pub trait SubpictureUpdater: Send {
    /// Returns `true` if the existing rendered regions are still valid for
    /// the given source/destination video formats and timestamp.
    fn validate(
        &mut self,
        subpic: &Subpicture,
        has_src_changed: bool,
        fmt_src: &VideoFormat,
        has_dst_changed: bool,
        fmt_dst: &VideoFormat,
        ts: VlcTick,
    ) -> bool;

    /// Regenerates or updates `subpic` regions for the target video geometry.
    fn update(
        &mut self,
        subpic: &mut Subpicture,
        fmt_src: &VideoFormat,
        fmt_dst: &VideoFormat,
        ts: VlcTick,
    );
}

/// Sub-picture unit (`subpicture_t`).
pub struct Subpicture {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub i_original_picture_width: u32,
    pub i_original_picture_height: u32,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_absolute: bool,
    pub i_alpha: u8,
    pub regions: Vec<SubpictureRegion>,
    pub updater: Option<Box<dyn SubpictureUpdater>>,
    last_src: Option<VideoFormat>,
    last_dst: Option<VideoFormat>,
}

impl std::fmt::Debug for Subpicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Subpicture")
            .field("i_start", &self.i_start)
            .field("i_stop", &self.i_stop)
            .field("i_original_picture_width", &self.i_original_picture_width)
            .field("i_original_picture_height", &self.i_original_picture_height)
            .field("b_ephemer", &self.b_ephemer)
            .field("b_fade", &self.b_fade)
            .field("b_absolute", &self.b_absolute)
            .field("i_alpha", &self.i_alpha)
            .field("regions", &self.regions)
            .field("has_updater", &self.updater.is_some())
            .finish()
    }
}

/// Allocates a new `Subpicture` (`subpicture_New`).
pub fn subpicture_new(updater: Option<Box<dyn SubpictureUpdater>>) -> Subpicture {
    Subpicture {
        i_start: VLC_TICK_INVALID,
        i_stop: VLC_TICK_INVALID,
        i_original_picture_width: 0,
        i_original_picture_height: 0,
        b_ephemer: false,
        b_fade: false,
        b_absolute: false,
        i_alpha: 0xFF,
        regions: Vec::new(),
        updater,
        last_src: None,
        last_dst: None,
    }
}

/// Destroys a `Subpicture` (`subpicture_Delete`).
pub fn subpicture_delete(subpic: Subpicture) {
    drop(subpic);
}

/// Updates a `Subpicture` for target display geometry and timestamp (`subpicture_Update`).
pub fn subpicture_update(
    subpic: &mut Subpicture,
    fmt_src: &VideoFormat,
    fmt_dst: &VideoFormat,
    orig_width: u32,
    orig_height: u32,
    ts: VlcTick,
) {
    let mut updater = match subpic.updater.take() {
        Some(u) => u,
        None => {
            subpic.i_original_picture_width = orig_width;
            subpic.i_original_picture_height = orig_height;
            return;
        }
    };

    let has_src_changed = subpic.last_src.as_ref() != Some(fmt_src);
    let has_dst_changed = subpic.last_dst.as_ref() != Some(fmt_dst);

    let is_valid = updater.validate(
        subpic,
        has_src_changed,
        fmt_src,
        has_dst_changed,
        fmt_dst,
        ts,
    );

    if !is_valid
        || subpic.i_original_picture_width != orig_width
        || subpic.i_original_picture_height != orig_height
    {
        subpic.i_original_picture_width = orig_width;
        subpic.i_original_picture_height = orig_height;
        updater.update(subpic, fmt_src, fmt_dst, ts);
        subpic.last_src = Some(fmt_src.clone());
        subpic.last_dst = Some(fmt_dst.clone());
    }

    subpic.updater = Some(updater);
}

/// Thread-safe FIFO queue of decoded subpictures (`id->fifo.spu` + `id->fifo.lock`).
#[derive(Clone, Default)]
pub struct SpuFifo {
    queue: Arc<Mutex<VecDeque<Subpicture>>>,
}

impl SpuFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, subpic: Subpicture) {
        if let Ok(mut guard) = self.queue.lock() {
            guard.push_back(subpic);
        }
    }

    pub fn drain_all(&self) -> VecDeque<Subpicture> {
        match self.queue.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                std::mem::take(&mut *guard)
            }
        }
    }

    pub fn clear(&self) {
        let _ = self.drain_all();
    }

    pub fn len(&self) -> usize {
        self.queue.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Allocates a subpicture buffer for a decoder (`spu_new_buffer`).
pub fn spu_new_buffer(updater: Option<Box<dyn SubpictureUpdater>>) -> Subpicture {
    subpicture_new(updater)
}

/// Queues a decoded subpicture into the stream ID's SPU FIFO (`decoder_queue_sub`).
pub fn decoder_queue_sub(fifo: &SpuFifo, subpic: Subpicture) {
    fifo.push(subpic);
}

/// Atomically dequeues all pending subpictures from the FIFO (`transcode_dequeue_all_subs`).
pub fn transcode_dequeue_all_subs(fifo: &SpuFifo) -> VecDeque<Subpicture> {
    fifo.drain_all()
}

/// Decoder owner callbacks (`struct decoder_owner_callbacks` for SPU).
#[derive(Clone, Default)]
pub struct DecoderOwnerCallbacks {
    pub spu_fifo: Option<SpuFifo>,
}

impl DecoderOwnerCallbacks {
    pub fn buffer_new(&self, updater: Option<Box<dyn SubpictureUpdater>>) -> Subpicture {
        spu_new_buffer(updater)
    }

    pub fn queue(&self, subpic: Subpicture) {
        if let Some(fifo) = &self.spu_fifo {
            decoder_queue_sub(fifo, subpic);
        }
    }
}

/// SPU decoder module implementation (`decoder_t::p_module` + `pf_decode`).
pub trait SpuDecoderModule: Send {
    fn name(&self) -> &str;
    fn decode(
        &mut self,
        fmt_in: &EsFormat,
        block: Option<&VlcFrame>,
        cbs: &DecoderOwnerCallbacks,
    ) -> i32;
}

/// Factory closure for loading an SPU decoder module (`decoder_LoadModule`).
pub type DecoderModuleLoader =
    Box<dyn FnMut(&EsFormat, bool, bool) -> Option<Box<dyn SpuDecoderModule>> + Send>;

/// Subtitle decoder state (`decoder_t` + `struct decoder_owner`).
pub struct SpuDecoder {
    pub fmt_in: EsFormat,
    pub p_module: Option<Box<dyn SpuDecoderModule>>,
    pub cbs: DecoderOwnerCallbacks,
    pub owner_id_bound: bool,
    module_loader: Option<DecoderModuleLoader>,
}

impl SpuDecoder {
    pub fn new(fmt_in: EsFormat, module_loader: Option<DecoderModuleLoader>) -> Self {
        Self {
            fmt_in,
            p_module: None,
            cbs: DecoderOwnerCallbacks::default(),
            owner_id_bound: false,
            module_loader,
        }
    }

    /// Loads a matching decoder module (`decoder_LoadModule`).
    pub fn load_module(&mut self, use_packetizer: bool, is_sout: bool) -> bool {
        self.p_module = self
            .module_loader
            .as_mut()
            .and_then(|loader| loader(&self.fmt_in, use_packetizer, is_sout));
        self.p_module.is_some()
    }

    /// Unloads the active decoder module (`module_unneed`).
    pub fn unload_module(&mut self) {
        self.p_module = None;
    }

    /// Decodes an input block (`pf_decode`), queuing resulting subpictures via `cbs`.
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> i32 {
        match self.p_module.as_mut() {
            Some(module) => module.decode(&self.fmt_in, block, &self.cbs),
            None => VLCDEC_ECRITICAL,
        }
    }
}

/// SPU encoder configuration (`transcode_encoder_config_t` SPU slice).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranscodeEncoderConfig {
    /// Target codec FourCC (`VlcFourcc(0)` indicates overlay mode, not transcoding).
    pub i_codec: VlcFourcc,
    pub psz_name: Option<String>,
    pub psz_lang: Option<String>,
    pub spu_width: u32,
    pub spu_height: u32,
}

/// Backend implementation for an SPU transcode encoder (`encoder_t`).
pub trait SpuEncoderBackend: Send {
    fn open(&mut self, cfg: &TranscodeEncoderConfig, fmt_in: &EsFormat) -> VlcResult<EsFormat>;
    fn encode(&mut self, subpic: &Subpicture) -> Option<VlcFrame>;
}

/// Factory closure for creating an SPU encoder backend (`sout_EncoderCreate`).
pub type EncoderBackendFactory =
    Box<dyn FnMut(&TranscodeEncoderConfig) -> Option<Box<dyn SpuEncoderBackend>> + Send>;

/// Transcode encoder wrapper (`transcode_encoder_t`).
pub struct TranscodeEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub opened: bool,
    backend: Box<dyn SpuEncoderBackend>,
}

/// Creates a new `TranscodeEncoder` (`transcode_encoder_new`).
pub fn transcode_encoder_new(
    backend: Option<Box<dyn SpuEncoderBackend>>,
    fmt_in: &EsFormat,
) -> Option<TranscodeEncoder> {
    let backend = backend?;
    Some(TranscodeEncoder {
        fmt_in: fmt_in.clone(),
        fmt_out: es_format_init(EsCategory::Spu, VlcFourcc(0)),
        opened: false,
        backend,
    })
}

/// Opens the transcode encoder with the given config (`transcode_encoder_open`).
pub fn transcode_encoder_open(
    encoder: &mut TranscodeEncoder,
    cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    let fmt_out = encoder.backend.open(cfg, &encoder.fmt_in)?;
    encoder.fmt_out = fmt_out;
    encoder.opened = true;
    Ok(())
}

/// Returns the output elementary stream format (`transcode_encoder_format_out`).
pub fn transcode_encoder_format_out(encoder: &TranscodeEncoder) -> &EsFormat {
    &encoder.fmt_out
}

/// Encodes a subpicture into an output frame (`transcode_encoder_encode`).
pub fn transcode_encoder_encode(
    encoder: &mut TranscodeEncoder,
    subpic: &Subpicture,
) -> Option<VlcFrame> {
    if !encoder.opened {
        return None;
    }
    encoder.backend.encode(subpic)
}

/// Closes and destroys a `TranscodeEncoder` (`transcode_encoder_delete`).
pub fn transcode_encoder_delete(encoder: TranscodeEncoder) {
    drop(encoder);
}

/// Stream output instance context (`sout_stream_t`).
#[derive(Default)]
pub struct SoutStream {
    pub name: String,
    pub debug_logs: Vec<String>,
    pub error_logs: Vec<String>,
    pub encoder_factory: Option<EncoderBackendFactory>,
}

impl SoutStream {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            debug_logs: Vec::new(),
            error_logs: Vec::new(),
            encoder_factory: None,
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.error_logs.push(msg.into());
    }
}

/// Callback adding the transcoded stream to the downstream sout mux/chain.
pub type DownstreamAddFn = Box<
    dyn FnMut(&mut SoutStream, &EsFormat, &EsFormat, Option<&str>) -> Option<DownstreamId> + Send,
>;
/// Callback forwarding an overlay subpicture to the video transcode pipeline.
pub type SendSubpictureFn = Box<dyn FnMut(Subpicture) + Send>;
/// Callback querying output video dimensions `(width, height)`.
pub type GetOutputDimensionsFn = Box<dyn FnMut() -> VlcResult<(u32, u32)> + Send>;
/// Callback returning the master sync clock drift in VLC ticks.
pub type GetMasterDriftFn = Box<dyn FnMut() -> VlcTick + Send>;

/// Per-ES transcode stream state (`sout_stream_id_sys_t`).
pub struct SoutStreamIdSys {
    pub b_transcode: bool,
    pub downstream_id: Option<DownstreamId>,
    pub es_id: Option<String>,
    pub p_decoder: SpuDecoder,
    pub fifo: SpuFifo,
    pub p_enccfg: TranscodeEncoderConfig,
    pub encoder: Option<TranscodeEncoder>,
    pub pf_transcode_downstream_add: Option<DownstreamAddFn>,
    pub pf_send_subpicture: Option<SendSubpictureFn>,
    pub pf_get_output_dimensions: Option<GetOutputDimensionsFn>,
    pub pf_get_master_drift: Option<GetMasterDriftFn>,
}

impl SoutStreamIdSys {
    pub fn new(p_decoder: SpuDecoder, p_enccfg: TranscodeEncoderConfig) -> Self {
        Self {
            b_transcode: false,
            downstream_id: None,
            es_id: None,
            p_decoder,
            fifo: SpuFifo::new(),
            p_enccfg,
            encoder: None,
            pf_transcode_downstream_add: None,
            pf_send_subpicture: None,
            pf_get_output_dimensions: None,
            pf_get_master_drift: None,
        }
    }
}

/// Initializes an SPU transcode or overlay stream (`transcode_spu_init`).
///
/// Opens the SPU decoder with FIFO callbacks. When `id.p_enccfg.i_codec` is
/// non-zero, also creates and opens the SPU encoder and registers the
/// downstream output stream, rolling back all acquired resources on failure.
pub fn transcode_spu_init(
    p_stream: &mut SoutStream,
    p_fmt: &EsFormat,
    id: &mut SoutStreamIdSys,
) -> VlcResult<()> {
    if id.p_enccfg.i_codec.0 != 0 {
        p_stream.msg_dbg(format!(
            "creating subtitle transcoding from fcc=`{}' to fcc=`{}'",
            p_fmt.i_codec, id.p_enccfg.i_codec
        ));
    } else {
        p_stream.msg_dbg(format!("subtitle (fcc=`{}') overlaying", p_fmt.i_codec));
    }

    id.fifo.clear();
    id.b_transcode = true;

    // Open decoder and attach SPU owner callbacks.
    id.p_decoder.owner_id_bound = true;
    id.p_decoder.cbs = DecoderOwnerCallbacks {
        spu_fifo: Some(id.fifo.clone()),
    };
    if !id.p_decoder.load_module(false, true) {
        p_stream.msg_err("cannot find spu decoder");
        return Err(VlcError::Generic("cannot find spu decoder".into()));
    }

    if id.p_enccfg.i_codec.0 != 0 {
        // Open encoder.
        assert!(id.encoder.is_none());
        let backend = p_stream
            .encoder_factory
            .as_mut()
            .and_then(|factory| factory(&id.p_enccfg));
        let mut encoder = match transcode_encoder_new(backend, &id.p_decoder.fmt_in) {
            Some(enc) => enc,
            None => {
                id.p_decoder.unload_module();
                return Err(VlcError::Generic("cannot create spu encoder".into()));
            }
        };

        if transcode_encoder_open(&mut encoder, &id.p_enccfg).is_err() {
            let enc_name = id.p_enccfg.psz_name.as_deref().unwrap_or("(null)");
            p_stream.msg_err(format!("cannot find spu encoder ({enc_name})"));
            transcode_encoder_delete(encoder);
            id.p_decoder.unload_module();
            return Err(VlcError::Generic(format!(
                "cannot find spu encoder ({enc_name})"
            )));
        }

        // Open output stream.
        let downstream_id = {
            let fmt_out = transcode_encoder_format_out(&encoder);
            match id.pf_transcode_downstream_add.as_mut() {
                Some(add_fn) => add_fn(
                    p_stream,
                    &id.p_decoder.fmt_in,
                    fmt_out,
                    id.es_id.as_deref(),
                ),
                None => None,
            }
        };

        match downstream_id {
            Some(ds_id) => {
                id.downstream_id = Some(ds_id);
                id.encoder = Some(encoder);
            }
            None => {
                p_stream.msg_err(format!(
                    "cannot output transcoded stream {}",
                    id.p_enccfg.i_codec
                ));
                transcode_encoder_delete(encoder);
                id.p_decoder.unload_module();
                return Err(VlcError::Generic(format!(
                    "cannot output transcoded stream {}",
                    id.p_enccfg.i_codec
                )));
            }
        }
    } else {
        assert_eq!(id.p_enccfg.i_codec.0, 0);
    }

    Ok(())
}

/// Cleans up SPU transcoding resources (`transcode_spu_clean`).
pub fn transcode_spu_clean(_p_stream: &mut SoutStream, id: &mut SoutStreamIdSys) {
    if let Some(encoder) = id.encoder.take() {
        transcode_encoder_delete(encoder);
    }
}

/// Processes one input SPU block (`transcode_spu_process`).
///
/// Decodes `in_block`, drains all queued subpictures from the FIFO, compensates
/// timestamps for master sync drift, and either forwards subpictures for video
/// overlay (`i_codec == 0`) or updates & encodes them into `out`.
pub fn transcode_spu_process(
    _p_stream: &mut SoutStream,
    id: &mut SoutStreamIdSys,
    in_block: Option<&VlcFrame>,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    out.clear();
    let mut b_error = false;

    let ret = id.p_decoder.decode(in_block);
    if ret != VLCDEC_SUCCESS {
        return Err(VlcError::Generic(format!("spu decoder failed ({ret})")));
    }

    let mut subpics = transcode_dequeue_all_subs(&id.fifo);

    while let Some(mut p_subpic) = subpics.pop_front() {
        if b_error {
            subpicture_delete(p_subpic);
            continue;
        }

        if let Some(get_drift) = id.pf_get_master_drift.as_mut() {
            let drift = get_drift();
            if drift != 0 {
                p_subpic.i_start = p_subpic.i_start.wrapping_sub(drift);
                if p_subpic.i_stop != 0 {
                    p_subpic.i_stop = p_subpic.i_stop.wrapping_sub(drift);
                }
            }
        }

        if id.p_enccfg.i_codec.0 == 0 {
            // Overlay mode.
            match id.pf_send_subpicture.as_mut() {
                Some(send_spu) => send_spu(p_subpic),
                None => {
                    subpicture_delete(p_subpic);
                    b_error = true;
                }
            }
        } else {
            // Transcode mode.
            let mut fmt = es_format_init(EsCategory::Video, VlcFourcc(0));

            let (w, h) = match id.pf_get_output_dimensions.as_mut() {
                Some(get_dims) => match get_dims() {
                    Ok(dims) => dims,
                    Err(_) => (id.p_enccfg.spu_width, id.p_enccfg.spu_height),
                },
                None => (id.p_enccfg.spu_width, id.p_enccfg.spu_height),
            };

            fmt.video.i_sar_num = w;
            fmt.video.i_visible_width = w;
            fmt.video.i_width = w;

            fmt.video.i_sar_den = h;
            fmt.video.i_visible_height = h;
            fmt.video.i_height = h;

            let start = p_subpic.i_start;
            subpicture_update(&mut p_subpic, &fmt.video, &fmt.video, w, h, start);
            es_format_clean(&mut fmt);

            let p_block = id
                .encoder
                .as_mut()
                .and_then(|enc| transcode_encoder_encode(enc, &p_subpic));
            subpicture_delete(p_subpic);

            if let Some(block) = p_block {
                out.push(block);
            } else {
                b_error = true;
            }
        }
    }

    if b_error {
        Err(VlcError::Generic("spu transcode processing failed".into()))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestUpdater {
        updates: Arc<Mutex<Vec<(u32, u32, VlcTick)>>>,
    }

    impl SubpictureUpdater for TestUpdater {
        fn validate(
            &mut self,
            _subpic: &Subpicture,
            has_src_changed: bool,
            _fmt_src: &VideoFormat,
            has_dst_changed: bool,
            _fmt_dst: &VideoFormat,
            _ts: VlcTick,
        ) -> bool {
            !has_src_changed && !has_dst_changed
        }

        fn update(
            &mut self,
            subpic: &mut Subpicture,
            _fmt_src: &VideoFormat,
            fmt_dst: &VideoFormat,
            ts: VlcTick,
        ) {
            if let Ok(mut log) = self.updates.lock() {
                log.push((fmt_dst.i_width, fmt_dst.i_height, ts));
            }
            subpic.regions.push(SubpictureRegion {
                width: fmt_dst.i_width,
                height: fmt_dst.i_height,
                alpha: 255,
                text: Some("rendered".into()),
                ..SubpictureRegion::default()
            });
        }
    }

    struct MockDecoder {
        fail_decode: bool,
        emit_specs: Vec<(VlcTick, VlcTick)>,
        updates_log: Option<Arc<Mutex<Vec<(u32, u32, VlcTick)>>>>,
    }

    impl SpuDecoderModule for MockDecoder {
        fn name(&self) -> &str {
            "mock-spu-dec"
        }

        fn decode(
            &mut self,
            _fmt_in: &EsFormat,
            _block: Option<&VlcFrame>,
            cbs: &DecoderOwnerCallbacks,
        ) -> i32 {
            if self.fail_decode {
                return VLCDEC_ECRITICAL;
            }
            for &(start, stop) in &self.emit_specs {
                let updater = self.updates_log.as_ref().map(|u| {
                    Box::new(TestUpdater {
                        updates: Arc::clone(u),
                    }) as Box<dyn SubpictureUpdater>
                });
                let mut spu = cbs.buffer_new(updater);
                spu.i_start = start;
                spu.i_stop = stop;
                cbs.queue(spu);
            }
            VLCDEC_SUCCESS
        }
    }

    struct MockEncoder {
        fail_open: bool,
        fail_after_n: Option<usize>,
        encoded_count: usize,
        codec: VlcFourcc,
    }

    impl SpuEncoderBackend for MockEncoder {
        fn open(&mut self, _cfg: &TranscodeEncoderConfig, _fmt_in: &EsFormat) -> VlcResult<EsFormat> {
            if self.fail_open {
                return Err(VlcError::NotFound("no spu encoder".into()));
            }
            Ok(es_format_init(EsCategory::Spu, self.codec))
        }

        fn encode(&mut self, subpic: &Subpicture) -> Option<VlcFrame> {
            if let Some(limit) = self.fail_after_n {
                if self.encoded_count >= limit {
                    return None;
                }
            }
            self.encoded_count += 1;
            let mut frame = VlcFrame::new(vec![subpic.regions.len() as u8]);
            frame.pts = subpic.i_start;
            frame.length = subpic.i_stop.saturating_sub(subpic.i_start);
            Some(frame)
        }
    }

    fn make_spu_fmt(fcc: [u8; 4]) -> EsFormat {
        es_format_init(EsCategory::Spu, VlcFourcc::from_bytes(fcc))
    }

    #[test]
    fn test_init_overlay_and_missing_decoder() {
        let fmt = make_spu_fmt(*b"subt");
        let mut stream = SoutStream::new("transcode");

        // Missing decoder fails cleanly.
        let dec_none = SpuDecoder::new(fmt.clone(), None);
        let mut id_err = SoutStreamIdSys::new(dec_none, TranscodeEncoderConfig::default());
        let err = transcode_spu_init(&mut stream, &fmt, &mut id_err).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(stream.error_logs.last().map(String::as_str), Some("cannot find spu decoder"));

        // Overlay mode (i_codec == 0) loads decoder without creating encoder.
        let dec_ok = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(|_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![],
                    updates_log: None,
                }))
            })),
        );
        let mut id_ok = SoutStreamIdSys::new(dec_ok, TranscodeEncoderConfig::default());
        transcode_spu_init(&mut stream, &fmt, &mut id_ok).unwrap();
        assert!(id_ok.b_transcode);
        assert!(id_ok.p_decoder.p_module.is_some());
        assert!(id_ok.encoder.is_none());
        assert!(stream.debug_logs.iter().any(|l| l.contains("overlaying")));
    }

    #[test]
    fn test_init_transcode_rollback_on_failures() {
        let fmt = make_spu_fmt(*b"subt");
        let cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            psz_name: Some("dvbsub".into()),
            psz_lang: None,
            spu_width: 720,
            spu_height: 576,
        };

        // Failure opening encoder unloads decoder module.
        let mut stream = SoutStream::new("transcode");
        stream.encoder_factory = Some(Box::new(|c| {
            Some(Box::new(MockEncoder {
                fail_open: true,
                fail_after_n: None,
                encoded_count: 0,
                codec: c.i_codec,
            }))
        }));
        let dec = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(|_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![],
                    updates_log: None,
                }))
            })),
        );
        let mut id = SoutStreamIdSys::new(dec, cfg.clone());
        assert!(transcode_spu_init(&mut stream, &fmt, &mut id).is_err());
        assert!(id.p_decoder.p_module.is_none());
        assert!(id.encoder.is_none());
        assert!(
            stream
                .error_logs
                .iter()
                .any(|l| l.contains("cannot find spu encoder (dvbsub)"))
        );

        // Failure adding downstream output also rolls back encoder and decoder.
        stream.encoder_factory = Some(Box::new(|c| {
            Some(Box::new(MockEncoder {
                fail_open: false,
                fail_after_n: None,
                encoded_count: 0,
                codec: c.i_codec,
            }))
        }));
        let dec2 = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(|_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![],
                    updates_log: None,
                }))
            })),
        );
        let mut id2 = SoutStreamIdSys::new(dec2, cfg);
        id2.pf_transcode_downstream_add = Some(Box::new(|_, _, _, _| None));
        assert!(transcode_spu_init(&mut stream, &fmt, &mut id2).is_err());
        assert!(id2.p_decoder.p_module.is_none());
        assert!(id2.encoder.is_none());
        assert!(id2.downstream_id.is_none());
        assert!(
            stream
                .error_logs
                .iter()
                .any(|l| l.contains("cannot output transcoded stream dvbs"))
        );
    }

    #[test]
    fn test_process_overlay_drift_and_missing_send_callback() {
        let fmt = make_spu_fmt(*b"ssa ");
        let mut stream = SoutStream::new("transcode");
        let dec = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(|_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![(1_000, 3_000), (5_000, 0)],
                    updates_log: None,
                }))
            })),
        );
        let mut id = SoutStreamIdSys::new(dec, TranscodeEncoderConfig::default());
        transcode_spu_init(&mut stream, &fmt, &mut id).unwrap();

        let delivered = Arc::new(Mutex::new(Vec::new()));
        let delivered_clone = Arc::clone(&delivered);
        id.pf_get_master_drift = Some(Box::new(|| 250));
        id.pf_send_subpicture = Some(Box::new(move |spu| {
            delivered_clone.lock().unwrap().push((spu.i_start, spu.i_stop));
        }));

        let mut out = Vec::new();
        transcode_spu_process(&mut stream, &mut id, Some(&VlcFrame::new(vec![1])), &mut out)
            .unwrap();
        assert!(out.is_empty());
        assert_eq!(*delivered.lock().unwrap(), vec![(750, 2_750), (4_750, 0)]);

        // Without pf_send_subpicture, returns Err and still drains the FIFO.
        id.pf_send_subpicture = None;
        let err = transcode_spu_process(&mut stream, &mut id, Some(&VlcFrame::new(vec![2])), &mut out);
        assert!(err.is_err());
        assert!(id.fifo.is_empty());
    }

    #[test]
    fn test_process_transcode_dimensions_and_clean() {
        let fmt = make_spu_fmt(*b"subt");
        let updates = Arc::new(Mutex::new(Vec::new()));
        let updates_for_dec = Arc::clone(&updates);

        let mut stream = SoutStream::new("transcode");
        stream.encoder_factory = Some(Box::new(|c| {
            Some(Box::new(MockEncoder {
                fail_open: false,
                fail_after_n: None,
                encoded_count: 0,
                codec: c.i_codec,
            }))
        }));

        let dec = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(move |_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![(10_000, 12_000)],
                    updates_log: Some(Arc::clone(&updates_for_dec)),
                }))
            })),
        );
        let cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            psz_name: Some("dvbsub".into()),
            psz_lang: None,
            spu_width: 720,
            spu_height: 480,
        };
        let mut id = SoutStreamIdSys::new(dec, cfg);
        id.pf_transcode_downstream_add = Some(Box::new(|_, _, _, _| Some(42)));
        id.pf_get_output_dimensions = Some(Box::new(|| Ok((1920, 1080))));

        transcode_spu_init(&mut stream, &fmt, &mut id).unwrap();
        assert_eq!(id.downstream_id, Some(42));

        let mut out = Vec::new();
        transcode_spu_process(&mut stream, &mut id, Some(&VlcFrame::new(vec![0xAA])), &mut out)
            .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pts, 10_000);
        assert_eq!(out[0].data, vec![1]);
        assert_eq!(*updates.lock().unwrap(), vec![(1920, 1080, 10_000)]);

        // Fallback to config dimensions when pf_get_output_dimensions fails.
        id.pf_get_output_dimensions = Some(Box::new(|| Err(VlcError::NoObj)));
        transcode_spu_process(&mut stream, &mut id, Some(&VlcFrame::new(vec![0xBB])), &mut out)
            .unwrap();
        assert_eq!(
            *updates.lock().unwrap(),
            vec![(1920, 1080, 10_000), (720, 480, 10_000)]
        );

        transcode_spu_clean(&mut stream, &mut id);
        assert!(id.encoder.is_none());
    }

    #[test]
    fn test_process_partial_encode_error_drains_remaining_subs() {
        let fmt = make_spu_fmt(*b"subt");
        let mut stream = SoutStream::new("transcode");
        stream.encoder_factory = Some(Box::new(|c| {
            Some(Box::new(MockEncoder {
                fail_open: false,
                fail_after_n: Some(1),
                encoded_count: 0,
                codec: c.i_codec,
            }))
        }));

        let dec = SpuDecoder::new(
            fmt.clone(),
            Some(Box::new(|_, _, _| {
                Some(Box::new(MockDecoder {
                    fail_decode: false,
                    emit_specs: vec![(100, 200), (300, 400), (500, 600)],
                    updates_log: None,
                }))
            })),
        );
        let cfg = TranscodeEncoderConfig {
            i_codec: VlcFourcc::from_bytes(*b"dvbs"),
            psz_name: Some("dvbsub".into()),
            psz_lang: None,
            spu_width: 640,
            spu_height: 360,
        };
        let mut id = SoutStreamIdSys::new(dec, cfg);
        id.pf_transcode_downstream_add = Some(Box::new(|_, _, _, _| Some(7)));

        transcode_spu_init(&mut stream, &fmt, &mut id).unwrap();

        let mut out = Vec::new();
        let res = transcode_spu_process(&mut stream, &mut id, Some(&VlcFrame::new(vec![1])), &mut out);
        assert!(res.is_err());
        // First subpicture succeeded before second failed; third was drained cleanly.
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pts, 100);
        assert!(id.fifo.is_empty());
    }
}
