//! Pure-Rust port of `videolan/vlc` `modules/mux/mp4/libmp4mux.h` (MP4/MOV muxer header).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/mux/mp4/libmp4mux.h`
//! - Copyright (C) 2001, 2002, 2003, 2006, 2015 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>,
//!   Gildas Bazin <gbazin at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Private block/frame flag bit shift (`BLOCK_FLAG_PRIVATE_SHIFT` / `VLC_FRAME_FLAG_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Sample block flag marking a fragment/segment boundary (`MP4_MUX_BLOCK_FLAG_BOUNDARY`).
pub const MP4_MUX_BLOCK_FLAG_BOUNDARY: u32 = 0x1 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Sample block flag marking a sync/random-access point (`MP4_MUX_BLOCK_FLAG_SYNC`).
pub const MP4_MUX_BLOCK_FLAG_SYNC: u32 = 0x2 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Muxer configuration option bitmask (`enum mp4mux_options`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4MuxOptions(pub u32);

impl Mp4MuxOptions {
    /// No options enabled.
    pub const NONE: Self = Self(0);
    /// Produce fragmented MP4 (`FRAGMENTED = 1 << 0`).
    pub const FRAGMENTED: Self = Self(1 << 0);
    /// Produce Apple QuickTime `.mov` layout (`QUICKTIME = 1 << 1`).
    pub const QUICKTIME: Self = Self(1 << 1);
    /// Enable 64-bit box/chunk-offset extensions (`USE64BITEXT = 1 << 2`).
    pub const USE64BITEXT: Self = Self(1 << 2);

    /// Creates an `Mp4MuxOptions` bitmask from raw bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Inserts the bits from `other` into `self`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Removes the bits in `other` from `self`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for Mp4MuxOptions {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Mp4MuxOptions {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Mp4MuxOptions {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for Mp4MuxOptions {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Option bit constant alias matching C `FRAGMENTED`.
pub const FRAGMENTED: Mp4MuxOptions = Mp4MuxOptions::FRAGMENTED;
/// Option bit constant alias matching C `QUICKTIME`.
pub const QUICKTIME: Mp4MuxOptions = Mp4MuxOptions::QUICKTIME;
/// Option bit constant alias matching C `USE64BITEXT`.
pub const USE64BITEXT: Mp4MuxOptions = Mp4MuxOptions::USE64BITEXT;

/// Track video interlacing mode (`enum mp4mux_interlacing`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Mp4MuxInterlacing {
    /// Progressive / non-interlaced (`INTERLACING_NONE = 0`).
    #[default]
    None = 0,
    /// Single field per sample (`INTERLACING_SINGLE_FIELD = 1`).
    SingleField = 1,
    /// Two fields per sample, top field first (`INTERLACING_TOPBOTTOM = 2`).
    TopBottom = 2,
    /// Two fields per sample, bottom field first (`INTERLACING_BOTTOMTOP = 3`).
    BottomTop = 3,
}

impl Mp4MuxInterlacing {
    /// Converts a raw `u8` discriminant to `Mp4MuxInterlacing`.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::None),
            1 => Some(Self::SingleField),
            2 => Some(Self::TopBottom),
            3 => Some(Self::BottomTop),
            _ => None,
        }
    }

    /// Returns the raw `u8` discriminant.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

pub const INTERLACING_NONE: Mp4MuxInterlacing = Mp4MuxInterlacing::None;
pub const INTERLACING_SINGLE_FIELD: Mp4MuxInterlacing = Mp4MuxInterlacing::SingleField;
pub const INTERLACING_TOPBOTTOM: Mp4MuxInterlacing = Mp4MuxInterlacing::TopBottom;
pub const INTERLACING_BOTTOMTOP: Mp4MuxInterlacing = Mp4MuxInterlacing::BottomTop;

/// Self-contained elementary stream format descriptor mirroring `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_profile: i32,
    pub i_level: i32,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub extra: Vec<u8>,
    pub video_width: u32,
    pub video_height: u32,
    pub video_frame_rate: VlcRational,
    pub video_sar: VlcRational,
    pub audio_channels: u8,
    pub audio_rate: u32,
    pub audio_bitspersample: u32,
    pub audio_blockalign: u32,
}

impl EsFormat {
    /// Initializes an `EsFormat` for a given category and codec fourcc (`es_format_Init`).
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            video_frame_rate: VlcRational::new(0, 1),
            video_sar: VlcRational::new(1, 1),
            ..Self::default()
        }
    }
}

/// Edit list (`elst`) entry (`mp4mux_edit_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4MuxEdit {
    /// Duration of the edit segment in media/movie ticks.
    pub i_duration: VlcTick,
    /// Media start time in ticks (`-1` / negative for empty edit).
    pub i_start_time: VlcTick,
    /// Presentation start offset in ticks.
    pub i_start_offset: VlcTick,
}

/// Muxed sample table record (`mp4mux_sample_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4MuxSample {
    /// Byte offset of the sample payload within the output stream.
    pub i_pos: u64,
    /// Sample payload size in bytes.
    pub i_size: i32,
    /// Composition-to-decoding timestamp delta (`PTS - DTS`) in ticks.
    pub i_pts_dts: VlcTick,
    /// Sample duration in ticks.
    pub i_length: VlcTick,
    /// Sample flags (including `VLC_FRAME_FLAG_*` / `MP4_MUX_BLOCK_FLAG_*`).
    pub i_flags: u32,
}

/// Pure-Rust ISO BMFF box/atom byte writer (`bo_t` from `vlc_boxes.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bo {
    data: Vec<u8>,
    basesize: usize,
}

impl Default for Bo {
    fn default() -> Self {
        Self::with_capacity(1024)
    }
}

impl Bo {
    /// Creates an empty box writer with initial reserve capacity (`bo_init`).
    pub fn with_capacity(basesize: usize) -> Self {
        let cap = basesize.max(16);
        Self {
            data: Vec::with_capacity(cap),
            basesize: cap,
        }
    }

    /// Returns the current written byte length (`bo_size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` when no bytes have been written.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the configured growth step size.
    pub fn base_size(&self) -> usize {
        self.basesize
    }

    /// Returns a read-only slice of the serialized bytes.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Consumes the box writer and returns the underlying byte buffer.
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    /// Appends a single byte (`bo_add_8`).
    pub fn add_8(&mut self, val: u8) {
        self.data.push(val);
    }

    /// Appends a big-endian 16-bit integer (`bo_add_16be`).
    pub fn add_16be(&mut self, val: u16) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    /// Appends a big-endian 24-bit unsigned integer (`bo_add_24be`).
    pub fn add_24be(&mut self, val: u32) {
        self.data.push(((val >> 16) & 0xff) as u8);
        self.data.push(((val >> 8) & 0xff) as u8);
        self.data.push((val & 0xff) as u8);
    }

    /// Appends a big-endian 32-bit integer (`bo_add_32be`).
    pub fn add_32be(&mut self, val: u32) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    /// Appends a big-endian 64-bit integer (`bo_add_64be`).
    pub fn add_64be(&mut self, val: u64) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    /// Overwrites a big-endian 32-bit integer at byte `offset` (`bo_set_32be`).
    ///
    /// Extends with zero bytes if `offset + 4` exceeds the current buffer length.
    pub fn set_32be(&mut self, offset: usize, val: u32) {
        let end = offset.saturating_add(4);
        if self.data.len() < end {
            self.data.resize(end, 0);
        }
        self.data[offset..end].copy_from_slice(&val.to_be_bytes());
    }

    /// Appends a raw slice of bytes (`bo_add_mem`).
    pub fn add_mem(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }

    /// Appends a 4-byte ASCII/FourCC tag (`bo_add_fourcc`).
    pub fn add_fourcc(&mut self, fcc: VlcFourcc) {
        self.data.extend_from_slice(&fcc.to_bytes());
    }

    /// Appends a 4-byte tag from a `&[u8; 4]` slice.
    pub fn add_fourcc_bytes(&mut self, fcc: &[u8; 4]) {
        self.data.extend_from_slice(fcc);
    }
}

/// Allocates a new ISO BMFF box writer with 4-byte zero size placeholder and 4-byte type (`box_new`).
pub fn box_new(fcc: &str) -> Bo {
    let bytes = fcc.as_bytes();
    let mut tag = [b' '; 4];
    let copy_len = bytes.len().min(4);
    tag[..copy_len].copy_from_slice(&bytes[..copy_len]);
    let mut bo = Bo::with_capacity(1024);
    bo.add_32be(0);
    bo.add_fourcc_bytes(&tag);
    bo
}

/// Allocates a new ISO BMFF FullBox writer with version and 24-bit flags (`box_full_new`).
pub fn box_full_new(fcc: &str, version: u8, flags: u32) -> Bo {
    let mut bo = box_new(fcc);
    bo.add_8(version);
    bo.add_24be(flags);
    bo
}

/// Patches the box's leading 32-bit size field (`box_fix`).
pub fn box_fix(box_buf: &mut Bo, size: u32) {
    box_buf.set_32be(0, size);
}

/// Finalizes `child` with its current byte size and appends it into `parent` (`box_gather`).
pub fn box_gather(parent: &mut Bo, mut child: Bo) {
    let child_size = u32::try_from(child.size()).unwrap_or(u32::MAX);
    box_fix(&mut child, child_size);
    parent.add_mem(child.as_slice());
}

/// Brand list associated with an MP4/MOV muxer handle (`mp4mux_handle_t::brands`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4MuxBrands {
    pub i_major: VlcFourcc,
    pub i_minor: u32,
    pub extra: Vec<VlcFourcc>,
}

/// Per-track muxer state (`mp4mux_trackinfo_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4MuxTrackInfo {
    i_track_id: u32,
    fmt: EsFormat,
    samples: Vec<Mp4MuxSample>,
    sample_priv: Vec<u8>,
    i_read_duration: VlcTick,
    i_timescale: u32,
    b_hasbframes: bool,
    e_interlace: Mp4MuxInterlacing,
    i_trex_default_length: VlcTick,
    i_trex_default_size: u32,
    edits: Vec<Mp4MuxEdit>,
}

impl Mp4MuxTrackInfo {
    /// Creates a new track descriptor (internal helper used by [`Mp4MuxHandle::add_track`]).
    fn new(id: u32, fmt: EsFormat, timescale: u32) -> Self {
        Self {
            i_track_id: id,
            fmt,
            samples: Vec::new(),
            sample_priv: Vec::new(),
            i_read_duration: 0,
            i_timescale: timescale,
            b_hasbframes: false,
            e_interlace: Mp4MuxInterlacing::None,
            i_trex_default_length: 0,
            i_trex_default_size: 0,
            edits: Vec::new(),
        }
    }

    /// Returns the track ID (`mp4mux_track_GetID`).
    pub const fn id(&self) -> u32 {
        self.i_track_id
    }

    /// Updates the track ID (`mp4mux_track_ChangeID`).
    pub fn change_id(&mut self, id: u32) {
        self.i_track_id = id;
    }

    /// Returns the track timescale (`mp4mux_track_GetTimescale`).
    pub const fn timescale(&self) -> u32 {
        self.i_timescale
    }

    /// Returns the accumulated track duration in ticks (`mp4mux_track_GetDuration`).
    pub const fn duration(&self) -> VlcTick {
        self.i_read_duration
    }

    /// Overrides the track duration in ticks (`mp4mux_track_ForceDuration`).
    pub fn force_duration(&mut self, duration: VlcTick) {
        self.i_read_duration = duration;
    }

    /// Returns `true` if the track contains B-frames (`mp4mux_track_HasBFrames`).
    pub const fn has_bframes(&self) -> bool {
        self.b_hasbframes
    }

    /// Marks the track as containing B-frames (`mp4mux_track_SetHasBFrames`).
    pub fn set_has_bframes(&mut self) {
        self.b_hasbframes = true;
    }

    /// Sets the track interlacing mode (`mp4mux_track_SetInterlacing`).
    pub fn set_interlacing(&mut self, interlacing: Mp4MuxInterlacing) {
        self.e_interlace = interlacing;
    }

    /// Returns the track interlacing mode (`mp4mux_track_GetInterlacing`).
    pub const fn interlacing(&self) -> Mp4MuxInterlacing {
        self.e_interlace
    }

    /// Replaces the track's private sample configuration bytes (`mp4mux_track_SetSamplePriv`).
    pub fn set_sample_priv(&mut self, data: Option<&[u8]>) -> VlcResult<()> {
        self.sample_priv.clear();
        if let Some(bytes) = data {
            if !bytes.is_empty() {
                self.sample_priv.extend_from_slice(bytes);
            }
        }
        Ok(())
    }

    /// Returns the track's private sample configuration bytes.
    pub fn sample_priv(&self) -> &[u8] {
        &self.sample_priv
    }

    /// Returns `true` when private sample configuration data is non-empty (`mp4mux_track_HasSamplePriv`).
    pub fn has_sample_priv(&self) -> bool {
        !self.sample_priv.is_empty()
    }

    /// Returns the default `trex` sample duration (`mp4mux_track_GetDefaultSampleDuration`).
    pub const fn default_sample_duration(&self) -> VlcTick {
        self.i_trex_default_length
    }

    /// Sets the default `trex` sample duration.
    pub fn set_default_sample_duration(&mut self, duration: VlcTick) {
        self.i_trex_default_length = duration;
    }

    /// Returns the default `trex` sample size (`mp4mux_track_GetDefaultSampleSize`).
    pub const fn default_sample_size(&self) -> u32 {
        self.i_trex_default_size
    }

    /// Sets the default `trex` sample size.
    pub fn set_default_sample_size(&mut self, size: u32) {
        self.i_trex_default_size = size;
    }

    /// Returns a reference to the track elementary stream format (`mp4mux_track_GetFmt`).
    pub const fn fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Returns a mutable reference to the track elementary stream format.
    pub fn fmt_mut(&mut self) -> &mut EsFormat {
        &mut self.fmt
    }

    /// Appends an edit list entry (`mp4mux_track_AddEdit`).
    pub fn add_edit(&mut self, edit: Mp4MuxEdit) -> bool {
        if self.edits.len() >= u32::MAX as usize {
            return false;
        }
        self.edits.push(edit);
        true
    }

    /// Returns the most recently added edit list entry (`mp4mux_track_GetLastEdit`).
    pub fn last_edit(&self) -> Option<&Mp4MuxEdit> {
        self.edits.last()
    }

    /// Returns all edit list entries for the track.
    pub fn edits(&self) -> &[Mp4MuxEdit] {
        &self.edits
    }

    /// Formats the edit list debug trace lines matching `mp4mux_track_DebugEdits`.
    pub fn format_edits_debug(&self) -> Vec<String> {
        self.edits
            .iter()
            .map(|e| {
                format!(
                    "tk {} elst media time {} duration {} offset {}",
                    self.i_track_id, e.i_start_time, e.i_duration, e.i_start_offset
                )
            })
            .collect()
    }

    /// Appends a sample entry and updates B-frame and duration stats (`mp4mux_track_AddSample`).
    pub fn add_sample(&mut self, entry: Mp4MuxSample) -> bool {
        if self.samples.len() >= u32::MAX as usize {
            return false;
        }
        self.samples.push(entry);
        if !self.b_hasbframes && entry.i_pts_dts != 0 {
            self.b_hasbframes = true;
        }
        if entry.i_length > 0 {
            self.i_read_duration = self.i_read_duration.saturating_add(entry.i_length);
        }
        true
    }

    /// Returns the most recently added sample (`mp4mux_track_GetLastSample`).
    pub fn last_sample(&self) -> Option<&Mp4MuxSample> {
        self.samples.last()
    }

    /// Returns the number of samples recorded in this track (`mp4mux_track_GetSampleCount`).
    pub fn sample_count(&self) -> u32 {
        u32::try_from(self.samples.len()).unwrap_or(u32::MAX)
    }

    /// Replaces the last sample and adjusts track duration (`mp4mux_track_UpdateLastSample`).
    pub fn update_last_sample(&mut self, entry: Mp4MuxSample) {
        if let Some(last) = self.samples.last_mut() {
            self.i_read_duration = self
                .i_read_duration
                .saturating_sub(last.i_length)
                .saturating_add(entry.i_length);
            *last = entry;
        }
    }

    /// Returns an immutable slice of all recorded samples.
    pub fn samples(&self) -> &[Mp4MuxSample] {
        &self.samples
    }

    /// Shifts all recorded sample file offsets by `offset`.
    fn shift_samples(&mut self, offset: i64) {
        for sample in &mut self.samples {
            sample.i_pos = if offset >= 0 {
                sample.i_pos.saturating_add(offset as u64)
            } else {
                sample.i_pos.saturating_sub(offset.unsigned_abs())
            };
        }
    }
}

/// MP4/MOV muxer handle (`mp4mux_handle_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4MuxHandle {
    options: Mp4MuxOptions,
    tracks: Vec<Mp4MuxTrackInfo>,
    brands: Mp4MuxBrands,
}

impl Mp4MuxHandle {
    /// Allocates a new MP4 muxer handle with the given option flags (`mp4mux_New`).
    pub fn new(options: Mp4MuxOptions) -> Self {
        Self {
            options,
            tracks: Vec::new(),
            brands: Mp4MuxBrands::default(),
        }
    }

    /// Enables 64-bit box/chunk extensions unless `QUICKTIME` mode is active (`mp4mux_Set64BitExt`).
    pub fn set_64bit_ext(&mut self) {
        if self.options.contains(Mp4MuxOptions::QUICKTIME) {
            return;
        }
        self.options.insert(Mp4MuxOptions::USE64BITEXT);
    }

    /// Checks whether all option bits in `opt` are active (`mp4mux_Is`).
    pub const fn is(&self, opt: Mp4MuxOptions) -> bool {
        self.options.intersects(opt)
    }

    /// Returns the full option flags.
    pub const fn options(&self) -> Mp4MuxOptions {
        self.options
    }

    /// Sets the major brand and minor version and appends the major brand to extra brands (`mp4mux_SetBrand`).
    pub fn set_brand(&mut self, major: VlcFourcc, minor: u32) {
        self.brands.i_major = major;
        self.brands.i_minor = minor;
        self.add_extra_brand(major);
    }

    /// Appends an extra compatible brand if not already present (`mp4mux_AddExtraBrand`).
    pub fn add_extra_brand(&mut self, brand: VlcFourcc) {
        if !self.brands.extra.contains(&brand) {
            self.brands.extra.push(brand);
        }
    }

    /// Returns the configured brands.
    pub const fn brands(&self) -> &Mp4MuxBrands {
        &self.brands
    }

    /// Registers a new track on the muxer (`mp4mux_track_Add`).
    ///
    /// Returns `None` if `id == 0` (matching upstream `if (unlikely(id == 0)) return NULL`).
    pub fn add_track(
        &mut self,
        id: u32,
        fmt: &EsFormat,
        timescale: u32,
    ) -> Option<usize> {
        if id == 0 {
            return None;
        }
        let track = Mp4MuxTrackInfo::new(id, fmt.clone(), timescale);
        self.tracks.push(track);
        Some(self.tracks.len() - 1)
    }

    /// Returns all tracks registered on the muxer.
    pub fn tracks(&self) -> &[Mp4MuxTrackInfo] {
        &self.tracks
    }

    /// Returns a mutable slice of all tracks registered on the muxer.
    pub fn tracks_mut(&mut self) -> &mut [Mp4MuxTrackInfo] {
        &mut self.tracks
    }

    /// Looks up a track by index.
    pub fn track(&self, index: usize) -> Option<&Mp4MuxTrackInfo> {
        self.tracks.get(index)
    }

    /// Looks up a mutable track by index.
    pub fn track_mut(&mut self, index: usize) -> Option<&mut Mp4MuxTrackInfo> {
        self.tracks.get_mut(index)
    }

    /// Shifts every sample byte offset across all tracks (`mp4mux_ShiftSamples`).
    pub fn shift_samples(&mut self, offset: i64) {
        for track in &mut self.tracks {
            track.shift_samples(offset);
        }
    }

    /// Serializes the `ftyp` file-type box (`mp4mux_GetFtyp`).
    pub fn get_ftyp(&self) -> Bo {
        let mut bx = box_new("ftyp");
        bx.add_fourcc(self.brands.i_major);
        bx.add_32be(self.brands.i_minor);
        for &brand in &self.brands.extra {
            bx.add_fourcc(brand);
        }
        let len = u32::try_from(bx.size()).unwrap_or(u32::MAX);
        box_fix(&mut bx, len);
        bx
    }
}

/// Abstract backend interface for the full MP4 muxer functions declared in `libmp4mux.h`
/// (`mp4mux_GetFtyp`, `mp4mux_GetMoov`, `mp4mux_CanMux`).
pub trait Mp4MuxBackend {
    /// Builds the `ftyp` box (`mp4mux_GetFtyp`).
    fn get_ftyp(&self, handle: &Mp4MuxHandle) -> VlcResult<Bo>;

    /// Builds the `moov` box for the given movie duration (`mp4mux_GetMoov`).
    fn get_moov(&mut self, handle: &mut Mp4MuxHandle, movie_duration: VlcTick) -> VlcResult<Bo>;

    /// Returns whether `fmt` can be muxed under `brand` and `fragmented` mode (`mp4mux_CanMux`).
    fn can_mux(&self, fmt: &EsFormat, brand: VlcFourcc, fragmented: bool) -> bool;
}

/// Creates a new [`Mp4MuxHandle`] (`mp4mux_New`).
pub fn mp4mux_new(options: Mp4MuxOptions) -> Mp4MuxHandle {
    Mp4MuxHandle::new(options)
}

/// Drops a [`Mp4MuxHandle`] (`mp4mux_Delete`).
pub fn mp4mux_delete(handle: Mp4MuxHandle) {
    drop(handle);
}

/// Enables 64-bit extensions unless `QUICKTIME` is set (`mp4mux_Set64BitExt`).
pub fn mp4mux_set_64bit_ext(handle: &mut Mp4MuxHandle) {
    handle.set_64bit_ext();
}

/// Checks whether an option flag is set (`mp4mux_Is`).
pub const fn mp4mux_is(handle: &Mp4MuxHandle, option: Mp4MuxOptions) -> bool {
    handle.is(option)
}

/// Sets the major/minor brand (`mp4mux_SetBrand`).
pub fn mp4mux_set_brand(handle: &mut Mp4MuxHandle, major: VlcFourcc, minor: u32) {
    handle.set_brand(major, minor);
}

/// Adds an extra compatible brand (`mp4mux_AddExtraBrand`).
pub fn mp4mux_add_extra_brand(handle: &mut Mp4MuxHandle, brand: VlcFourcc) {
    handle.add_extra_brand(brand);
}

/// Adds a track to `handle` and returns a mutable reference to it (`mp4mux_track_Add`).
pub fn mp4mux_track_add<'a>(
    handle: &'a mut Mp4MuxHandle,
    id: u32,
    fmt: &EsFormat,
    timescale: u32,
) -> Option<&'a mut Mp4MuxTrackInfo> {
    let idx = handle.add_track(id, fmt, timescale)?;
    handle.track_mut(idx)
}

/// Returns the track ID (`mp4mux_track_GetID`).
pub const fn mp4mux_track_get_id(track: &Mp4MuxTrackInfo) -> u32 {
    track.id()
}

/// Changes the track ID (`mp4mux_track_ChangeID`).
pub fn mp4mux_track_change_id(track: &mut Mp4MuxTrackInfo, id: u32) {
    track.change_id(id);
}

/// Returns the track timescale (`mp4mux_track_GetTimescale`).
pub const fn mp4mux_track_get_timescale(track: &Mp4MuxTrackInfo) -> u32 {
    track.timescale()
}

/// Returns the track duration (`mp4mux_track_GetDuration`).
pub const fn mp4mux_track_get_duration(track: &Mp4MuxTrackInfo) -> VlcTick {
    track.duration()
}

/// Forces the track duration (`mp4mux_track_ForceDuration`).
pub fn mp4mux_track_force_duration(track: &mut Mp4MuxTrackInfo, duration: VlcTick) {
    track.force_duration(duration);
}

/// Returns whether the track has B-frames (`mp4mux_track_HasBFrames`).
pub const fn mp4mux_track_has_bframes(track: &Mp4MuxTrackInfo) -> bool {
    track.has_bframes()
}

/// Marks the track as having B-frames (`mp4mux_track_SetHasBFrames`).
pub fn mp4mux_track_set_has_bframes(track: &mut Mp4MuxTrackInfo) {
    track.set_has_bframes();
}

/// Sets track interlacing mode (`mp4mux_track_SetInterlacing`).
pub fn mp4mux_track_set_interlacing(track: &mut Mp4MuxTrackInfo, interlacing: Mp4MuxInterlacing) {
    track.set_interlacing(interlacing);
}

/// Gets track interlacing mode (`mp4mux_track_GetInterlacing`).
pub const fn mp4mux_track_get_interlacing(track: &Mp4MuxTrackInfo) -> Mp4MuxInterlacing {
    track.interlacing()
}

/// Sets track private sample data (`mp4mux_track_SetSamplePriv`).
pub fn mp4mux_track_set_sample_priv(
    track: &mut Mp4MuxTrackInfo,
    data: Option<&[u8]>,
) -> VlcResult<()> {
    track.set_sample_priv(data)
}

/// Returns whether track private sample data is present (`mp4mux_track_HasSamplePriv`).
pub fn mp4mux_track_has_sample_priv(track: &Mp4MuxTrackInfo) -> bool {
    track.has_sample_priv()
}

/// Returns the default sample duration (`mp4mux_track_GetDefaultSampleDuration`).
pub const fn mp4mux_track_get_default_sample_duration(track: &Mp4MuxTrackInfo) -> VlcTick {
    track.default_sample_duration()
}

/// Returns the default sample size (`mp4mux_track_GetDefaultSampleSize`).
pub const fn mp4mux_track_get_default_sample_size(track: &Mp4MuxTrackInfo) -> u32 {
    track.default_sample_size()
}

/// Returns the track format (`mp4mux_track_GetFmt`).
pub const fn mp4mux_track_get_fmt(track: &Mp4MuxTrackInfo) -> &EsFormat {
    track.fmt()
}

/// Appends an edit list entry (`mp4mux_track_AddEdit`).
pub fn mp4mux_track_add_edit(track: &mut Mp4MuxTrackInfo, edit: &Mp4MuxEdit) -> bool {
    track.add_edit(*edit)
}

/// Returns the last edit list entry (`mp4mux_track_GetLastEdit`).
pub fn mp4mux_track_get_last_edit(track: &Mp4MuxTrackInfo) -> Option<&Mp4MuxEdit> {
    track.last_edit()
}

/// Returns edit list debug messages (`mp4mux_track_DebugEdits`).
pub fn mp4mux_track_debug_edits(track: &Mp4MuxTrackInfo) -> Vec<String> {
    track.format_edits_debug()
}

/// Appends a sample to the track (`mp4mux_track_AddSample`).
pub fn mp4mux_track_add_sample(track: &mut Mp4MuxTrackInfo, sample: &Mp4MuxSample) -> bool {
    track.add_sample(*sample)
}

/// Returns the last sample in the track (`mp4mux_track_GetLastSample`).
pub fn mp4mux_track_get_last_sample(track: &Mp4MuxTrackInfo) -> Option<&Mp4MuxSample> {
    track.last_sample()
}

/// Returns the sample count of the track (`mp4mux_track_GetSampleCount`).
pub fn mp4mux_track_get_sample_count(track: &Mp4MuxTrackInfo) -> u32 {
    track.sample_count()
}

/// Updates the last sample in the track (`mp4mux_track_UpdateLastSample`).
pub fn mp4mux_track_update_last_sample(track: &mut Mp4MuxTrackInfo, sample: &Mp4MuxSample) {
    track.update_last_sample(*sample);
}

/// Builds the `ftyp` box from `handle` (`mp4mux_GetFtyp`).
pub fn mp4mux_get_ftyp(handle: &Mp4MuxHandle) -> Bo {
    handle.get_ftyp()
}

/// Shifts sample offsets across all tracks (`mp4mux_ShiftSamples`).
pub fn mp4mux_shift_samples(handle: &mut Mp4MuxHandle, offset: i64) {
    handle.shift_samples(offset);
}

impl fmt::Display for Mp4MuxInterlacing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("none"),
            Self::SingleField => f.write_str("single-field"),
            Self::TopBottom => f.write_str("top-bottom"),
            Self::BottomTop => f.write_str("bottom-top"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_and_block_flags_match_upstream() {
        assert_eq!(MP4_MUX_BLOCK_FLAG_BOUNDARY, 1 << 24);
        assert_eq!(MP4_MUX_BLOCK_FLAG_SYNC, 2 << 24);
        assert_eq!(Mp4MuxOptions::FRAGMENTED.bits(), 1);
        assert_eq!(Mp4MuxOptions::QUICKTIME.bits(), 2);
        assert_eq!(Mp4MuxOptions::USE64BITEXT.bits(), 4);

        let mut qt = mp4mux_new(QUICKTIME);
        mp4mux_set_64bit_ext(&mut qt);
        assert!(!mp4mux_is(&qt, USE64BITEXT));

        let mut mp4 = mp4mux_new(FRAGMENTED);
        mp4mux_set_64bit_ext(&mut mp4);
        assert!(mp4mux_is(&mp4, FRAGMENTED));
        assert!(mp4mux_is(&mp4, USE64BITEXT));
        mp4mux_delete(qt);
        mp4mux_delete(mp4);
    }

    #[test]
    fn brands_and_ftyp_box_serialization() {
        let mut h = mp4mux_new(Mp4MuxOptions::NONE);
        let major = VlcFourcc::from_bytes(*b"isom");
        let extra = VlcFourcc::from_bytes(*b"mp41");
        mp4mux_set_brand(&mut h, major, 512);
        mp4mux_add_extra_brand(&mut h, major); // deduplicated
        mp4mux_add_extra_brand(&mut h, extra);

        let ftyp = mp4mux_get_ftyp(&h);
        let bytes = ftyp.as_slice();
        assert_eq!(bytes.len(), 24);
        assert_eq!(&bytes[0..4], &24u32.to_be_bytes());
        assert_eq!(&bytes[4..8], b"ftyp");
        assert_eq!(&bytes[8..12], b"isom");
        assert_eq!(&bytes[12..16], &512u32.to_be_bytes());
        assert_eq!(&bytes[16..20], b"isom");
        assert_eq!(&bytes[20..24], b"mp41");
    }

    #[test]
    fn track_samples_edits_and_shift() {
        let mut h = mp4mux_new(Mp4MuxOptions::NONE);
        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        assert!(mp4mux_track_add(&mut h, 0, &fmt, 90_000).is_none());

        let track = mp4mux_track_add(&mut h, 1, &fmt, 90_000).expect("track 1 added");
        assert_eq!(mp4mux_track_get_id(track), 1);
        assert_eq!(mp4mux_track_get_timescale(track), 90_000);
        mp4mux_track_set_interlacing(track, INTERLACING_TOPBOTTOM);
        assert_eq!(mp4mux_track_get_interlacing(track), Mp4MuxInterlacing::TopBottom);

        assert!(mp4mux_track_set_sample_priv(track, Some(&[0xAA, 0xBB])).is_ok());
        assert!(mp4mux_track_has_sample_priv(track));
        assert!(mp4mux_track_set_sample_priv(track, None).is_ok());
        assert!(!mp4mux_track_has_sample_priv(track));

        let edit = Mp4MuxEdit {
            i_duration: vlc_tick_from_sec(2),
            i_start_time: 0,
            i_start_offset: vlc_tick_from_ms(40),
        };
        assert!(mp4mux_track_add_edit(track, &edit));
        assert_eq!(mp4mux_track_get_last_edit(track), Some(&edit));
        assert_eq!(mp4mux_track_debug_edits(track).len(), 1);

        let s1 = Mp4MuxSample {
            i_pos: 100,
            i_size: 500,
            i_pts_dts: 0,
            i_length: vlc_tick_from_ms(33),
            i_flags: MP4_MUX_BLOCK_FLAG_SYNC,
        };
        let s2 = Mp4MuxSample {
            i_pos: 600,
            i_size: 250,
            i_pts_dts: vlc_tick_from_ms(33),
            i_length: vlc_tick_from_ms(33),
            i_flags: 0,
        };
        assert!(mp4mux_track_add_sample(track, &s1));
        assert!(!mp4mux_track_has_bframes(track));
        assert!(mp4mux_track_add_sample(track, &s2));
        assert!(mp4mux_track_has_bframes(track));
        assert_eq!(mp4mux_track_get_sample_count(track), 2);
        assert_eq!(mp4mux_track_get_duration(track), vlc_tick_from_ms(66));

        let s2_updated = Mp4MuxSample {
            i_length: vlc_tick_from_ms(50),
            ..s2
        };
        mp4mux_track_update_last_sample(track, &s2_updated);
        assert_eq!(mp4mux_track_get_duration(track), vlc_tick_from_ms(83));

        mp4mux_shift_samples(&mut h, 64);
        assert_eq!(h.track(0).unwrap().samples()[0].i_pos, 164);
        assert_eq!(h.track(0).unwrap().samples()[1].i_pos, 664);
    }

    #[test]
    fn box_helpers_new_full_fix_and_gather() {
        let mut parent = box_new("moov");
        let mut child = box_full_new("mvhd", 1, 0x010203);
        child.add_64be(123456);
        box_gather(&mut parent, child);
        let total = u32::try_from(parent.size()).unwrap();
        box_fix(&mut parent, total);

        let data = parent.as_slice();
        assert_eq!(&data[0..4], &total.to_be_bytes());
        assert_eq!(&data[4..8], b"moov");
        assert_eq!(&data[8..12], &20u32.to_be_bytes());
        assert_eq!(&data[12..16], b"mvhd");
        assert_eq!(data[16], 1);
        assert_eq!(&data[17..20], &[0x01, 0x02, 0x03]);
    }
}
