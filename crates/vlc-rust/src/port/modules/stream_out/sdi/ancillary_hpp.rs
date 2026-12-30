//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/Ancillary.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/sdi/Ancillary.hpp` (VideoLAN / VideoLabs, 2014–2018)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides the `Ancillary` trait, generic `AbstractPacket<T>` container,
//! SMPTE 291M 10-bit ancillary packet encoder (`Data10bitPacket`), SMPTE 2016-1
//! Active Format Description generator (`Afd` / `AFD`), and SMPTE 334-2 /
//! CEA-708 Caption Distribution Packet generator (`Captions`).

use std::mem;

use crate::prelude::{VlcError, VlcRational, VlcResult};

/// Required 10-bit word alignment for V210 4:2:2 10-bit packing (`V210::ALIGNMENT_U16`).
pub const V210_ALIGNMENT_U16: usize = 6;

/// SMPTE 2016-1 AFD Ancillary Data Identifier (DID) and Secondary DID (SDID).
pub const AFD_DID: u8 = 0x41;
pub const AFD_SDID: u8 = 0x05;

/// SMPTE 334-2 CEA-708 Captions (CDP) Ancillary DID and SDID.
pub const CAPTIONS_DID: u8 = 0x61;
pub const CAPTIONS_SDID: u8 = 0x01;

/// Padding word inserted by `Data10bitPacket::pad` to satisfy V210 alignment.
pub const V210_PADDING_WORD: u16 = 0x040;

/// Encodes an 8-bit ancillary byte into a 10-bit SDI word with SMPTE 291M
/// even-parity bit (bit 8) and its complement (bit 9).
#[inline]
pub const fn with_parity_bit(v: u16) -> u16 {
    let odd_parity = (v.count_ones() & 1) != 0;
    v | if odd_parity { 0x100 } else { 0x200 }
}

/// Abstract SDI ancillary generator interface (`sdi::Ancillary`).
pub trait Ancillary {
    /// Encodes the ancillary packet into V210 10-bit packed bytes inside `buf`.
    ///
    /// Returns early without modifying `buf` if `buf` is too small or there is
    /// no payload to emit.
    fn fill_buffer(&mut self, buf: &mut [u8]);
}

/// Generic packet payload container (`sdi::Ancillary::AbstractPacket<T>`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AbstractPacket<T> {
    payload: Vec<T>,
}

impl<T> AbstractPacket<T> {
    /// Creates an empty packet.
    pub fn empty() -> Self {
        Self { payload: Vec::new() }
    }

    /// Wraps an existing payload vector.
    pub fn new(payload: Vec<T>) -> Self {
        Self { payload }
    }

    /// Byte size of the underlying payload (`payload.len() * size_of::<T>()`),
    /// matching `AbstractPacket::size()` in C++.
    pub fn size(&self) -> usize {
        self.payload.len() * mem::size_of::<T>()
    }

    /// Number of elements in the payload.
    pub fn len(&self) -> usize {
        self.payload.len()
    }

    /// Returns `true` if the payload contains no elements.
    pub fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }

    /// Returns a slice view over the typed payload elements.
    pub fn payload(&self) -> &[T] {
        &self.payload
    }

    /// Consumes the packet and returns its inner payload vector.
    pub fn into_payload(self) -> Vec<T> {
        self.payload
    }
}

impl AbstractPacket<u8> {
    /// Returns the raw byte slice (`AbstractPacket<uint8_t>::data()`).
    pub fn data(&self) -> &[u8] {
        &self.payload
    }
}

impl AbstractPacket<u16> {
    /// Returns the 10-bit words stored in `u16` elements.
    pub fn words(&self) -> &[u16] {
        &self.payload
    }

    /// Serializes the `u16` payload into little-endian bytes.
    pub fn to_le_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.size());
        for &w in &self.payload {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out
    }
}

/// SMPTE 291M 10-bit ancillary data packet (`sdi::Ancillary::Data10bitPacket`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data10bitPacket {
    inner: AbstractPacket<u16>,
}

impl Data10bitPacket {
    /// Builds a 10-bit ancillary packet with ADF (`0x000, 0x3ff, 0x3ff`),
    /// parity-encoded `did`, `sdid`, data count, user data words, and checksum.
    pub fn new(did: u8, sdid: u8, other: &AbstractPacket<u8>) -> Self {
        let other_bytes = other.data();
        let mut payload = Vec::with_capacity(6 + 1 + other_bytes.len());
        payload.push(0x000);
        payload.push(0x3ff);
        payload.push(0x3ff);
        payload.push(with_parity_bit(did as u16));
        payload.push(with_parity_bit(sdid as u16));
        payload.push(with_parity_bit(other.size() as u16));

        for &byte in other_bytes {
            payload.push(with_parity_bit(byte as u16));
        }

        let mut sum: u16 = 0;
        for &word in &payload[3..] {
            sum = (sum + word) & 0x1ff;
        }
        payload.push(sum | ((!sum & 0x100) << 1));

        Self {
            inner: AbstractPacket::new(payload),
        }
    }

    /// Pads the 10-bit word payload to a multiple of `V210_ALIGNMENT_U16` (6)
    /// using `0x040` padding words.
    pub fn pad(&mut self) {
        while self.inner.payload.len() % V210_ALIGNMENT_U16 != 0 {
            self.inner.payload.push(V210_PADDING_WORD);
        }
    }

    /// Returns the byte size of the 10-bit word buffer (`words.len() * 2`).
    pub fn size(&self) -> usize {
        self.inner.size()
    }

    /// Returns the number of 10-bit words currently in the packet.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if the packet has no words.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Returns the underlying 10-bit words.
    pub fn words(&self) -> &[u16] {
        self.inner.words()
    }

    /// Returns the inner `AbstractPacket<u16>`.
    pub fn as_packet(&self) -> &AbstractPacket<u16> {
        &self.inner
    }

    /// Serializes the 10-bit words into little-endian bytes.
    pub fn to_le_bytes(&self) -> Vec<u8> {
        self.inner.to_le_bytes()
    }
}

/// Private SMPTE 2016-1 AFD user-data payload (`sdi::AFD::AFDData`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct AfdData {
    inner: AbstractPacket<u8>,
}

impl AfdData {
    fn new(code: u8, ar: u8) -> Self {
        let mut payload = vec![0u8; 8];
        let bar_data_flags: u8 = 0;
        let bar_data_val1: u16 = 0;
        let bar_data_val2: u16 = 0;

        payload[0] = ((code & 0x0f) << 3) | ((ar & 0x01) << 2);
        payload[1] = 0;
        payload[2] = 0;
        payload[3] = bar_data_flags << 4;
        payload[4] = (bar_data_val1 >> 8) as u8;
        payload[5] = (bar_data_val1 & 0xff) as u8;
        payload[6] = (bar_data_val2 >> 8) as u8;
        payload[7] = (bar_data_val2 & 0xff) as u8;

        Self {
            inner: AbstractPacket::new(payload),
        }
    }

    fn as_packet(&self) -> &AbstractPacket<u8> {
        &self.inner
    }
}

/// Active Format Description ancillary generator (`sdi::AFD`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Afd {
    afdcode: u8,
    ar: u8,
}

/// C++ source-name alias for [`Afd`].
pub type AFD = Afd;

impl Afd {
    /// Creates an AFD generator with SMPTE 2016-1 `afdcode` (4 bits) and
    /// aspect ratio flag `ar` (1 bit).
    pub const fn new(afdcode: u8, ar: u8) -> Self {
        Self { afdcode, ar }
    }

    /// Returns the configured AFD code.
    pub const fn afdcode(&self) -> u8 {
        self.afdcode
    }

    /// Returns the configured aspect ratio bit.
    pub const fn ar(&self) -> u8 {
        self.ar
    }

    /// Builds the padded 10-bit AFD packet and writes V210-packed bytes into `buf`,
    /// returning the number of bytes written or an error if `buf` is too small.
    pub fn try_fill_buffer(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let afd = AfdData::new(self.afdcode, self.ar);
        let mut packet = Data10bitPacket::new(AFD_DID, AFD_SDID, afd.as_packet());
        packet.pad();

        let v210_bytes = (packet.len() / V210_ALIGNMENT_U16) * 16;
        if packet.size() > buf.len() || v210_bytes > buf.len() {
            return Err(VlcError::InvalidArg(format!(
                "buffer too small for AFD V210 packet: need {} bytes, got {}",
                v210_bytes.max(packet.size()),
                buf.len()
            )));
        }

        Ok(v210_convert_10bit(packet.words(), buf))
    }
}

impl Ancillary for Afd {
    fn fill_buffer(&mut self, buf: &mut [u8]) {
        let _ = self.try_fill_buffer(buf);
    }
}

/// Private SMPTE 334-2 Caption Distribution Packet (`sdi::Captions::CDP`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cdp {
    inner: AbstractPacket<u8>,
}

impl Cdp {
    fn new(buf: &[u8], rate: u8, cdp_counter: u16) -> Self {
        let cc_count = (buf.len() / 3).min(31);
        let mut payload = Vec::with_capacity(9 + cc_count * 3 + 3 + 1);
        payload.push(0x96); // header id byte 0
        payload.push(0x69); // header id byte 1
        payload.push((9 + 3 + 1 + cc_count * 3) as u8); // total CDP length
        payload.push((rate << 4) | 0x0f);
        payload.push(0x43); // cc_data_present | caption_service_active | reserved
        payload.push((cdp_counter >> 8) as u8);
        payload.push((cdp_counter & 0xff) as u8);
        payload.push(0x72); // ccdata_id
        payload.push(0xe0 | (cc_count as u8)); // cc_count

        payload.extend_from_slice(&buf[..cc_count * 3]);

        // CDP footer
        payload.push(0x74); // footer id
        payload.push((cdp_counter >> 8) as u8);
        payload.push((cdp_counter & 0xff) as u8);

        let mut sum: u16 = 0;
        for &b in &payload {
            sum = (sum + b as u16) & 0xff;
        }
        let cdpsum = if sum != 0 { (256 - sum) as u8 } else { 0 };
        payload.push(cdpsum);

        Self {
            inner: AbstractPacket::new(payload),
        }
    }

    fn as_packet(&self) -> &AbstractPacket<u8> {
        &self.inner
    }
}

/// Closed-caption CDP ancillary generator (`sdi::Captions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captions<'a> {
    data: &'a [u8],
    rate: u32,
    cdp_counter: u16,
}

impl<'a> Captions<'a> {
    /// Creates a `Captions` encoder referencing raw CEA-708 `cc_data` triplets
    /// and a frame rate `num / den`.
    pub fn new(data: &'a [u8], num: u32, den: u32) -> Self {
        let (rnum, rden) = ureduce(num, den);
        let rate = match (rnum, rden) {
            (24000, 1001) => 1,
            (24, 1) => 2,
            (25, 1) => 3,
            (30000, 1001) => 4,
            (30, 1) => 5,
            (50, 1) => 6,
            (60000, 1001) => 7,
            (60, 1) => 8,
            _ => 1,
        };
        Self {
            data,
            rate,
            cdp_counter: 0,
        }
    }

    /// Creates a `Captions` encoder using a [`VlcRational`] frame rate.
    pub fn from_rational(data: &'a [u8], fps: VlcRational) -> Self {
        Self::new(data, fps.num, fps.den)
    }

    /// Returns the SMPTE 334-2 frame rate code (`1..=8`).
    pub const fn rate(&self) -> u32 {
        self.rate
    }

    /// Returns the current CDP sequence counter.
    pub const fn cdp_counter(&self) -> u16 {
        self.cdp_counter
    }

    /// Encodes the captions into a V210 ancillary buffer, returning bytes written
    /// (0 if there are no complete 3-byte triplets) or an error if `buf` is too small.
    pub fn try_fill_buffer(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let cc_count = (self.data.len() / 3).min(31);
        if cc_count == 0 {
            return Ok(0);
        }

        let seq = self.cdp_counter;
        self.cdp_counter = self.cdp_counter.wrapping_add(1);

        let cdp = Cdp::new(self.data, self.rate as u8, seq);
        let mut packet = Data10bitPacket::new(CAPTIONS_DID, CAPTIONS_SDID, cdp.as_packet());
        packet.pad();

        let v210_bytes = (packet.len() / V210_ALIGNMENT_U16) * 16;
        if packet.size() > buf.len() || v210_bytes > buf.len() {
            return Err(VlcError::InvalidArg(format!(
                "buffer too small for Captions V210 packet: need {} bytes, got {}",
                v210_bytes.max(packet.size()),
                buf.len()
            )));
        }

        Ok(v210_convert_10bit(packet.words(), buf))
    }
}

impl Ancillary for Captions<'_> {
    fn fill_buffer(&mut self, buf: &mut [u8]) {
        let _ = self.try_fill_buffer(buf);
    }
}

/// Reduces `num / den` by their greatest common divisor (matching `vlc_ureduce`).
fn ureduce(num: u32, den: u32) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 {
        (num, den)
    } else {
        (num / a, den / a)
    }
}

/// Packs 10-bit words into little-endian V210 32-bit words (matching `V210::Convert`).
fn v210_convert_10bit(src: &[u16], dst: &mut [u8]) -> usize {
    let groups = src.len() / V210_ALIGNMENT_U16;
    let required_bytes = groups * 16;
    if dst.len() < required_bytes {
        return 0;
    }
    for (group_idx, chunk) in src.chunks_exact(V210_ALIGNMENT_U16).enumerate() {
        let w0 = (chunk[0] as u32) << 10;
        let w1 = (chunk[1] as u32) | ((chunk[2] as u32) << 20);
        let w2 = (chunk[3] as u32) << 10;
        let w3 = (chunk[4] as u32) | ((chunk[5] as u32) << 20);
        let base = group_idx * 16;
        dst[base..base + 4].copy_from_slice(&w0.to_le_bytes());
        dst[base + 4..base + 8].copy_from_slice(&w1.to_le_bytes());
        dst[base + 8..base + 12].copy_from_slice(&w2.to_le_bytes());
        dst[base + 12..base + 16].copy_from_slice(&w3.to_le_bytes());
    }
    required_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_10bit_packet_header_parity_checksum_and_pad() {
        let user = AbstractPacket::new(vec![0x44u8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(user.size(), 8);

        let mut pkt = Data10bitPacket::new(AFD_DID, AFD_SDID, &user);
        assert_eq!(pkt.len(), 15);
        assert_eq!(pkt.size(), 30);

        let words = pkt.words();
        assert_eq!(&words[0..3], &[0x000, 0x3ff, 0x3ff]);
        assert_eq!(words[3], 0x241); // 0x41 has 2 ones -> even -> bit 9 set
        assert_eq!(words[4], 0x205); // 0x05 has 2 ones -> even -> bit 9 set
        assert_eq!(words[5], 0x108); // 0x08 has 1 one  -> odd  -> bit 8 set
        assert_eq!(words[6], 0x244); // 0x44 has 2 ones -> even -> bit 9 set

        // Verify 9-bit checksum + bit-9 complement.
        let sum: u16 = words[3..14].iter().fold(0u16, |acc, &w| (acc + w) & 0x1ff);
        assert_eq!(words[14], sum | ((!sum & 0x100) << 1));

        pkt.pad();
        assert_eq!(pkt.len() % V210_ALIGNMENT_U16, 0);
        assert_eq!(pkt.len(), 18);
        assert_eq!(&pkt.words()[15..18], &[0x040, 0x040, 0x040]);
    }

    #[test]
    fn afd_fill_buffer_and_undersized_guard() {
        let mut afd = Afd::new(0x08, 0x01);
        assert_eq!(afd.afdcode(), 0x08);
        assert_eq!(afd.ar(), 0x01);

        let mut small = [0u8; 16];
        assert!(matches!(
            afd.try_fill_buffer(&mut small),
            Err(VlcError::InvalidArg(_))
        ));
        afd.fill_buffer(&mut small);
        assert_eq!(small, [0u8; 16]);

        let mut out = [0u8; 48];
        let written = afd.try_fill_buffer(&mut out).unwrap();
        assert_eq!(written, 48);

        // First V210 group packs [0x000, 0x3ff, 0x3ff, 0x241, 0x205, 0x108].
        let dw0 = u32::from_le_bytes(out[0..4].try_into().unwrap());
        let dw1 = u32::from_le_bytes(out[4..8].try_into().unwrap());
        let dw2 = u32::from_le_bytes(out[8..12].try_into().unwrap());
        let dw3 = u32::from_le_bytes(out[12..16].try_into().unwrap());
        assert_eq!(dw0, 0x000);
        assert_eq!(dw1, 0x3ff | (0x3ff << 20));
        assert_eq!(dw2, 0x241 << 10);
        assert_eq!(dw3, 0x205 | (0x108 << 20));
    }

    #[test]
    fn captions_rate_reduction_and_cdp_counter() {
        let cc_data = [0xfcu8, 0x80, 0x80, 0xfd, 0x00, 0x00];
        let mut cap = Captions::from_rational(&cc_data, VlcRational::new(60000, 2002));
        assert_eq!(cap.rate(), 4); // 30000 / 1001
        assert_eq!(cap.cdp_counter(), 0);

        let cap_50 = Captions::new(&cc_data, 100, 2);
        assert_eq!(cap_50.rate(), 6);

        let mut buf = [0u8; 128];
        let n1 = cap.try_fill_buffer(&mut buf).unwrap();
        assert!(n1 > 0);
        assert_eq!(n1 % 16, 0);
        assert_eq!(cap.cdp_counter(), 1);

        cap.fill_buffer(&mut buf);
        assert_eq!(cap.cdp_counter(), 2);

        let mut empty_cap = Captions::new(&[0x01, 0x02], 25, 1);
        assert_eq!(empty_cap.try_fill_buffer(&mut buf).unwrap(), 0);
        assert_eq!(empty_cap.cdp_counter(), 0);
    }

    #[test]
    fn abstract_packet_sizes_and_le_serialization() {
        let u8_pkt = AbstractPacket::new(vec![1u8, 2, 3]);
        assert_eq!(u8_pkt.len(), 3);
        assert_eq!(u8_pkt.size(), 3);
        assert_eq!(u8_pkt.data(), &[1, 2, 3]);

        let u16_pkt = AbstractPacket::new(vec![0x0102u16, 0x0304]);
        assert_eq!(u16_pkt.len(), 2);
        assert_eq!(u16_pkt.size(), 4);
        assert_eq!(u16_pkt.to_le_bytes(), vec![0x02, 0x01, 0x04, 0x03]);
    }
}
