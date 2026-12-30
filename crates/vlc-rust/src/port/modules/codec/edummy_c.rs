//! Pure-Rust port of `videolan/vlc` `modules/codec/edummy.c` (dummy encoder plugin).
//!
//! Upstream source: `modules/codec/edummy.c` (~102 LOC)
//! Original copyright: (C) 2002 VLC authors and VideoLAN (Author: Gildas Bazin).
//! License provenance: LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC licensing).

use crate::prelude::*;

/// Standard VLC success status (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Module shortname declared in `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Dummy";

/// Module description declared in `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Dummy encoder";

/// Module shortcut declared in `vlc_module_begin()` and `add_submodule()`.
pub const MODULE_SHORTCUT: &str = "dummy";

/// Primary module capability declared in `vlc_module_begin()`.
pub const VIDEO_ENCODER_CAPABILITY: &str = "video encoder";

/// Primary module priority/score declared in `set_capability("video encoder", 0)`.
pub const VIDEO_ENCODER_SCORE: i32 = 0;

/// Submodule capability declared in `add_submodule()`.
pub const AUDIO_ENCODER_CAPABILITY: &str = "audio encoder";

/// Submodule priority/score declared in `set_capability("audio encoder", 0)`.
pub const AUDIO_ENCODER_SCORE: i32 = 0;

/// Descriptor capturing the module/submodule registration from `vlc_module_begin()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DummyEncoderModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub category: EsCategory,
}

/// Primary module descriptor (`"video encoder"` capability).
pub const VIDEO_ENCODER_DESCRIPTOR: DummyEncoderModuleDescriptor = DummyEncoderModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: VIDEO_ENCODER_CAPABILITY,
    score: VIDEO_ENCODER_SCORE,
    shortcut: MODULE_SHORTCUT,
    category: EsCategory::Video,
};

/// Submodule descriptor (`"audio encoder"` capability).
pub const AUDIO_ENCODER_DESCRIPTOR: DummyEncoderModuleDescriptor = DummyEncoderModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: AUDIO_ENCODER_CAPABILITY,
    score: AUDIO_ENCODER_SCORE,
    shortcut: MODULE_SHORTCUT,
    category: EsCategory::Audio,
};

/// Video picture input passed to `EncodeVideo` (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DummyPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub pts: VlcTick,
    pub planes: Vec<Vec<u8>>,
}

impl DummyPicture {
    /// Creates a new `DummyPicture` with the given chroma, dimensions, and invalid PTS.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            pts: VLC_TICK_INVALID,
            planes: Vec::new(),
        }
    }
}

/// Callback signature for encoding a video picture (`encode_video`).
pub type EncodeVideoFn = fn(&mut DummyEncoder, Option<&DummyPicture>) -> Option<VlcFrame>;

/// Callback signature for encoding an audio block/frame (`encode_audio`).
pub type EncodeAudioFn = fn(&mut DummyEncoder, Option<&VlcFrame>) -> Option<VlcFrame>;

/// Encoder operations table mirroring `struct vlc_encoder_operations`.
#[derive(Debug, Copy, Clone, Default)]
pub struct VlcEncoderOperations {
    pub encode_video: Option<EncodeVideoFn>,
    pub encode_audio: Option<EncodeAudioFn>,
}

/// Static video encoder operations (`video_ops` in `OpenVideoEncoder`).
pub const VIDEO_OPS: VlcEncoderOperations = VlcEncoderOperations {
    encode_video: Some(encode_video),
    encode_audio: None,
};

/// Static audio encoder operations (`audio_ops` in `OpenAudioEncoder`).
pub const AUDIO_OPS: VlcEncoderOperations = VlcEncoderOperations {
    encode_video: None,
    encode_audio: Some(encode_audio),
};

/// Minimal dummy encoder state mirroring `encoder_t`.
#[derive(Debug, Clone)]
pub struct DummyEncoder {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub ops: Option<&'static VlcEncoderOperations>,
}

impl Default for DummyEncoder {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            ops: None,
        }
    }
}

impl DummyEncoder {
    /// Creates a new `DummyEncoder` with no active operations table bound.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ops: None,
        }
    }

    /// Opens the dummy video encoder, binding `VIDEO_OPS`.
    pub fn open_video(&mut self) -> VlcResult<()> {
        let rc = open_video_encoder(self);
        if rc == VLC_SUCCESS {
            Ok(())
        } else {
            Err(VlcError::Generic(format!("open_video_encoder failed with {rc}")))
        }
    }

    /// Opens the dummy audio encoder, binding `AUDIO_OPS`.
    pub fn open_audio(&mut self) -> VlcResult<()> {
        let rc = open_audio_encoder(self);
        if rc == VLC_SUCCESS {
            Ok(())
        } else {
            Err(VlcError::Generic(format!("open_audio_encoder failed with {rc}")))
        }
    }

    /// Dispatches video encoding via the bound `ops` table, returning `None` for the dummy encoder.
    pub fn encode_video(&mut self, pict: Option<&DummyPicture>) -> Option<VlcFrame> {
        let func = self.ops.and_then(|ops| ops.encode_video)?;
        func(self, pict)
    }

    /// Dispatches audio encoding via the bound `ops` table, returning `None` for the dummy encoder.
    pub fn encode_audio(&mut self, buf: Option<&VlcFrame>) -> Option<VlcFrame> {
        let func = self.ops.and_then(|ops| ops.encode_audio)?;
        func(self, buf)
    }

    /// Clears the bound operations table.
    pub fn close(&mut self) {
        self.ops = None;
    }
}

/// Opens the dummy video encoder (`OpenVideoEncoder` in `modules/codec/edummy.c`).
///
/// Binds `VIDEO_OPS` (`encode_video`) to `enc.ops` and returns `VLC_SUCCESS`.
pub fn open_video_encoder(enc: &mut DummyEncoder) -> i32 {
    enc.ops = Some(&VIDEO_OPS);
    VLC_SUCCESS
}

/// Opens the dummy audio encoder (`OpenAudioEncoder` in `modules/codec/edummy.c`).
///
/// Binds `AUDIO_OPS` (`encode_audio`) to `enc.ops` and returns `VLC_SUCCESS`.
pub fn open_audio_encoder(enc: &mut DummyEncoder) -> i32 {
    enc.ops = Some(&AUDIO_OPS);
    VLC_SUCCESS
}

/// Dummy video encode callback (`EncodeVideo` in `modules/codec/edummy.c`).
///
/// Discards the input picture and always returns `None` (`NULL`).
pub fn encode_video(_enc: &mut DummyEncoder, _pict: Option<&DummyPicture>) -> Option<VlcFrame> {
    None
}

/// Dummy audio encode callback (`EncodeAudio` in `modules/codec/edummy.c`).
///
/// Discards the input audio block and always returns `None` (`NULL`).
pub fn encode_audio(_enc: &mut DummyEncoder, _buf: Option<&VlcFrame>) -> Option<VlcFrame> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_metadata_and_descriptors() {
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.shortname, "Dummy");
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.description, "Dummy encoder");
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.capability, "video encoder");
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.score, 0);
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.shortcut, "dummy");
        assert_eq!(VIDEO_ENCODER_DESCRIPTOR.category, EsCategory::Video);

        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.shortname, "Dummy");
        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.description, "Dummy encoder");
        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.capability, "audio encoder");
        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.score, 0);
        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.shortcut, "dummy");
        assert_eq!(AUDIO_ENCODER_DESCRIPTOR.category, EsCategory::Audio);
    }

    #[test]
    fn test_open_video_encoder_and_encode_returns_none() {
        let mut enc = DummyEncoder::new(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        assert!(enc.ops.is_none());

        let rc = open_video_encoder(&mut enc);
        assert_eq!(rc, VLC_SUCCESS);

        let ops = enc.ops.expect("video ops should be bound");
        assert!(ops.encode_video.is_some());
        assert!(ops.encode_audio.is_none());

        let mut pict = DummyPicture::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        pict.pts = VLC_TICK_0 + vlc_tick_from_ms(33);
        assert!(encode_video(&mut enc, Some(&pict)).is_none());
        assert!(enc.encode_video(Some(&pict)).is_none());
        assert!(enc.encode_video(None).is_none());
    }

    #[test]
    fn test_open_audio_encoder_and_encode_returns_none() {
        let mut enc = DummyEncoder::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"f32l"));
        assert!(enc.ops.is_none());

        let rc = open_audio_encoder(&mut enc);
        assert_eq!(rc, VLC_SUCCESS);

        let ops = enc.ops.expect("audio ops should be bound");
        assert!(ops.encode_video.is_none());
        assert!(ops.encode_audio.is_some());

        let mut frame = VlcFrame::new(vec![0u8; 256]);
        frame.pts = VLC_TICK_0;
        frame.nb_samples = 64;
        assert!(encode_audio(&mut enc, Some(&frame)).is_none());
        assert!(enc.encode_audio(Some(&frame)).is_none());
        assert!(enc.encode_audio(None).is_none());
    }

    #[test]
    fn test_encoder_lifecycle_open_and_close() {
        let mut enc = DummyEncoder::default();
        enc.open_video().expect("open_video should succeed");
        assert!(enc.ops.is_some());
        assert!(enc.encode_audio(None).is_none());

        enc.close();
        assert!(enc.ops.is_none());

        enc.open_audio().expect("open_audio should succeed");
        assert!(enc.ops.is_some());
        assert!(enc.encode_video(None).is_none());

        enc.close();
        assert!(enc.ops.is_none());
    }
}
