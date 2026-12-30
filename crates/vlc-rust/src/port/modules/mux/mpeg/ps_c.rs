//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/ps.c`.
//!
//! MPEG Program Stream (ISO/IEC 13818-1) / MPEG-1 System (ISO/IEC 1172-1)
//! multiplexer module.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/mux/mpeg/ps.c` (with helper definitions from
//!   `modules/mux/mpeg/bits.h`, `modules/mux/mpeg/pes.h`, `modules/mux/mpeg/pes.c`,
//!   and `modules/demux/mpeg/timestamps.h`).
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Eric Petit, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// Module option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-ps-";

/// Default DTS delay in milliseconds (`sout-ps-dts-delay`).
pub const DEFAULT_DTS_DELAY_MS: i64 = 200;

/// Maximum PES payload size in bytes (`PES_PAYLOAD_SIZE_MAX` from `pes.h`).
pub const PES_PAYLOAD_SIZE_MAX: usize = 65_500;

/// Supported sout configuration option keys.
pub const PS_SOUT_OPTIONS: &[&str] = &["dts-delay", "pes-max-size"];

/// Module shortcuts (`add_shortcut("ps", "mpeg1", "dvd")`).
pub const PS_MODULE_SHORTCUTS: &[&str] = &["ps", "mpeg1", "dvd"];

/// Output MIME type returned by `MUX_GET_MIME`.
pub const PS_MIME_TYPE: &str = "video/mpeg";

/// MPEG-PS Pack Header start code (`0x000001ba`, written as 32-bit `0x01ba`).
pub const PS_PACK_START_CODE: u32 = 0x01ba;

/// MPEG-PS System Header start code (`0x000001bb`, written as 32-bit `0x01bb`).
pub const PS_SYSTEM_HEADER_START_CODE: u32 = 0x01bb;

/// MPEG-PS Program Stream Map start code (`0x000001bc`, written as 32-bit `0x01bc`).
pub const PS_PSM_START_CODE: u32 = 0x01bc;

/// MPEG Program End Code written when closing the muxer (`0x00 0x00 0x01 0xb9`).
pub const PS_PROGRAM_END_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0xb9];

/// Frame flag indicating a header packet (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Frame flag indicating an intra keyframe (`VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// PES stream ID constants from `modules/mux/mpeg/pes.h`.
pub const PES_PROGRAM_STREAM_MAP: u8 = 0xbc;
pub const PES_PRIVATE_STREAM_1: u8 = 0xbd;
pub const PES_PADDING: u8 = 0xbe;
pub const PES_PRIVATE_STREAM_2: u8 = 0xbf;
pub const PES_ECM: u8 = 0xb0;
pub const PES_EMM: u8 = 0xb1;
pub const PES_PROGRAM_STREAM_DIRECTORY: u8 = 0xff;
pub const PES_DSMCC_STREAM: u8 = 0xf2;
pub const PES_ITU_T_H222_1_TYPE_E_STREAM: u8 = 0xf8;
pub const PES_EXTENDED_STREAM_ID: u8 = 0xfd;

/// VLC codec FourCC constants referenced by `ps.c`.
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPEGH: VlcFourcc = VlcFourcc::from_bytes(*b"MHAS");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");

/// Original FourCC sub-identifiers for `VLC_CODEC_MP4A`.
pub const FOURCC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");
pub const FOURCC_LATM: VlcFourcc = VlcFourcc::from_bytes(*b"LATM");

/// 90 kHz MPEG timestamp (`ts_90khz_t` from `timestamps.h`).
pub type Ts90Khz = i64;

/// Convert a `VlcTick` (`CLOCK_FREQ = 1_000_000`) to a 90 kHz MPEG timestamp (`TO_SCALE_NZ`).
#[inline]
pub const fn to_scale_nz(tick: VlcTick) -> Ts90Khz {
    (tick * 9) / 100
}

/// Convert a 90 kHz MPEG timestamp back to `VlcTick` (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(ts: Ts90Khz) -> VlcTick {
    (ts * 100) / 9
}

/// Bit-level writer matching `bits_buffer_t` in `modules/mux/mpeg/bits.h`.
#[derive(Debug, Clone)]
pub struct BitsBuffer {
    data: Vec<u8>,
    pos: usize,
    mask: u8,
}

impl BitsBuffer {
    /// Allocate and zero-initialize a bit buffer of `size` bytes (`bits_initwrite`).
    pub fn with_size(size: usize) -> Self {
        Self {
            data: vec![0u8; size],
            pos: 0,
            mask: 0x80,
        }
    }

    /// Return `true` if writing `count` bits would exceed the buffer capacity (`bits_will_overflow`).
    pub fn will_overflow(&self, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        let bits_left_in_byte = (self.mask.trailing_zeros() as usize) + 1;
        if count <= bits_left_in_byte {
            return self.pos >= self.data.len();
        }
        let leftover = count - bits_left_in_byte;
        let byte_shift = leftover.div_ceil(8);
        self.pos + byte_shift >= self.data.len()
    }

    /// Align the cursor to the next byte boundary (`bits_align`).
    pub fn align(&mut self) {
        if self.mask != 0x80 && self.pos < self.data.len() {
            self.mask = 0x80;
            self.pos += 1;
            if self.pos < self.data.len() {
                self.data[self.pos] = 0x00;
            }
        }
    }

    /// Write the lowest `count` bits of `bits` MSB-first (`bits_write`).
    pub fn write(&mut self, mut count: usize, bits: u64) {
        if self.will_overflow(count) {
            return;
        }

        while count > 0 {
            count -= 1;
            let bit_set = ((bits >> count) & 0x01) != 0;
            if bit_set {
                self.data[self.pos] |= self.mask;
            } else {
                self.data[self.pos] &= !self.mask;
            }
            self.mask >>= 1;
            if self.mask == 0 {
                self.pos += 1;
                self.mask = 0x80;
            }
        }
    }

    /// Number of whole bytes written so far (`bits.i_data`).
    pub fn bytes_written(&self) -> usize {
        self.pos
    }

    /// Read-only view of the underlying buffer.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Mutable view of the underlying buffer.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Consume the buffer and return the backing byte vector.
    pub fn into_vec(self) -> Vec<u8> {
        self.data
    }
}

/// Elementary stream format descriptor (`es_format_t` subset needed by `ps.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: i64,
    pub language: Option<String>,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Construct a new elementary stream descriptor with sensible defaults.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            bitrate: 0,
            language: None,
            extra: Vec::new(),
        }
    }
}

/// Per-stream muxer state (`ps_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsStream {
    pub stream_id: i32,
    pub stream_type: u8,
    /// Maximum buffer size used in the system header (`i_max_buff_size`).
    pub max_buff_size: usize,
    /// ISO 639-2/T three-byte language code (zeroed if unknown/unset).
    pub lang: [u8; 3],
    /// Last seen DTS for this stream (`-1` prior to first packet).
    pub dts: VlcTick,
}

/// An input elementary stream registered with the PS muxer (`sout_input_t`).
#[derive(Debug, Clone)]
pub struct PsInput {
    pub fmt: EsFormat,
    pub fifo: VecDeque<VlcFrame>,
    pub stream: PsStream,
}

/// Configuration parameters for `PsMuxer::open` (`sout-ps-*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsMuxConfig {
    /// Muxer shortcut name (`"ps"`, `"mpeg1"`, `"dvd"`). `"mpeg1"` disables MPEG-2 mode.
    pub mux_name: String,
    /// DTS delay in milliseconds (`sout-ps-dts-delay`, default 200 ms).
    pub dts_delay_ms: i64,
    /// Maximum PES payload size (`sout-ps-pes-max-size`, default `PES_PAYLOAD_SIZE_MAX`).
    pub pes_max_size: usize,
}

impl Default for PsMuxConfig {
    fn default() -> Self {
        Self {
            mux_name: "ps".to_string(),
            dts_delay_ms: DEFAULT_DTS_DELAY_MS,
            pes_max_size: PES_PAYLOAD_SIZE_MAX,
        }
    }
}

/// Control query corresponding to `Control(sout_mux_t *, int, va_list)`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum PsControlQuery {
    CanAddStreamWhileMuxing,
    GetMime,
    Unknown(i32),
}

/// Control response returned by `PsMuxer::control`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PsControlReply {
    CanAddStreamWhileMuxing(bool),
    Mime(String),
}

/// Internal multiplexer state (`sout_mux_sys_t`).
#[derive(Debug, Clone)]
pub struct SoutMuxSys {
    /// Unused MPEG audio stream IDs (`0xc0..=0xcf`).
    pub stream_id_mpga: [bool; 16],
    /// Unused MPEG/AVC/HEVC/VVC video stream IDs (`0xe0..=0xef`).
    pub stream_id_mpgv: [bool; 16],
    /// Unused A/52 (AC-3) private sub-stream IDs (`0x80..=0x87`).
    pub stream_id_a52: [bool; 8],
    /// Unused DVD SPU private sub-stream IDs (`0x20..=0x3f`).
    pub stream_id_spu: [bool; 32],
    /// Unused DTS private sub-stream IDs (`0x88..=0x8f`).
    pub stream_id_dts: [bool; 8],
    /// Unused DVD LPCM private sub-stream IDs (`0xa0..=0xaf`).
    pub stream_id_lpcm: [bool; 16],

    pub audio_bound: i32,
    pub video_bound: i32,
    pub pes_count: i64,
    pub system_header: i32,
    pub dts_delay: VlcTick,
    /// Upper-bound mux rate in units of 50 bytes/second.
    pub rate_bound: i32,

    pub instant_bitrate: i64,
    pub instant_size: i64,
    pub instant_dts: VlcTick,

    pub mpeg2: bool,
    pub pes_max_size: usize,

    pub psm_version: i32,
    pub crc32_table: [u32; 256],
}

impl SoutMuxSys {
    /// Initialize `sout_mux_sys_t` state from `PsMuxConfig` (`Open`).
    pub fn new(config: &PsMuxConfig) -> Self {
        let mut sys = Self {
            stream_id_mpga: [true; 16],
            stream_id_mpgv: [true; 16],
            stream_id_a52: [true; 8],
            stream_id_spu: [true; 32],
            stream_id_dts: [true; 8],
            stream_id_lpcm: [true; 16],
            audio_bound: 0,
            video_bound: 0,
            pes_count: 0,
            system_header: 0,
            dts_delay: vlc_tick_from_ms(config.dts_delay_ms),
            rate_bound: 0,
            instant_bitrate: 0,
            instant_size: 0,
            instant_dts: 0,
            mpeg2: config.mux_name != "mpeg1",
            pes_max_size: config.pes_max_size,
            psm_version: 0,
            crc32_table: [0u32; 256],
        };

        if sys.mpeg2 {
            sys.crc32_table = build_mpeg2_crc32_table();
        }

        sys
    }
}

/// MPEG-PS / MPEG-1 System multiplexer (`ps.c`).
#[derive(Debug, Clone)]
pub struct PsMuxer {
    pub sys: SoutMuxSys,
    pub inputs: Vec<PsInput>,
}

impl PsMuxer {
    /// Open and initialize a new MPEG-PS multiplexer (`Open`).
    pub fn open(config: PsMuxConfig) -> Self {
        Self {
            sys: SoutMuxSys::new(&config),
            inputs: Vec::new(),
        }
    }

    /// Close the multiplexer and emit the trailing MPEG program end code (`Close`).
    pub fn close(self) -> VlcFrame {
        VlcFrame::new(PS_PROGRAM_END_CODE.to_vec())
    }

    /// Handle muxer control queries (`Control`).
    pub fn control(&self, query: PsControlQuery) -> VlcResult<PsControlReply> {
        match query {
            PsControlQuery::CanAddStreamWhileMuxing => {
                Ok(PsControlReply::CanAddStreamWhileMuxing(true))
            }
            PsControlQuery::GetMime => Ok(PsControlReply::Mime(PS_MIME_TYPE.to_string())),
            PsControlQuery::Unknown(code) => Err(VlcError::Generic(format!(
                "unsupported PS mux control query: {code}"
            ))),
        }
    }

    /// Register a new elementary stream (`AddStream`), returning its input index.
    pub fn add_stream(&mut self, fmt: EsFormat) -> VlcResult<usize> {
        let mut stream_type: u8 = 0x81;
        let stream_id: i32;

        match fmt.codec {
            VLC_CODEC_MPGV | VLC_CODEC_MP2V | VLC_CODEC_MP1V => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpgv, 0xe0, 0xef);
                stream_type = 0x02; // ISO/IEC 13818 Video
            }
            VLC_CODEC_MP4V => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpgv, 0xe0, 0xef);
                stream_type = 0x10;
            }
            VLC_CODEC_H264 => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpgv, 0xe0, 0xef);
                stream_type = 0x1b;
            }
            VLC_CODEC_HEVC => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpgv, 0xe0, 0xef);
                stream_type = 0x24;
            }
            VLC_CODEC_VVC => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpgv, 0xe0, 0xef);
                stream_type = 0x33;
            }
            VLC_CODEC_DVD_LPCM => {
                let sub = stream_id_get(&mut self.sys.stream_id_lpcm, 0xa0, 0xaf);
                stream_id = if sub < 0 { -1 } else { 0xbd00 | sub };
            }
            VLC_CODEC_DTS => {
                let sub = stream_id_get(&mut self.sys.stream_id_dts, 0x88, 0x8f);
                stream_id = if sub < 0 { -1 } else { 0xbd00 | sub };
            }
            VLC_CODEC_A52 => {
                let sub = stream_id_get(&mut self.sys.stream_id_a52, 0x80, 0x87);
                stream_id = if sub < 0 { -1 } else { 0xbd00 | sub };
            }
            VLC_CODEC_MPGA => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpga, 0xc0, 0xcf);
                stream_type = 0x03; // ISO/IEC 11172 Audio
            }
            VLC_CODEC_MP4A => {
                if fmt.original_fourcc == FOURCC_ADTS {
                    stream_type = 0x0f; // ISO/IEC 13818-7
                } else if fmt.original_fourcc == FOURCC_LATM {
                    stream_type = 0x11; // ISO/IEC 14496-3
                } else {
                    return Err(VlcError::Unsupported(
                        "MP4A stream requires ADTS or LATM original_fourcc".to_string(),
                    ));
                }
                stream_id = stream_id_get(&mut self.sys.stream_id_mpga, 0xc0, 0xcf);
            }
            VLC_CODEC_MPEGH => {
                stream_id = stream_id_get(&mut self.sys.stream_id_mpga, 0xc0, 0xcf);
                stream_type = 0x2d; // ISO/IEC 23008-3 Main
            }
            VLC_CODEC_SPU => {
                let sub = stream_id_get(&mut self.sys.stream_id_spu, 0x20, 0x3f);
                stream_id = if sub < 0 { -1 } else { 0xbd00 | sub };
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported PS mux codec: {other}"
                )));
            }
        }

        if stream_id < 0 {
            return Err(VlcError::Generic(
                "no free PS stream IDs remaining for codec".to_string(),
            ));
        }

        let max_buff_size = match fmt.cat {
            EsCategory::Audio => {
                self.sys.audio_bound += 1;
                4 * 1024
            }
            EsCategory::Video => {
                self.sys.video_bound += 1;
                400 * 1024
            }
            _ => 4 * 1024,
        };

        self.sys.instant_bitrate += fmt.bitrate + 1000;
        self.sys.rate_bound += ((fmt.bitrate * 2) / (8 * 50)) as i32;
        self.sys.psm_version += 1;

        let lang = fmt
            .language
            .as_deref()
            .and_then(find_iso639_2t)
            .unwrap_or([0, 0, 0]);

        let index = self.inputs.len();
        self.inputs.push(PsInput {
            fmt,
            fifo: VecDeque::new(),
            stream: PsStream {
                stream_id,
                stream_type,
                max_buff_size,
                lang,
                dts: -1,
            },
        });
        Ok(index)
    }

    /// Remove a previously added stream (`DelStream`).
    pub fn del_stream(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.inputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "stream index {index} out of bounds"
            )));
        }
        let input = self.inputs.remove(index);
        let stream_id = input.stream.stream_id;

        // Release all stream IDs allocated by `add_stream` so repeated add/del does not leak IDs.
        match input.fmt.codec {
            VLC_CODEC_MPGV
            | VLC_CODEC_MP2V
            | VLC_CODEC_MP1V
            | VLC_CODEC_MP4V
            | VLC_CODEC_H264
            | VLC_CODEC_HEVC
            | VLC_CODEC_VVC => {
                stream_id_release(&mut self.sys.stream_id_mpgv, 0xe0, stream_id);
            }
            VLC_CODEC_DVD_LPCM => {
                stream_id_release(&mut self.sys.stream_id_lpcm, 0xa0, stream_id & 0xff);
            }
            VLC_CODEC_DTS => {
                stream_id_release(&mut self.sys.stream_id_dts, 0x88, stream_id & 0xff);
            }
            VLC_CODEC_A52 => {
                stream_id_release(&mut self.sys.stream_id_a52, 0x80, stream_id & 0xff);
            }
            VLC_CODEC_MPGA | VLC_CODEC_MP4A | VLC_CODEC_MPEGH => {
                stream_id_release(&mut self.sys.stream_id_mpga, 0xc0, stream_id);
            }
            VLC_CODEC_SPU => {
                stream_id_release(&mut self.sys.stream_id_spu, 0x20, stream_id & 0xff);
            }
            _ => {}
        }

        match input.fmt.cat {
            EsCategory::Audio => self.sys.audio_bound -= 1,
            EsCategory::Video => self.sys.video_bound -= 1,
            _ => {}
        }

        self.sys.instant_bitrate -= input.fmt.bitrate + 1000;
        self.sys.rate_bound -= ((input.fmt.bitrate * 2) / (8 * 50)) as i32;
        self.sys.psm_version += 1;

        Ok(())
    }

    /// Push a raw elementary stream frame into an input stream's FIFO.
    pub fn push_frame(&mut self, index: usize, frame: VlcFrame) -> VlcResult<()> {
        let input = self.inputs.get_mut(index).ok_or_else(|| {
            VlcError::InvalidArg(format!("stream index {index} out of bounds"))
        })?;
        input.fifo.push_back(frame);
        Ok(())
    }

    /// Select the next non-empty stream with the smallest front DTS (`sout_MuxGetStream`).
    pub fn select_next_stream(&self) -> Option<(usize, VlcTick)> {
        let mut best_idx = None;
        let mut best_dts = i64::MAX;

        for (i, input) in self.inputs.iter().enumerate() {
            if let Some(front) = input.fifo.front() {
                if front.dts < best_dts {
                    best_dts = front.dts;
                    best_idx = Some(i);
                }
            }
        }

        best_idx.map(|i| (i, best_dts))
    }

    /// Multiplex all currently queued frames into MPEG-PS packets (`Mux`).
    pub fn mux(&mut self) -> VlcResult<Vec<VlcFrame>> {
        let mut out = Vec::new();

        while let Some((stream_idx, dts)) = self.select_next_stream() {
            self.inputs[stream_idx].stream.dts = dts;

            let mut packet_group: Vec<VlcFrame> = Vec::new();

            // Write PackHeader every 30 PES packets.
            if self.sys.pes_count % 30 == 0 {
                let nb_inputs = self.inputs.len();
                let mut mindts = i64::MAX;
                // Compute minimum active DTS across non-SPU inputs (fixes C's loop variable typo).
                for inp in &self.inputs {
                    if inp.fmt.cat == EsCategory::Spu && nb_inputs > 1 {
                        continue;
                    }
                    if inp.stream.dts >= 0 && mindts > inp.stream.dts {
                        mindts = inp.stream.dts;
                    }
                }

                if mindts != i64::MAX && mindts > self.sys.instant_dts {
                    if self.sys.instant_size != 0
                        && dts - self.sys.instant_dts > vlc_tick_from_sec(1)
                    {
                        let instant = self.sys.instant_size * 8 * CLOCK_FREQ
                            / (dts - self.sys.instant_dts);
                        self.sys.instant_bitrate = (self.sys.instant_bitrate + instant) / 2;
                        self.sys.instant_size = 0;
                        self.sys.instant_dts = dts;
                    } else if self.sys.instant_size == 0 {
                        self.sys.instant_dts = dts;
                    }

                    packet_group.push(self.build_pack_header(dts));
                }
            }

            // Write SystemHeader every 300 PES packets.
            if self.sys.pes_count % 300 == 0 {
                packet_group.push(self.build_system_header(dts));
                for pk in &mut packet_group {
                    pk.flags |= BLOCK_FLAG_HEADER;
                }
            }

            // Write ProgramStreamMap every 300 PES packets in MPEG-2 mode.
            if self.sys.mpeg2 && self.sys.pes_count % 300 == 0 {
                packet_group.push(self.build_psm(dts));
            }

            let (data_frame, fmt, stream_id) = {
                let inp = &mut self.inputs[stream_idx];
                let frame = inp
                    .fifo
                    .pop_front()
                    .ok_or_else(|| VlcError::Generic("unexpected empty input fifo".to_string()))?;
                (frame, inp.fmt.clone(), inp.stream.stream_id)
            };

            let pes_frames = es_to_pes(
                data_frame,
                &fmt,
                stream_id,
                self.sys.mpeg2,
                false,
                0,
                self.sys.pes_max_size,
                0,
            );
            packet_group.extend(pes_frames);

            for pk in &packet_group {
                self.sys.instant_size += pk.data.len() as i64;
            }

            out.extend(packet_group);
            self.sys.pes_count += 1;
        }

        Ok(out)
    }

    /// Encode an MPEG-1 or MPEG-2 Pack Header (`MuxWritePackHeader`).
    pub fn build_pack_header(&self, dts: VlcTick) -> VlcFrame {
        let scr = to_scale_nz(dts - self.sys.dts_delay);
        let mut bits = BitsBuffer::with_size(14);

        bits.write(32, PS_PACK_START_CODE as u64);

        // Spec requires rounding mux rate upwards in units of 50 bytes/sec.
        let mux_rate = ((self.sys.instant_bitrate + 8 * 50 - 1) / (8 * 50)).max(0) as u64;

        if self.sys.mpeg2 {
            bits.write(2, 0x01);
        } else {
            bits.write(4, 0x02);
        }

        bits.write(3, ((scr >> 30) & 0x07) as u64);
        bits.write(1, 1); // marker
        bits.write(15, ((scr >> 15) & 0x7fff) as u64);
        bits.write(1, 1); // marker
        bits.write(15, (scr & 0x7fff) as u64);
        bits.write(1, 1); // marker

        if self.sys.mpeg2 {
            bits.write(9, 0); // SCR extension
        }
        bits.write(1, 1); // marker

        bits.write(22, mux_rate);
        bits.write(1, 1); // marker

        if self.sys.mpeg2 {
            bits.write(1, 1); // marker
            bits.write(5, 0x1f); // reserved
            bits.write(3, 0); // stuffing length
        }

        let len = if self.sys.mpeg2 { 14 } else { 12 };
        let mut data = bits.into_vec();
        data.truncate(len);

        let mut frame = VlcFrame::new(data);
        frame.pts = dts;
        frame.dts = dts;
        frame
    }

    /// Encode an MPEG System Header (`MuxWriteSystemHeader`).
    pub fn build_system_header(&self, dts: VlcTick) -> VlcFrame {
        let nb_private = self
            .inputs
            .iter()
            .filter(|inp| (inp.stream.stream_id & 0xff00) == 0xbd00)
            .count();

        // Private stream 1 (0xbd) is declared once in the system header.
        let nb_stream = self.inputs.len() - if nb_private > 0 { nb_private - 1 } else { 0 };
        let hdr_size = 12 + nb_stream * 3;
        let mut bits = BitsBuffer::with_size(hdr_size);

        let rate_bound = self.sys.rate_bound.max(0) as u64;

        bits.write(32, PS_SYSTEM_HEADER_START_CODE as u64);
        bits.write(16, (12 - 6 + nb_stream * 3) as u64);
        bits.write(1, 1); // marker bit
        bits.write(22, rate_bound);
        bits.write(1, 1); // marker bit

        bits.write(6, self.sys.audio_bound.max(0) as u64);
        bits.write(1, 0); // fixed flag
        bits.write(1, 0); // CSPS flag
        bits.write(1, 0); // system audio lock flag
        bits.write(1, 0); // system video lock flag
        bits.write(1, 1); // marker bit

        bits.write(5, self.sys.video_bound.max(0) as u64);
        bits.write(1, 1); // packet rate restriction flag
        bits.write(7, 0xff); // reserved bits

        let mut emitted_private = false;
        for inp in &self.inputs {
            let stream = &inp.stream;
            if (stream.stream_id & 0xff00) == 0xbd00 {
                if emitted_private {
                    continue;
                }
                emitted_private = true;
                bits.write(8, 0xbd);
            } else {
                bits.write(8, (stream.stream_id & 0xff) as u64);
            }

            bits.write(2, 0x03); // reserved
            if inp.fmt.cat == EsCategory::Video {
                bits.write(1, 1);
                bits.write(13, (stream.max_buff_size / 1024) as u64);
            } else {
                bits.write(1, 0);
                bits.write(13, (stream.max_buff_size / 128) as u64);
            }
        }

        let mut frame = VlcFrame::new(bits.into_vec());
        frame.dts = dts;
        frame.pts = dts;
        frame
    }

    /// Encode an MPEG-2 Program Stream Map (`MuxWritePSM`).
    pub fn build_psm(&self, dts: VlcTick) -> VlcFrame {
        let mut es_map_size = 0usize;
        for inp in &self.inputs {
            es_map_size += 4;
            if inp.stream.lang[0] != 0 {
                es_map_size += 6;
            }
        }

        let psm_size = 16 + es_map_size;
        let mut bits = BitsBuffer::with_size(psm_size);

        bits.write(32, PS_PSM_START_CODE as u64);
        bits.write(16, (psm_size - 6) as u64);
        bits.write(1, 1); // current_next_indicator
        bits.write(2, 0x0f); // reserved (low 2 bits = 0b11)
        bits.write(5, self.sys.psm_version.max(0) as u64);
        bits.write(7, 0xff); // reserved (low 7 bits = 0x7f)
        bits.write(1, 1); // marker

        bits.write(16, 0); // program_stream_info_length
        bits.write(16, es_map_size as u64); // elementary_stream_map_length

        for inp in &self.inputs {
            let stream = &inp.stream;
            bits.write(8, stream.stream_type as u64);
            bits.write(8, (stream.stream_id & 0xff) as u64);

            if stream.lang[0] != 0 {
                bits.write(16, 6); // elementary_stream_info_length
                bits.write(8, 0x0a); // ISO 639 language descriptor tag
                bits.write(8, 4); // descriptor_length
                bits.write(8, stream.lang[0] as u64);
                bits.write(8, stream.lang[1] as u64);
                bits.write(8, stream.lang[2] as u64);
                bits.write(8, 0); // audio type: undefined
            } else {
                bits.write(16, 0);
            }
        }

        // Compute MPEG-2 CRC32 across the entire zero-padded PSM buffer before writing CRC.
        let mut crc: u32 = 0xffff_ffff;
        for &byte in bits.as_slice() {
            let idx = (((crc >> 24) as u8) ^ byte) as usize;
            crc = (crc << 8) ^ self.sys.crc32_table[idx];
        }
        bits.write(32, crc as u64);

        let mut frame = VlcFrame::new(bits.into_vec());
        frame.dts = dts;
        frame.pts = dts;
        frame
    }
}

/// Initialize all entries of a stream-ID availability table to `true` (`StreamIdInit`).
pub fn stream_id_init(id: &mut [bool]) {
    id.fill(true);
}

/// Allocate the first available stream ID in `[id_min..=id_max]` (`StreamIdGet`).
pub fn stream_id_get(id: &mut [bool], id_min: i32, id_max: i32) -> i32 {
    if id_max < id_min {
        return -1;
    }
    let span = (id_max - id_min) as usize;
    for (i, slot) in id.iter_mut().enumerate().take(span + 1) {
        if *slot {
            *slot = false;
            return id_min + i as i32;
        }
    }
    -1
}

/// Release a previously allocated stream ID back into the pool (`StreamIdRelease`).
pub fn stream_id_release(id: &mut [bool], id_min: i32, stream_id: i32) {
    let idx = stream_id - id_min;
    if idx >= 0 && (idx as usize) < id.len() {
        id[idx as usize] = true;
    }
}

/// Build the MPEG-2 CRC-32 lookup table (`0x04c11db7` polynomial) as in `ps.c:Open`.
pub fn build_mpeg2_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut k = 0u32;
        let mut j = (i << 24) | 0x0080_0000;
        while j != 0x8000_0000 {
            k = (k << 1)
                ^ if ((k ^ j) & 0x8000_0000) != 0 {
                    0x04c1_1db7
                } else {
                    0
                };
            j <<= 1;
        }
        table[i as usize] = k;
    }
    table
}

/// Write a single PES packet header (`PESHeader` from `modules/mux/mpeg/pes.c`).
#[allow(clippy::too_many_arguments)]
pub fn pes_header(
    pts: Ts90Khz,
    dts: Ts90Khz,
    es_size: usize,
    fmt: &EsFormat,
    mut stream_id: i32,
    mpeg2: bool,
    data_alignment: bool,
    mut header_size: usize,
) -> Vec<u8> {
    let mut extra = 0usize;
    let mut private_id: i32 = -1;
    let mut stream_id_extension: u8 = 0;

    if (stream_id >> 8) == PES_PRIVATE_STREAM_1 as i32 {
        private_id = stream_id & 0xff;
        stream_id = PES_PRIVATE_STREAM_1 as i32;
        extra = 1;
        if (private_id & 0xf0) == 0x80 {
            extra += 3;
        }
    } else if (stream_id >> 8) == PES_EXTENDED_STREAM_ID as i32 {
        stream_id_extension = (stream_id & 0x7f) as u8;
        stream_id = PES_EXTENDED_STREAM_ID as i32;
    }

    let mut bits = BitsBuffer::with_size(50);
    bits.write(24, 0x01);
    bits.write(8, (stream_id & 0xff) as u64);

    let sid = (stream_id & 0xff) as u8;
    match sid {
        PES_PROGRAM_STREAM_MAP
        | PES_PADDING
        | PES_PRIVATE_STREAM_2
        | PES_ECM
        | PES_EMM
        | PES_PROGRAM_STREAM_DIRECTORY
        | PES_DSMCC_STREAM
        | PES_ITU_T_H222_1_TYPE_E_STREAM => {
            bits.write(16, es_size as u64);
            bits.align();
            let n = bits.bytes_written();
            let mut out = bits.into_vec();
            out.truncate(n);
            return out;
        }
        _ => {}
    }

    if mpeg2 {
        let mut pes_extension_flag = false;
        let pts_dts: u8 = if pts > 0
            && dts > 0
            && (pts != dts
                || (fmt.cat == EsCategory::Video
                    && fmt.codec != VLC_CODEC_MPGV
                    && fmt.codec != VLC_CODEC_MP2V
                    && fmt.codec != VLC_CODEC_MP1V))
        {
            if header_size == 0 {
                header_size = 0x0a;
            }
            0x03
        } else if pts > 0 {
            if header_size == 0 {
                header_size = 0x05;
            }
            0x02
        } else {
            0x00
        };

        if sid == PES_EXTENDED_STREAM_ID {
            pes_extension_flag = true;
            header_size += 2;
        }
        if pes_extension_flag {
            header_size += 1;
        }

        if es_size > PES_PAYLOAD_SIZE_MAX {
            bits.write(16, 0);
        } else {
            bits.write(16, (es_size + extra + 3 + header_size) as u64);
        }

        bits.write(2, 0x02); // MPEG-2 ID
        bits.write(2, 0x00); // scrambling control
        bits.write(1, 0x00); // priority
        bits.write(1, u64::from(data_alignment));
        bits.write(1, 0x00); // copyright
        bits.write(1, 0x00); // original or copy

        bits.write(2, pts_dts as u64);
        bits.write(1, 0x00); // ESCR
        bits.write(1, 0x00); // ES rate
        bits.write(1, 0x00); // DSM trick mode
        bits.write(1, 0x00); // additional copy info
        bits.write(1, 0x00); // PES CRC
        bits.write(1, u64::from(pes_extension_flag));
        bits.write(8, header_size as u64);

        if (pts_dts & 0x02) != 0 {
            bits.write(4, pts_dts as u64);
            bits.write(3, ((pts >> 30) & 0x07) as u64);
            bits.write(1, 0x01);
            bits.write(15, ((pts >> 15) & 0x7fff) as u64);
            bits.write(1, 0x01);
            bits.write(15, (pts & 0x7fff) as u64);
            bits.write(1, 0x01);
            header_size = header_size.saturating_sub(5);
        }

        if (pts_dts & 0x01) != 0 {
            bits.write(4, 0x01);
            bits.write(3, ((dts >> 30) & 0x07) as u64);
            bits.write(1, 0x01);
            bits.write(15, ((dts >> 15) & 0x7fff) as u64);
            bits.write(1, 0x01);
            bits.write(15, (dts & 0x7fff) as u64);
            bits.write(1, 0x01);
            header_size = header_size.saturating_sub(5);
        }

        if pes_extension_flag {
            bits.write(1, 0x00); // PES_private_data_flag
            bits.write(1, 0x00); // pack_header_field_flag
            bits.write(1, 0x00); // program_packet_sequence_counter_flag
            bits.write(1, 0x00); // P-STD_buffer_flag
            bits.write(3, 0x07); // reserved
            bits.write(1, 0x01); // PES_extension_flag_2
            if sid == PES_EXTENDED_STREAM_ID {
                bits.write(1, 0x01); // marker
                bits.write(7, 0x01); // PES_extension_field_length
                bits.write(1, 0x01); // stream_id_extension_flag
                bits.write(7, stream_id_extension as u64);
                header_size = header_size.saturating_sub(2);
            }
            header_size = header_size.saturating_sub(1);
        }

        while header_size > 0 {
            bits.write(8, 0xff);
            header_size -= 1;
        }
    } else {
        let pts_dts: u8;
        if pts > 0 && dts > 0 && (pts != dts || fmt.cat == EsCategory::Video) {
            bits.write(16, (es_size + extra + 10) as u64);
            pts_dts = 0x03;
        } else if pts > 0 {
            bits.write(16, (es_size + extra + 5) as u64);
            pts_dts = 0x02;
        } else {
            bits.write(16, (es_size + extra + 1) as u64);
            pts_dts = 0x00;
        }

        if (pts_dts & 0x02) != 0 {
            bits.write(4, pts_dts as u64);
            bits.write(3, ((pts >> 30) & 0x07) as u64);
            bits.write(1, 0x01);
            bits.write(15, ((pts >> 15) & 0x7fff) as u64);
            bits.write(1, 0x01);
            bits.write(15, (pts & 0x7fff) as u64);
            bits.write(1, 0x01);
        }
        if (pts_dts & 0x01) != 0 {
            bits.write(4, 0x01);
            bits.write(3, ((dts >> 30) & 0x07) as u64);
            bits.write(1, 0x01);
            bits.write(15, ((dts >> 15) & 0x7fff) as u64);
            bits.write(1, 0x01);
            bits.write(15, (dts & 0x7fff) as u64);
            bits.write(1, 0x01);
        }
        if pts_dts == 0 {
            bits.write(8, 0x0f);
        }
    }

    bits.align();
    if sid == PES_PRIVATE_STREAM_1 && private_id != -1 {
        bits.write(8, (private_id & 0xff) as u64);
        if (private_id & 0xf0) == 0x80 {
            bits.write(24, 0); // AC-3 / DTS sub-header placeholder
        }
    }
    bits.align();

    let n = bits.bytes_written();
    let mut out = bits.into_vec();
    out.truncate(n);
    out
}

/// Encapsulate an elementary stream frame into one or more PES packets (`EStoPES`).
#[allow(clippy::too_many_arguments)]
pub fn es_to_pes(
    es: VlcFrame,
    fmt: &EsFormat,
    stream_id: i32,
    mpeg2: bool,
    data_alignment: bool,
    header_size: usize,
    mut max_pes_size: usize,
    ts_offset: VlcTick,
) -> Vec<VlcFrame> {
    if max_pes_size == 0 || (fmt.cat != EsCategory::Video && max_pes_size > PES_PAYLOAD_SIZE_MAX) {
        max_pes_size = PES_PAYLOAD_SIZE_MAX;
    }

    let mut pts: Ts90Khz = if es.pts != VLC_TICK_INVALID {
        to_scale_nz(es.pts - ts_offset)
    } else {
        0
    };
    let mut dts: Ts90Khz = if es.dts != VLC_TICK_INVALID {
        to_scale_nz(es.dts - ts_offset)
    } else {
        0
    };

    let mut packets: Vec<VlcFrame> = Vec::new();
    let mut offset = 0usize;
    let total_len = es.data.len();

    loop {
        let remaining = total_len - offset;
        let payload_len = remaining.min(max_pes_size);
        let hdr = pes_header(
            pts,
            dts,
            payload_len,
            fmt,
            stream_id,
            mpeg2,
            data_alignment,
            header_size,
        );
        // Only the first PES packet carries PTS/DTS.
        pts = 0;
        dts = 0;

        let mut buf = Vec::with_capacity(hdr.len() + payload_len);
        buf.extend_from_slice(&hdr);
        if payload_len > 0 {
            buf.extend_from_slice(&es.data[offset..offset + payload_len]);
        }

        let mut pkt = VlcFrame::new(buf);
        if packets.is_empty() {
            pkt.pts = es.pts;
            pkt.dts = es.dts;
            pkt.length = es.length;
            pkt.flags = es.flags;
            pkt.nb_samples = es.nb_samples;
        } else {
            pkt.pts = 0;
            pkt.dts = 0;
            pkt.length = 0;
        }
        packets.push(pkt);

        offset += payload_len;
        if offset >= total_len {
            break;
        }
    }

    let count = packets.len() as i64;
    if count > 0 {
        let mut block_dts = packets[0].dts;
        let seg_len = packets[0].length / count;
        for pkt in &mut packets {
            pkt.dts = block_dts;
            pkt.length = seg_len;
            block_dts += seg_len;
        }
    }

    packets
}

/// Resolve an ISO-639 language string to its 3-byte ISO-639-2/T code (`vlc_find_iso639(..., false)`).
pub fn find_iso639_2t(code: &str) -> Option<[u8; 3]> {
    const TABLE: &[(&str, &str, &str)] = &[
        ("ar", "ara", "ara"),
        ("bg", "bul", "bul"),
        ("ca", "cat", "cat"),
        ("cs", "ces", "cze"),
        ("da", "dan", "dan"),
        ("de", "deu", "ger"),
        ("el", "ell", "gre"),
        ("en", "eng", "eng"),
        ("es", "spa", "spa"),
        ("et", "est", "est"),
        ("fi", "fin", "fin"),
        ("fr", "fra", "fre"),
        ("he", "heb", "heb"),
        ("hi", "hin", "hin"),
        ("hr", "hrv", "hrv"),
        ("hu", "hun", "hun"),
        ("id", "ind", "ind"),
        ("is", "isl", "ice"),
        ("it", "ita", "ita"),
        ("ja", "jpn", "jpn"),
        ("ko", "kor", "kor"),
        ("lt", "lit", "lit"),
        ("lv", "lav", "lav"),
        ("nb", "nob", "nob"),
        ("nl", "nld", "dut"),
        ("nn", "nno", "nno"),
        ("no", "nor", "nor"),
        ("pl", "pol", "pol"),
        ("pt", "por", "por"),
        ("ro", "ron", "rum"),
        ("ru", "rus", "rus"),
        ("sk", "slk", "slo"),
        ("sl", "slv", "slv"),
        ("sr", "srp", "srp"),
        ("sv", "swe", "swe"),
        ("th", "tha", "tha"),
        ("tr", "tur", "tur"),
        ("uk", "ukr", "ukr"),
        ("vi", "vie", "vie"),
        ("zh", "zho", "chi"),
    ];

    let trimmed = code.trim();
    if trimmed.len() == 2 {
        for &(iso1, iso2t, _) in TABLE {
            if trimmed.eq_ignore_ascii_case(iso1) {
                let b = iso2t.as_bytes();
                return Some([b[0], b[1], b[2]]);
            }
        }
        return None;
    }

    if trimmed.len() == 3 && trimmed.bytes().all(|b| b.is_ascii_alphabetic()) {
        for &(_, iso2t, iso2b) in TABLE {
            if trimmed.eq_ignore_ascii_case(iso2b) || trimmed.eq_ignore_ascii_case(iso2t) {
                let b = iso2t.as_bytes();
                return Some([b[0], b[1], b[2]]);
            }
        }
        // Fallback: preserve lowercase 3-letter ISO-639-2 code if valid ASCII letters.
        let lower = trimmed.to_ascii_lowercase();
        let b = lower.as_bytes();
        return Some([b[0], b[1], b[2]]);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_id_pool_allocate_and_release() {
        let mut pool = [false; 4];
        stream_id_init(&mut pool);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), 0xe0);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), 0xe1);
        stream_id_release(&mut pool, 0xe0, 0xe0);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), 0xe0);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), 0xe2);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), 0xe3);
        assert_eq!(stream_id_get(&mut pool, 0xe0, 0xe3), -1);
    }

    #[test]
    fn open_control_add_del_stream_and_close() {
        let mut mux = PsMuxer::open(PsMuxConfig::default());
        assert!(mux.sys.mpeg2);
        assert_eq!(mux.sys.dts_delay, vlc_tick_from_ms(200));
        assert_eq!(
            mux.control(PsControlQuery::CanAddStreamWhileMuxing).unwrap(),
            PsControlReply::CanAddStreamWhileMuxing(true)
        );
        assert_eq!(
            mux.control(PsControlQuery::GetMime).unwrap(),
            PsControlReply::Mime("video/mpeg".to_string())
        );

        let mut vfmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        vfmt.bitrate = 2_000_000;
        let v_idx = mux.add_stream(vfmt).unwrap();
        assert_eq!(mux.inputs[v_idx].stream.stream_id, 0xe0);
        assert_eq!(mux.inputs[v_idx].stream.stream_type, 0x1b);
        assert_eq!(mux.sys.video_bound, 1);

        let mut afmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_A52);
        afmt.bitrate = 192_000;
        afmt.language = Some("en".to_string());
        let a_idx = mux.add_stream(afmt).unwrap();
        assert_eq!(mux.inputs[a_idx].stream.stream_id, 0xbd80);
        assert_eq!(mux.inputs[a_idx].stream.lang, *b"eng");
        assert_eq!(mux.sys.audio_bound, 1);

        mux.del_stream(a_idx).unwrap();
        assert_eq!(mux.sys.audio_bound, 0);
        assert!(mux.sys.stream_id_a52[0]);

        let end = mux.close();
        assert_eq!(end.data, PS_PROGRAM_END_CODE);
    }

    #[test]
    fn mux_emits_pack_system_psm_and_pes_headers() {
        let mut mux = PsMuxer::open(PsMuxConfig::default());
        let mut vfmt = EsFormat::new(EsCategory::Video, VLC_CODEC_MPGV);
        vfmt.bitrate = 1_000_000;
        vfmt.language = Some("fr".to_string());
        let idx = mux.add_stream(vfmt).unwrap();

        let mut frame = VlcFrame::new(vec![0xaa, 0xbb, 0xcc, 0xdd]);
        frame.pts = vlc_tick_from_ms(500);
        frame.dts = vlc_tick_from_ms(500);
        mux.push_frame(idx, frame).unwrap();

        let packets = mux.mux().unwrap();
        // First PES (pes_count == 0) emits: PackHeader, SystemHeader, PSM, PES packet.
        assert_eq!(packets.len(), 4);
        assert_eq!(&packets[0].data[0..4], &[0x00, 0x00, 0x01, 0xba]);
        assert_eq!(packets[0].data.len(), 14);
        assert_ne!(packets[0].flags & BLOCK_FLAG_HEADER, 0);

        assert_eq!(&packets[1].data[0..4], &[0x00, 0x00, 0x01, 0xbb]);
        assert_eq!(packets[1].data.len(), 15);
        assert_ne!(packets[1].flags & BLOCK_FLAG_HEADER, 0);

        assert_eq!(&packets[2].data[0..4], &[0x00, 0x00, 0x01, 0xbc]);
        // PSM size: 16 base + 4 (stream) + 6 (ISO639 lang descriptor) = 26 bytes.
        assert_eq!(packets[2].data.len(), 26);
        // Verify trailing 4 bytes match ps.c's CRC32 computation over zero-padded PSM buffer.
        let mut psm_zeroed = packets[2].data.clone();
        psm_zeroed[22..26].fill(0);
        let mut expected_crc: u32 = 0xffff_ffff;
        for &b in &psm_zeroed {
            let i = (((expected_crc >> 24) as u8) ^ b) as usize;
            expected_crc = (expected_crc << 8) ^ mux.sys.crc32_table[i];
        }
        let actual_crc = u32::from_be_bytes([
            packets[2].data[22],
            packets[2].data[23],
            packets[2].data[24],
            packets[2].data[25],
        ]);
        assert_eq!(actual_crc, expected_crc);

        assert_eq!(&packets[3].data[0..4], &[0x00, 0x00, 0x01, 0xe0]);
        assert!(packets[3].data.ends_with(&[0xaa, 0xbb, 0xcc, 0xdd]));
    }

    #[test]
    fn es_to_pes_splits_large_payload_and_resolves_iso639() {
        assert_eq!(find_iso639_2t("EN"), Some(*b"eng"));
        assert_eq!(find_iso639_2t("ger"), Some(*b"deu"));
        assert_eq!(find_iso639_2t("invalid-code"), None);

        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let mut es = VlcFrame::new(vec![0x5a; 25]);
        es.pts = vlc_tick_from_ms(1000);
        es.dts = vlc_tick_from_ms(900);
        es.length = vlc_tick_from_ms(30);

        let pes = es_to_pes(es, &fmt, 0xe0, true, false, 0, 10, 0);
        assert_eq!(pes.len(), 3);
        assert_eq!(&pes[0].data[0..4], &[0x00, 0x00, 0x01, 0xe0]);
        assert_eq!(pes[0].dts, vlc_tick_from_ms(900));
        assert_eq!(pes[1].dts, vlc_tick_from_ms(910));
        assert_eq!(pes[2].dts, vlc_tick_from_ms(920));
        assert_eq!(pes[2].data.len() - 9, 5);
    }

    #[test]
    fn mpeg1_mode_pack_header_and_no_psm() {
        let cfg = PsMuxConfig {
            mux_name: "mpeg1".to_string(),
            dts_delay_ms: 200,
            pes_max_size: PES_PAYLOAD_SIZE_MAX,
        };
        let mut mux = PsMuxer::open(cfg);
        assert!(!mux.sys.mpeg2);

        let vfmt = EsFormat::new(EsCategory::Video, VLC_CODEC_MP1V);
        let idx = mux.add_stream(vfmt).unwrap();

        let mut frame = VlcFrame::new(vec![0x11, 0x22]);
        frame.pts = vlc_tick_from_ms(400);
        frame.dts = vlc_tick_from_ms(400);
        mux.push_frame(idx, frame).unwrap();

        let packets = mux.mux().unwrap();
        // MPEG-1 mode skips PSM: PackHeader (12 bytes), SystemHeader (15 bytes), PES.
        assert_eq!(packets.len(), 3);
        assert_eq!(packets[0].data.len(), 12);
        assert_eq!(&packets[0].data[0..4], &[0x00, 0x00, 0x01, 0xba]);
        assert_eq!(&packets[1].data[0..4], &[0x00, 0x00, 0x01, 0xbb]);
        assert_eq!(&packets[2].data[0..4], &[0x00, 0x00, 0x01, 0xe0]);
    }
}
