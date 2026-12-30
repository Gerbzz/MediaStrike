//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/nvdec_priv.h`.
//!
//! NVDEC private common definitions: decoder device opaque extraction,
//! CUDA error checking/logging helpers, and NVDEC picture context types.
//!
//! Upstream provenance:
//! - File: `modules/hw/nvdec/nvdec_priv.h`
//! - Copyright © 2019-2023 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Logging sink abstraction mirroring VLC's `vlc_object_t*` logging macros
/// (`FFNV_LOG_FUNC` / `FFNV_DEBUG_LOG_FUNC`).
pub trait NvdecLog {
    /// Logs an error message (`msg_Err`).
    fn msg_err(&mut self, msg: &str);
    /// Logs a debug message (`msg_Dbg`).
    fn msg_dbg(&mut self, msg: &str);
}

/// Simple in-memory logger useful for tests and headless diagnostics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BufferedNvdecLogger {
    pub errors: Vec<String>,
    pub debugs: Vec<String>,
}

impl BufferedNvdecLogger {
    pub fn new() -> Self {
        Self::default()
    }
}

impl NvdecLog for BufferedNvdecLogger {
    fn msg_err(&mut self, msg: &str) {
        self.errors.push(msg.to_owned());
    }

    fn msg_dbg(&mut self, msg: &str) {
        self.debugs.push(msg.to_owned());
    }
}

/// Equivalent of `FFNV_LOG_FUNC(logctx, msg, ...)`.
pub fn ffnv_log_func<L: NvdecLog + ?Sized>(logctx: &mut L, msg: &str) {
    logctx.msg_err(msg);
}

/// Equivalent of `FFNV_DEBUG_LOG_FUNC(logctx, msg, ...)`.
pub fn ffnv_debug_log_func<L: NvdecLog + ?Sized>(logctx: &mut L, msg: &str) {
    logctx.msg_dbg(msg);
}

/// CUDA Driver API result code (`CUresult`).
pub type CuResult = u32;
pub type CUresult = CuResult;

/// CUDA success status (`CUDA_SUCCESS`).
pub const CUDA_SUCCESS: CuResult = 0;
pub const CUDA_ERROR_INVALID_VALUE: CuResult = 1;
pub const CUDA_ERROR_OUT_OF_MEMORY: CuResult = 2;
pub const CUDA_ERROR_NOT_INITIALIZED: CuResult = 3;
pub const CUDA_ERROR_INVALID_CONTEXT: CuResult = 201;
pub const CUDA_ERROR_INVALID_HANDLE: CuResult = 400;
pub const CUDA_ERROR_UNKNOWN: CuResult = 999;

/// Opaque CUDA context handle (`CUcontext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuContext(pub u64);
pub type CUcontext = CuContext;

impl CuContext {
    pub const fn null() -> Self {
        Self(0)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// CUDA device memory pointer handle (`CUdeviceptr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuDevicePtr(pub u64);
pub type CUdeviceptr = CuDevicePtr;

impl CuDevicePtr {
    pub const fn null() -> Self {
        Self(0)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Lookup callback signature for CUDA error names and descriptions.
pub type CuErrorLookupFn = fn(CuResult) -> Option<&'static str>;

/// Built-in fallback mapping for common CUDA error names (`cuGetErrorName`).
pub const fn default_cu_get_error_name(result: CuResult) -> Option<&'static str> {
    match result {
        CUDA_SUCCESS => Some("CUDA_SUCCESS"),
        CUDA_ERROR_INVALID_VALUE => Some("CUDA_ERROR_INVALID_VALUE"),
        CUDA_ERROR_OUT_OF_MEMORY => Some("CUDA_ERROR_OUT_OF_MEMORY"),
        CUDA_ERROR_NOT_INITIALIZED => Some("CUDA_ERROR_NOT_INITIALIZED"),
        CUDA_ERROR_INVALID_CONTEXT => Some("CUDA_ERROR_INVALID_CONTEXT"),
        CUDA_ERROR_INVALID_HANDLE => Some("CUDA_ERROR_INVALID_HANDLE"),
        CUDA_ERROR_UNKNOWN => Some("CUDA_ERROR_UNKNOWN"),
        _ => None,
    }
}

/// Built-in fallback mapping for common CUDA error strings (`cuGetErrorString`).
pub const fn default_cu_get_error_string(result: CuResult) -> Option<&'static str> {
    match result {
        CUDA_SUCCESS => Some("no error"),
        CUDA_ERROR_INVALID_VALUE => Some("invalid argument"),
        CUDA_ERROR_OUT_OF_MEMORY => Some("out of memory"),
        CUDA_ERROR_NOT_INITIALIZED => Some("initialization error"),
        CUDA_ERROR_INVALID_CONTEXT => Some("invalid device context"),
        CUDA_ERROR_INVALID_HANDLE => Some("invalid resource handle"),
        CUDA_ERROR_UNKNOWN => Some("unknown error"),
        _ => None,
    }
}

/// Pure-Rust representation of `ffnvcodec`'s `CudaFunctions` dispatch table
/// used by `nvdec_priv.h`.
#[derive(Copy, Clone)]
pub struct CudaFunctions {
    pub cu_get_error_name: CuErrorLookupFn,
    pub cu_get_error_string: CuErrorLookupFn,
}

impl Default for CudaFunctions {
    fn default() -> Self {
        Self {
            cu_get_error_name: default_cu_get_error_name,
            cu_get_error_string: default_cu_get_error_string,
        }
    }
}

impl fmt::Debug for CudaFunctions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CudaFunctions").finish_non_exhaustive()
    }
}

impl CudaFunctions {
    /// Resolves the symbolic CUDA error name, falling back to `"CUDA_ERROR_UNKNOWN"`.
    pub fn error_name(&self, result: CuResult) -> &'static str {
        (self.cu_get_error_name)(result).unwrap_or("CUDA_ERROR_UNKNOWN")
    }

    /// Resolves the human-readable CUDA error string, falling back to `"unknown error"`.
    pub fn error_string(&self, result: CuResult) -> &'static str {
        (self.cu_get_error_string)(result).unwrap_or("unknown error")
    }
}

/// Decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    Nvdec,
    Other(u32),
}

pub const VLC_DECODER_DEVICE_NVDEC: VlcDecoderDeviceType = VlcDecoderDeviceType::Nvdec;

/// NVDEC decoder device payload (`decoder_device_nvdec_t`).
#[derive(Debug, Copy, Clone)]
pub struct DecoderDeviceNvdec {
    pub cuda_functions: CudaFunctions,
    pub cu_ctx: CuContext,
}

pub type decoder_device_nvdec_t = DecoderDeviceNvdec;

/// Minimal representation of `vlc_decoder_device` for `GetNVDECOpaqueDevice`.
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<DecoderDeviceNvdec>,
}

/// Returns the NVDEC opaque payload if `device` is an active NVDEC decoder device.
///
/// Mirrors `GetNVDECOpaqueDevice(vlc_decoder_device *device)`.
pub fn get_nvdec_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<&DecoderDeviceNvdec> {
    let dev = device?;
    if dev.device_type != VLC_DECODER_DEVICE_NVDEC {
        return None;
    }
    dev.opaque.as_ref()
}

/// Mutable counterpart to [`get_nvdec_opaque_device`].
pub fn get_nvdec_opaque_device_mut(
    device: Option<&mut VlcDecoderDevice>,
) -> Option<&mut DecoderDeviceNvdec> {
    let dev = device?;
    if dev.device_type != VLC_DECODER_DEVICE_NVDEC {
        return None;
    }
    dev.opaque.as_mut()
}

/// C-name alias for [`get_nvdec_opaque_device`].
pub fn GetNVDECOpaqueDevice(device: Option<&VlcDecoderDevice>) -> Option<&DecoderDeviceNvdec> {
    get_nvdec_opaque_device(device)
}

/// Checks a CUDA Driver API `CuResult`, logging an error and returning
/// `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) when `result != CUDA_SUCCESS`.
///
/// Mirrors `CudaCheckErr(vlc_object_t *obj, CudaFunctions *cudaFunctions, CUresult result, const char *psz_func)`.
pub fn cuda_check_err<L: NvdecLog + ?Sized>(
    obj: Option<&mut L>,
    cuda_functions: &CudaFunctions,
    result: CuResult,
    psz_func: &str,
) -> VlcResult<()> {
    if result != CUDA_SUCCESS {
        let err_name = cuda_functions.error_name(result);
        let err_str = cuda_functions.error_string(result);
        let formatted = format!("{psz_func} failed: {err_str} ({err_name})");
        if let Some(logger) = obj {
            ffnv_log_func(logger, &formatted);
        }
        return Err(VlcError::Generic(formatted));
    }
    Ok(())
}

/// C-name alias for [`cuda_check_err`].
pub fn CudaCheckErr<L: NvdecLog + ?Sized>(
    obj: Option<&mut L>,
    cuda_functions: &CudaFunctions,
    result: CuResult,
    psz_func: &str,
) -> VlcResult<()> {
    cuda_check_err(obj, cuda_functions, result, psz_func)
}

/// Base metadata mirroring VLC's `picture_context_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PictureContextHeader {
    pub video_context_id: Option<u64>,
    pub codec: VlcFourcc,
}

/// Trait implemented by concrete picture contexts (`picture_context_t`) so
/// safe Rust code can perform checked downcasts in place of C `container_of`.
pub trait PictureContext: Any {
    fn header(&self) -> &PictureContextHeader;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// NVDEC picture context for `VLC_CODEC_NVDEC_OPAQUE` / `VLC_CODEC_NVDEC_OPAQUE_16B`
/// (`pic_context_nvdec_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PicContextNvdec {
    pub ctx: PictureContextHeader,
    pub device_ptr: CuDevicePtr,
    pub buffer_pitch: u32,
    pub buffer_height: u32,
}

pub type pic_context_nvdec_t = PicContextNvdec;

impl PictureContext for PicContextNvdec {
    fn header(&self) -> &PictureContextHeader {
        &self.ctx
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Safely retrieves `&PicContextNvdec` from a `&dyn PictureContext`,
/// replacing C's `NVDEC_PICCONTEXT_FROM_PICCTX(pic_ctx)` (`container_of`).
pub fn nvdec_piccontext_from_picctx(pic_ctx: &dyn PictureContext) -> Option<&PicContextNvdec> {
    pic_ctx.as_any().downcast_ref::<PicContextNvdec>()
}

/// Mutable counterpart to [`nvdec_piccontext_from_picctx`].
pub fn nvdec_piccontext_from_picctx_mut(
    pic_ctx: &mut dyn PictureContext,
) -> Option<&mut PicContextNvdec> {
    pic_ctx.as_any_mut().downcast_mut::<PicContextNvdec>()
}

/// C-name alias for [`nvdec_piccontext_from_picctx`].
pub fn NVDEC_PICCONTEXT_FROM_PICCTX(pic_ctx: &dyn PictureContext) -> Option<&PicContextNvdec> {
    nvdec_piccontext_from_picctx(pic_ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OtherPicContext {
        header: PictureContextHeader,
    }

    impl PictureContext for OtherPicContext {
        fn header(&self) -> &PictureContextHeader {
            &self.header
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }

    #[test]
    fn get_nvdec_opaque_device_filters_type_and_none() {
        assert!(GetNVDECOpaqueDevice(None).is_none());

        let nvdec = DecoderDeviceNvdec {
            cuda_functions: CudaFunctions::default(),
            cu_ctx: CuContext(0x1234),
        };

        let other_dev = VlcDecoderDevice {
            device_type: VlcDecoderDeviceType::Other(7),
            opaque: Some(nvdec),
        };
        assert!(GetNVDECOpaqueDevice(Some(&other_dev)).is_none());

        let empty_nvdec_dev = VlcDecoderDevice {
            device_type: VLC_DECODER_DEVICE_NVDEC,
            opaque: None,
        };
        assert!(GetNVDECOpaqueDevice(Some(&empty_nvdec_dev)).is_none());

        let valid_dev = VlcDecoderDevice {
            device_type: VLC_DECODER_DEVICE_NVDEC,
            opaque: Some(nvdec),
        };
        let extracted = GetNVDECOpaqueDevice(Some(&valid_dev)).expect("expected NVDEC opaque");
        assert_eq!(extracted.cu_ctx, CuContext(0x1234));
    }

    #[test]
    fn cuda_check_err_handles_success_known_and_unknown_errors() {
        let funcs = CudaFunctions::default();
        let mut logger = BufferedNvdecLogger::new();

        assert_eq!(
            CudaCheckErr(Some(&mut logger), &funcs, CUDA_SUCCESS, "cuInit"),
            Ok(())
        );
        assert!(logger.errors.is_empty());

        let err = CudaCheckErr(
            Some(&mut logger),
            &funcs,
            CUDA_ERROR_INVALID_CONTEXT,
            "cuCtxPushCurrent",
        )
        .unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic(
                "cuCtxPushCurrent failed: invalid device context (CUDA_ERROR_INVALID_CONTEXT)"
                    .to_owned()
            )
        );
        assert_eq!(logger.errors.len(), 1);

        let unknown = CudaCheckErr(Some(&mut logger), &funcs, 12345, "cuStreamSynchronize")
            .unwrap_err();
        assert_eq!(
            unknown,
            VlcError::Generic(
                "cuStreamSynchronize failed: unknown error (CUDA_ERROR_UNKNOWN)".to_owned()
            )
        );
        assert_eq!(logger.errors.len(), 2);
    }

    #[test]
    fn nvdec_piccontext_from_picctx_downcasts_safely() {
        let mut pic_ctx = PicContextNvdec {
            ctx: PictureContextHeader {
                video_context_id: Some(42),
                codec: VlcFourcc::from_bytes(*b"NVD0"),
            },
            device_ptr: CuDevicePtr(0xDEAD_BEEF),
            buffer_pitch: 2048,
            buffer_height: 1088,
        };

        let dyn_ref: &dyn PictureContext = &pic_ctx;
        let recovered = NVDEC_PICCONTEXT_FROM_PICCTX(dyn_ref).expect("expected PicContextNvdec");
        assert_eq!(recovered.device_ptr, CuDevicePtr(0xDEAD_BEEF));
        assert_eq!(recovered.buffer_pitch, 2048);
        assert_eq!(recovered.buffer_height, 1088);
        assert_eq!(recovered.ctx.video_context_id, Some(42));

        let dyn_mut: &mut dyn PictureContext = &mut pic_ctx;
        let recovered_mut =
            nvdec_piccontext_from_picctx_mut(dyn_mut).expect("expected mutable PicContextNvdec");
        recovered_mut.buffer_pitch = 4096;
        assert_eq!(pic_ctx.buffer_pitch, 4096);

        let other = OtherPicContext {
            header: PictureContextHeader::default(),
        };
        assert!(NVDEC_PICCONTEXT_FROM_PICCTX(&other).is_none());
    }

    #[test]
    fn ffnv_log_helpers_route_to_err_and_debug() {
        let mut logger = BufferedNvdecLogger::new();
        ffnv_log_func(&mut logger, "decoder failure");
        ffnv_debug_log_func(&mut logger, "surface allocated");

        assert_eq!(logger.errors, vec!["decoder failure"]);
        assert_eq!(logger.debugs, vec!["surface allocated"]);
    }
}
