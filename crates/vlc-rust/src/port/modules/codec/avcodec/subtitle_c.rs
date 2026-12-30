//! Pure-Rust port of `videolan/vlc` [`modules/codec/avcodec/subtitle.c`].
//!
//! Upstream provenance:
//! - Source: `modules/codec/avcodec/subtitle.c` (Copyright (C) 2009 Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), as distributed by VideoLAN.
//!
//! Implements the libavcodec-backed subtitle decoder wrapper (`InitSubtitleDec`,
//! `EndSubtitleDec`, `Flush`, `DecodeBlock`, `DecodeSubtitle`, `ConvertRegionRGBA`,
//! and `ConvertSubtitle`), supporting `HDMV_PGS_SUBTITLE`, `XSUB`, and
//! `DVB_SUBTITLE` with palettized-to-RGBA region conversion and DVB PES framing.

use std::collections::HashMap;

use crate::prelude::*;

/// FFmpeg `AV_INPUT_BUFFER_PADDING_SIZE` (64 bytes of zeroed tail padding).
pub const AV_INPUT_BUFFER_PADDING_SIZE: usize = 64;

/// FFmpeg `AV_NOPTS_VALUE` sentinel (`INT64_MIN`).
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

/// FFmpeg `AV_TIME_BASE_Q` (`1 / 1_000_000` seconds per tick).
pub const AV_TIME_BASE_Q: VlcRational = VlcRational::new(1, 1_000_000);

/// VLC block/frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;

/// VLC block/frame flag indicating corrupted payload data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 1;

/// Subpicture horizontal left alignment (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;

/// Subpicture vertical top alignment (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;

/// RGBA chroma fourcc (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Convert a VLC tick to an FFmpeg `AV_TIME_BASE` timestamp (`TO_AV_TS`).
#[inline]
pub const fn to_av_ts(tick: VlcTick) -> i64 {
    if tick == VLC_TICK_INVALID {
        AV_NOPTS_VALUE
    } else {
        tick.saturating_sub(VLC_TICK_0)
    }
}

/// Convert an FFmpeg `AV_TIME_BASE` timestamp to a VLC tick (`FROM_AV_TS`).
#[inline]
pub const fn from_av_ts(ts: i64) -> VlcTick {
    if ts == AV_NOPTS_VALUE {
        VLC_TICK_INVALID
    } else {
        ts.saturating_add(VLC_TICK_0)
    }
}

/// Subset of FFmpeg `enum AVCodecID` validated by `InitSubtitleDec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvCodecId {
    HdmvPgsSubtitle,
    Xsub,
    DvbSubtitle,
    Other(u32),
}

/// Descriptor corresponding to FFmpeg `const AVCodec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodecDescriptor {
    pub id: AvCodecId,
    pub name: String,
}

impl AvCodecDescriptor {
    pub fn new(id: AvCodecId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// DVB subtitle stream identifier metadata (`fmt_in->subs.dvb`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DvbSubsFormat {
    pub id: u32,
}

/// SPU original frame geometry metadata (`fmt_in->subs.spu`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SpuSubsFormat {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
}

/// Subtitle-specific elementary stream format fields (`fmt_in->subs`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SubsFormat {
    pub forced: bool,
    pub dvb: DvbSubsFormat,
    pub spu: SpuSubsFormat,
}

/// Decoder input elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SubtitleEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
    pub subs: SubsFormat,
}

/// Video pixel format descriptor (`video_format_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
}

/// Converted subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub absolute: bool,
    pub in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: u32,
    pub plane: PicturePlane,
}

/// Decoded VLC subpicture output (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
}

/// FFmpeg `AVSubtitleRect` representation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvSubtitleRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub nb_colors: usize,
    /// Palettized pixel indices (`data[0]`), row-major `w * h`.
    pub data0: Vec<u8>,
    /// Palette entries (`data[1]`), 4 bytes per entry (`0xAARRGGBB` in native endian).
    pub data1: Vec<u8>,
}

/// FFmpeg `AVSubtitle` representation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvSubtitle {
    pub format: u16,
    pub start_display_time: u32,
    pub end_display_time: u32,
    pub rects: Vec<AvSubtitleRect>,
    pub pts: i64,
}

/// FFmpeg `AVPacket` input passed to `avcodec_decode_subtitle2`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvPacket {
    /// Logical payload bytes (with `AV_INPUT_BUFFER_PADDING_SIZE` zero bytes appended in `padded_data`).
    pub data: Vec<u8>,
    pub pts: i64,
}

impl AvPacket {
    /// Creates a packet holding `payload` and validates zero-padded buffer tailing.
    pub fn from_slice(payload: &[u8], pts: i64) -> Self {
        let mut data = Vec::with_capacity(payload.len() + AV_INPUT_BUFFER_PADDING_SIZE);
        data.extend_from_slice(payload);
        data.resize(payload.len() + AV_INPUT_BUFFER_PADDING_SIZE, 0);
        Self { data, pts }
    }

    /// Returns the unpadded payload slice.
    pub fn payload(&self) -> &[u8] {
        let logical_len = self.data.len().saturating_sub(AV_INPUT_BUFFER_PADDING_SIZE);
        &self.data[..logical_len]
    }
}

/// FFmpeg `AVCodecContext` state managed by the subtitle decoder.
#[derive(Debug, Clone, PartialEq)]
pub struct AvCodecContext {
    pub codec: AvCodecDescriptor,
    pub coded_width: i32,
    pub coded_height: i32,
    pub extradata: Vec<u8>,
    pub pkt_timebase: VlcRational,
    pub priv_options: HashMap<String, VlcValue>,
    pub is_open: bool,
    pub flushed_count: u64,
}

impl AvCodecContext {
    pub fn new(codec: AvCodecDescriptor) -> Self {
        Self {
            codec,
            coded_width: 0,
            coded_height: 0,
            extradata: Vec::new(),
            pkt_timebase: AV_TIME_BASE_Q,
            priv_options: HashMap::new(),
            is_open: false,
            flushed_count: 0,
        }
    }
}

/// Diagnostic log severity matching `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded decoder log entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Backend interface abstracting `avcodec_open2`, `avcodec_flush_buffers`,
/// and `avcodec_decode_subtitle2`.
pub trait AvSubtitleBackend {
    /// Opens the codec context and consumes recognized entries from `options`.
    fn open(
        &mut self,
        ctx: &mut AvCodecContext,
        options: &mut HashMap<String, String>,
    ) -> VlcResult<()>;

    /// Flushes any buffered decoder state (`avcodec_flush_buffers`).
    fn flush(&mut self, ctx: &mut AvCodecContext);

    /// Decodes a single packet, returning `(bytes_consumed, Option<AvSubtitle>)`.
    fn decode_subtitle2(
        &mut self,
        ctx: &mut AvCodecContext,
        pkt: &AvPacket,
    ) -> VlcResult<(usize, Option<AvSubtitle>)>;
}

/// Pure-Rust default `AvSubtitleBackend` handling option parsing, state tracking,
/// and basic structural framing checks for PGS, DVB subtitle, and XSUB streams.
#[derive(Debug, Default)]
pub struct DefaultAvSubtitleBackend {
    pub last_flushed_gen: u64,
}

impl AvSubtitleBackend for DefaultAvSubtitleBackend {
    fn open(
        &mut self,
        ctx: &mut AvCodecContext,
        options: &mut HashMap<String, String>,
    ) -> VlcResult<()> {
        match ctx.codec.id {
            AvCodecId::HdmvPgsSubtitle | AvCodecId::Xsub | AvCodecId::DvbSubtitle => {
                // Consume standard subtitle decoder options if present.
                for key in ["forced_subs_only", "threads", "debug"] {
                    if let Some(val) = options.remove(key) {
                        ctx.priv_options
                            .insert(key.to_string(), VlcValue::String(val));
                    }
                }
                ctx.is_open = true;
                Ok(())
            }
            AvCodecId::Other(_) => Err(VlcError::Unsupported(format!(
                "unsupported subtitle codec {}",
                ctx.codec.name
            ))),
        }
    }

    fn flush(&mut self, ctx: &mut AvCodecContext) {
        ctx.flushed_count = ctx.flushed_count.saturating_add(1);
        self.last_flushed_gen = ctx.flushed_count;
    }

    fn decode_subtitle2(
        &mut self,
        ctx: &mut AvCodecContext,
        pkt: &AvPacket,
    ) -> VlcResult<(usize, Option<AvSubtitle>)> {
        if !ctx.is_open {
            return Err(VlcError::Generic("codec context is not open".to_string()));
        }
        let payload = pkt.payload();
        if payload.is_empty() {
            return Ok((0, None));
        }

        match ctx.codec.id {
            AvCodecId::DvbSubtitle => {
                // DVB subtitle segments start with sync_byte 0x0F.
                if payload[0] != 0x0F {
                    return Err(VlcError::InvalidArg(
                        "invalid DVB subtitle segment sync byte".to_string(),
                    ));
                }
                Ok((payload.len(), None))
            }
            AvCodecId::HdmvPgsSubtitle => {
                // PGS segments begin with segment_type (0x14..=0x17 or 0x80) and 16-bit size.
                if payload.len() < 3 {
                    return Err(VlcError::InvalidArg(
                        "truncated HDMV PGS subtitle segment".to_string(),
                    ));
                }
                let seg_type = payload[0];
                let seg_len = u16::from_be_bytes([payload[1], payload[2]]) as usize;
                if !matches!(seg_type, 0x14..=0x17 | 0x80) {
                    return Err(VlcError::InvalidArg(format!(
                        "unknown HDMV PGS segment type 0x{seg_type:02x}"
                    )));
                }
                let consumed = (3 + seg_len).min(payload.len());
                Ok((consumed, None))
            }
            AvCodecId::Xsub => Ok((payload.len(), None)),
            AvCodecId::Other(_) => Err(VlcError::Unsupported(
                "non validated subtitle codec".to_string(),
            )),
        }
    }
}

/// Parses VLC's `avcodec-options` comma-separated `key=value` string (`vlc_av_get_options`).
pub fn parse_av_options(opts: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for entry in opts.split(',') {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                map.insert(key.to_string(), v.trim().to_string());
            }
        } else {
            map.insert(trimmed.to_string(), String::new());
        }
    }
    map
}

/// Pure-Rust equivalent of `decoder_t` + `decoder_sys_t` for `avcodec/subtitle.c`.
pub struct SubtitleDecoder<B: AvSubtitleBackend = DefaultAvSubtitleBackend> {
    pub context: AvCodecContext,
    pub codec: AvCodecDescriptor,
    pub need_ephemer: bool,
    pub fmt_in: SubtitleEsFormat,
    pub backend: B,
    pub logs: Vec<LogEntry>,
}

impl<B: AvSubtitleBackend> SubtitleDecoder<B> {
    /// Port of `InitSubtitleDec`.
    pub fn init(
        fmt_in: SubtitleEsFormat,
        codec: AvCodecDescriptor,
        avcodec_options: Option<&str>,
        mut backend: B,
    ) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let mut context = AvCodecContext::new(codec.clone());

        match codec.id {
            AvCodecId::HdmvPgsSubtitle => {
                if fmt_in.subs.forced {
                    context
                        .priv_options
                        .insert("forced_subs_only".to_string(), VlcValue::Int(1));
                }
            }
            AvCodecId::Xsub | AvCodecId::DvbSubtitle => {}
            AvCodecId::Other(_) => {
                logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: "refusing to decode non validated subtitle codec".to_string(),
                });
                return Err(VlcError::Generic(
                    "refusing to decode non validated subtitle codec".to_string(),
                ));
            }
        }

        let need_ephemer = codec.id == AvCodecId::HdmvPgsSubtitle;

        if codec.id == AvCodecId::DvbSubtitle {
            if fmt_in.extra.len() > 3 {
                context.extradata = fmt_in.extra.clone();
            } else {
                let dvb_id = fmt_in.subs.dvb.id;
                let low = (dvb_id & 0xFFFF) as u16;
                let high = ((dvb_id >> 16) & 0xFFFF) as u16;
                let mut extradata = Vec::with_capacity(4);
                extradata.extend_from_slice(&low.to_be_bytes());
                extradata.extend_from_slice(&high.to_be_bytes());
                context.extradata = extradata;
            }
        }

        context.pkt_timebase = AV_TIME_BASE_Q;

        let mut options = avcodec_options.map(parse_av_options).unwrap_or_default();
        let open_res = backend.open(&mut context, &mut options);

        let mut unknown_keys: Vec<String> = options.into_keys().collect();
        unknown_keys.sort();
        for key in unknown_keys {
            logs.push(LogEntry {
                level: LogLevel::Error,
                message: format!("Unknown option \"{key}\""),
            });
        }

        if open_res.is_err() {
            logs.push(LogEntry {
                level: LogLevel::Error,
                message: format!("cannot open codec ({})", codec.name),
            });
            return Err(VlcError::Generic(format!(
                "cannot open codec ({})",
                codec.name
            )));
        }

        logs.push(LogEntry {
            level: LogLevel::Debug,
            message: format!("libavcodec codec ({}) started", codec.name),
        });

        Ok(Self {
            context,
            codec,
            need_ephemer,
            fmt_in,
            backend,
            logs,
        })
    }

    /// Port of `Flush`.
    pub fn flush(&mut self) {
        self.backend.flush(&mut self.context);
    }

    /// Port of `DecodeBlock`: decodes up to one subpicture from `block`.
    ///
    /// Consumes decoded bytes from `block`; releases `block` (sets it to `None`)
    /// when corrupted, empty, errored, or when no subpicture is produced.
    pub fn decode_block(&mut self, block: &mut Option<VlcFrame>) -> Option<Subpicture> {
        let blk = block.as_mut()?;

        if (blk.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0
            && (blk.flags & BLOCK_FLAG_CORRUPTED) != 0
        {
            self.flush();
            *block = None;
            return None;
        }

        if blk.data.is_empty() {
            *block = None;
            return None;
        }

        if self.codec.id == AvCodecId::DvbSubtitle && blk.data.len() > 3 {
            // Drop data identifier / stream id (2 leading bytes) and 0x3F/FF trailer (1 byte).
            let new_len = blk.data.len() - 1;
            blk.data.truncate(new_len);
            blk.data.drain(..2);
        }

        let pkt = AvPacket::from_slice(&blk.data, to_av_ts(blk.pts));
        let decode_res = self.backend.decode_subtitle2(&mut self.context, &pkt);

        let (used, maybe_subtitle) = match decode_res {
            Ok((used, sub)) => (used.min(blk.data.len()), sub),
            Err(_) => {
                self.logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: format!("cannot decode one subtitle ({} bytes)", blk.data.len()),
                });
                *block = None;
                return None;
            }
        };

        blk.data.drain(..used);

        let spu = maybe_subtitle.and_then(|sub| self.convert_subtitle(&sub, from_av_ts(sub.pts)));
        if spu.is_none() {
            *block = None;
        }
        spu
    }

    /// Port of `DecodeSubtitle`: drains all subpictures produced from `block`.
    pub fn decode_subtitle(&mut self, mut block: Option<VlcFrame>) -> VlcResult<Vec<Subpicture>> {
        let mut out = Vec::new();
        while let Some(spu) = self.decode_block(&mut block) {
            out.push(spu);
        }
        Ok(out)
    }

    /// Port of `ConvertSubtitle`.
    pub fn convert_subtitle(&mut self, ffsub: &AvSubtitle, pts: VlcTick) -> Option<Subpicture> {
        let start = pts.saturating_add(vlc_tick_from_ms(i64::from(ffsub.start_display_time)));
        let stop = pts.saturating_add(vlc_tick_from_ms(i64::from(ffsub.end_display_time)));

        let (orig_w, orig_h) = if self.context.coded_width > 0 && self.context.coded_height > 0 {
            (
                self.context.coded_width as u32,
                self.context.coded_height as u32,
            )
        } else {
            (
                self.fmt_in.subs.spu.original_frame_width,
                self.fmt_in.subs.spu.original_frame_height,
            )
        };

        let mut regions = Vec::with_capacity(ffsub.rects.len());
        for rec in &ffsub.rects {
            let region = match ffsub.format {
                0 => convert_region_rgba(rec),
                other => {
                    self.logs.push(LogEntry {
                        level: LogLevel::Warn,
                        message: format!("unsupported subtitle type {other}"),
                    });
                    None
                }
            };
            if let Some(r) = region {
                regions.push(r);
            }
        }

        Some(Subpicture {
            start,
            stop,
            ephemer: self.need_ephemer,
            original_picture_width: orig_w,
            original_picture_height: orig_h,
            regions,
        })
    }
}

/// Port of `ConvertRegionRGBA`: converts a palettized `AVSubtitleRect` into an RGBA `SubpictureRegion`.
pub fn convert_region_rgba(ffregion: &AvSubtitleRect) -> Option<SubpictureRegion> {
    if ffregion.w <= 0 || ffregion.h <= 0 {
        return None;
    }

    let w = ffregion.w as usize;
    let h = ffregion.h as usize;
    let pixel_count = w.checked_mul(h)?;
    if ffregion.data0.len() < pixel_count {
        return None;
    }

    let fmt = VideoFormat {
        chroma: VLC_CODEC_RGBA,
        width: w as u32,
        height: h as u32,
        visible_width: w as u32,
        visible_height: h as u32,
        x_offset: 0,
        y_offset: 0,
    };

    let pixel_pitch = 4usize;
    let pitch = w.checked_mul(pixel_pitch)?;
    let mut pixels = vec![0u8; h.checked_mul(pitch)?];

    for y in 0..h {
        for x in 0..w {
            let index = ffregion.data0[y * w + x] as usize;
            if index >= ffregion.nb_colors {
                return None;
            }
            let pal_off = index.checked_mul(4)?;
            let pal_bytes: [u8; 4] = ffregion
                .data1
                .get(pal_off..pal_off + 4)?
                .try_into()
                .ok()?;
            let color = u32::from_ne_bytes(pal_bytes);

            let dst_off = y * pitch + x * pixel_pitch;
            pixels[dst_off] = ((color >> 16) & 0xff) as u8;
            pixels[dst_off + 1] = ((color >> 8) & 0xff) as u8;
            pixels[dst_off + 2] = (color & 0xff) as u8;
            pixels[dst_off + 3] = ((color >> 24) & 0xff) as u8;
        }
    }

    Some(SubpictureRegion {
        fmt,
        absolute: true,
        in_window: false,
        x: ffregion.x,
        y: ffregion.y,
        align: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
        plane: PicturePlane {
            pixels,
            pitch,
            pixel_pitch,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        queued: Vec<(usize, Option<AvSubtitle>)>,
        last_pkt_payloads: Vec<Vec<u8>>,
    }

    impl AvSubtitleBackend for MockBackend {
        fn open(
            &mut self,
            ctx: &mut AvCodecContext,
            options: &mut HashMap<String, String>,
        ) -> VlcResult<()> {
            options.remove("threads");
            ctx.is_open = true;
            Ok(())
        }

        fn flush(&mut self, ctx: &mut AvCodecContext) {
            ctx.flushed_count += 1;
        }

        fn decode_subtitle2(
            &mut self,
            _ctx: &mut AvCodecContext,
            pkt: &AvPacket,
        ) -> VlcResult<(usize, Option<AvSubtitle>)> {
            self.last_pkt_payloads.push(pkt.payload().to_vec());
            if self.queued.is_empty() {
                Ok((pkt.payload().len(), None))
            } else {
                Ok(self.queued.remove(0))
            }
        }
    }

    #[test]
    fn init_validates_codec_and_dvb_extradata() {
        let mut fmt = SubtitleEsFormat::default();
        fmt.subs.dvb.id = 0x1234_ABCD;
        let dec = SubtitleDecoder::init(
            fmt,
            AvCodecDescriptor::new(AvCodecId::DvbSubtitle, "dvbsub"),
            Some("threads=2,bogus_opt=1"),
            DefaultAvSubtitleBackend::default(),
        )
        .expect("dvbsub init succeeds");

        assert!(!dec.need_ephemer);
        assert_eq!(dec.context.extradata, vec![0xAB, 0xCD, 0x12, 0x34]);
        assert!(
            dec.logs
                .iter()
                .any(|l| l.level == LogLevel::Error && l.message.contains("bogus_opt"))
        );

        let rejected = SubtitleDecoder::init(
            SubtitleEsFormat::default(),
            AvCodecDescriptor::new(AvCodecId::Other(999), "ass"),
            None,
            DefaultAvSubtitleBackend::default(),
        );
        assert!(rejected.is_err());
    }

    #[test]
    fn init_pgs_sets_forced_subs_only_and_ephemer() {
        let mut fmt = SubtitleEsFormat::default();
        fmt.subs.forced = true;

        let dec = SubtitleDecoder::init(
            fmt,
            AvCodecDescriptor::new(AvCodecId::HdmvPgsSubtitle, "pgssub"),
            None,
            DefaultAvSubtitleBackend::default(),
        )
        .expect("pgssub init succeeds");

        assert!(dec.need_ephemer);
        assert_eq!(
            dec.context.priv_options.get("forced_subs_only"),
            Some(&VlcValue::Int(1))
        );
    }

    #[test]
    fn convert_region_rgba_unpacks_argb_palette_correctly() {
        // Color 0: opaque red-ish A=0x80, R=0x11, G=0x22, B=0x33 -> 0x80112233
        // Color 1: opaque blue-ish A=0xFF, R=0xAA, G=0xBB, B=0xCC -> 0xFFAABBCC
        let c0: u32 = 0x8011_2233;
        let c1: u32 = 0xFFAA_BBCC;
        let mut palette = Vec::new();
        palette.extend_from_slice(&c0.to_ne_bytes());
        palette.extend_from_slice(&c1.to_ne_bytes());

        let rect = AvSubtitleRect {
            x: 10,
            y: 20,
            w: 2,
            h: 1,
            nb_colors: 2,
            data0: vec![0, 1],
            data1: palette,
        };

        let region = convert_region_rgba(&rect).expect("valid region");
        assert_eq!(region.fmt.chroma, VLC_CODEC_RGBA);
        assert_eq!(region.x, 10);
        assert_eq!(region.y, 20);
        assert_eq!(region.align, SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT);
        assert_eq!(
            region.plane.pixels,
            vec![0x11, 0x22, 0x33, 0x80, 0xAA, 0xBB, 0xCC, 0xFF]
        );
    }

    #[test]
    fn decode_subtitle_trims_dvb_pes_and_produces_spu() {
        let mut fmt = SubtitleEsFormat::default();
        fmt.subs.spu.original_frame_width = 1920;
        fmt.subs.spu.original_frame_height = 1080;

        let sub = AvSubtitle {
            format: 0,
            start_display_time: 100,
            end_display_time: 1500,
            rects: vec![AvSubtitleRect {
                x: 5,
                y: 6,
                w: 1,
                h: 1,
                nb_colors: 1,
                data0: vec![0],
                data1: 0xFF01_0203u32.to_ne_bytes().to_vec(),
            }],
            pts: to_av_ts(VLC_TICK_0 + 5_000_000),
        };

        let backend = MockBackend {
            queued: vec![(3, Some(sub))],
            last_pkt_payloads: Vec::new(),
        };

        let mut dec = SubtitleDecoder::init(
            fmt,
            AvCodecDescriptor::new(AvCodecId::DvbSubtitle, "dvbsub"),
            None,
            backend,
        )
        .expect("init ok");

        // 2-byte prefix (0x20, 0x00) + 3-byte DVB payload (0x0F, 0x10, 0x00) + 1-byte trailer (0xFF).
        let frame = VlcFrame::new(vec![0x20, 0x00, 0x0F, 0x10, 0x00, 0xFF]);
        let spus = dec.decode_subtitle(Some(frame)).expect("decode ok");

        assert_eq!(dec.backend.last_pkt_payloads[0], vec![0x0F, 0x10, 0x00]);
        assert_eq!(spus.len(), 1);
        assert_eq!(spus[0].start, VLC_TICK_0 + 5_100_000);
        assert_eq!(spus[0].stop, VLC_TICK_0 + 6_500_000);
        assert_eq!(spus[0].original_picture_width, 1920);
        assert_eq!(spus[0].original_picture_height, 1080);
        assert_eq!(spus[0].regions.len(), 1);
    }

    #[test]
    fn corrupted_block_flushes_and_drops_output() {
        let mut dec = SubtitleDecoder::init(
            SubtitleEsFormat::default(),
            AvCodecDescriptor::new(AvCodecId::Xsub, "xsub"),
            None,
            DefaultAvSubtitleBackend::default(),
        )
        .expect("init ok");

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.flags = BLOCK_FLAG_CORRUPTED;
        let spus = dec.decode_subtitle(Some(frame)).expect("decode ok");

        assert!(spus.is_empty());
        assert_eq!(dec.context.flushed_count, 1);
    }
}
