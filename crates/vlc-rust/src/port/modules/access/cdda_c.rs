//! Pure-Rust port of `videolan/vlc` `modules/access/cdda.c`.
//!
//! Audio CD (CDDA) input and demux module.
//!
//! # Provenance
//! - Upstream source: `modules/access/cdda.c` (~864 LOC) in `videolan/vlc`
//! - Original copyright: Copyright (C) 2000, 2003-2006, 2008-2009 VLC authors and VideoLAN
//! - Original authors: Laurent Aimar, Gildas Bazin
//! - License: LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Invalid sector sentinel (`INVALID_SECTOR`).
pub const INVALID_SECTOR: u32 = u32::MAX;

/// Number of CDDA blocks read per `Demux` iteration (~267 ms).
pub const CDDA_BLOCKS_ONCE: u32 = 20;

/// Raw CDDA sector payload size in bytes (`CDDA_DATA_SIZE` / `CD_RAW_SECTOR_SIZE`).
pub const CDDA_DATA_SIZE: usize = 2352;

/// Number of XA/CDDA frames per second (`CD_ROM_XA_FRAMES` / `CD_ROM_CDDA_FRAMES`).
pub const CD_ROM_XA_FRAMES: i32 = 75;

/// XA interval between data and audio sessions (`CD_ROM_XA_INTERVAL`).
pub const CD_ROM_XA_INTERVAL: i32 = (60 + 90 + 2) * CD_ROM_XA_FRAMES;

/// Number of CDDA frames (sectors) per second (`(44100 * 4) / 2352 == 75`).
pub const CD_ROM_CDDA_FRAMES: u32 = (44_100 * 4) / (CDDA_DATA_SIZE as u32);

/// Subcode Channel Q data track flag (`CD_ROM_SUBCODE_DATA`).
pub const CD_ROM_SUBCODE_DATA: i32 = 0x04;

/// CDDA audio sample rate in Hz.
pub const CDDA_SAMPLE_RATE: u32 = 44_100;

/// CDDA channel count (stereo).
pub const CDDA_CHANNELS: u32 = 2;

/// Bytes per stereo 16-bit PCM sample frame (`4`).
pub const CDDA_BYTES_PER_SAMPLE: usize = 4;

/// Sector type passed to `ioctl_ReadSectors` for CDDA (`CDDA_TYPE`).
pub const CDDA_TYPE: i32 = 0;

/// Standard 2-second (150-frame) TOC pregap offset (`LBAPregap`).
pub const CDDA_PREGAP_SECTORS: i32 = 150;

/// Signed 16-bit little-endian PCM codec FourCC (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Default MusicBrainz server hostname (`MUSICBRAINZ_DEFAULT_SERVER`).
pub const MUSICBRAINZ_DEFAULT_SERVER: &str = "musicbrainz.org";

/// Platform default Audio CD device path (`CD_DEVICE`).
#[cfg(any(target_os = "windows", target_os = "os2"))]
pub const CD_DEVICE: &str = "D:";
#[cfg(target_os = "openbsd")]
pub const CD_DEVICE: &str = "/dev/cd0c";
#[cfg(target_os = "linux")]
pub const CD_DEVICE: &str = "/dev/sr0";
#[cfg(not(any(
    target_os = "windows",
    target_os = "os2",
    target_os = "openbsd",
    target_os = "linux"
)))]
pub const CD_DEVICE: &str = "/dev/cdrom";

/// Module metadata matching the `vlc_module_begin()` descriptor in `cdda.c`.
pub const MODULE_SHORTNAME: &str = "Audio CD";
pub const MODULE_DESCRIPTION: &str = "Audio CD input";
pub const MODULE_HELP: &str = "Usage hint: [cdda:][device][@[track]]";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["cdda", "cddasimple"];

/// Single TOC sector entry (`vcddev_sector_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VcdSector {
    pub i_lba: i32,
    pub i_control: i32,
}

/// Disc Table of Contents (`vcddev_toc_t`).
///
/// `i_tracks` is the number of tracks (`i_last_track - i_first_track + 1`,
/// or stored track entries), while `p_sectors` contains `i_tracks + 1`
/// entries where `p_sectors[i_tracks]` is the lead-out sector.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VcdToc {
    pub i_tracks: i32,
    pub p_sectors: Vec<VcdSector>,
    pub i_first_track: i32,
    pub i_last_track: i32,
}

impl VcdToc {
    /// Creates an empty TOC.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the TOC to an empty state (`vcddev_toc_Reset`).
    pub fn reset(&mut self) {
        self.i_tracks = 0;
        self.p_sectors.clear();
        self.i_first_track = 0;
        self.i_last_track = 0;
    }
}

/// Result of reading raw CDDA sectors (`ioctl_ReadSectors`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SectorReadStatus {
    /// `0`: All requested sectors read successfully.
    Ok,
    /// `-1`: Recoverable read error (e.g., scratched sector); demuxer skips one sector.
    RecoverableError,
    /// `-2`: Irrecoverable error (disc ejected / drive disconnected); demuxer aborts.
    FatalError,
}

/// Track entry returned by MusicBrainz (`musicbrainz_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MusicBrainzTrack {
    pub index: u32,
    pub title: Option<String>,
    pub artist: Option<String>,
}

/// Release entry returned by MusicBrainz (`musicbrainz_release_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MusicBrainzRelease {
    pub id: Option<String>,
    pub group_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub date: Option<String>,
    pub coverart_url: Option<String>,
    pub tracks: Vec<MusicBrainzTrack>,
}

/// Recording result returned by MusicBrainz (`musicbrainz_recording_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MusicBrainzRecording {
    pub releases: Vec<MusicBrainzRelease>,
}

/// Configuration variables inherited by the CDDA module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CddaConfig {
    pub cd_audio: String,
    pub cdda_track: u32,
    pub cdda_first_sector: u32,
    pub cdda_last_sector: u32,
    pub disc_caching_ms: i64,
    pub musicbrainz_server: String,
    pub metadata_network_access: bool,
}

impl Default for CddaConfig {
    fn default() -> Self {
        Self {
            cd_audio: CD_DEVICE.to_string(),
            cdda_track: 0,
            cdda_first_sector: INVALID_SECTOR,
            cdda_last_sector: INVALID_SECTOR,
            disc_caching_ms: 300,
            musicbrainz_server: MUSICBRAINZ_DEFAULT_SERVER.to_string(),
            metadata_network_access: false,
        }
    }
}

/// Elementary stream audio format configured by `DemuxOpen`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CddaAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
}

impl Default for CddaAudioFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16L,
            rate: CDDA_SAMPLE_RATE,
            channels: CDDA_CHANNELS,
        }
    }
}

/// Abstract CD-ROM device interface corresponding to `vcddev_t` and `ioctl_*`.
pub trait CddaDevice {
    /// Reads the disc TOC (`ioctl_GetTOC`).
    fn read_toc(&self) -> VlcResult<VcdToc>;

    /// Reads `count` raw CDDA sectors starting at `lba` into `buf` (`ioctl_ReadSectors`).
    fn read_sectors(&self, lba: u32, count: u32, buf: &mut [u8]) -> SectorReadStatus;

    /// Reads optional CD-TEXT entries (`ioctl_GetCdText`). Entry `0` holds album metadata;
    /// entries `1..` hold per-track metadata.
    fn read_cd_text(&self) -> VlcResult<Vec<Option<VlcMeta>>> {
        Err(VlcError::NotFound("CD-TEXT information missing".to_string()))
    }
}

/// Abstract MusicBrainz metadata client used by `GetMusicbrainzInfo`.
pub trait MusicBrainzClient {
    fn lookup_by_disc_id(&self, server: &str, disc_id: &str) -> Option<MusicBrainzRecording>;
    fn lookup_by_toc(&self, server: &str, toc_query: &str) -> Option<MusicBrainzRecording>;
}

/// Resolved target from `DiscOpen`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscTarget {
    pub device_path: String,
    pub track: u32,
}

/// Decodes a percent-encoded URI string (`vlc_uri_decode_duplicate`).
pub fn uri_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses `"/Track <number>*"` matching `sscanf(sl, "/Track %2u", &track) == 1`.
fn parse_gnome_track_suffix(suffix: &str) -> Option<u32> {
    let rest = suffix.strip_prefix("/Track ")?;
    let trimmed = rest.trim_start();
    let digits: String = trimmed
        .chars()
        .take(2)
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// Resolves the device path and track number according to `DiscOpen` in `cdda.c`.
///
/// When `unix_cdda_location` is `true` (corresponding to `DIR_SEP_CHAR == '/'`),
/// non-empty `location` strings are URI-decoded and checked for GNOME CDDA syntax
/// (`"/"` or `"/Track <nn>"`), prepending `"/dev/"`.
/// When `trim_drive_backslash` is `true` (Windows / OS/2), a trailing `"\\"` after
/// a drive colon (e.g., `"D:\\"`) is trimmed to `"D:"`.
pub fn resolve_disc_target_with_platform(
    location: Option<&str>,
    filepath: Option<&str>,
    config: &CddaConfig,
    unix_cdda_location: bool,
    trim_drive_backslash: bool,
) -> VlcResult<DiscTarget> {
    let mut track = config.cdda_track;

    let mut devpath = if let Some(path) = filepath {
        path.to_string()
    } else if let Some(loc) = location.filter(|s| !s.is_empty()) {
        if !unix_cdda_location {
            return Err(VlcError::Unsupported(
                "CDDA URI location parsing is only supported on POSIX paths".to_string(),
            ));
        }
        let mut dec = uri_decode(loc);
        if let Some(sl_idx) = dec.rfind('/') {
            let suffix = &dec[sl_idx..];
            if suffix.len() == 1 {
                dec.truncate(sl_idx);
            } else if let Some(parsed_track) = parse_gnome_track_suffix(suffix) {
                if parsed_track != 0 {
                    track = parsed_track;
                }
                dec.truncate(sl_idx);
            }
        }
        format!("/dev/{dec}")
    } else if !config.cd_audio.is_empty() {
        config.cd_audio.clone()
    } else {
        return Err(VlcError::NotFound("no Audio CD device configured".to_string()));
    };

    if trim_drive_backslash {
        let b = devpath.as_bytes();
        if b.len() == 3 && b[0] != 0 && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
            devpath.truncate(2);
        }
    }

    Ok(DiscTarget {
        device_path: devpath,
        track,
    })
}

/// Platform-default wrapper around [`resolve_disc_target_with_platform`].
pub fn resolve_disc_target(
    location: Option<&str>,
    filepath: Option<&str>,
    config: &CddaConfig,
) -> VlcResult<DiscTarget> {
    let unix_loc = cfg!(not(any(target_os = "windows", target_os = "os2")));
    let trim_backslash = cfg!(any(target_os = "windows", target_os = "os2"));
    resolve_disc_target_with_platform(location, filepath, config, unix_loc, trim_backslash)
}

/// Adds the 150-frame CD pregap to an LBA sector (`LBAPregap`).
#[inline]
pub const fn lba_pregap(i_sector: i32) -> i32 {
    i_sector + CDDA_PREGAP_SECTORS
}

/// Converts a sector/frame count to `VlcTick` at `rate` frames per second (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return VLC_TICK_INVALID;
    }
    ((samples as i64) * CLOCK_FREQ) / (rate as i64)
}

/// Converts a `VlcTick` duration to a sector/frame count at `rate` frames per second
/// (`samples_from_vlc_tick`).
#[inline]
pub const fn samples_from_vlc_tick(tick: VlcTick, rate: u32) -> u32 {
    if tick <= 0 {
        return 0;
    }
    ((tick * (rate as i64)) / CLOCK_FREQ) as u32
}

/// Exact rational-remainder timestamp accumulator mirroring VLC's `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CddaDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl CddaDate {
    /// Initializes a `CddaDate` (`date_Init`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the current timestamp and resets remainder (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` ticks at `divider_num / divider_den` Hz (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let divider = self.divider_num as u64;
        let dividend = (count as u64) * (CLOCK_FREQ as u64) * (self.divider_den as u64)
            + (self.remainder as u64);
        self.date += (dividend / divider) as VlcTick;
        self.remainder = (dividend % divider) as u32;
        self.date
    }
}

/// Computes the contiguous audio track range in `toc`, stripping leading/trailing
/// data tracks and fixing copy-protected TOCs (`TOC_GetAudioRange`).
///
/// Returns `(audio_track_count, first_audio_track, last_audio_track)`.
pub fn toc_get_audio_range(toc: &mut VcdToc) -> (i32, i32, i32) {
    if toc.i_tracks < 1 || toc.p_sectors.is_empty() {
        return (0, 0, 0);
    }

    let mut i_first = toc.i_first_track;
    let mut i_last = toc.i_last_track;

    let mut i = i_first;
    while i < toc.i_tracks {
        let idx = (i - 1) as usize;
        if idx >= toc.p_sectors.len() || (toc.p_sectors[idx].i_control & CD_ROM_SUBCODE_DATA) == 0 {
            break;
        }
        i_first += 1;
        i += 1;
    }

    let mut i = i_last;
    while i > 0 {
        let idx = (i - 1) as usize;
        if idx < toc.p_sectors.len() && (toc.p_sectors[idx].i_control & CD_ROM_SUBCODE_DATA) == 0 {
            break;
        }
        i_last -= 1;
        i -= 1;
    }

    // FIX copy protection TOC
    // https://github.com/metabrainz/libdiscid/blob/e46249415eb6d657ecc63667b03d670a4347712f/src/toc.c#L101
    loop {
        let last_idx = i_last - toc.i_first_track;
        let lout_idx = toc.i_tracks;
        if last_idx < 0
            || lout_idx < 0
            || (last_idx as usize) >= toc.p_sectors.len()
            || (lout_idx as usize) >= toc.p_sectors.len()
        {
            break;
        }
        let last_lba = toc.p_sectors[last_idx as usize].i_lba;
        let lout_lba = toc.p_sectors[lout_idx as usize].i_lba;
        if lout_lba > last_lba || i_last <= i_first {
            break;
        }
        i_last -= 1;
        toc.i_last_track = i_last;
        toc.p_sectors[last_idx as usize].i_lba -= CD_ROM_XA_INTERVAL;
        toc.i_tracks -= 1;
    }

    let count = if i_last >= i_first {
        i_last - i_first + 1
    } else {
        0
    };
    (count, i_first, i_last)
}

/// Computes the MusicBrainz DiscID for a CDDA TOC (`BuildMusicbrainzDiscID`).
///
/// Uses FIPS 180-4 SHA-1 and MusicBrainz URL-safe Base64 (`+` -> `.`, `/` -> `_`, `=` -> `-`).
pub fn build_musicbrainz_disc_id(
    toc: &VcdToc,
    i_total: i32,
    i_first: i32,
    i_last: i32,
) -> Option<String> {
    if i_total < 0 || toc.i_tracks < 0 {
        return None;
    }
    let total_usize = i_total as usize;
    let tracks_usize = toc.i_tracks as usize;
    if total_usize > toc.p_sectors.len() || tracks_usize >= toc.p_sectors.len() {
        return None;
    }

    let mut hasher = Sha1::new();
    hasher.update(format!("{:02X}", i_first as u32).as_bytes());
    hasher.update(format!("{:02X}", i_last as u32).as_bytes());

    let i_last_track_end = if toc.i_tracks > i_total {
        lba_pregap(toc.p_sectors[total_usize].i_lba) - CD_ROM_XA_INTERVAL
    } else {
        lba_pregap(toc.p_sectors[tracks_usize].i_lba)
    };
    hasher.update(format!("{:08X}", i_last_track_end as u32).as_bytes());

    for i in 0..total_usize {
        hasher.update(format!("{:08X}", lba_pregap(toc.p_sectors[i].i_lba) as u32).as_bytes());
    }

    for i in i_total..100 {
        if i == toc.i_tracks {
            continue;
        }
        hasher.update(b"00000000");
    }

    let digest = hasher.finalize();
    Some(musicbrainz_base64(&digest))
}

/// Builds the fuzzy TOC query string used when DiscID lookup is unavailable (`GetMusicbrainzInfo`).
pub fn build_musicbrainz_toc_query(
    toc: &VcdToc,
    i_total: i32,
    i_first: i32,
    i_last: i32,
) -> Option<String> {
    if i_total < 0 || toc.i_tracks < 0 {
        return None;
    }
    let total_usize = i_total as usize;
    let tracks_usize = toc.i_tracks as usize;
    if total_usize > toc.p_sectors.len() || tracks_usize >= toc.p_sectors.len() {
        return None;
    }

    let i_last_track_end = if toc.i_tracks > i_total {
        lba_pregap(toc.p_sectors[total_usize].i_lba) - CD_ROM_XA_INTERVAL
    } else {
        lba_pregap(toc.p_sectors[tracks_usize].i_lba)
    };

    let mut query = format!("toc={}+{}", i_first, i_last);
    query.push_str(&format!("+{}", i_last_track_end));
    for i in 0..total_usize {
        query.push_str(&format!("+{}", lba_pregap(toc.p_sectors[i].i_lba)));
    }
    Some(query)
}

fn musicbrainz_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('-');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('-');
        }
        i += 3;
    }
    out
}

/// Pure-Rust SHA-1 (FIPS 180-4) for MusicBrainz DiscID hashing.
struct Sha1 {
    state: [u32; 5],
    bit_len: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Sha1 {
    const fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0],
            bit_len: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        for &b in data {
            self.buf[self.buf_len] = b;
            self.buf_len += 1;
            self.bit_len = self.bit_len.wrapping_add(8);
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
    }

    fn finalize(mut self) -> [u8; 20] {
        let total_bits = self.bit_len;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            while self.buf_len < 64 {
                self.buf[self.buf_len] = 0;
                self.buf_len += 1;
            }
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        while self.buf_len < 56 {
            self.buf[self.buf_len] = 0;
            self.buf_len += 1;
        }
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut out = [0u8; 20];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = self.state;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
    }
}

/// Fetches MusicBrainz recording metadata using DiscID first and TOC query fallback
/// (`GetMusicbrainzInfo`).
pub fn get_musicbrainz_info(
    client: &dyn MusicBrainzClient,
    server: &str,
    toc: &VcdToc,
    i_total: i32,
    i_first: i32,
    i_last: i32,
) -> Option<MusicBrainzRecording> {
    if server.is_empty() {
        return None;
    }
    if let Some(disc_id) = build_musicbrainz_disc_id(toc, i_total, i_first, i_last) {
        if let Some(rec) = client.lookup_by_disc_id(server, &disc_id) {
            return Some(rec);
        }
    }
    if let Some(query) = build_musicbrainz_toc_query(toc, i_total, i_first, i_last) {
        return client.lookup_by_toc(server, &query);
    }
    None
}

/// Status returned by `CddaDemuxer::demux`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxStatus {
    /// Emitted an audio frame along with the updated PCR timestamp (`es_out_SetPCR`).
    Frame { frame: VlcFrame, pcr: VlcTick },
    /// Skipped a recoverable bad sector (`VLC_DEMUXER_SUCCESS` with no frame).
    SkippedSector,
    /// Reached end of track (`VLC_DEMUXER_EOF`).
    Eof,
}

/// Control queries handled by `CddaDemuxer::control` (`DemuxControl`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    SetPauseState(bool),
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
}

/// Control responses returned by `CddaDemuxer::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Single-track CDDA demuxer (`demux_sys_t` + `DemuxOpen` / `Demux` / `DemuxControl`).
pub struct CddaDemuxer<D: CddaDevice> {
    device: D,
    format: CddaAudioFormat,
    pts: CddaDate,
    start: u32,
    length: u32,
    position: u32,
    disc_caching_ms: i64,
}

impl<D: CddaDevice> fmt::Debug for CddaDemuxer<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CddaDemuxer")
            .field("format", &self.format)
            .field("pts", &self.pts)
            .field("start", &self.start)
            .field("length", &self.length)
            .field("position", &self.position)
            .finish()
    }
}

impl<D: CddaDevice> CddaDemuxer<D> {
    /// Opens a single CDDA track demuxer (`DemuxOpen`).
    pub fn open(device: D, track: u32, config: &CddaConfig) -> VlcResult<Self> {
        let mut start = config.cdda_first_sector;
        let mut length = config.cdda_last_sector.wrapping_sub(start);

        if start == INVALID_SECTOR || length == INVALID_SECTOR {
            let mut toc = device.read_toc()?;
            let (i_cdda_tracks, i_cdda_first, i_cdda_last) = toc_get_audio_range(&mut toc);

            if track == 0 || i_cdda_tracks <= 0 || track > (i_cdda_tracks as u32) {
                return Err(VlcError::InvalidArg(format!(
                    "invalid track number: {track}/{i_cdda_tracks}"
                )));
            }

            let t = (track - 1) as usize;
            if t + 1 >= toc.p_sectors.len() {
                return Err(VlcError::InvalidArg(format!(
                    "track index {t} out of TOC bounds"
                )));
            }

            let i_first_sector = toc.p_sectors[t].i_lba;
            let mut i_last_sector = toc.p_sectors[t + 1].i_lba;
            if (i_cdda_first as u32) + (t as u32) == (i_cdda_last as u32)
                && toc.i_last_track > i_cdda_last
            {
                i_last_sector -= CD_ROM_XA_INTERVAL;
            }
            if i_last_sector < i_first_sector || i_first_sector < 0 {
                return Err(VlcError::Generic("invalid track sector range".to_string()));
            }

            start = i_first_sector as u32;
            length = (i_last_sector - i_first_sector) as u32;
        }

        let mut pts = CddaDate::new(CD_ROM_CDDA_FRAMES, 1);
        pts.set(VLC_TICK_0);

        Ok(Self {
            device,
            format: CddaAudioFormat::default(),
            pts,
            start,
            length,
            position: 0,
            disc_caching_ms: config.disc_caching_ms,
        })
    }

    /// Returns the elementary stream format (`AUDIO_ES`, `VLC_CODEC_S16L`, 44.1 kHz stereo).
    pub const fn format(&self) -> CddaAudioFormat {
        self.format
    }

    /// Track start LBA sector.
    pub const fn start_sector(&self) -> u32 {
        self.start
    }

    /// Track length in sectors.
    pub const fn length_sectors(&self) -> u32 {
        self.length
    }

    /// Current sector offset within the track.
    pub const fn position_sectors(&self) -> u32 {
        self.position
    }

    /// Reads up to [`CDDA_BLOCKS_ONCE`] sectors and produces the next PCM [`VlcFrame`] (`Demux`).
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        if self.position >= self.length {
            return Ok(DemuxStatus::Eof);
        }

        let mut count = CDDA_BLOCKS_ONCE;
        if self.position.saturating_add(count) >= self.length {
            count = self.length - self.position;
        }

        let byte_len = (count as usize) * CDDA_DATA_SIZE;
        let mut buf = vec![0u8; byte_len];

        let lba = self.start.saturating_add(self.position);
        match self.device.read_sectors(lba, count, &mut buf) {
            SectorReadStatus::Ok => {}
            SectorReadStatus::RecoverableError => {
                // Skip potentially bad sector
                self.position = self.position.saturating_add(1);
                return Ok(DemuxStatus::SkippedSector);
            }
            SectorReadStatus::FatalError => {
                return Err(VlcError::Io(format!("cannot read sector {}", self.position)));
            }
        }

        self.position += count;

        let pts = self.pts.get();
        let pcr = self.pts.increment(count);

        let mut frame = VlcFrame::new(buf);
        frame.nb_samples = (byte_len / CDDA_BYTES_PER_SAMPLE) as u32;
        frame.dts = pts;
        frame.pts = pts;

        Ok(DemuxStatus::Frame { frame, pcr })
    }

    /// Handles demuxer control queries (`DemuxControl`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanSeek
            | DemuxControlQuery::CanPause
            | DemuxControlQuery::CanControlPace => Ok(DemuxControlReply::Bool(true)),
            DemuxControlQuery::GetPtsDelay => {
                Ok(DemuxControlReply::Tick(vlc_tick_from_ms(self.disc_caching_ms)))
            }
            DemuxControlQuery::SetPauseState(_) => Ok(DemuxControlReply::Ack),
            DemuxControlQuery::GetPosition => {
                let pos = if self.length == 0 {
                    0.0
                } else {
                    (self.position as f64) / (self.length as f64)
                };
                Ok(DemuxControlReply::Position(pos))
            }
            DemuxControlQuery::SetPosition(pos) => {
                let clamped = if pos.is_finite() { pos.clamp(0.0, 1.0) } else { 0.0 };
                let target = (clamped * (self.length as f64)).round() as u32;
                self.position = target.min(self.length);
                self.pts.set(VLC_TICK_0);
                self.pts.increment(self.position);
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::GetLength => Ok(DemuxControlReply::Tick(vlc_tick_from_samples(
                self.length,
                CD_ROM_CDDA_FRAMES,
            ))),
            DemuxControlQuery::GetTime => Ok(DemuxControlReply::Tick(vlc_tick_from_samples(
                self.position,
                CD_ROM_CDDA_FRAMES,
            ))),
            DemuxControlQuery::SetTime(tick) => {
                self.position = samples_from_vlc_tick(tick, CD_ROM_CDDA_FRAMES).min(self.length);
                self.pts.set(VLC_TICK_0);
                self.pts.increment(self.position);
                Ok(DemuxControlReply::Ack)
            }
        }
    }

    /// Releases the underlying device.
    pub fn close(self) -> D {
        self.device
    }
}

/// Standard metadata keys mirroring `vlc_meta_*` used in `cdda.c`.
pub mod meta_keys {
    pub const TITLE: &str = "title";
    pub const ARTIST: &str = "artist";
    pub const ALBUM_ARTIST: &str = "album_artist";
    pub const ALBUM: &str = "album";
    pub const GENRE: &str = "genre";
    pub const DESCRIPTION: &str = "description";
    pub const DATE: &str = "date";
    pub const TRACK_NUM: &str = "track_number";
    pub const TRACK_TOTAL: &str = "track_total";
    pub const ARTWORK_URL: &str = "artwork_url";
    pub const AUTHOR: &str = "AUTHOR";
    pub const COMPOSER: &str = "COMPOSER";
    pub const ARRANGER: &str = "ARRANGER";
    pub const ISRC: &str = "ISRC";
}

/// Playlist entry emitted by `CddaAccess::read_dir` (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CddaInputItem {
    pub url: String,
    pub name: String,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub meta: VlcMeta,
}

/// Whole-disc CDDA directory access (`access_sys_t` + `AccessOpen` / `ReadDir` / `AccessGetMeta`).
#[derive(Debug)]
pub struct CddaAccess<D: CddaDevice> {
    device: D,
    toc: VcdToc,
    i_cdda_tracks: i32,
    i_cdda_first: i32,
    i_cdda_last: i32,
    cdtext: Vec<Option<VlcMeta>>,
    mbrecord: Option<MusicBrainzRecording>,
}

impl<D: CddaDevice> CddaAccess<D> {
    /// Opens whole-disc directory access (`AccessOpen`).
    pub fn open(
        device: D,
        config: &CddaConfig,
        mb_client: Option<&dyn MusicBrainzClient>,
    ) -> VlcResult<Self> {
        let mut toc = device.read_toc()?;
        let (i_cdda_tracks, i_cdda_first, i_cdda_last) = toc_get_audio_range(&mut toc);
        if i_cdda_tracks == 0 {
            return Err(VlcError::NotFound("no audio tracks found".to_string()));
        }

        let cdtext = device.read_cd_text().unwrap_or_default();
        let mbrecord = if config.metadata_network_access {
            mb_client.and_then(|client| {
                get_musicbrainz_info(
                    client,
                    &config.musicbrainz_server,
                    &toc,
                    i_cdda_tracks,
                    i_cdda_first,
                    i_cdda_last,
                )
            })
        } else {
            None
        };

        Ok(Self {
            device,
            toc,
            i_cdda_tracks,
            i_cdda_first,
            i_cdda_last,
            cdtext,
            mbrecord,
        })
    }

    /// Number of audio tracks discovered in the TOC.
    pub const fn track_count(&self) -> i32 {
        self.i_cdda_tracks
    }

    /// Populates disc-level metadata (`AccessGetMeta`).
    pub fn get_meta(&self, meta: &mut VlcMeta) {
        meta.set(meta_keys::TITLE, "Audio CD");
        if let Some(Some(album_meta)) = self.cdtext.first() {
            for (k, v) in &album_meta.fields {
                meta.set(k.clone(), v.clone());
            }
        }
    }

    /// Enumerates all audio tracks on the disc as playlist entries (`ReadDir`).
    pub fn read_dir(&self, access_url: &str) -> VlcResult<Vec<CddaInputItem>> {
        let mut items = Vec::with_capacity(self.i_cdda_tracks.max(0) as usize);
        let cdda_offset = self.i_cdda_first - self.toc.i_first_track;
        let track_total = self
            .toc
            .i_last_track
            .saturating_sub(self.toc.i_first_track)
            .max(0);

        for i in 0..self.i_cdda_tracks {
            let sector_idx = (i + cdda_offset) as usize;
            if sector_idx + 1 >= self.toc.p_sectors.len() {
                break;
            }

            let i_first_sector = self.toc.p_sectors[sector_idx].i_lba;
            let mut i_last_sector = self.toc.p_sectors[sector_idx + 1].i_lba;
            if self.i_cdda_first + i == self.i_cdda_last
                && self.toc.i_last_track > self.i_cdda_last
            {
                i_last_sector -= CD_ROM_XA_INTERVAL;
            }

            let sector_span = (i_last_sector - i_first_sector).max(0) as u32;
            let duration = vlc_tick_from_samples(sector_span, CD_ROM_CDDA_FRAMES);
            let default_name = format!("Audio CD - Track {:02}", i + 1);

            let options = vec![
                format!("cdda-track={}", i + 1),
                format!("cdda-first-sector={i_first_sector}"),
                format!("cdda-last-sector={i_last_sector}"),
            ];

            let mut title: Option<&str> = None;
            let mut artist: Option<&str> = None;
            let mut album_artist: Option<&str> = None;
            let mut album: Option<&str> = None;
            let mut genre: Option<&str> = None;
            let mut description: Option<&str> = None;
            let mut author: Option<&str> = None;
            let mut composer: Option<&str> = None;
            let mut arranger: Option<&str> = None;
            let mut isrc: Option<&str> = None;
            let mut year: u32 = 0;

            if !self.cdtext.is_empty() {
                if let Some(Some(m)) = self.cdtext.first() {
                    fill_if_empty(&mut genre, m.get(meta_keys::GENRE));
                    fill_if_empty(&mut description, m.get(meta_keys::DESCRIPTION));
                }
                if let Some(Some(m)) = self.cdtext.get((i + 1) as usize) {
                    fill_if_empty(&mut title, m.get(meta_keys::TITLE));
                    fill_if_empty(&mut artist, m.get(meta_keys::ARTIST));
                    fill_if_empty(&mut album_artist, m.get(meta_keys::ALBUM_ARTIST));
                    fill_if_empty(&mut album, m.get(meta_keys::ALBUM));
                    fill_if_empty(&mut genre, m.get(meta_keys::GENRE));
                    fill_if_empty(&mut description, m.get(meta_keys::DESCRIPTION));
                    author = m.get(meta_keys::AUTHOR);
                    composer = m.get(meta_keys::COMPOSER);
                    arranger = m.get(meta_keys::ARRANGER);
                    isrc = m.get(meta_keys::ISRC);
                }
            }

            let mut meta = VlcMeta::new();
            let mut item_name = default_name;

            if let Some(rec) = &self.mbrecord {
                if let Some(r) = rec.releases.first() {
                    for trk in &r.tracks {
                        if trk.index == (i as u32) + 1 {
                            if let Some(t) = trk.title.as_deref() {
                                fill_if_empty(&mut title, Some(t));
                                fill_if_empty(&mut artist, trk.artist.as_deref());
                            }
                            break;
                        }
                    }
                    fill_if_empty(&mut album, r.title.as_deref());
                    if let Some(ra) = non_empty(r.artist.as_deref()) {
                        artist = Some(ra);
                        meta.set(meta_keys::ALBUM_ARTIST, ra);
                    }
                    if year == 0 {
                        if let Some(date_str) = r.date.as_deref() {
                            if let Some(parsed_year) = parse_year_4(date_str) {
                                year = parsed_year;
                            }
                        }
                    }
                    if let Some(art) = non_empty(r.coverart_url.as_deref()) {
                        meta.set(meta_keys::ARTWORK_URL, art);
                    }
                }
            }

            if let Some(t) = non_empty(title) {
                item_name = t.to_string();
                meta.set(meta_keys::TITLE, t);
            }
            if let Some(a) = non_empty(artist) {
                meta.set(meta_keys::ARTIST, a);
            }
            if let Some(aa) = non_empty(album_artist) {
                meta.set(meta_keys::ALBUM_ARTIST, aa);
            }
            if let Some(g) = non_empty(genre) {
                meta.set(meta_keys::GENRE, g);
            }
            if let Some(d) = non_empty(description) {
                meta.set(meta_keys::DESCRIPTION, d);
            }
            if let Some(al) = non_empty(album) {
                meta.set(meta_keys::ALBUM, al);
            }
            if let Some(au) = non_empty(author) {
                meta.set(meta_keys::AUTHOR, au);
            }
            if let Some(co) = non_empty(composer) {
                meta.set(meta_keys::COMPOSER, co);
            }
            if let Some(ar) = non_empty(arranger) {
                meta.set(meta_keys::ARRANGER, ar);
            }
            if let Some(is) = non_empty(isrc) {
                meta.set(meta_keys::ISRC, is);
            }
            if year != 0 {
                meta.set(meta_keys::DATE, year.to_string());
            }

            let track_num = (i + 1).to_string();
            if track_num.len() < 4 {
                meta.set(meta_keys::TRACK_NUM, track_num);
            }
            meta.set(meta_keys::TRACK_TOTAL, track_total.to_string());

            items.push(CddaInputItem {
                url: access_url.to_string(),
                name: item_name,
                duration,
                options,
                meta,
            });
        }

        Ok(items)
    }

    /// Closes the access module and returns the underlying device (`AccessClose`).
    pub fn close(self) -> D {
        self.device
    }
}

#[inline]
fn non_empty(s: Option<&str>) -> Option<&str> {
    s.filter(|v| !v.is_empty())
}

#[inline]
fn fill_if_empty<'a>(target: &mut Option<&'a str>, candidate: Option<&'a str>) {
    if non_empty(*target).is_none() {
        *target = candidate;
    }
}

fn parse_year_4(s: &str) -> Option<u32> {
    let digits: String = s.chars().take(4).take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u32>().ok()
    }
}

/// Top-level CDDA session dispatched by `Open` in `cdda.c`:
/// opens directory listing when `track == 0`, or single-track demuxing when `track > 0`.
#[derive(Debug)]
pub enum CddaSession<D: CddaDevice> {
    Access(CddaAccess<D>),
    Demux(CddaDemuxer<D>),
}

impl<D: CddaDevice> CddaSession<D> {
    /// Opens a CDDA session (`Open`).
    pub fn open<F>(
        location: Option<&str>,
        filepath: Option<&str>,
        config: &CddaConfig,
        mb_client: Option<&dyn MusicBrainzClient>,
        open_device: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(&str) -> VlcResult<D>,
    {
        let target = resolve_disc_target(location, filepath, config)?;
        let device = open_device(&target.device_path)?;
        if target.track == 0 {
            Ok(Self::Access(CddaAccess::open(device, config, mb_client)?))
        } else {
            Ok(Self::Demux(CddaDemuxer::open(device, target.track, config)?))
        }
    }

    /// Closes the session and returns the underlying device (`Close`).
    pub fn close(self) -> D {
        match self {
            Self::Access(a) => a.close(),
            Self::Demux(d) => d.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDisc {
        toc: VcdToc,
        cdtext: Vec<Option<VlcMeta>>,
        bad_sector_lba: Option<u32>,
        fatal_sector_lba: Option<u32>,
    }

    impl CddaDevice for MockDisc {
        fn read_toc(&self) -> VlcResult<VcdToc> {
            Ok(self.toc.clone())
        }

        fn read_sectors(&self, lba: u32, count: u32, buf: &mut [u8]) -> SectorReadStatus {
            if self.fatal_sector_lba == Some(lba) {
                return SectorReadStatus::FatalError;
            }
            if self.bad_sector_lba == Some(lba) {
                return SectorReadStatus::RecoverableError;
            }
            for i in 0..count {
                let start = (i as usize) * CDDA_DATA_SIZE;
                let end = start + CDDA_DATA_SIZE;
                buf[start..end].fill(((lba + i) & 0xFF) as u8);
            }
            SectorReadStatus::Ok
        }

        fn read_cd_text(&self) -> VlcResult<Vec<Option<VlcMeta>>> {
            Ok(self.cdtext.clone())
        }
    }

    fn sample_mixed_toc() -> VcdToc {
        // 2 audio tracks + 1 trailing data track + leadout
        VcdToc {
            i_tracks: 3,
            i_first_track: 1,
            i_last_track: 3,
            p_sectors: vec![
                VcdSector { i_lba: 0, i_control: 0 },
                VcdSector { i_lba: 1500, i_control: 0 },
                VcdSector { i_lba: 3000, i_control: CD_ROM_SUBCODE_DATA },
                VcdSector { i_lba: 5000, i_control: CD_ROM_SUBCODE_DATA },
            ],
        }
    }

    #[test]
    fn gnome_uri_and_windows_drive_resolution() {
        let mut cfg = CddaConfig::default();
        cfg.cdda_track = 3;

        let t1 = resolve_disc_target_with_platform(
            Some("sr0/Track%202"),
            None,
            &cfg,
            true,
            false,
        )
        .unwrap();
        assert_eq!(t1.device_path, "/dev/sr0");
        assert_eq!(t1.track, 2);

        // "/Track 0" preserves inherited track
        let t2 = resolve_disc_target_with_platform(
            Some("sr0/Track 0"),
            None,
            &cfg,
            true,
            false,
        )
        .unwrap();
        assert_eq!(t2.device_path, "/dev/sr0");
        assert_eq!(t2.track, 3);

        // Windows backslash trimming
        let t3 = resolve_disc_target_with_platform(None, Some("D:\\"), &cfg, false, true).unwrap();
        assert_eq!(t3.device_path, "D:");
    }

    #[test]
    fn toc_audio_range_and_musicbrainz_disc_id() {
        let mut toc = sample_mixed_toc();
        let (count, first, last) = toc_get_audio_range(&mut toc);
        assert_eq!((count, first, last), (2, 1, 2));

        // Known pure-audio 1-track TOC DiscID vector
        let pure_toc = VcdToc {
            i_tracks: 1,
            i_first_track: 1,
            i_last_track: 1,
            p_sectors: vec![
                VcdSector { i_lba: 0, i_control: 0 },
                VcdSector { i_lba: 15000, i_control: 0 },
            ],
        };
        let disc_id = build_musicbrainz_disc_id(&pure_toc, 1, 1, 1).unwrap();
        assert_eq!(disc_id.len(), 28);
        assert!(disc_id.ends_with('-'));

        let query = build_musicbrainz_toc_query(&pure_toc, 1, 1, 1).unwrap();
        assert_eq!(query, "toc=1+1+15150+150");
    }

    #[test]
    fn demuxer_reads_frames_skips_bad_sector_and_seeks() {
        let mut cfg = CddaConfig::default();
        cfg.cdda_first_sector = 100;
        cfg.cdda_last_sector = 125;

        let disc = MockDisc {
            toc: sample_mixed_toc(),
            cdtext: vec![],
            bad_sector_lba: Some(120),
            fatal_sector_lba: None,
        };

        let mut demuxer = CddaDemuxer::open(disc, 1, &cfg).unwrap();
        assert_eq!(demuxer.length_sectors(), 25);

        // First read: 20 sectors (100..120)
        match demuxer.demux().unwrap() {
            DemuxStatus::Frame { frame, pcr } => {
                assert_eq!(frame.data.len(), 20 * CDDA_DATA_SIZE);
                assert_eq!(frame.nb_samples, (20 * CDDA_DATA_SIZE / 4) as u32);
                assert_eq!(frame.pts, VLC_TICK_0);
                assert!(pcr > frame.pts);
            }
            other => panic!("unexpected demux status: {other:?}"),
        }

        // Next sector is 120 (recoverable error -> skips 1 sector)
        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::SkippedSector);
        assert_eq!(demuxer.position_sectors(), 21);

        // Remaining 4 sectors
        match demuxer.demux().unwrap() {
            DemuxStatus::Frame { frame, .. } => {
                assert_eq!(frame.data.len(), 4 * CDDA_DATA_SIZE);
            }
            other => panic!("unexpected demux status: {other:?}"),
        }

        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::Eof);

        // Seek back to start via SetTime(0)
        demuxer.control(DemuxControlQuery::SetTime(0)).unwrap();
        assert_eq!(demuxer.position_sectors(), 0);
        assert_eq!(
            demuxer.control(DemuxControlQuery::GetLength).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_samples(25, CD_ROM_CDDA_FRAMES))
        );
    }

    #[test]
    fn access_readdir_merges_cdtext_and_options() {
        let mut album_meta = VlcMeta::new();
        album_meta.set(meta_keys::GENRE, "Jazz");
        let mut trk1_meta = VlcMeta::new();
        trk1_meta.set(meta_keys::TITLE, "Opening Theme");
        trk1_meta.set(meta_keys::ARTIST, "Quartet");
        trk1_meta.set(meta_keys::ISRC, "USRC17607839");

        let disc = MockDisc {
            toc: sample_mixed_toc(),
            cdtext: vec![Some(album_meta), Some(trk1_meta)],
            bad_sector_lba: None,
            fatal_sector_lba: None,
        };

        let cfg = CddaConfig::default();
        let access = CddaAccess::open(disc, &cfg, None).unwrap();
        assert_eq!(access.track_count(), 2);

        let items = access.read_dir("cdda:///dev/sr0").unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Opening Theme");
        assert_eq!(items[0].meta.get(meta_keys::GENRE), Some("Jazz"));
        assert_eq!(items[0].meta.get(meta_keys::ISRC), Some("USRC17607839"));
        assert_eq!(items[0].options[0], "cdda-track=1");
        assert_eq!(items[1].name, "Audio CD - Track 02");
        assert_eq!(items[1].options[0], "cdda-track=2");
    }
}
