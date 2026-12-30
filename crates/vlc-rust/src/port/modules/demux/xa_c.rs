//! Pure-Rust port of `videolan/vlc` `modules/demux/xa.c` (`XA demuxer`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/xa.c` (plus `date_t` timing from `src/misc/mtime.c`,
//!   `VLC_CODEC_ADPCM_XA_EA` from `include/vlc_fourcc.h`, and `demux_vaControlHelper`
//!   semantics from `src/input/demux.c`).
//! - Copyright (C) 2005 Rémi Denis-Courmont
//! - Authors: Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later, per upstream VLC headers).

use std::io::{ErrorKind, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin ()` in `modules/demux/xa.c`.
pub const MODULE_NAME: &str = "xa";
pub const MODULE_DESCRIPTION: &str = "XA demuxer";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_DEMUX";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;

/// FourCC codec constant `VLC_CODEC_ADPCM_XA_EA` (`VLC_FOURCC('X','A','J', 0)`).
pub const VLC_CODEC_ADPCM_XA_EA: VlcFourcc = VlcFourcc::from_bytes(*b"XAJ\0");

/// Fixed size of the XA file header (`HEADER_LENGTH` in `modules/demux/xa.c`).
pub const HEADER_LENGTH: usize = 24;

/// Number of PCM samples represented by each EA ADPCM XA frame (`FRAME_LENGTH`).
pub const FRAME_LENGTH: u32 = 28;

/// Recognized 4-byte XA file magic signatures (`"XAI"`, `"XAJ"`, `"XA\0"` with NUL).
pub const XA_MAGIC_IDS: [&[u8; 4]; 3] = [b"XAI\0", b"XAJ\0", b"XA\0\0"];

/// Expected `wFormatTag` value in valid XA headers.
pub const XA_FORMAT_TAG_ADPCM: u16 = 1;

/// Demuxer step status codes mirroring `VLC_DEMUXER_*` in `include/vlc_demux.h`.
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// High-level demuxer step outcome corresponding to `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = VLC_DEMUXER_EGENERIC,
    Eof = VLC_DEMUXER_EOF,
    Success = VLC_DEMUXER_SUCCESS,
}

/// Parsed 24-byte EA XA header (`xa_header_t` in `modules/demux/xa.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XaHeader {
    pub xa_id: [u8; 4],
    pub size: u32,
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

impl XaHeader {
    /// Checks the 10-byte prefix heuristic used by `Open` in `modules/demux/xa.c`.
    ///
    /// Verifies that `peek` has at least 10 bytes, begins with one of `"XAI\0"`,
    /// `"XAJ\0"`, or `"XA\0\0"`, and has little-endian `wFormatTag == 1` at offset 8.
    pub fn probe(peek: &[u8]) -> bool {
        if peek.len() < 10 {
            return false;
        }
        let magic = [peek[0], peek[1], peek[2], peek[3]];
        if !XA_MAGIC_IDS.iter().any(|&m| *m == magic) {
            return false;
        }
        u16::from_le_bytes([peek[8], peek[9]]) == XA_FORMAT_TAG_ADPCM
    }

    /// Parses a 24-byte little-endian XA header buffer (`HEADER_LENGTH` bytes).
    pub fn parse(buf: &[u8; HEADER_LENGTH]) -> Self {
        Self {
            xa_id: [buf[0], buf[1], buf[2], buf[3]],
            size: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            format_tag: u16::from_le_bytes([buf[8], buf[9]]),
            channels: u16::from_le_bytes([buf[10], buf[11]]),
            samples_per_sec: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
            avg_bytes_per_sec: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            block_align: u16::from_le_bytes([buf[20], buf[21]]),
            bits_per_sample: u16::from_le_bytes([buf[22], buf[23]]),
        }
    }

    /// Serializes this header back into its 24-byte little-endian representation.
    pub fn to_bytes(self) -> [u8; HEADER_LENGTH] {
        let mut out = [0u8; HEADER_LENGTH];
        out[0..4].copy_from_slice(&self.xa_id);
        out[4..8].copy_from_slice(&self.size.to_le_bytes());
        out[8..10].copy_from_slice(&self.format_tag.to_le_bytes());
        out[10..12].copy_from_slice(&self.channels.to_le_bytes());
        out[12..16].copy_from_slice(&self.samples_per_sec.to_le_bytes());
        out[16..20].copy_from_slice(&self.avg_bytes_per_sec.to_le_bytes());
        out[20..22].copy_from_slice(&self.block_align.to_le_bytes());
        out[22..24].copy_from_slice(&self.bits_per_sample.to_le_bytes());
        out
    }

    /// Returns `true` if `xa_id` matches one of the recognized XA signatures.
    pub fn has_valid_magic(&self) -> bool {
        XA_MAGIC_IDS.iter().any(|&m| *m == self.xa_id)
    }
}

/// Bresenham fractional timestamp tracker mirroring `date_t` (`src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 1,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl VlcDate {
    /// Initializes a `VlcDate` (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the current timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, date: VlcTick) {
        self.date = date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Changes the clock divider while rescaling the remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            let scaled = (self.remainder as u64)
                .saturating_mul(divider_num as u64)
                / (self.divider_num as u64);
            self.remainder = scaled as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Advances the timestamp by `nb_samples` (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let den = self.divider_num as i128;
        let quot = (dividend / den) as i64;
        let rem = (dividend % den) as u32;

        self.date = self.date.saturating_add(quot);
        let rem_sum = (self.remainder as u64) + (rem as u64);
        if rem_sum >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.remainder = (rem_sum - self.divider_num as u64) as u32;
        } else {
            self.remainder = rem_sum as u32;
        }
        self.date
    }

    /// Rewinds the timestamp by `nb_samples` (`date_Decrement`).
    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let den = self.divider_num as i128;
        let quot = (dividend / den) as i64;
        let rem_adjust = (dividend % den) as u32;

        self.date = self.date.saturating_sub(quot);
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder =
                ((self.remainder as u64) + (self.divider_num as u64) - (rem_adjust as u64)) as u32;
        } else {
            self.remainder -= rem_adjust;
        }
        self.date
    }
}

/// Elementary stream audio format populated during `Open` (`es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XaEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub block_align: u32,
    pub bits_per_sample: u16,
    pub bitrate: u32,
}

/// Demuxed EA ADPCM XA packet with PCR metadata (`es_out_SetPCR` + `es_out_Send`).
#[derive(Debug, Clone, PartialEq)]
pub struct XaPacket {
    pub frame: VlcFrame,
    pub pcr: VlcTick,
}

/// Control queries forwarded to `demux_vaControlHelper` by `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControl {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
    GetNormalTime,
}

/// Typed reply returned by `XaDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Pure-Rust EA XA demuxer (`demux_sys_t` + `demux_t` in `modules/demux/xa.c`).
#[derive(Debug)]
pub struct XaDemuxer<R> {
    stream: R,
    stream_size: Option<u64>,
    pub format: XaEsFormat,
    pub data_size: u64,
    pub block_frames: u32,
    pub frame_size: u32,
    pub bitrate: u32,
    pub pts: VlcDate,
}

impl<R: Read + Seek> XaDemuxer<R> {
    /// Probes and opens an XA stream (`Open` in `modules/demux/xa.c`).
    pub fn open(mut stream: R) -> VlcResult<Self> {
        let start_pos = stream
            .stream_position()
            .map_err(|e| VlcError::Io(format!("stream tell failed: {e}")))?;
        let end_pos = stream
            .seek(SeekFrom::End(0))
            .map_err(|e| VlcError::Io(format!("stream size probe failed: {e}")))?;
        stream
            .seek(SeekFrom::Start(start_pos))
            .map_err(|e| VlcError::Io(format!("stream rewind failed: {e}")))?;

        let mut peek = [0u8; 10];
        let peeked = read_up_to(&mut stream, &mut peek)
            .map_err(|e| VlcError::Io(format!("peek failed: {e}")))?;
        stream
            .seek(SeekFrom::Start(start_pos))
            .map_err(|e| VlcError::Io(format!("stream rewind after peek failed: {e}")))?;

        if peeked < 10 || !XaHeader::probe(&peek[..peeked]) {
            return Err(VlcError::Generic("not a valid XA stream".to_string()));
        }

        let mut raw_hdr = [0u8; HEADER_LENGTH];
        let hdr_len = read_up_to(&mut stream, &mut raw_hdr)
            .map_err(|e| VlcError::Io(format!("header read failed: {e}")))?;
        if hdr_len < HEADER_LENGTH {
            return Err(VlcError::Generic("truncated XA header".to_string()));
        }

        let xa = XaHeader::parse(&raw_hdr);
        let rate = xa.samples_per_sec;
        let channels = xa.channels;
        let bits_per_sample = xa.bits_per_sample;
        let bytes_per_frame = 15u32.saturating_mul(channels as u32);
        let frame_length = FRAME_LENGTH;

        if rate == 0 || channels == 0 || bits_per_sample != 16 {
            return Err(VlcError::Generic(format!(
                "invalid XA audio parameters: rate={rate}, channels={channels}, bps={bits_per_sample}"
            )));
        }

        let bitrate_u64 = ((rate as u64) * (bytes_per_frame as u64) * 8) / (frame_length as u64);
        let bitrate = u32::try_from(bitrate_u64).unwrap_or(u32::MAX);

        // Mirrors `p_sys->i_data_size = xa.iSize * 15 / 56;` in `modules/demux/xa.c`.
        let data_size = ((xa.size as u64) * 15) / 56;
        // Mirrors `p_sys->i_block_frames = fmt.audio.i_rate / (FRAME_LENGTH * 20) + 1;`.
        let block_frames = rate / (FRAME_LENGTH * 20) + 1;

        let format = XaEsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_ADPCM_XA_EA,
            rate,
            channels,
            bytes_per_frame,
            frame_length,
            block_align: bytes_per_frame,
            bits_per_sample,
            bitrate,
        };

        let mut pts = VlcDate::init(rate, 1);
        pts.set(VLC_TICK_0);

        let stream_size = end_pos.checked_sub(start_pos);

        Ok(Self {
            stream,
            stream_size,
            format,
            data_size,
            block_frames,
            frame_size: bytes_per_frame,
            bitrate,
            pts,
        })
    }

    /// Reads the next block of EA ADPCM XA frames (`Demux` in `modules/demux/xa.c`).
    ///
    /// Returns `Ok(None)` on end-of-stream (`VLC_DEMUXER_EOF`).
    pub fn demux(&mut self) -> VlcResult<Option<XaPacket>> {
        let offset = self
            .stream
            .stream_position()
            .map_err(|e| VlcError::Io(format!("stream tell failed: {e}")))?;

        if self.data_size > 0 && (offset as i64 - HEADER_LENGTH as i64) >= self.data_size as i64 {
            return Ok(None);
        }

        let to_read = (self.frame_size as usize).saturating_mul(self.block_frames as usize);
        let mut data = vec![0u8; to_read];
        let nread = read_up_to(&mut self.stream, &mut data)
            .map_err(|e| VlcError::Io(format!("cannot read data: {e}")))?;
        if nread == 0 {
            return Ok(None);
        }
        data.truncate(nread);

        let frames = (nread as u32) / self.frame_size;
        let pts = self.pts.get();
        let next_pts = self
            .pts
            .increment(frames.saturating_mul(FRAME_LENGTH));

        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame.nb_samples = frames.saturating_mul(FRAME_LENGTH);
        frame.length = next_pts.saturating_sub(pts);

        Ok(Some(XaPacket { frame, pcr: pts }))
    }

    /// Convenience wrapper returning the raw `DemuxStatus` (`VLC_DEMUXER_*`) and packet.
    pub fn demux_step(&mut self) -> (DemuxStatus, Option<XaPacket>) {
        match self.demux() {
            Ok(Some(pkt)) => (DemuxStatus::Success, Some(pkt)),
            Ok(None) => (DemuxStatus::Eof, None),
            Err(_) => (DemuxStatus::Error, None),
        }
    }

    /// Handles demux control queries (`Control` / `demux_vaControlHelper`).
    pub fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlValue> {
        let start = HEADER_LENGTH as i64;
        let end = if self.data_size > 0 {
            start.saturating_add(self.data_size as i64)
        } else {
            self.stream_size.map(|s| s as i64).unwrap_or(-1)
        };
        let bitrate = self.bitrate as i64;
        let align = if self.frame_size == 0 {
            1i64
        } else {
            self.frame_size as i64
        };
        let tell = self
            .stream
            .stream_position()
            .map_err(|e| VlcError::Io(format!("stream tell failed: {e}")))? as i64;

        match query {
            DemuxControl::CanSeek => {
                let can_seek = !(bitrate <= 0 && start >= end);
                Ok(DemuxControlValue::Bool(can_seek))
            }
            DemuxControl::GetLength => {
                if bitrate > 0 && end > start {
                    let ticks = (((end - start) as i128) * 8 * (CLOCK_FREQ as i128))
                        / (bitrate as i128);
                    Ok(DemuxControlValue::Tick(ticks as VlcTick))
                } else {
                    Err(VlcError::Generic("unknown stream length".to_string()))
                }
            }
            DemuxControl::GetTime => {
                if bitrate > 0 && tell >= start {
                    let ticks = (((tell - start) as i128) * 8 * (CLOCK_FREQ as i128))
                        / (bitrate as i128);
                    Ok(DemuxControlValue::Tick(ticks as VlcTick))
                } else {
                    Err(VlcError::Generic("cannot compute current time".to_string()))
                }
            }
            DemuxControl::GetPosition => {
                if start < end {
                    let pos = (tell - start) as f64 / (end - start) as f64;
                    Ok(DemuxControlValue::Position(pos))
                } else {
                    Err(VlcError::Generic("cannot compute position".to_string()))
                }
            }
            DemuxControl::SetPosition(f) => {
                if start < end && (0.0..=1.0).contains(&f) {
                    let block = ((f * (end - start) as f64) as i64) / align;
                    let target = (start + block * align) as u64;
                    self.stream
                        .seek(SeekFrom::Start(target))
                        .map_err(|e| VlcError::Io(format!("seek failed: {e}")))?;
                    Ok(DemuxControlValue::Ack)
                } else {
                    Err(VlcError::Generic("invalid seek position".to_string()))
                }
            }
            DemuxControl::SetTime(time) => {
                if bitrate > 0 && time >= 0 {
                    let samples = ((time as i128) * (bitrate as i128)) / (CLOCK_FREQ as i128);
                    let block = (samples as i64) / (8 * align);
                    let target = (start + block * align) as u64;
                    self.stream
                        .seek(SeekFrom::Start(target))
                        .map_err(|e| VlcError::Io(format!("seek failed: {e}")))?;
                    Ok(DemuxControlValue::Ack)
                } else {
                    Err(VlcError::Generic("invalid seek time".to_string()))
                }
            }
            DemuxControl::GetNormalTime => Err(VlcError::Generic(
                "DEMUX_GET_NORMAL_TIME unsupported".to_string(),
            )),
        }
    }

    /// Returns a shared reference to the underlying stream.
    pub fn stream(&self) -> &R {
        &self.stream
    }
}

fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0usize;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn build_xa_bytes(
        magic: [u8; 4],
        xa_size: u32,
        format_tag: u16,
        channels: u16,
        rate: u32,
        bits_per_sample: u16,
        payload: &[u8],
    ) -> Vec<u8> {
        let hdr = XaHeader {
            xa_id: magic,
            size: xa_size,
            format_tag,
            channels,
            samples_per_sec: rate,
            avg_bytes_per_sec: 0,
            block_align: 15 * channels,
            bits_per_sample,
        };
        let mut bytes = Vec::with_capacity(HEADER_LENGTH + payload.len());
        bytes.extend_from_slice(&hdr.to_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn probe_and_open_validate_magic_and_audio_params() {
        let good = build_xa_bytes(*b"XAI\0", 56 * 4, 1, 2, 44100, 16, &[0xAA; 120]);
        assert!(XaHeader::probe(&good));
        let demuxer = XaDemuxer::open(Cursor::new(good)).expect("valid XAI stream");
        assert_eq!(demuxer.format.codec, VLC_CODEC_ADPCM_XA_EA);
        assert_eq!(demuxer.format.category, EsCategory::Audio);
        assert_eq!(demuxer.frame_size, 30);
        assert_eq!(demuxer.data_size, 60);
        assert_eq!(demuxer.block_frames, 44100 / (FRAME_LENGTH * 20) + 1);
        assert_eq!(demuxer.bitrate, (44100 * 30 * 8) / FRAME_LENGTH);

        let bad_magic = build_xa_bytes(*b"XAK\0", 56, 1, 2, 44100, 16, &[0; 30]);
        assert!(!XaHeader::probe(&bad_magic));
        assert!(XaDemuxer::open(Cursor::new(bad_magic)).is_err());

        let bad_tag = build_xa_bytes(*b"XA\0\0", 56, 2, 2, 44100, 16, &[0; 30]);
        assert!(XaDemuxer::open(Cursor::new(bad_tag)).is_err());

        let bad_bps = build_xa_bytes(*b"XAJ\0", 56, 1, 2, 44100, 8, &[0; 30]);
        assert!(XaDemuxer::open(Cursor::new(bad_bps)).is_err());
    }

    #[test]
    fn demux_respects_data_size_cap_and_advances_pts() {
        // 1 channel => frame_size = 15. rate = 560 => block_frames = 2.
        // xa_size = 112 => i_data_size = 112 * 15 / 56 = 30 bytes (2 frames).
        let mut payload = vec![0x11u8; 15];
        payload.extend_from_slice(&[0x22u8; 15]);
        payload.extend_from_slice(&[0x33u8; 30]); // trailing bytes past i_data_size
        let bytes = build_xa_bytes(*b"XAJ\0", 112, 1, 1, 560, 16, &payload);

        let mut demuxer = XaDemuxer::open(Cursor::new(bytes)).expect("open");
        assert_eq!(demuxer.block_frames, 2);
        assert_eq!(demuxer.data_size, 30);

        let (status1, pkt1) = demuxer.demux_step();
        assert_eq!(status1, DemuxStatus::Success);
        let pkt1 = pkt1.expect("first packet");
        assert_eq!(pkt1.frame.data.len(), 30);
        assert_eq!(pkt1.frame.pts, VLC_TICK_0);
        assert_eq!(pkt1.frame.dts, VLC_TICK_0);
        assert_eq!(pkt1.pcr, VLC_TICK_0);
        assert_eq!(pkt1.frame.nb_samples, 2 * FRAME_LENGTH);
        // 56 samples at 560 Hz => 0.1s = 100_000 ticks.
        assert_eq!(demuxer.pts.get(), VLC_TICK_0 + 100_000);

        // Offset is now HEADER_LENGTH + 30 >= HEADER_LENGTH + data_size -> EOF.
        let (status2, pkt2) = demuxer.demux_step();
        assert_eq!(status2, DemuxStatus::Eof);
        assert!(pkt2.is_none());
    }

    #[test]
    fn control_helper_length_position_and_seek() {
        // 1 channel => frame_size = 15. rate = 28_000 => bitrate = 28_000 * 15 * 8 / 28 = 120_000 bps.
        // xa_size = 56 * 10 => data_size = 150 bytes (10 frames = 280 samples = 10_000 us).
        let payload = vec![0x5Au8; 150];
        let bytes = build_xa_bytes(*b"XA\0\0", 56 * 10, 1, 1, 28_000, 16, &payload);
        let mut demuxer = XaDemuxer::open(Cursor::new(bytes)).expect("open");

        assert_eq!(
            demuxer.control(DemuxControl::CanSeek).unwrap(),
            DemuxControlValue::Bool(true)
        );
        assert_eq!(
            demuxer.control(DemuxControl::GetLength).unwrap(),
            DemuxControlValue::Tick(10_000)
        );
        assert_eq!(
            demuxer.control(DemuxControl::GetTime).unwrap(),
            DemuxControlValue::Tick(0)
        );

        demuxer
            .control(DemuxControl::SetPosition(0.5))
            .expect("seek to midpoint");
        assert_eq!(
            demuxer.stream().position(),
            HEADER_LENGTH as u64 + 75
        );
        assert_eq!(
            demuxer.control(DemuxControl::GetPosition).unwrap(),
            DemuxControlValue::Position(0.5)
        );
        assert_eq!(
            demuxer.control(DemuxControl::GetTime).unwrap(),
            DemuxControlValue::Tick(5_000)
        );

        demuxer
            .control(DemuxControl::SetTime(2_000))
            .expect("seek by time");
        assert_eq!(
            demuxer.stream().position(),
            HEADER_LENGTH as u64 + 30
        );
        assert!(demuxer.control(DemuxControl::GetNormalTime).is_err());
    }

    #[test]
    fn vlc_date_bresenham_keeps_exact_fractional_ticks() {
        // 44100 Hz does not divide CLOCK_FREQ (1_000_000) evenly.
        let mut d = VlcDate::init(44_100, 1);
        d.set(VLC_TICK_0);
        for _ in 0..441 {
            d.increment(100);
        }
        // 441 * 100 = 44_100 samples => exactly 1 second = CLOCK_FREQ ticks.
        assert_eq!(d.get(), VLC_TICK_0 + CLOCK_FREQ);
    }
}
