//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/Ancillary.cpp`
//! (with class and interface declarations from `modules/stream_out/sdi/Ancillary.hpp`).
//!
//! Copyright © 2014-2016 VideoLAN and VideoLAN Authors
//!                  2018 VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;

/// 10-bit word alignment required by V210 packing (`V210::ALIGNMENT_U16`).
pub const V210_ALIGNMENT_U16: usize = 6;

/// 10-bit SDI ancillary padding word inserted to satisfy `V210_ALIGNMENT_U16`.
pub const V210_PADDING_WORD: u16 = 0x040;

/// SMPTE 2016-3 Active Format Description DID (`0x41`).
pub const AFD_DID: u8 = 0x41;

/// SMPTE 2016-3 Active Format Description SDID (`0x05`).
pub const AFD_SDID: u8 = 0x05;

/// SMPTE 334-2 CEA-708 Caption Distribution Packet DID (`0x61`).
pub const CAPTIONS_DID: u8 = 0x61;

/// SMPTE 334-2 CEA-708 Caption Distribution Packet SDID (`0x01`).
pub const CAPTIONS_SDID: u8 = 0x01;

/// CEA-708 CDP header identifier byte 0 (`0x96`).
pub const CDP_HEADER_ID_0: u8 = 0x96;

/// CEA-708 CDP header identifier byte 1 (`0x69`).
pub const CDP_HEADER_ID_1: u8 = 0x69;

/// CEA-708 CDP `ccdata_id` marker (`0x72`).
pub const CDP_CCDATA_ID: u8 = 0x72;

/// CEA-708 CDP footer identifier marker (`0x74`).
pub const CDP_FOOTER_ID: u8 = 0x74;

/// Computes the bit parity (`vlc_parity`): returns `1` if `v` has an odd
/// number of set bits, `0` if even.
#[inline]
pub const fn vlc_parity(v: u16) -> u16 {
    (v.count_ones() & 1) as u16
}

/// Attaches the SMPTE 291M even parity bit (bit 8) and its inverse (bit 9)
/// to an 8-bit ancillary word (`withparitybit`).
#[inline]
pub const fn with_parity_bit(v: u16) -> u16 {
    v | if vlc_parity(v) != 0 { 0x100 } else { 0x200 }
}

/// Reduces a rational fraction `num / den` so neither component exceeds `max`
/// (with `max == 0` meaning `u32::MAX`), matching `vlc_ureduce`.
///
/// Returns `(reduced_num, reduced_den, exact)`.
pub fn vlc_ureduce(mut num: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    let mut exact = true;

    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = num;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    num /= gcd;
    den /= gcd;

    let uint_max = u32::MAX as u64;
    if max == 0 || max > uint_max {
        max = uint_max;
    }

    if num > max || den > max {
        let (mut a0_num, mut a0_den) = (0u64, 1u64);
        let (mut a1_num, mut a1_den) = (1u64, 0u64);
        exact = false;

        loop {
            let x = num / den;
            if x > max {
                break;
            }
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);

            if a2n > max || a2d > max {
                break;
            }

            num %= den;

            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if num == 0 {
                break;
            }
            std::mem::swap(&mut num, &mut den);
        }

        num = a1_num;
        den = a1_den;

        if den == 0 {
            num = max;
            den = 1;
        }
    }

    (num as u32, den as u32, exact)
}

/// Converts 10-bit SDI ancillary words (packed in groups of 6 `u16`s) into
/// V210 little-endian 32-bit words, matching `V210::Convert(const uint16_t *, size_t, void *)`.
///
/// Returns the number of bytes written to `dst`.
pub fn v210_convert_10bit(src: &[u16], dst: &mut [u8]) -> usize {
    let groups = (src.len() / V210_ALIGNMENT_U16).min(dst.len() / 16);
    for i in 0..groups {
        let s = &src[i * 6..i * 6 + 6];
        let d = &mut dst[i * 16..i * 16 + 16];

        let w0 = (s[0] as u32) << 10;
        let w1 = (s[1] as u32) | ((s[2] as u32) << 20);
        let w2 = (s[3] as u32) << 10;
        let w3 = (s[4] as u32) | ((s[5] as u32) << 20);

        d[0..4].copy_from_slice(&w0.to_le_bytes());
        d[4..8].copy_from_slice(&w1.to_le_bytes());
        d[8..12].copy_from_slice(&w2.to_le_bytes());
        d[12..16].copy_from_slice(&w3.to_le_bytes());
    }
    groups * 16
}

/// Base interface for SDI VANC ancillary packet generators (`sdi::Ancillary`).
pub trait Ancillary {
    /// Serializes the ancillary payload into a V210 VANC buffer.
    fn fill_buffer(&mut self, buf: &mut [u8]);
}

/// Generic packet payload container (`sdi::Ancillary::AbstractPacket<T>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbstractPacket<T> {
    payload: Vec<T>,
}

impl<T> AbstractPacket<T> {
    /// Creates an [`AbstractPacket`] wrapping an existing payload vector.
    pub fn new(payload: Vec<T>) -> Self {
        Self { payload }
    }

    /// Number of elements in the payload.
    pub fn len(&self) -> usize {
        self.payload.len()
    }

    /// Total byte size of the payload (`payload.size() * sizeof(T)`).
    pub fn byte_size(&self) -> usize {
        self.payload.len() * std::mem::size_of::<T>()
    }

    /// Returns `true` if the payload contains no elements.
    pub fn is_empty(&self) -> bool {
        self.payload.is_empty()
    }

    /// Returns a slice of the underlying payload elements.
    pub fn as_slice(&self) -> &[T] {
        &self.payload
    }

    /// Returns a mutable reference to the underlying payload vector.
    pub fn payload_mut(&mut self) -> &mut Vec<T> {
        &mut self.payload
    }

    /// Consumes the packet and returns its inner payload vector.
    pub fn into_vec(self) -> Vec<T> {
        self.payload
    }
}

/// 10-bit SMPTE 291M ancillary data packet (`sdi::Ancillary::Data10bitPacket`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data10bitPacket {
    inner: AbstractPacket<u16>,
}

impl Data10bitPacket {
    /// Builds a 10-bit SMPTE 291M ancillary packet with ADF (`0x000, 0x3ff, 0x3ff`),
    /// parity-protected `did`, `sdid`, data count, user data bytes, and 9-bit
    /// checksum word (`Data10bitPacket::Data10bitPacket`).
    pub fn new(did: u8, sdid: u8, other: &[u8]) -> Self {
        let mut payload = Vec::with_capacity(6 + 1 + other.len());
        payload.push(0x000);
        payload.push(0x3ff);
        payload.push(0x3ff);
        payload.push(with_parity_bit(did as u16));
        payload.push(with_parity_bit(sdid as u16));
        payload.push(with_parity_bit(other.len() as u16));

        for &byte in other {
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

    /// Builds a [`Data10bitPacket`] from an [`AbstractPacket<u8>`].
    pub fn from_packet(did: u8, sdid: u8, other: &AbstractPacket<u8>) -> Self {
        Self::new(did, sdid, other.as_slice())
    }

    /// Pads the 10-bit word stream with `0x040` until its length is a multiple
    /// of [`V210_ALIGNMENT_U16`] (`Data10bitPacket::pad`).
    pub fn pad(&mut self) {
        let payload = self.inner.payload_mut();
        while payload.len() % V210_ALIGNMENT_U16 != 0 {
            payload.push(V210_PADDING_WORD);
        }
    }

    /// Returns the 10-bit words in the packet.
    pub fn words(&self) -> &[u16] {
        self.inner.as_slice()
    }

    /// Returns the size of the packet in bytes (`payload.len() * 2`).
    pub fn byte_size(&self) -> usize {
        self.inner.byte_size()
    }

    /// Returns the number of bytes required to V210-pack the aligned words.
    pub fn v210_byte_size(&self) -> usize {
        (self.inner.len() / V210_ALIGNMENT_U16) * 16
    }
}

/// SMPTE 2016-1 Active Format Description payload (`sdi::AFD::AFDData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AfdData {
    inner: AbstractPacket<u8>,
}

/// Type alias matching upstream `AFDData`.
pub type AFDData = AfdData;

impl AfdData {
    /// Constructs an 8-byte SMPTE 2016-1 AFD user data payload.
    pub fn new(code: u8, ar: u8) -> Self {
        let bar_data_flags: i32 = 0;
        let bar_data_val1: i32 = 0;
        let bar_data_val2: i32 = 0;

        let payload = vec![
            ((code & 0x0F) << 3) | ((ar & 0x01) << 2), // SMPTE 2016-1
            0,                                         // reserved
            0,                                         // reserved
            (bar_data_flags << 4) as u8,
            (bar_data_val1 << 8) as u8,
            (bar_data_val1 & 0xff) as u8,
            (bar_data_val2 << 8) as u8,
            (bar_data_val2 & 0xff) as u8,
        ];

        Self {
            inner: AbstractPacket::new(payload),
        }
    }

    /// Returns the raw AFD payload bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.inner.as_slice()
    }

    /// Returns a reference to the underlying [`AbstractPacket<u8>`].
    pub fn packet(&self) -> &AbstractPacket<u8> {
        &self.inner
    }
}

/// SMPTE 2016-1 / 2016-3 Active Format Description generator (`sdi::AFD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Afd {
    afdcode: u8,
    ar: u8,
}

/// Type alias matching upstream `AFD`.
pub type AFD = Afd;

impl Afd {
    /// Creates a new AFD ancillary generator (`AFD::AFD`).
    pub fn new(afdcode: u8, ar: u8) -> Self {
        Self { afdcode, ar }
    }

    /// Returns the configured 4-bit AFD code.
    pub fn afd_code(&self) -> u8 {
        self.afdcode
    }

    /// Returns the configured aspect ratio flag bit.
    pub fn aspect_ratio(&self) -> u8 {
        self.ar
    }
}

impl Ancillary for Afd {
    /// Formats the AFD packet, pads it for V210, and writes it into `buf`
    /// (`AFD::FillBuffer`).
    fn fill_buffer(&mut self, buf: &mut [u8]) {
        let afd = AfdData::new(self.afdcode, self.ar);

        let mut packet = Data10bitPacket::from_packet(AFD_DID, AFD_SDID, afd.packet());
        packet.pad();

        if packet.byte_size() > buf.len() || packet.v210_byte_size() > buf.len() {
            return;
        }

        // Convert to v210 and write into VANC.
        v210_convert_10bit(packet.words(), buf);
    }
}

/// CEA-708 Caption Distribution Packet (`sdi::Captions::CDP`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cdp {
    inner: AbstractPacket<u8>,
}

/// Type alias matching upstream `CDP`.
pub type CDP = Cdp;

impl Cdp {
    /// Builds a CEA-708 CDP packet from `buf` (`cc_count = buf.len() / 3`),
    /// frame `rate` code, and 16-bit `cdp_counter` (`Captions::CDP::CDP`).
    pub fn new(buf: &[u8], rate: u8, cdp_counter: u16) -> Self {
        let cc_count = buf.len() / 3;
        let mut payload = Vec::with_capacity(9 + cc_count * 3 + 3 + 1);

        payload.push(CDP_HEADER_ID_0); // header id
        payload.push(CDP_HEADER_ID_1);
        payload.push((9 + 3 + 1 + cc_count * 3) as u8); // len
        payload.push((rate << 4) | 0x0f);
        payload.push(0x43); // cc_data_present | caption_service_active | reserved
        payload.push((cdp_counter >> 8) as u8);
        payload.push((cdp_counter & 0xff) as u8);
        payload.push(CDP_CCDATA_ID); // ccdata_id
        payload.push(0xe0 | (cc_count as u8)); // cc_count

        // cc data
        payload.extend_from_slice(&buf[..cc_count * 3]);

        // cdp footer
        payload.push(CDP_FOOTER_ID); // footer id
        payload.push((cdp_counter >> 8) as u8);
        payload.push((cdp_counter & 0xff) as u8);

        let mut sum: u16 = 0;
        for &byte in &payload {
            sum = (sum + byte as u16) & 0xff;
        }
        payload.push(if sum != 0 { (256 - sum) as u8 } else { 0 }); // cdpsum

        Self {
            inner: AbstractPacket::new(payload),
        }
    }

    /// Returns the raw CDP packet bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.inner.as_slice()
    }

    /// Returns a reference to the underlying [`AbstractPacket<u8>`].
    pub fn packet(&self) -> &AbstractPacket<u8> {
        &self.inner
    }
}

/// SMPTE 334-2 CEA-708 Closed Captions VANC generator (`sdi::Captions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captions<'a> {
    data: &'a [u8],
    rate: u8,
    cdp_counter: u16,
}

impl<'a> Captions<'a> {
    /// Creates a new closed-captions ancillary generator from raw CC triplets
    /// and a frame rate fraction `num / den` (`Captions::Captions`).
    pub fn new(data: &'a [u8], num: u32, den: u32) -> Self {
        let (rnum, rden, _) = vlc_ureduce(num as u64, den as u64, 0);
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

    /// Creates a new [`Captions`] generator from a [`VlcRational`] frame rate.
    pub fn from_rational(data: &'a [u8], fps: VlcRational) -> Self {
        Self::new(data, fps.num, fps.den)
    }

    /// Returns the SMPTE 334-2 CDP frame rate code (1..=8).
    pub fn rate(&self) -> u8 {
        self.rate
    }

    /// Returns the current 16-bit CDP sequence counter.
    pub fn cdp_counter(&self) -> u16 {
        self.cdp_counter
    }
}

impl<'a> Ancillary for Captions<'a> {
    /// Builds a CDP packet, wraps it as a 10-bit SMPTE 291M ancillary packet,
    /// pads to V210 alignment, and writes into `buf` (`Captions::FillBuffer`).
    fn fill_buffer(&mut self, buf: &mut [u8]) {
        let cc_count = (self.data.len() / 3) as u8;
        if cc_count == 0 {
            return;
        }

        let counter = self.cdp_counter;
        self.cdp_counter = self.cdp_counter.wrapping_add(1);

        let cdp = Cdp::new(self.data, self.rate, counter);

        let mut packet = Data10bitPacket::from_packet(CAPTIONS_DID, CAPTIONS_SDID, cdp.packet());
        packet.pad();

        if packet.byte_size() > buf.len() || packet.v210_byte_size() > buf.len() {
            return;
        }

        // Convert to v210 and write into VBI line 15 of VANC.
        v210_convert_10bit(packet.words(), buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack_v210_words(v210: &[u8]) -> Vec<u16> {
        let mut out = Vec::with_capacity((v210.len() / 16) * 6);
        for chunk in v210.chunks_exact(16) {
            let w0 = u32::from_le_bytes(chunk[0..4].try_into().unwrap());
            let w1 = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
            let w2 = u32::from_le_bytes(chunk[8..12].try_into().unwrap());
            let w3 = u32::from_le_bytes(chunk[12..16].try_into().unwrap());

            out.push(((w0 >> 10) & 0x3ff) as u16);
            out.push((w1 & 0x3ff) as u16);
            out.push(((w1 >> 20) & 0x3ff) as u16);
            out.push(((w2 >> 10) & 0x3ff) as u16);
            out.push((w3 & 0x3ff) as u16);
            out.push(((w3 >> 20) & 0x3ff) as u16);
        }
        out
    }

    #[test]
    fn test_parity_and_data10bit_packet() {
        assert_eq!(vlc_parity(0x00), 0);
        assert_eq!(vlc_parity(0x01), 1);
        assert_eq!(vlc_parity(0x41), 0);
        assert_eq!(vlc_parity(0x61), 1);

        assert_eq!(with_parity_bit(0x41), 0x241);
        assert_eq!(with_parity_bit(0x05), 0x205);
        assert_eq!(with_parity_bit(0x61), 0x161);

        let data = [0x11u8, 0x22, 0x33];
        let mut pkt = Data10bitPacket::new(0x41, 0x05, &data);
        // 3 ADF + 3 header (DID, SDID, DC) + 3 data + 1 checksum = 10 words
        assert_eq!(pkt.words().len(), 10);
        assert_eq!(pkt.words()[0..3], [0x000, 0x3ff, 0x3ff]);
        assert_eq!(pkt.words()[3], with_parity_bit(0x41));
        assert_eq!(pkt.words()[4], with_parity_bit(0x05));
        assert_eq!(pkt.words()[5], with_parity_bit(3));

        let sum: u16 = pkt.words()[3..9].iter().fold(0u16, |acc, &w| (acc + w) & 0x1ff);
        assert_eq!(pkt.words()[9], sum | ((!sum & 0x100) << 1));

        pkt.pad();
        assert_eq!(pkt.words().len(), 12);
        assert_eq!(&pkt.words()[10..12], &[0x040, 0x040]);
    }

    #[test]
    fn test_afd_fill_buffer() {
        let afd_data = AfdData::new(0x08, 1);
        assert_eq!(afd_data.as_bytes(), &[0x44, 0, 0, 0, 0, 0, 0, 0]);

        let mut afd = Afd::new(0x08, 1);
        assert_eq!(afd.afd_code(), 0x08);
        assert_eq!(afd.aspect_ratio(), 1);

        // Buffer too small: must leave buffer untouched.
        let mut small = [0xAAu8; 32];
        afd.fill_buffer(&mut small);
        assert!(small.iter().all(|&b| b == 0xAA));

        // 15 words -> padded to 18 words -> 3 V210 groups * 16 bytes = 48 bytes.
        let mut out = [0u8; 48];
        afd.fill_buffer(&mut out);
        let words = unpack_v210_words(&out);
        assert_eq!(words.len(), 18);
        assert_eq!(
            &words[0..6],
            &[
                0x000,
                0x3ff,
                0x3ff,
                with_parity_bit(AFD_DID as u16),
                with_parity_bit(AFD_SDID as u16),
                with_parity_bit(8)
            ]
        );
        assert_eq!(words[6], with_parity_bit(0x44));
        assert_eq!(&words[15..18], &[0x040, 0x040, 0x040]);
    }

    #[test]
    fn test_cdp_checksum_and_captions_rates() {
        let cc = [0xfcu8, 0x80, 0x80, 0xfd, 0x20, 0x20];
        let cdp = Cdp::new(&cc, 4, 0x1234);
        let bytes = cdp.as_bytes();
        // 9 header + 6 cc + 3 footer + 1 checksum = 19 bytes
        assert_eq!(bytes.len(), 19);
        assert_eq!(bytes[0], 0x96);
        assert_eq!(bytes[1], 0x69);
        assert_eq!(bytes[2], 19);
        assert_eq!(bytes[3], 0x4f);
        assert_eq!(bytes[4], 0x43);
        assert_eq!(bytes[5], 0x12);
        assert_eq!(bytes[6], 0x34);
        assert_eq!(bytes[7], 0x72);
        assert_eq!(bytes[8], 0xe2);
        assert_eq!(&bytes[9..15], &cc);
        assert_eq!(bytes[15], 0x74);
        assert_eq!(bytes[16], 0x12);
        assert_eq!(bytes[17], 0x34);

        let total_mod_256: u16 = bytes.iter().map(|&b| b as u16).sum::<u16>() & 0xff;
        assert_eq!(total_mod_256, 0);

        // Verify fraction reduction and rate table.
        assert_eq!(Captions::new(&[], 48000, 2002).rate(), 1);
        assert_eq!(Captions::new(&[], 24, 1).rate(), 2);
        assert_eq!(Captions::new(&[], 25, 1).rate(), 3);
        assert_eq!(Captions::from_rational(&[], VlcRational::new(30000, 1001)).rate(), 4);
        assert_eq!(Captions::new(&[], 30, 1).rate(), 5);
        assert_eq!(Captions::new(&[], 50, 1).rate(), 6);
        assert_eq!(Captions::new(&[], 60000, 1001).rate(), 7);
        assert_eq!(Captions::new(&[], 60, 1).rate(), 8);
        assert_eq!(Captions::new(&[], 15, 1).rate(), 1);
    }

    #[test]
    fn test_captions_fill_buffer_and_counter_increment() {
        let mut empty_cap = Captions::new(&[0x01, 0x02], 30000, 1001);
        let mut buf = [0x55u8; 128];
        empty_cap.fill_buffer(&mut buf);
        assert!(buf.iter().all(|&b| b == 0x55));
        assert_eq!(empty_cap.cdp_counter(), 0);

        let cc = [0xfcu8, 0x80, 0x80, 0xfd, 0x20, 0x20];
        let mut cap = Captions::new(&cc, 30000, 1001);
        // CDP = 19 bytes -> Data10bitPacket = 6 + 19 + 1 = 26 words -> padded to 30 words -> 80 V210 bytes.
        let mut vanc = [0u8; 80];
        cap.fill_buffer(&mut vanc);
        assert_eq!(cap.cdp_counter(), 1);

        let words = unpack_v210_words(&vanc);
        assert_eq!(words.len(), 30);
        assert_eq!(words[3], with_parity_bit(CAPTIONS_DID as u16));
        assert_eq!(words[4], with_parity_bit(CAPTIONS_SDID as u16));
        assert_eq!(words[5], with_parity_bit(19));
        assert_eq!(&words[26..30], &[0x040, 0x040, 0x040, 0x040]);

        cap.fill_buffer(&mut vanc);
        assert_eq!(cap.cdp_counter(), 2);
    }
}
