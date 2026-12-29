//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/swresample.h`.
//!
//! Upstream source: `modules/audio_filter/channel_mixer/swresample.h`
//! Copyright (C) 2026 VideoLabs, VLC authors and VideoLAN
//! Authors: Steve Lhomme <robux4@videolabs.io>
//!
//! Licensed under the ISC license in the upstream header, within the
//! VideoLAN VLC codebase (LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Audio filter plugin subcategory (`SUBCAT_AUDIO_AFILTER` from `include/vlc_plugin.h`).
pub const SUBCAT_AUDIO_AFILTER: i32 = 203;

/// Module human-readable description from `SWRESAMPLER_MODULE`.
pub const SWRESAMPLER_DESCRIPTION: &str = "Audio filter to remap audio channels with libswresample";

/// Module capability string passed to `set_capability("audio converter", 4)`.
pub const SWRESAMPLER_CAPABILITY: &str = "audio converter";

/// Module capability score/priority passed to `set_capability("audio converter", 4)`.
pub const SWRESAMPLER_PRIORITY: i32 = 4;

/// Symbol name of the upstream module open callback (`CreateMatrixMixer`).
pub const SWRESAMPLER_CALLBACK_NAME: &str = "CreateMatrixMixer";

/// Function pointer type mirroring `int CreateMatrixMixer( vlc_object_t * );`.
pub type CreateMatrixMixerFn<T> = fn(&mut T) -> VlcResult<()>;

/// Trait implemented by matrix-mixer module providers matching `CreateMatrixMixer`.
pub trait MatrixMixerEntry {
    /// Target VLC object / filter state passed to `CreateMatrixMixer`.
    type Object;

    /// Initializes the libswresample matrix-mixer filter for `obj`.
    fn create_matrix_mixer(obj: &mut Self::Object) -> VlcResult<()>;
}

/// Static module descriptor metadata expanded from `SWRESAMPLER_MODULE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SwresamplerModuleInfo {
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub subcategory: i32,
    pub callback_name: &'static str,
}

impl SwresamplerModuleInfo {
    /// Returns the canonical `SWRESAMPLER_MODULE` metadata.
    pub const fn new() -> Self {
        Self {
            description: SWRESAMPLER_DESCRIPTION,
            capability: SWRESAMPLER_CAPABILITY,
            priority: SWRESAMPLER_PRIORITY,
            subcategory: SUBCAT_AUDIO_AFILTER,
            callback_name: SWRESAMPLER_CALLBACK_NAME,
        }
    }

    /// Validates that module metadata matches expected VLC plugin invariants.
    pub fn validate(&self) -> VlcResult<()> {
        if self.description.is_empty() {
            return Err(VlcError::InvalidArg("module description must not be empty".to_string()));
        }
        if self.capability.is_empty() {
            return Err(VlcError::InvalidArg("module capability must not be empty".to_string()));
        }
        if self.priority < 0 {
            return Err(VlcError::InvalidArg("module priority must be non-negative".to_string()));
        }
        if self.subcategory != SUBCAT_AUDIO_AFILTER {
            return Err(VlcError::InvalidArg(format!(
                "unexpected subcategory {} (expected {})",
                self.subcategory, SUBCAT_AUDIO_AFILTER
            )));
        }
        if self.callback_name.is_empty() {
            return Err(VlcError::InvalidArg("callback name must not be empty".to_string()));
        }
        Ok(())
    }
}

impl Default for SwresamplerModuleInfo {
    fn default() -> Self {
        Self::new()
    }
}

/// Full `SWRESAMPLER_MODULE` descriptor binding static metadata and `CreateMatrixMixer`.
pub struct SwresamplerModuleDescriptor<O = ()> {
    pub info: SwresamplerModuleInfo,
    pub callback: Option<CreateMatrixMixerFn<O>>,
}

impl<O> Clone for SwresamplerModuleDescriptor<O> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<O> Copy for SwresamplerModuleDescriptor<O> {}

impl<O> fmt::Debug for SwresamplerModuleDescriptor<O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SwresamplerModuleDescriptor")
            .field("info", &self.info)
            .field("callback_bound", &self.callback.is_some())
            .finish()
    }
}

impl<O> SwresamplerModuleDescriptor<O> {
    /// Creates a `SWRESAMPLER_MODULE` descriptor with the given `CreateMatrixMixer` callback.
    pub const fn with_callback(callback: CreateMatrixMixerFn<O>) -> Self {
        Self {
            info: SwresamplerModuleInfo::new(),
            callback: Some(callback),
        }
    }

    /// Invokes the bound `CreateMatrixMixer` callback on `obj`.
    pub fn invoke(&self, obj: &mut O) -> VlcResult<()> {
        match self.callback {
            Some(cb) => cb(obj),
            None => Err(VlcError::NotFound(format!(
                "callback '{}' is not bound",
                self.info.callback_name
            ))),
        }
    }

    /// Returns `true` when this module advertises the `"audio converter"` capability.
    pub fn is_audio_converter(&self) -> bool {
        self.info.capability == SWRESAMPLER_CAPABILITY
    }
}

impl SwresamplerModuleDescriptor<()> {
    /// Creates an unbound metadata-only `SWRESAMPLER_MODULE` descriptor.
    pub const fn metadata() -> Self {
        Self {
            info: SwresamplerModuleInfo::new(),
            callback: None,
        }
    }
}

impl Default for SwresamplerModuleDescriptor<()> {
    fn default() -> Self {
        Self::metadata()
    }
}

/// Unbound `SWRESAMPLER_MODULE` metadata constant matching the header macro constants.
pub const SWRESAMPLER_MODULE: SwresamplerModuleDescriptor<()> =
    SwresamplerModuleDescriptor::metadata();

/// Builds a `SWRESAMPLER_MODULE` descriptor bound to a `CreateMatrixMixer` implementation.
pub const fn swresampler_module<O>(
    create_matrix_mixer: CreateMatrixMixerFn<O>,
) -> SwresamplerModuleDescriptor<O> {
    SwresamplerModuleDescriptor::with_callback(create_matrix_mixer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockFilter {
        initialized: bool,
        reject: bool,
    }

    fn mock_create_matrix_mixer(filter: &mut MockFilter) -> VlcResult<()> {
        if filter.reject {
            return Err(VlcError::Generic("unsupported channel layout".to_string()));
        }
        filter.initialized = true;
        Ok(())
    }

    #[test]
    fn module_metadata_matches_upstream_macro() {
        assert_eq!(SWRESAMPLER_MODULE.info.description, SWRESAMPLER_DESCRIPTION);
        assert_eq!(SWRESAMPLER_MODULE.info.capability, "audio converter");
        assert_eq!(SWRESAMPLER_MODULE.info.priority, 4);
        assert_eq!(SWRESAMPLER_MODULE.info.subcategory, 203);
        assert_eq!(SWRESAMPLER_MODULE.info.callback_name, "CreateMatrixMixer");
        assert!(SWRESAMPLER_MODULE.is_audio_converter());
        assert!(SWRESAMPLER_MODULE.info.validate().is_ok());
    }

    #[test]
    fn bound_descriptor_invokes_create_matrix_mixer() {
        let desc = swresampler_module(mock_create_matrix_mixer);
        let mut ok_filter = MockFilter::default();
        assert_eq!(desc.invoke(&mut ok_filter), Ok(()));
        assert!(ok_filter.initialized);

        let mut fail_filter = MockFilter {
            initialized: false,
            reject: true,
        };
        assert!(matches!(desc.invoke(&mut fail_filter), Err(VlcError::Generic(_))));
        assert!(!fail_filter.initialized);
    }

    #[test]
    fn unbound_descriptor_and_invalid_metadata_return_errors() {
        let mut unit = ();
        assert!(matches!(
            SWRESAMPLER_MODULE.invoke(&mut unit),
            Err(VlcError::NotFound(_))
        ));

        let bad_subcat = SwresamplerModuleInfo {
            subcategory: 999,
            ..SwresamplerModuleInfo::new()
        };
        assert!(matches!(bad_subcat.validate(), Err(VlcError::InvalidArg(_))));
    }
}
