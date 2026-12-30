//! AVC-Intra SPS/PPS lookup tables and Annex B extradata builder.
//!
//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/avci.h`.
//!
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

/// AVC-Intra High 4:2:2 1080p Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_422_1080P_SPS: [u8; 60] = [
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x22, 0x33,
    0x19, 0xc6, 0x63, 0x23, 0x21, 0x01, 0x11, 0x98,
    0xce, 0x33, 0x19, 0x18, 0x21, 0x02, 0x56, 0xb9,
    0x3d, 0x7d, 0x7e, 0x4f, 0xe3, 0x3f, 0x11, 0xf1,
    0x9e, 0x08, 0xb8, 0x8c, 0x54, 0x43, 0xc0, 0x78,
    0x02, 0x27, 0xe2, 0x70, 0x1e, 0x30, 0x10, 0x10,
    0x14, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00,
    0x03, 0x00, 0xca, 0x10,
];

/// AVC-Intra High 4:2:2 1080i Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_422_1080I_SPS: [u8; 83] = [
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x22, 0x33,
    0x19, 0xc6, 0x63, 0x23, 0x21, 0x01, 0x11, 0x98,
    0xce, 0x33, 0x19, 0x18, 0x21, 0x03, 0x3a, 0x46,
    0x65, 0x6a, 0x65, 0x24, 0xad, 0xe9, 0x12, 0x32,
    0x14, 0x1a, 0x26, 0x34, 0xad, 0xa4, 0x41, 0x82,
    0x23, 0x01, 0x50, 0x2b, 0x1a, 0x24, 0x69, 0x48,
    0x30, 0x40, 0x2e, 0x11, 0x12, 0x08, 0xc6, 0x8c,
    0x04, 0x41, 0x28, 0x4c, 0x34, 0xf0, 0x1e, 0x01,
    0x13, 0xf2, 0xe0, 0x3c, 0x60, 0x20, 0x20, 0x28,
    0x00, 0x00, 0x03, 0x00, 0x08, 0x00, 0x00, 0x03,
    0x01, 0x94, 0x20,
];

/// AVC-Intra High 4:2:2 720p Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_422_720P_SPS: [u8; 70] = [
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x2a, 0x33,
    0x1d, 0xc7, 0x62, 0xa1, 0x08, 0x40, 0x54, 0x66,
    0x3b, 0x8e, 0xc5, 0x42, 0x02, 0x10, 0x25, 0x64,
    0x2c, 0x89, 0xe8, 0x85, 0xe4, 0x21, 0x4b, 0x90,
    0x83, 0x06, 0x95, 0xd1, 0x06, 0x46, 0x97, 0x20,
    0xc8, 0xd7, 0x43, 0x08, 0x11, 0xc2, 0x1e, 0x4c,
    0x91, 0x0f, 0x01, 0x40, 0x16, 0xec, 0x07, 0x8c,
    0x04, 0x04, 0x05, 0x00, 0x00, 0x03, 0x00, 0x01,
    0x00, 0x00, 0x03, 0x00, 0x64, 0x84,
];

/// AVC-Intra High 10 1080p Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_10_1080P_SPS: [u8; 64] = [
    0x6e, 0x10, 0x28, 0xa6, 0xd4, 0x20, 0x32, 0x33,
    0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56,
    0x4e, 0x6f, 0x37, 0xcd, 0xf9, 0xbf, 0x81, 0x6b,
    0xf3, 0x7c, 0xde, 0x6e, 0x6c, 0xd3, 0x3c, 0x05,
    0xa0, 0x22, 0x7e, 0x5f, 0xfc, 0x00, 0x0c, 0x00,
    0x13, 0x8c, 0x04, 0x04, 0x05, 0x00, 0x00, 0x03,
    0x00, 0x01, 0x00, 0x00, 0x03, 0x00, 0x32, 0x84,
];

/// AVC-Intra High 10 1080i Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_10_1080I_SPS: [u8; 82] = [
    0x6e, 0x10, 0x28, 0xa6, 0xd4, 0x20, 0x32, 0x33,
    0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56,
    0x4e, 0x6e, 0x61, 0x87, 0x3e, 0x73, 0x4d, 0x98,
    0x0c, 0x03, 0x06, 0x9c, 0x0b, 0x73, 0xe6, 0xc0,
    0xb5, 0x18, 0x63, 0x0d, 0x39, 0xe0, 0x5b, 0x02,
    0xd4, 0xc6, 0x19, 0x1a, 0x79, 0x8c, 0x32, 0x34,
    0x24, 0xf0, 0x16, 0x81, 0x13, 0xf7, 0xff, 0x80,
    0x02, 0x00, 0x01, 0xf1, 0x80, 0x80, 0x80, 0xa0,
    0x00, 0x00, 0x03, 0x00, 0x20, 0x00, 0x00, 0x06,
    0x50, 0x80,
];

/// AVC-Intra High 10 720p Sequence Parameter Set payload (without NAL header).
pub const AVCI_HIGH_10_720P_SPS: [u8; 62] = [
    0x6e, 0x10, 0x20, 0xa6, 0xd4, 0x20, 0x32, 0x33,
    0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56,
    0x4e, 0x6f, 0x37, 0xcd, 0xf9, 0xbf, 0x81, 0x6b,
    0xf3, 0x7c, 0xde, 0x6e, 0x6c, 0xd3, 0x3c, 0x0f,
    0x01, 0x6e, 0xff, 0xc0, 0x00, 0xc0, 0x01, 0x38,
    0xc0, 0x40, 0x40, 0x50, 0x00, 0x00, 0x03, 0x00,
    0x10, 0x00, 0x00, 0x06, 0x48, 0x40,
];

/// AVC-Intra High 4:2:2 1080i/1080p Picture Parameter Set payload (without NAL header).
pub const AVCI_HIGH_422_1080X_PPS: [u8; 4] = [0xce, 0x33, 0x48, 0xd0];

/// AVC-Intra High 4:2:2 720p Picture Parameter Set payload (without NAL header).
pub const AVCI_HIGH_422_720P_PPS: [u8; 4] = [0xce, 0x31, 0x12, 0x11];

/// AVC-Intra High 10 Picture Parameter Set payload (without NAL header).
pub const AVCI_HIGH_10_PPS: [u8; 4] = [0xee, 0x31, 0x12, 0x11];

/// Number of entries in [`AVCI_LOOKUP_TABLE`].
pub const AVCI_ENTRIES: usize = 6;

/// H.264 SPS NAL unit header byte prepended to AVC-Intra SPS payloads.
const SPS_NAL_HEADER: u8 = 0x67;

/// H.264 PPS NAL unit header byte prepended to AVC-Intra PPS payloads.
const PPS_NAL_HEADER: u8 = 0x68;

/// 4-byte Annex B start code prefix.
const ANNEXB_STARTCODE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// Entry in the AVC-Intra SPS/PPS lookup table (`AVCi_lookup_table`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvciEntry {
    pub interlace: bool,
    pub sps: &'static [u8],
    pub pps: &'static [u8],
    pub res: u16,
}

impl AvciEntry {
    /// Returns the SPS payload length in bytes (`i_sps`).
    pub const fn sps_len(&self) -> u8 {
        self.sps.len() as u8
    }

    /// Returns the PPS payload length in bytes (`i_pps`).
    pub const fn pps_len(&self) -> u8 {
        self.pps.len() as u8
    }
}

/// Static lookup table mapping `(res, interlace)` to AVC-Intra SPS/PPS payloads.
pub const AVCI_LOOKUP_TABLE: [AvciEntry; AVCI_ENTRIES] = [
    AvciEntry {
        interlace: true,
        sps: &AVCI_HIGH_422_1080I_SPS,
        pps: &AVCI_HIGH_422_1080X_PPS,
        res: 1920,
    },
    AvciEntry {
        interlace: false,
        sps: &AVCI_HIGH_422_1080P_SPS,
        pps: &AVCI_HIGH_422_1080X_PPS,
        res: 1920,
    },
    AvciEntry {
        interlace: false,
        sps: &AVCI_HIGH_422_720P_SPS,
        pps: &AVCI_HIGH_422_720P_PPS,
        res: 1280,
    },
    AvciEntry {
        interlace: true,
        sps: &AVCI_HIGH_10_1080I_SPS,
        pps: &AVCI_HIGH_10_PPS,
        res: 1440,
    },
    AvciEntry {
        interlace: false,
        sps: &AVCI_HIGH_10_1080P_SPS,
        pps: &AVCI_HIGH_10_PPS,
        res: 1440,
    },
    AvciEntry {
        interlace: false,
        sps: &AVCI_HIGH_10_720P_SPS,
        pps: &AVCI_HIGH_10_PPS,
        res: 960,
    },
];

/// Looks up the matching [`AvciEntry`] for horizontal resolution `res` and `interlace` flag.
pub const fn avci_lookup_entry(res: u16, interlace: bool) -> Option<&'static AvciEntry> {
    let mut i = 0;
    while i < AVCI_ENTRIES {
        if AVCI_LOOKUP_TABLE[i].interlace == interlace && AVCI_LOOKUP_TABLE[i].res == res {
            return Some(&AVCI_LOOKUP_TABLE[i]);
        }
        i += 1;
    }
    None
}

/// Looks up the `(sps, pps)` payload slices for horizontal resolution `res` and `interlace` flag.
///
/// Mirrors `AVCi_lookup` in `modules/demux/mp4/avci.h`.
pub const fn avci_lookup(res: u16, interlace: bool) -> Option<(&'static [u8], &'static [u8])> {
    match avci_lookup_entry(res, interlace) {
        Some(entry) => Some((entry.sps, entry.pps)),
        None => None,
    }
}

/// Builds an Annex B extradata buffer containing SPS and PPS NAL units for the given
/// AVC-Intra horizontal resolution `res` and `interlaced` flag.
///
/// Mirrors `AVCi_create_AnnexB` in `modules/demux/mp4/avci.h`.
/// Returns `None` if `(res, interlaced)` is not present in [`AVCI_LOOKUP_TABLE`].
pub fn avci_create_annexb(res: u16, interlaced: bool) -> Option<Vec<u8>> {
    let (sps, pps) = avci_lookup(res, interlaced)?;
    let size = sps.len() + pps.len() + 2 * 5;
    let mut data = Vec::with_capacity(size);
    data.extend_from_slice(&ANNEXB_STARTCODE);
    data.push(SPS_NAL_HEADER);
    data.extend_from_slice(sps);
    data.extend_from_slice(&ANNEXB_STARTCODE);
    data.push(PPS_NAL_HEADER);
    data.extend_from_slice(pps);
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_all_supported_profiles() {
        let cases = [
            (1920, true, 83, 4),
            (1920, false, 60, 4),
            (1280, false, 70, 4),
            (1440, true, 82, 4),
            (1440, false, 64, 4),
            (960, false, 62, 4),
        ];

        for (res, interlace, expected_sps_len, expected_pps_len) in cases {
            let entry = avci_lookup_entry(res, interlace).expect("known AVC-Intra profile");
            assert_eq!(entry.sps.len(), expected_sps_len);
            assert_eq!(entry.pps.len(), expected_pps_len);
            assert_eq!(entry.sps_len() as usize, expected_sps_len);
            assert_eq!(entry.pps_len() as usize, expected_pps_len);

            let (sps, pps) = avci_lookup(res, interlace).expect("avci_lookup should succeed");
            assert_eq!(sps, entry.sps);
            assert_eq!(pps, entry.pps);
        }
    }

    #[test]
    fn lookup_unsupported_profiles_returns_none() {
        assert!(avci_lookup(1280, true).is_none());
        assert!(avci_lookup(960, true).is_none());
        assert!(avci_lookup(3840, false).is_none());
        assert!(avci_create_annexb(1280, true).is_none());
    }

    #[test]
    fn create_annexb_formats_startcodes_and_nal_headers() {
        let annexb = avci_create_annexb(1920, false).expect("1920p AVCi extradata");
        let expected_len = AVCI_HIGH_422_1080P_SPS.len() + AVCI_HIGH_422_1080X_PPS.len() + 10;
        assert_eq!(annexb.len(), expected_len);
        assert_eq!(&annexb[0..4], &[0x00, 0x00, 0x00, 0x01]);
        assert_eq!(annexb[4], 0x67);
        assert_eq!(&annexb[5..5 + AVCI_HIGH_422_1080P_SPS.len()], &AVCI_HIGH_422_1080P_SPS);

        let pps_start = 5 + AVCI_HIGH_422_1080P_SPS.len();
        assert_eq!(&annexb[pps_start..pps_start + 4], &[0x00, 0x00, 0x00, 0x01]);
        assert_eq!(annexb[pps_start + 4], 0x68);
        assert_eq!(&annexb[pps_start + 5..], &AVCI_HIGH_422_1080X_PPS);
    }
}
