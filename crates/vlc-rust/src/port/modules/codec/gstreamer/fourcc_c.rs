//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/fourcc.c`.
//!
//! Original provenance:
//! - File: `modules/codec/gstreamer/fourcc.c`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Author: Vikram Fugro <vikram.fugro@gmail.com>
//! - License: LGPL-2.1-or-later (GNU Library/Lesser General Public License v2.1 or later)
//!
//! Converts between GStreamer raw video format strings and VLC `VlcFourcc` codec identifiers.

use crate::prelude::*;

pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");

pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");

pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

/// Mapping entry between a GStreamer raw video format name and a VLC FourCC (`gst_vlc_rawvideo_fourcc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GstVlcRawvideoFourcc {
    pub gst: &'static str,
    pub i_fourcc: VlcFourcc,
}

/// Raw Video Formats (`raw_video_fmts`).
///
/// NOTE: Entries must remain sorted in lexicographical order by `gst` for binary search.
pub const RAW_VIDEO_FMTS: &[GstVlcRawvideoFourcc] = &[
    GstVlcRawvideoFourcc { gst: "I420_10BE", i_fourcc: VLC_CODEC_I420_10B },
    GstVlcRawvideoFourcc { gst: "I420_10LE", i_fourcc: VLC_CODEC_I420_10L },
    GstVlcRawvideoFourcc { gst: "I420_12BE", i_fourcc: VLC_CODEC_I420_12B },
    GstVlcRawvideoFourcc { gst: "I420_12LE", i_fourcc: VLC_CODEC_I420_12L },
    GstVlcRawvideoFourcc { gst: "I420_16BE", i_fourcc: VLC_CODEC_I420_16B },
    GstVlcRawvideoFourcc { gst: "I420_16LE", i_fourcc: VLC_CODEC_I420_16L },
    GstVlcRawvideoFourcc { gst: "I420_9BE", i_fourcc: VLC_CODEC_I420_9B },
    GstVlcRawvideoFourcc { gst: "I420_9LE", i_fourcc: VLC_CODEC_I420_9L },
    GstVlcRawvideoFourcc { gst: "I422_10BE", i_fourcc: VLC_CODEC_I422_10B },
    GstVlcRawvideoFourcc { gst: "I422_10LE", i_fourcc: VLC_CODEC_I422_10L },
    GstVlcRawvideoFourcc { gst: "I422_12BE", i_fourcc: VLC_CODEC_I422_12B },
    GstVlcRawvideoFourcc { gst: "I422_12LE", i_fourcc: VLC_CODEC_I422_12L },
    GstVlcRawvideoFourcc { gst: "I422_16BE", i_fourcc: VLC_CODEC_I422_16B },
    GstVlcRawvideoFourcc { gst: "I422_16LE", i_fourcc: VLC_CODEC_I422_16L },
    GstVlcRawvideoFourcc { gst: "I422_9BE", i_fourcc: VLC_CODEC_I422_9B },
    GstVlcRawvideoFourcc { gst: "I422_9LE", i_fourcc: VLC_CODEC_I422_9L },
    GstVlcRawvideoFourcc { gst: "I444_10BE", i_fourcc: VLC_CODEC_I444_10B },
    GstVlcRawvideoFourcc { gst: "I444_10LE", i_fourcc: VLC_CODEC_I444_10L },
    GstVlcRawvideoFourcc { gst: "I444_12BE", i_fourcc: VLC_CODEC_I444_12B },
    GstVlcRawvideoFourcc { gst: "I444_12LE", i_fourcc: VLC_CODEC_I444_12L },
    GstVlcRawvideoFourcc { gst: "I444_16BE", i_fourcc: VLC_CODEC_I444_16B },
    GstVlcRawvideoFourcc { gst: "I444_16LE", i_fourcc: VLC_CODEC_I444_16L },
    GstVlcRawvideoFourcc { gst: "I444_9BE", i_fourcc: VLC_CODEC_I444_9B },
    GstVlcRawvideoFourcc { gst: "I444_9LE", i_fourcc: VLC_CODEC_I444_9L },
];

/// Port of `GetGstVLCFourcc( const char* gst )`.
///
/// Looks up a GStreamer raw video format string in `RAW_VIDEO_FMTS` via binary search
/// and returns the matching `VlcFourcc`, or `VLC_CODEC_UNKNOWN` if not found.
pub fn get_gst_vlc_fourcc(gst: &str) -> VlcFourcc {
    match RAW_VIDEO_FMTS.binary_search_by(|ent| ent.gst.cmp(gst)) {
        Ok(idx) => RAW_VIDEO_FMTS[idx].i_fourcc,
        Err(_) => VLC_CODEC_UNKNOWN,
    }
}

/// Nullable-input wrapper matching `GetGstVLCFourcc(NULL)` returning `VLC_CODEC_UNKNOWN`.
pub fn get_gst_vlc_fourcc_opt(gst: Option<&str>) -> VlcFourcc {
    match gst {
        Some(name) => get_gst_vlc_fourcc(name),
        None => VLC_CODEC_UNKNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_video_table_is_strictly_sorted() {
        for pair in RAW_VIDEO_FMTS.windows(2) {
            assert!(
                pair[0].gst < pair[1].gst,
                "RAW_VIDEO_FMTS must be sorted: {:?} >= {:?}",
                pair[0].gst,
                pair[1].gst
            );
            assert!(pair[0].gst.len() < 10);
        }
        assert!(RAW_VIDEO_FMTS.last().unwrap().gst.len() < 10);
        assert_eq!(RAW_VIDEO_FMTS.len(), 24);
    }

    #[test]
    fn lookup_all_known_formats() {
        for entry in RAW_VIDEO_FMTS {
            assert_eq!(get_gst_vlc_fourcc(entry.gst), entry.i_fourcc);
            assert_eq!(get_gst_vlc_fourcc_opt(Some(entry.gst)), entry.i_fourcc);
        }
        assert_eq!(get_gst_vlc_fourcc("I420_10BE"), VLC_CODEC_I420_10B);
        assert_eq!(get_gst_vlc_fourcc("I422_12LE"), VLC_CODEC_I422_12L);
        assert_eq!(get_gst_vlc_fourcc("I444_9LE"), VLC_CODEC_I444_9L);
    }

    #[test]
    fn lookup_unknown_and_none_returns_unknown() {
        assert_eq!(get_gst_vlc_fourcc(""), VLC_CODEC_UNKNOWN);
        assert_eq!(get_gst_vlc_fourcc("I420"), VLC_CODEC_UNKNOWN);
        assert_eq!(get_gst_vlc_fourcc("i420_10be"), VLC_CODEC_UNKNOWN);
        assert_eq!(get_gst_vlc_fourcc("NV12"), VLC_CODEC_UNKNOWN);
        assert_eq!(get_gst_vlc_fourcc_opt(None), VLC_CODEC_UNKNOWN);
    }
}
