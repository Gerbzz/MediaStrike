//! Pure-Rust port of `videolan/vlc` [`modules/demux/mp4/meta.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/mp4/meta.h).
//!
//! MP4 / QuickTime metadata handling types, iTunes triplet callback contracts,
//! and self-contained `SetupMeta` box traversal.
//!
//! # Provenance & License
//! Ported from `modules/demux/mp4/meta.h` (and companion triplet/box dispatch
//! contracts from `modules/demux/mp4/meta.c`) in `videolan/vlc`.
//! Copyright (C) 2001-2004, 2010, 2014 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later.

use crate::prelude::*;

/// Discriminant for [`QtItunesTripletData`], corresponding to the anonymous
/// `enum { iTunSMPB, iTunNORM, iTunEncodingParams }` in `struct qt_itunes_triplet_data`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum QtItunesTripletType {
    /// Gapless playback / encoder delay and padding (`iTunSMPB`).
    iTunSMPB,
    /// Sound Check volume normalization and peak data (`iTunNORM`).
    iTunNORM,
    /// Target bitrate and VBR quality (`Encoding Params`).
    iTunEncodingParams,
}

/// Gapless audio timing payload (`SMPB` arm of `qt_itunes_triplet_data`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct QtItunesSmpb {
    pub delay: u32,
    pub padding: u32,
    pub original_samplescount: u64,
}

/// Sound Check loudness normalization payload (`NORM` arm of `qt_itunes_triplet_data`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QtItunesNorm {
    pub volume_adjust: f32,
    pub peak: f32,
}

/// Encoder parameters payload (`EncodingParams` arm of `qt_itunes_triplet_data`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct QtItunesEncodingParams {
    pub target_bitrate: u32,
    pub target_quality: u32,
}

/// Safe tagged-enum representation of `struct qt_itunes_triplet_data` from
/// `modules/demux/mp4/meta.h`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum QtItunesTripletData {
    Smpb(QtItunesSmpb),
    Norm(QtItunesNorm),
    EncodingParams(QtItunesEncodingParams),
}

/// C-header name alias for [`QtItunesTripletData`].
pub type qt_itunes_triplet_data = QtItunesTripletData;

impl QtItunesTripletData {
    /// Returns the discriminant corresponding to C's `data.type`.
    pub const fn triplet_type(&self) -> QtItunesTripletType {
        match self {
            Self::Smpb(_) => QtItunesTripletType::iTunSMPB,
            Self::Norm(_) => QtItunesTripletType::iTunNORM,
            Self::EncodingParams(_) => QtItunesTripletType::iTunEncodingParams,
        }
    }

    /// Returns the `SMPB` variant payload if present.
    pub const fn as_smpb(&self) -> Option<&QtItunesSmpb> {
        match self {
            Self::Smpb(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the `NORM` variant payload if present.
    pub const fn as_norm(&self) -> Option<&QtItunesNorm> {
        match self {
            Self::Norm(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the `EncodingParams` variant payload if present.
    pub const fn as_encoding_params(&self) -> Option<&QtItunesEncodingParams> {
        match self {
            Self::EncodingParams(v) => Some(v),
            _ => None,
        }
    }
}

/// Callback interface corresponding to `qt_itunes_callback` in `modules/demux/mp4/meta.h`.
///
/// Any `FnMut(&QtItunesTripletData)` closure automatically implements this trait,
/// eliminating the need for an untyped `void *priv` context pointer.
pub trait QtItunesCallback {
    fn on_triplet(&mut self, data: &QtItunesTripletData);
}

impl<F> QtItunesCallback for F
where
    F: FnMut(&QtItunesTripletData),
{
    fn on_triplet(&mut self, data: &QtItunesTripletData) {
        self(data);
    }
}

/// Well-known data type indicators for QuickTime/iTunes `data` atoms.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum Mp4WellKnownType {
    Reserved,
    Utf8,
    Utf16Be,
    Sjis,
    BeSigned,
    Utf8Sort,
    Utf16BeSort,
    Other(u32),
}

/// Entry inside an `mdta` `keys` box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4KeyEntry {
    pub namespace: VlcFourcc,
    pub value: String,
}

/// Self-contained payload representation for an MP4 metadata box node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mp4BoxData {
    #[default]
    Empty,
    Binary(Vec<u8>),
    Data {
        well_known_type: Mp4WellKnownType,
        blob: Vec<u8>,
    },
    Keys(Vec<Mp4KeyEntry>),
}

/// Self-contained MP4 metadata box tree node (`MP4_Box_t` projection for `SetupMeta`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4BoxNode {
    pub box_type: VlcFourcc,
    pub handler: VlcFourcc,
    pub index: u32,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4BoxNode>,
}

impl Mp4BoxNode {
    /// Creates a new box node with empty payload and no children.
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            box_type,
            handler: VlcFourcc(0),
            index: 0,
            data: Mp4BoxData::Empty,
            children: Vec::new(),
        }
    }

    /// Finds the first direct child matching `fourcc`.
    pub fn find_child(&self, fourcc: VlcFourcc) -> Option<&Mp4BoxNode> {
        self.children.iter().find(|c| c.box_type == fourcc)
    }

    /// Extracts a UTF-8 string from a `data` atom or direct `data` child if available.
    pub fn decode_string(&self) -> Option<String> {
        let data_atom = VlcFourcc::from_bytes(*b"data");
        if self.box_type == data_atom {
            return decode_box_data_string(&self.data);
        }
        if let Some(child) = self.find_child(data_atom) {
            return decode_box_data_string(&child.data);
        }
        match &self.data {
            Mp4BoxData::Binary(blob) if !blob.is_empty() => {
                Some(String::from_utf8_lossy(blob).trim_end_matches('\0').to_string())
            }
            _ => None,
        }
    }
}

fn decode_box_data_string(data: &Mp4BoxData) -> Option<String> {
    let Mp4BoxData::Data { well_known_type, blob } = data else {
        return None;
    };
    if blob.is_empty() {
        return None;
    }
    match well_known_type {
        Mp4WellKnownType::Utf8 | Mp4WellKnownType::Utf8Sort => {
            Some(String::from_utf8_lossy(blob).trim_end_matches('\0').to_string())
        }
        Mp4WellKnownType::Utf16Be | Mp4WellKnownType::Utf16BeSort => {
            let units: Vec<u16> = blob
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
        }
        _ => None,
    }
}

/// Parses an `iTunSMPB` whitespace-separated hexadecimal payload into
/// [`QtItunesTripletData::Smpb`].
///
/// Upstream format: `"%*X %X %X %llX"` (leading reserved field, delay, padding,
/// original sample count).
pub fn parse_itun_smpb(value: &str) -> VlcResult<QtItunesTripletData> {
    let mut tokens = value.split_ascii_whitespace();
    let t0 = tokens
        .next()
        .ok_or_else(|| VlcError::InvalidArg("iTunSMPB missing initial hex field".into()))?;
    let _reserved = u32::from_str_radix(t0, 16)
        .map_err(|e| VlcError::InvalidArg(format!("iTunSMPB invalid reserved field: {e}")))?;
    let t1 = tokens
        .next()
        .ok_or_else(|| VlcError::InvalidArg("iTunSMPB missing delay field".into()))?;
    let delay = u32::from_str_radix(t1, 16)
        .map_err(|e| VlcError::InvalidArg(format!("iTunSMPB invalid delay: {e}")))?;
    let t2 = tokens
        .next()
        .ok_or_else(|| VlcError::InvalidArg("iTunSMPB missing padding field".into()))?;
    let padding = u32::from_str_radix(t2, 16)
        .map_err(|e| VlcError::InvalidArg(format!("iTunSMPB invalid padding: {e}")))?;
    let t3 = tokens
        .next()
        .ok_or_else(|| VlcError::InvalidArg("iTunSMPB missing sample count field".into()))?;
    let original_samplescount = u64::from_str_radix(t3, 16)
        .map_err(|e| VlcError::InvalidArg(format!("iTunSMPB invalid sample count: {e}")))?;

    Ok(QtItunesTripletData::Smpb(QtItunesSmpb {
        delay,
        padding,
        original_samplescount,
    }))
}

/// Parses an `iTunNORM` whitespace-separated hexadecimal payload into
/// [`QtItunesTripletData::Norm`].
///
/// Upstream parses 8 hex `u32` fields (`0`, `1`, skip 4, `6`, `7`) and computes:
/// - `volume_adjust = -10.0 * log10(max(v0, v1) / 1000.0)`
/// - `peak = max(v6, v7) / 32768.0`
/// Returns `Ok(None)` when either volume or peak max is zero, matching upstream
/// callback suppression.
pub fn parse_itun_norm(value: &str) -> VlcResult<Option<QtItunesTripletData>> {
    let mut parsed = [0u32; 8];
    let mut tokens = value.split_ascii_whitespace();
    for (idx, slot) in parsed.iter_mut().enumerate() {
        let tok = tokens
            .next()
            .ok_or_else(|| VlcError::InvalidArg(format!("iTunNORM missing field {idx}")))?;
        *slot = u32::from_str_radix(tok, 16)
            .map_err(|e| VlcError::InvalidArg(format!("iTunNORM invalid hex at {idx}: {e}")))?;
    }

    let vol = parsed[0].max(parsed[1]);
    let peak_raw = parsed[6].max(parsed[7]);
    if vol == 0 || peak_raw == 0 {
        return Ok(None);
    }

    let volume_adjust = (-10.0_f64 * ((vol as f64) / 1000.0).log10()) as f32;
    let peak = ((peak_raw as f64) / 32768.0) as f32;
    Ok(Some(QtItunesTripletData::Norm(QtItunesNorm {
        volume_adjust,
        peak,
    })))
}

/// Parses an iTunes `"Encoding Params"` binary blob (sequence of 8-byte
/// `[fourcc][u32_be]` pairs for `"brat"` and `"vbrq"`).
pub fn parse_itun_encoding_params(blob: &[u8]) -> QtItunesTripletData {
    let mut params = QtItunesEncodingParams::default();
    for chunk in blob.chunks_exact(8) {
        let tag = &chunk[0..4];
        let val = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if tag == b"brat" {
            params.target_bitrate = val;
        } else if tag == b"vbrq" {
            params.target_quality = val;
        }
    }
    QtItunesTripletData::EncodingParams(params)
}

fn xa9_atom_to_meta_key(box_type: VlcFourcc) -> Option<&'static str> {
    match &box_type.to_bytes() {
        b"\xa9nam" => Some("title"),
        b"\xa9aut" | b"\xa9ART" => Some("artist"),
        b"\xa9cpy" => Some("copyright"),
        b"\xa9day" => Some("date"),
        b"\xa9des" | b"\xa9cmt" | b"desc" => Some("description"),
        b"\xa9gen" => Some("genre"),
        b"\xa9alb" => Some("album"),
        b"\xa9trk" => Some("track_number"),
        b"\xa9url" => Some("url"),
        b"\xa9too" | b"\xa9enc" | b"@PRM" | b"@PRQ" | b"MCPS" => Some("encoded_by"),
        b"\xa9pub" => Some("publisher"),
        b"\xa9dir" => Some("director"),
        b"aART" => Some("album_artist"),
        b"\xa9wrt" => Some("Writer"),
        b"\xa9com" => Some("Composer"),
        b"\xa9prd" => Some("Producer"),
        b"\xa9inf" => Some("Information"),
        b"\xa9grp" => Some("Grouping"),
        b"\xa9lyr" => Some("Lyrics"),
        b"purl" => Some("Podcast URL"),
        _ => None,
    }
}

fn apple_name_to_meta_key(name: &str) -> Option<&'static str> {
    match name {
        "displayname" => Some("now_playing"),
        "software" | "Encoded_With" => Some("encoded_by"),
        "album" => Some("album"),
        "artist" => Some("artist"),
        "comment" | "description" => Some("description"),
        "copyright" => Some("copyright"),
        "creationdate" => Some("date"),
        "director" => Some("director"),
        "genre" => Some("genre"),
        "publisher" => Some("publisher"),
        "information" => Some("Information"),
        "keywords" => Some("Keywords"),
        "make" => Some("Vendor"),
        _ => None,
    }
}

fn extract_triplet_payload(atom: &Mp4BoxNode) -> Option<&[u8]> {
    match &atom.data {
        Mp4BoxData::Binary(b) if b.len() > 4 => Some(&b[4..]),
        Mp4BoxData::Data { blob, .. } if blob.len() > 4 => Some(&blob[4..]),
        _ => None,
    }
}

fn handle_itun_triplet<C: QtItunesCallback + ?Sized>(
    meta: &mut VlcMeta,
    box_node: &Mp4BoxNode,
    callback: &mut Option<&mut C>,
) {
    let Some(mean_box) = box_node.find_child(VlcFourcc::from_bytes(*b"mean")) else {
        return;
    };
    let Some(name_box) = box_node.find_child(VlcFourcc::from_bytes(*b"name")) else {
        return;
    };
    let Some(data_box) = box_node.find_child(VlcFourcc::from_bytes(*b"data")) else {
        return;
    };
    let Some(mean_bytes) = extract_triplet_payload(mean_box) else {
        return;
    };
    if mean_bytes != b"com.apple.iTunes" {
        return;
    }
    let Some(name_bytes) = extract_triplet_payload(name_box) else {
        return;
    };
    let key = String::from_utf8_lossy(name_bytes);

    match key.as_ref() {
        "iTunSMPB" => {
            if let Some(val) = decode_box_data_string(&data_box.data) {
                if let Ok(triplet) = parse_itun_smpb(&val) {
                    if let Some(cb) = callback.as_deref_mut() {
                        cb.on_triplet(&triplet);
                    }
                }
            }
        }
        "iTunNORM" => {
            if let Some(val) = decode_box_data_string(&data_box.data) {
                if let Ok(Some(triplet)) = parse_itun_norm(&val) {
                    if let Some(cb) = callback.as_deref_mut() {
                        cb.on_triplet(&triplet);
                    }
                }
            }
        }
        "Encoding Params" => {
            if let Mp4BoxData::Data { blob, .. } = &data_box.data {
                let triplet = parse_itun_encoding_params(blob);
                if let Some(cb) = callback.as_deref_mut() {
                    cb.on_triplet(&triplet);
                }
            }
        }
        other if other.len() >= 11 && other[..11].eq_ignore_ascii_case("REPLAYGAIN_") => {
            if let Some(val) = decode_box_data_string(&data_box.data) {
                meta.set(other, val);
            }
        }
        _ => {}
    }
}

fn setup_mdir_meta<C: QtItunesCallback + ?Sized>(
    meta: &mut VlcMeta,
    box_node: &Mp4BoxNode,
    callback: &mut Option<&mut C>,
) {
    let data_atom = VlcFourcc::from_bytes(*b"data");
    let Some(data_box) = box_node.find_child(data_atom) else {
        if let Some(key) = xa9_atom_to_meta_key(box_node.box_type) {
            if let Some(val) = box_node.decode_string() {
                meta.set(key, val);
            }
        }
        return;
    };

    let bytes = box_node.box_type.to_bytes();
    match &bytes {
        b"atID" | b"cnID" => {
            if let Mp4BoxData::Data {
                well_known_type: Mp4WellKnownType::BeSigned,
                blob,
            } = &data_box.data
            {
                if blob.len() >= 4 {
                    let id_val = i32::from_be_bytes([blob[0], blob[1], blob[2], blob[3]]);
                    let label = if &bytes == b"atID" {
                        "iTunes Account ID"
                    } else {
                        "iTunes Catalog ID"
                    };
                    meta.set(label, id_val.to_string());
                }
            }
        }
        b"cpil" => {
            if let Mp4BoxData::Data {
                well_known_type: Mp4WellKnownType::BeSigned,
                blob,
            } = &data_box.data
            {
                if !blob.is_empty() {
                    meta.set("compilation", if blob[0] != 0 { "1" } else { "0" });
                }
            }
        }
        b"disk" => {
            if let Mp4BoxData::Data {
                well_known_type: Mp4WellKnownType::Reserved,
                blob,
            } = &data_box.data
            {
                if blob.len() >= 6 {
                    let disc_num = u16::from_be_bytes([blob[2], blob[3]]);
                    let disc_tot = u16::from_be_bytes([blob[4], blob[5]]);
                    meta.set("disc_number", disc_num.to_string());
                    meta.set("disc_total", disc_tot.to_string());
                }
            }
        }
        b"rtng" => {
            if let Mp4BoxData::Data { blob, .. } = &data_box.data {
                if !blob.is_empty() {
                    let rating = match blob[0] {
                        0x4 => "Explicit",
                        0x2 => "Clean",
                        _ => "None",
                    };
                    meta.set("Rating", rating);
                }
            }
        }
        b"trkn" => {
            if let Mp4BoxData::Data {
                well_known_type: Mp4WellKnownType::Reserved,
                blob,
            } = &data_box.data
            {
                if blob.len() >= 4 {
                    let track = u16::from_be_bytes([blob[2], blob[3]]);
                    meta.set("track_number", track.to_string());
                    if blob.len() >= 8 {
                        let total = u16::from_be_bytes([blob[4], blob[5]]);
                        if total != 0 {
                            meta.set("track_total", total.to_string());
                        }
                    }
                }
            }
        }
        b"----" => handle_itun_triplet(meta, box_node, callback),
        _ => {
            if let Some(key) = xa9_atom_to_meta_key(box_node.box_type) {
                if let Some(val) = box_node.decode_string() {
                    meta.set(key, val);
                }
            }
        }
    }
}

fn setup_mdta_meta(meta: &mut VlcMeta, box_node: &Mp4BoxNode, keys_box: Option<&Mp4BoxNode>) {
    let Some(keys_node) = keys_box else {
        return;
    };
    let Mp4BoxData::Keys(entries) = &keys_node.data else {
        return;
    };
    if box_node.index == 0 || (box_node.index as usize) > entries.len() {
        return;
    }

    let entry = &entries[(box_node.index as usize) - 1];
    let mdta_ns = VlcFourcc::from_bytes(*b"mdta");
    let udta_ns = VlcFourcc::from_bytes(*b"udta");
    if entry.namespace == mdta_ns {
        if let Some(rest) = entry.value.strip_prefix("com.apple.quicktime.") {
            if let Some(key) = apple_name_to_meta_key(rest) {
                if let Some(val) = box_node.decode_string() {
                    meta.set(key, val);
                }
            }
        }
    } else if entry.namespace == udta_ns {
        if let Some(fourcc_str) = box_node.decode_string() {
            let raw = fourcc_str.as_bytes();
            if raw.len() == 4 {
                let atom_fc = VlcFourcc::from_bytes([raw[0], raw[1], raw[2], raw[3]]);
                if let Some(key) = xa9_atom_to_meta_key(atom_fc) {
                    if let Some(val) = box_node.decode_string() {
                        meta.set(key, val);
                    }
                }
            }
        }
    }
}

/// Pure-Rust port of `SetupMeta` from `modules/demux/mp4/meta.h`.
///
/// Traverses `udta` child metadata boxes (`mdir`, `mdta`, or `udta` fallback),
/// populates `meta`, and dispatches parsed iTunes triplets (`iTunSMPB`,
/// `iTunNORM`, `Encoding Params`) to `callback`.
#[allow(non_snake_case)]
pub fn SetupMeta<C: QtItunesCallback + ?Sized>(
    meta: &mut VlcMeta,
    udta: &Mp4BoxNode,
    mut callback: Option<&mut C>,
) {
    let mdta_handler = VlcFourcc::from_bytes(*b"mdta");
    let keys_box = udta.find_child(VlcFourcc::from_bytes(*b"keys"));

    for child in &udta.children {
        if udta.handler == mdta_handler {
            setup_mdta_meta(meta, child, keys_box);
        } else {
            setup_mdir_meta(meta, child, &mut callback);
        }
    }
}

/// Idiomatic snake_case alias for [`SetupMeta`].
pub fn setup_meta<C: QtItunesCallback + ?Sized>(
    meta: &mut VlcMeta,
    udta: &Mp4BoxNode,
    callback: Option<&mut C>,
) {
    SetupMeta(meta, udta, callback);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triplet_data_variants_and_smpb_parsing() {
        let parsed = parse_itun_smpb(" 00000000 00000840 000001A0 00000000002B8000 ").unwrap();
        assert_eq!(parsed.triplet_type(), QtItunesTripletType::iTunSMPB);
        let smpb = parsed.as_smpb().expect("expected SMPB variant");
        assert_eq!(smpb.delay, 0x840);
        assert_eq!(smpb.padding, 0x1A0);
        assert_eq!(smpb.original_samplescount, 0x2B8000);
        assert!(parsed.as_norm().is_none());
        assert!(parsed.as_encoding_params().is_none());
    }

    #[test]
    fn itun_norm_computation_and_zero_suppression() {
        // volume = 0x03E8 = 1000 -> -10 * log10(1.0) = 0.0 dB; peak = 0x4000 = 16384 -> 0.5
        let res = parse_itun_norm(
            "000003E8 000001F4 00000000 00000000 00000000 00000000 00004000 00002000",
        )
        .unwrap()
        .expect("expected non-zero NORM triplet");
        assert_eq!(res.triplet_type(), QtItunesTripletType::iTunNORM);
        let norm = res.as_norm().expect("expected NORM variant");
        assert!(norm.volume_adjust.abs() < 1e-6);
        assert!((norm.peak - 0.5).abs() < 1e-6);

        // Zero volume suppresses triplet emission just like upstream meta.c
        let suppressed = parse_itun_norm(
            "00000000 00000000 00000000 00000000 00000000 00000000 00004000 00004000",
        )
        .unwrap();
        assert!(suppressed.is_none());
    }

    #[test]
    fn itun_encoding_params_binary_parsing() {
        let mut blob = Vec::new();
        blob.extend_from_slice(b"brat");
        blob.extend_from_slice(&256_000u32.to_be_bytes());
        blob.extend_from_slice(b"vbrq");
        blob.extend_from_slice(&95u32.to_be_bytes());
        blob.extend_from_slice(&[0xAA, 0xBB]); // trailing < 8 bytes ignored

        let parsed = parse_itun_encoding_params(&blob);
        assert_eq!(parsed.triplet_type(), QtItunesTripletType::iTunEncodingParams);
        let ep = parsed
            .as_encoding_params()
            .expect("expected EncodingParams variant");
        assert_eq!(ep.target_bitrate, 256_000);
        assert_eq!(ep.target_quality, 95);
    }

    #[test]
    fn setup_meta_dispatches_atoms_and_itunes_triplet_callback() {
        let mut udta = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"ilst"));
        udta.handler = VlcFourcc::from_bytes(*b"mdir");

        // Standard ©nam title atom
        let mut title_box = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"\xa9nam"));
        let mut title_data = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"data"));
        title_data.data = Mp4BoxData::Data {
            well_known_type: Mp4WellKnownType::Utf8,
            blob: b"MediaStrike Track".to_vec(),
        };
        title_box.children.push(title_data);
        udta.children.push(title_box);

        // Track number/total atom
        let mut trkn_box = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"trkn"));
        let mut trkn_data = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"data"));
        trkn_data.data = Mp4BoxData::Data {
            well_known_type: Mp4WellKnownType::Reserved,
            blob: vec![0, 0, 0, 3, 0, 12, 0, 0],
        };
        trkn_box.children.push(trkn_data);
        udta.children.push(trkn_box);

        // iTunes ---- triplet for iTunSMPB
        let mut itun_box = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"----"));
        let mut mean = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"mean"));
        mean.data = Mp4BoxData::Binary(b"\x00\x00\x00\x00com.apple.iTunes".to_vec());
        let mut name = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"name"));
        name.data = Mp4BoxData::Binary(b"\x00\x00\x00\x00iTunSMPB".to_vec());
        let mut data = Mp4BoxNode::new(VlcFourcc::from_bytes(*b"data"));
        data.data = Mp4BoxData::Data {
            well_known_type: Mp4WellKnownType::Utf8,
            blob: b"00000000 00000840 00000200 0000000000100000".to_vec(),
        };
        itun_box.children.push(mean);
        itun_box.children.push(name);
        itun_box.children.push(data);
        udta.children.push(itun_box);

        let mut meta = VlcMeta::new();
        let mut captured = Vec::new();
        let mut cb = |triplet: &QtItunesTripletData| captured.push(*triplet);
        SetupMeta(&mut meta, &udta, Some(&mut cb));

        assert_eq!(meta.get("title"), Some("MediaStrike Track"));
        assert_eq!(meta.get("track_number"), Some("3"));
        assert_eq!(meta.get("track_total"), Some("12"));
        assert_eq!(captured.len(), 1);
        assert_eq!(
            captured[0].as_smpb(),
            Some(&QtItunesSmpb {
                delay: 0x840,
                padding: 0x200,
                original_samplescount: 0x10_0000,
            })
        );
    }
}
