//! Pure-Rust port of `videolan/vlc` [`modules/mux/extradata.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/mux/extradata.h):
//! Muxing extradata builder/gatherer interface.
//!
//! Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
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

use std::fmt;

use crate::prelude::*;

/// Target container extradata format (`enum mux_extradata_type_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MuxExtradataType {
    /// ISO Base Media File Format extradata (`EXTRADATA_ISOBMFF`).
    #[default]
    Isobmff = 0,
}

/// C-enum alias matching upstream `EXTRADATA_ISOBMFF`.
pub const EXTRADATA_ISOBMFF: MuxExtradataType = MuxExtradataType::Isobmff;

impl MuxExtradataType {
    /// Returns the raw integer discriminant matching `enum mux_extradata_type_e`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for MuxExtradataType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Isobmff),
            other => Err(VlcError::InvalidArg(format!(
                "unknown mux_extradata_type_e value: {other}"
            ))),
        }
    }
}

/// Codec-specific extradata builder backend contract.
///
/// Mirrors the callback table used by `mux_extradata_builder_t` implementations
/// to initialize, inspect incoming elementary-stream packets, populate container
/// extradata, and clean up associated state on drop.
pub trait MuxExtradataBackend: Send {
    /// Initializes backend state for codec `fcc` and target container `extradata_type`.
    fn init(&mut self, _fcc: VlcFourcc, _extradata_type: MuxExtradataType) -> VlcResult<()> {
        Ok(())
    }

    /// Feeds an elementary stream packet into the builder, writing gathered
    /// container extradata into `out_extradata` once available.
    fn feed(&mut self, data: &[u8], out_extradata: &mut Vec<u8>);

    /// Releases backend-owned resources during builder teardown.
    fn deinit(&mut self, _extradata: &mut Vec<u8>) {}
}

/// Closure-backed [`MuxExtradataBackend`] for lightweight or test builders.
pub struct FnExtradataBackend<F> {
    feed_fn: F,
}

impl<F> FnExtradataBackend<F>
where
    F: FnMut(&[u8], &mut Vec<u8>) + Send,
{
    /// Wraps a packet-feeding closure into a [`MuxExtradataBackend`].
    pub fn new(feed_fn: F) -> Self {
        Self { feed_fn }
    }
}

impl<F> MuxExtradataBackend for FnExtradataBackend<F>
where
    F: FnMut(&[u8], &mut Vec<u8>) + Send,
{
    fn feed(&mut self, data: &[u8], out_extradata: &mut Vec<u8>) {
        (self.feed_fn)(data, out_extradata);
    }
}

/// Muxing extradata builder/gatherer handle (`mux_extradata_builder_t`).
///
/// Accumulates elementary-stream payloads fed by a muxer until codec-specific
/// configuration bytes (such as ISOBMFF `avcC`, `hvcC`, `av1C`, `dac3`, or
/// `dec3` records) are available via [`MuxExtradataBuilder::get`].
pub struct MuxExtradataBuilder {
    fcc: VlcFourcc,
    extradata_type: MuxExtradataType,
    extra: Vec<u8>,
    backend: Box<dyn MuxExtradataBackend>,
    deinitialized: bool,
}

impl fmt::Debug for MuxExtradataBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MuxExtradataBuilder")
            .field("fcc", &self.fcc)
            .field("extradata_type", &self.extradata_type)
            .field("extra_len", &self.extra.len())
            .finish()
    }
}

impl MuxExtradataBuilder {
    /// Creates and initializes a new extradata builder for codec `fcc` and
    /// target container format `extradata_type` (`mux_extradata_builder_New`).
    pub fn new(
        fcc: VlcFourcc,
        extradata_type: MuxExtradataType,
        mut backend: Box<dyn MuxExtradataBackend>,
    ) -> VlcResult<Self> {
        backend.init(fcc, extradata_type)?;
        Ok(Self {
            fcc,
            extradata_type,
            extra: Vec::new(),
            backend,
            deinitialized: false,
        })
    }

    /// Feeds elementary-stream bytes into the builder (`mux_extradata_builder_Feed`).
    pub fn feed(&mut self, data: &[u8]) {
        self.backend.feed(data, &mut self.extra);
    }

    /// Returns the currently gathered extradata bytes (`mux_extradata_builder_Get`).
    ///
    /// Returns an empty slice until the backend has extracted valid extradata.
    pub fn get(&self) -> &[u8] {
        &self.extra
    }

    /// Returns `true` when non-empty extradata has been gathered.
    pub fn has_extradata(&self) -> bool {
        !self.extra.is_empty()
    }

    /// Returns the codec fourcc configured for this builder.
    pub fn fourcc(&self) -> VlcFourcc {
        self.fcc
    }

    /// Returns the target extradata container type configured for this builder.
    pub fn extradata_type(&self) -> MuxExtradataType {
        self.extradata_type
    }
}

impl Drop for MuxExtradataBuilder {
    fn drop(&mut self) {
        if !self.deinitialized {
            self.deinitialized = true;
            self.backend.deinit(&mut self.extra);
        }
    }
}

/// Creates a new [`MuxExtradataBuilder`] (`mux_extradata_builder_New`).
pub fn mux_extradata_builder_new(
    fcc: VlcFourcc,
    extradata_type: MuxExtradataType,
    backend: Box<dyn MuxExtradataBackend>,
) -> VlcResult<MuxExtradataBuilder> {
    MuxExtradataBuilder::new(fcc, extradata_type, backend)
}

/// Destroys a [`MuxExtradataBuilder`] (`mux_extradata_builder_Delete`).
pub fn mux_extradata_builder_delete(builder: MuxExtradataBuilder) {
    drop(builder);
}

/// Feeds elementary-stream data to `builder` (`mux_extradata_builder_Feed`).
pub fn mux_extradata_builder_feed(builder: &mut MuxExtradataBuilder, data: &[u8]) {
    builder.feed(data);
}

/// Returns a slice to the gathered extradata bytes (`mux_extradata_builder_Get`).
pub fn mux_extradata_builder_get(builder: &MuxExtradataBuilder) -> &[u8] {
    builder.get()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    struct TrackingBackend {
        fail_init: bool,
        deinit_called: Arc<AtomicBool>,
    }

    impl MuxExtradataBackend for TrackingBackend {
        fn init(&mut self, fcc: VlcFourcc, extradata_type: MuxExtradataType) -> VlcResult<()> {
            if self.fail_init {
                return Err(VlcError::Unsupported(format!(
                    "unsupported codec {fcc} for {extradata_type:?}"
                )));
            }
            Ok(())
        }

        fn feed(&mut self, data: &[u8], out_extradata: &mut Vec<u8>) {
            if out_extradata.is_empty() && data.starts_with(&[0x0b, 0x77]) && data.len() >= 5 {
                out_extradata.extend_from_slice(&data[2..5]);
            }
        }

        fn deinit(&mut self, extradata: &mut Vec<u8>) {
            extradata.clear();
            self.deinit_called.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn extradata_type_enum_and_raw_conversions() {
        assert_eq!(EXTRADATA_ISOBMFF, MuxExtradataType::Isobmff);
        assert_eq!(MuxExtradataType::default(), MuxExtradataType::Isobmff);
        assert_eq!(MuxExtradataType::Isobmff.as_raw(), 0);
        assert_eq!(MuxExtradataType::try_from(0), Ok(MuxExtradataType::Isobmff));
        assert!(matches!(
            MuxExtradataType::try_from(42),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn builder_feed_get_and_delete_lifecycle() {
        let deinit_called = Arc::new(AtomicBool::new(false));
        let backend = Box::new(TrackingBackend {
            fail_init: false,
            deinit_called: Arc::clone(&deinit_called),
        });
        let fcc = VlcFourcc::from_bytes(*b"a52 ");

        let mut builder = mux_extradata_builder_new(fcc, EXTRADATA_ISOBMFF, backend)
            .expect("builder creation should succeed");
        assert_eq!(builder.fourcc(), fcc);
        assert_eq!(builder.extradata_type(), MuxExtradataType::Isobmff);
        assert!(!builder.has_extradata());
        assert!(mux_extradata_builder_get(&builder).is_empty());

        // Non-matching packet leaves extradata empty.
        mux_extradata_builder_feed(&mut builder, &[0x00, 0x01, 0x02]);
        assert!(mux_extradata_builder_get(&builder).is_empty());

        // Matching sync header extracts extradata once.
        mux_extradata_builder_feed(&mut builder, &[0x0b, 0x77, 0x10, 0x20, 0x30]);
        assert!(builder.has_extradata());
        assert_eq!(mux_extradata_builder_get(&builder), &[0x10, 0x20, 0x30]);

        // Subsequent packets do not overwrite already gathered extradata.
        mux_extradata_builder_feed(&mut builder, &[0x0b, 0x77, 0xaa, 0xbb, 0xcc]);
        assert_eq!(mux_extradata_builder_get(&builder), &[0x10, 0x20, 0x30]);

        mux_extradata_builder_delete(builder);
        assert!(deinit_called.load(Ordering::SeqCst));
    }

    #[test]
    fn builder_propagates_init_failure_without_deinit() {
        let deinit_called = Arc::new(AtomicBool::new(false));
        let backend = Box::new(TrackingBackend {
            fail_init: true,
            deinit_called: Arc::clone(&deinit_called),
        });

        let res = mux_extradata_builder_new(
            VlcFourcc::from_bytes(*b"mp4v"),
            EXTRADATA_ISOBMFF,
            backend,
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert!(!deinit_called.load(Ordering::SeqCst));
    }

    #[test]
    fn closure_backend_collects_extradata() {
        let backend = Box::new(FnExtradataBackend::new(|data: &[u8], out: &mut Vec<u8>| {
            if out.is_empty() && !data.is_empty() {
                out.extend_from_slice(data);
            }
        }));
        let mut builder =
            MuxExtradataBuilder::new(VlcFourcc::from_bytes(*b"av01"), EXTRADATA_ISOBMFF, backend)
                .expect("closure backend init always succeeds");
        builder.feed(b"\x81\x08\x00\x00");
        assert_eq!(builder.get(), b"\x81\x08\x00\x00");
    }
}
