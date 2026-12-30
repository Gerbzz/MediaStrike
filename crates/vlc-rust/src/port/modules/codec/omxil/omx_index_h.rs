//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Index.h` (OpenMAX IL 1.1.2).
//!
//! Upstream provenance:
//! - Source path: `modules/codec/omxil/OMX_Index.h` in `videolan/vlc`
//! - VLC repository license: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Original Khronos Group header notice:
//!   Copyright (c) 2008 The Khronos Group Inc. (MIT/X11-style permission notice).
//!
//! Defines `OmxIndexType` (`OMX_INDEXTYPE`) and index-range helpers used by OpenMAX IL
//! `GetParameter` / `SetParameter` / `GetConfig` / `SetConfig` operations.

use std::fmt;

use crate::prelude::*;

/// Highest inclusive raw value reserved for vendor-specific OpenMAX IL indices.
///
/// Vendor-specific structures lie in `0x7F00_0000..=0x7FFF_FFFE`.
pub const OMX_INDEX_VENDOR_END: u32 = 0x7FFF_FFFE;

/// Functional domain / address space partition of an [`OmxIndexType`] value.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum OmxIndexDomain {
    Component,
    Port,
    Reserved,
    Audio,
    Image,
    Video,
    Common,
    Other,
    Time,
    KhronosExtensions,
    Vendor,
    Max,
}

/// OpenMAX IL 1.1.2 parameter and configuration index enumeration (`OMX_INDEXTYPE`).
///
/// Entries beginning with `Param` are used with `OMX_GetParameter` / `OMX_SetParameter`,
/// while entries beginning with `Config` (and `AutoPauseAfterCapture`) are used with
/// `OMX_GetConfig` / `OMX_SetConfig`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum OmxIndexType {
    /// Unused start marker for component indices (`0x0100_0000`).
    ComponentStartUnused = 0x0100_0000,
    /// Reference: `OMX_PRIORITYMGMTTYPE`.
    ParamPriorityMgmt,
    /// Reference: `OMX_PORT_PARAM_TYPE`.
    ParamAudioInit,
    /// Reference: `OMX_PORT_PARAM_TYPE`.
    ParamImageInit,
    /// Reference: `OMX_PORT_PARAM_TYPE`.
    ParamVideoInit,
    /// Reference: `OMX_PORT_PARAM_TYPE`.
    ParamOtherInit,
    /// Reference: `OMX_PARAM_U32TYPE`.
    ParamNumAvailableStreams,
    /// Reference: `OMX_PARAM_U32TYPE`.
    ParamActiveStream,
    /// Reference: `OMX_PARAM_SUSPENSIONPOLICYTYPE`.
    ParamSuspensionPolicy,
    /// Reference: `OMX_PARAM_SUSPENSIONTYPE`.
    ParamComponentSuspended,
    /// Reference: `OMX_CONFIG_BOOLEANTYPE`.
    ConfigCapturing,
    /// Reference: `OMX_CONFIG_CAPTUREMODETYPE`.
    ConfigCaptureMode,
    /// Reference: `OMX_CONFIG_BOOLEANTYPE`.
    AutoPauseAfterCapture,
    /// Reference: `OMX_PARAM_CONTENTURITYPE`.
    ParamContentUri,
    /// Reference: `OMX_PARAM_CONTENTPIPETYPE`.
    ParamCustomContentPipe,
    /// Reference: `OMX_RESOURCECONCEALMENTTYPE`.
    ParamDisableResourceConcealment,
    /// Reference: `OMX_CONFIG_METADATAITEMCOUNTTYPE`.
    ConfigMetadataItemCount,
    /// Reference: `OMX_CONFIG_CONTAINERNODECOUNTTYPE`.
    ConfigContainerNodeCount,
    /// Reference: `OMX_CONFIG_METADATAITEMTYPE`.
    ConfigMetadataItem,
    /// Reference: `OMX_CONFIG_CONTAINERNODEIDTYPE`.
    ConfigCounterNodeId,
    /// Reference: `OMX_PARAM_METADATAFILTERTYPE`.
    ParamMetadataFilterType,
    /// Reference: `OMX_PARAM_METADATAFILTERTYPE`.
    ParamMetadataKeyFilter,
    /// Reference: `OMX_PRIORITYMGMTTYPE`.
    ConfigPriorityMgmt,
    /// Reference: `OMX_PARAM_COMPONENTROLETYPE`.
    ParamStandardComponentRole,

    /// Unused start marker for port indices (`0x0200_0000`).
    PortStartUnused = 0x0200_0000,
    /// Reference: `OMX_PARAM_PORTDEFINITIONTYPE`.
    ParamPortDefinition,
    /// Reference: `OMX_PARAM_BUFFERSUPPLIERTYPE`.
    ParamCompBufferSupplier,

    /// Unused start marker for reserved indices (`0x0300_0000`).
    ReservedStartUnused = 0x0300_0000,

    // Audio parameters and configurations
    /// Unused start marker for audio indices (`0x0400_0000`).
    AudioStartUnused = 0x0400_0000,
    /// Reference: `OMX_AUDIO_PARAM_PORTFORMATTYPE`.
    ParamAudioPortFormat,
    /// Reference: `OMX_AUDIO_PARAM_PCMMODETYPE`.
    ParamAudioPcm,
    /// Reference: `OMX_AUDIO_PARAM_AACPROFILETYPE`.
    ParamAudioAac,
    /// Reference: `OMX_AUDIO_PARAM_RATYPE`.
    ParamAudioRa,
    /// Reference: `OMX_AUDIO_PARAM_MP3TYPE`.
    ParamAudioMp3,
    /// Reference: `OMX_AUDIO_PARAM_ADPCMTYPE`.
    ParamAudioAdpcm,
    /// Reference: `OMX_AUDIO_PARAM_G723TYPE`.
    ParamAudioG723,
    /// Reference: `OMX_AUDIO_PARAM_G729TYPE`.
    ParamAudioG729,
    /// Reference: `OMX_AUDIO_PARAM_AMRTYPE`.
    ParamAudioAmr,
    /// Reference: `OMX_AUDIO_PARAM_WMATYPE`.
    ParamAudioWma,
    /// Reference: `OMX_AUDIO_PARAM_SBCTYPE`.
    ParamAudioSbc,
    /// Reference: `OMX_AUDIO_PARAM_MIDITYPE`.
    ParamAudioMidi,
    /// Reference: `OMX_AUDIO_PARAM_GSMFRTYPE`.
    ParamAudioGsmFr,
    /// Reference: `OMX_AUDIO_PARAM_MIDILOADUSERSOUNDTYPE`.
    ParamAudioMidiLoadUserSound,
    /// Reference: `OMX_AUDIO_PARAM_G726TYPE`.
    ParamAudioG726,
    /// Reference: `OMX_AUDIO_PARAM_GSMEFRTYPE`.
    ParamAudioGsmEfr,
    /// Reference: `OMX_AUDIO_PARAM_GSMHRTYPE`.
    ParamAudioGsmHr,
    /// Reference: `OMX_AUDIO_PARAM_PDCFRTYPE`.
    ParamAudioPdcFr,
    /// Reference: `OMX_AUDIO_PARAM_PDCEFRTYPE`.
    ParamAudioPdcEfr,
    /// Reference: `OMX_AUDIO_PARAM_PDCHRTYPE`.
    ParamAudioPdcHr,
    /// Reference: `OMX_AUDIO_PARAM_TDMAFRTYPE`.
    ParamAudioTdmaFr,
    /// Reference: `OMX_AUDIO_PARAM_TDMAEFRTYPE`.
    ParamAudioTdmaEfr,
    /// Reference: `OMX_AUDIO_PARAM_QCELP8TYPE`.
    ParamAudioQcelp8,
    /// Reference: `OMX_AUDIO_PARAM_QCELP13TYPE`.
    ParamAudioQcelp13,
    /// Reference: `OMX_AUDIO_PARAM_EVRCTYPE`.
    ParamAudioEvrc,
    /// Reference: `OMX_AUDIO_PARAM_SMVTYPE`.
    ParamAudioSmv,
    /// Reference: `OMX_AUDIO_PARAM_VORBISTYPE`.
    ParamAudioVorbis,
    /// Reference: `OMX_AUDIO_CONFIG_MIDIIMMEDIATEEVENTTYPE`.
    ConfigAudioMidiImmediateEvent,
    /// Reference: `OMX_AUDIO_CONFIG_MIDICONTROLTYPE`.
    ConfigAudioMidiControl,
    /// Reference: `OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE`.
    ConfigAudioMidiSoundBankProgram,
    /// Reference: `OMX_AUDIO_CONFIG_MIDISTATUSTYPE`.
    ConfigAudioMidiStatus,
    /// Reference: `OMX_AUDIO_CONFIG_MIDIMETAEVENTTYPE`.
    ConfigAudioMidiMetaEvent,
    /// Reference: `OMX_AUDIO_CONFIG_MIDIMETAEVENTDATATYPE`.
    ConfigAudioMidiMetaEventData,
    /// Reference: `OMX_AUDIO_CONFIG_VOLUMETYPE`.
    ConfigAudioVolume,
    /// Reference: `OMX_AUDIO_CONFIG_BALANCETYPE`.
    ConfigAudioBalance,
    /// Reference: `OMX_AUDIO_CONFIG_CHANNELMUTETYPE`.
    ConfigAudioChannelMute,
    /// Reference: `OMX_AUDIO_CONFIG_MUTETYPE`.
    ConfigAudioMute,
    /// Reference: `OMX_AUDIO_CONFIG_LOUDNESSTYPE`.
    ConfigAudioLoudness,
    /// Reference: `OMX_AUDIO_CONFIG_ECHOCANCELATIONTYPE`.
    ConfigAudioEchoCancelation,
    /// Reference: `OMX_AUDIO_CONFIG_NOISEREDUCTIONTYPE`.
    ConfigAudioNoiseReduction,
    /// Reference: `OMX_AUDIO_CONFIG_BASSTYPE`.
    ConfigAudioBass,
    /// Reference: `OMX_AUDIO_CONFIG_TREBLETYPE`.
    ConfigAudioTreble,
    /// Reference: `OMX_AUDIO_CONFIG_STEREOWIDENINGTYPE`.
    ConfigAudioStereoWidening,
    /// Reference: `OMX_AUDIO_CONFIG_CHORUSTYPE`.
    ConfigAudioChorus,
    /// Reference: `OMX_AUDIO_CONFIG_EQUALIZERTYPE`.
    ConfigAudioEqualizer,
    /// Reference: `OMX_AUDIO_CONFIG_REVERBERATIONTYPE`.
    ConfigAudioReverberation,
    /// Reference: `OMX_AUDIO_CONFIG_CHANNELVOLUMETYPE`.
    ConfigAudioChannelVolume,

    // Image specific parameters and configurations
    /// Unused start marker for image indices (`0x0500_0000`).
    ImageStartUnused = 0x0500_0000,
    /// Reference: `OMX_IMAGE_PARAM_PORTFORMATTYPE`.
    ParamImagePortFormat,
    /// Reference: `OMX_IMAGE_PARAM_FLASHCONTROLTYPE`.
    ParamFlashControl,
    /// Reference: `OMX_IMAGE_CONFIG_FOCUSCONTROLTYPE`.
    ConfigFocusControl,
    /// Reference: `OMX_IMAGE_PARAM_QFACTORTYPE`.
    ParamQFactor,
    /// Reference: `OMX_IMAGE_PARAM_QUANTIZATIONTABLETYPE`.
    ParamQuantizationTable,
    /// Reference: `OMX_IMAGE_PARAM_HUFFMANTTABLETYPE`.
    ParamHuffmanTable,
    /// Reference: `OMX_IMAGE_PARAM_FLASHCONTROLTYPE`.
    ConfigFlashControl,

    // Video specific parameters and configurations
    /// Unused start marker for video indices (`0x0600_0000`).
    VideoStartUnused = 0x0600_0000,
    /// Reference: `OMX_VIDEO_PARAM_PORTFORMATTYPE`.
    ParamVideoPortFormat,
    /// Reference: `OMX_VIDEO_PARAM_QUANTIZATIONTYPE`.
    ParamVideoQuantization,
    /// Reference: `OMX_VIDEO_PARAM_VIDEOFASTUPDATETYPE`.
    ParamVideoFastUpdate,
    /// Reference: `OMX_VIDEO_PARAM_BITRATETYPE`.
    ParamVideoBitrate,
    /// Reference: `OMX_VIDEO_PARAM_MOTIONVECTORTYPE`.
    ParamVideoMotionVector,
    /// Reference: `OMX_VIDEO_PARAM_INTRAREFRESHTYPE`.
    ParamVideoIntraRefresh,
    /// Reference: `OMX_VIDEO_PARAM_ERRORCORRECTIONTYPE`.
    ParamVideoErrorCorrection,
    /// Reference: `OMX_VIDEO_PARAM_VBSMCTYPE`.
    ParamVideoVbsmc,
    /// Reference: `OMX_VIDEO_PARAM_MPEG2TYPE`.
    ParamVideoMpeg2,
    /// Reference: `OMX_VIDEO_PARAM_MPEG4TYPE`.
    ParamVideoMpeg4,
    /// Reference: `OMX_VIDEO_PARAM_WMVTYPE`.
    ParamVideoWmv,
    /// Reference: `OMX_VIDEO_PARAM_RVTYPE`.
    ParamVideoRv,
    /// Reference: `OMX_VIDEO_PARAM_AVCTYPE`.
    ParamVideoAvc,
    /// Reference: `OMX_VIDEO_PARAM_H263TYPE`.
    ParamVideoH263,
    /// Reference: `OMX_VIDEO_PARAM_PROFILELEVELTYPE`.
    ParamVideoProfileLevelQuerySupported,
    /// Reference: `OMX_VIDEO_PARAM_PROFILELEVELTYPE`.
    ParamVideoProfileLevelCurrent,
    /// Reference: `OMX_VIDEO_CONFIG_BITRATETYPE`.
    ConfigVideoBitrate,
    /// Reference: `OMX_CONFIG_FRAMERATETYPE`.
    ConfigVideoFramerate,
    /// Reference: `OMX_CONFIG_INTRAREFRESHVOPTYPE`.
    ConfigVideoIntraVopRefresh,
    /// Reference: `OMX_CONFIG_MACROBLOCKERRORMAPTYPE`.
    ConfigVideoIntraMbRefresh,
    /// Reference: `OMX_CONFIG_MBERRORREPORTINGTYPE`.
    ConfigVideoMbErrorReporting,
    /// Reference: `OMX_PARAM_MACROBLOCKSTYPE`.
    ParamVideoMacroblocksPerFrame,
    /// Reference: `OMX_CONFIG_MACROBLOCKERRORMAPTYPE`.
    ConfigVideoMacroBlockErrorMap,
    /// Reference: `OMX_VIDEO_PARAM_AVCSLICEFMO`.
    ParamVideoSliceFmo,
    /// Reference: `OMX_VIDEO_CONFIG_AVCINTRAPERIOD`.
    ConfigVideoAvcIntraPeriod,
    /// Reference: `OMX_VIDEO_CONFIG_NALSIZE`.
    ConfigVideoNalSize,

    // Image & Video common configurations
    /// Unused start marker for common indices (`0x0700_0000`).
    CommonStartUnused = 0x0700_0000,
    /// Reference: `OMX_PARAM_DEBLOCKINGTYPE`.
    ParamCommonDeblocking,
    /// Reference: `OMX_PARAM_SENSORMODETYPE`.
    ParamCommonSensorMode,
    /// Reference: `OMX_PARAM_INTERLEAVETYPE`.
    ParamCommonInterleave,
    /// Reference: `OMX_CONFIG_COLORCONVERSIONTYPE`.
    ConfigCommonColorFormatConversion,
    /// Reference: `OMX_CONFIG_SCALEFACTORTYPE`.
    ConfigCommonScale,
    /// Reference: `OMX_CONFIG_IMAGEFILTERTYPE`.
    ConfigCommonImageFilter,
    /// Reference: `OMX_CONFIG_COLORENHANCEMENTTYPE`.
    ConfigCommonColorEnhancement,
    /// Reference: `OMX_CONFIG_COLORKEYTYPE`.
    ConfigCommonColorKey,
    /// Reference: `OMX_CONFIG_COLORBLENDTYPE`.
    ConfigCommonColorBlend,
    /// Reference: `OMX_CONFIG_FRAMESTABTYPE`.
    ConfigCommonFrameStabilisation,
    /// Reference: `OMX_CONFIG_ROTATIONTYPE`.
    ConfigCommonRotate,
    /// Reference: `OMX_CONFIG_MIRRORTYPE`.
    ConfigCommonMirror,
    /// Reference: `OMX_CONFIG_POINTTYPE`.
    ConfigCommonOutputPosition,
    /// Reference: `OMX_CONFIG_RECTTYPE`.
    ConfigCommonInputCrop,
    /// Reference: `OMX_CONFIG_RECTTYPE`.
    ConfigCommonOutputCrop,
    /// Reference: `OMX_CONFIG_SCALEFACTORTYPE`.
    ConfigCommonDigitalZoom,
    /// Reference: `OMX_CONFIG_SCALEFACTORTYPE`.
    ConfigCommonOpticalZoom,
    /// Reference: `OMX_CONFIG_WHITEBALCONTROLTYPE`.
    ConfigCommonWhiteBalance,
    /// Reference: `OMX_CONFIG_EXPOSURECONTROLTYPE`.
    ConfigCommonExposure,
    /// Reference: `OMX_CONFIG_CONTRASTTYPE`.
    ConfigCommonContrast,
    /// Reference: `OMX_CONFIG_BRIGHTNESSTYPE`.
    ConfigCommonBrightness,
    /// Reference: `OMX_CONFIG_BACKLIGHTTYPE`.
    ConfigCommonBacklight,
    /// Reference: `OMX_CONFIG_GAMMATYPE`.
    ConfigCommonGamma,
    /// Reference: `OMX_CONFIG_SATURATIONTYPE`.
    ConfigCommonSaturation,
    /// Reference: `OMX_CONFIG_LIGHTNESSTYPE`.
    ConfigCommonLightness,
    /// Reference: `OMX_CONFIG_RECTTYPE`.
    ConfigCommonExclusionRect,
    /// Reference: `OMX_CONFIG_DITHERTYPE`.
    ConfigCommonDithering,
    /// Reference: `OMX_CONFIG_PLANEBLENDTYPE`.
    ConfigCommonPlaneBlend,
    /// Reference: `OMX_CONFIG_EXPOSUREVALUETYPE`.
    ConfigCommonExposureValue,
    /// Reference: `OMX_FRAMESIZETYPE`.
    ConfigCommonOutputSize,
    /// Reference: `OMX_OTHER_EXTRADATATYPE`.
    ParamCommonExtraQuantData,
    /// Reference: `OMX_CONFIG_FOCUSREGIONTYPE`.
    ConfigCommonFocusRegion,
    /// Reference: `OMX_PARAM_FOCUSSTATUSTYPE`.
    ConfigCommonFocusStatus,
    /// Reference: `OMX_CONFIG_TRANSITIONEFFECTTYPE`.
    ConfigCommonTransitionEffect,

    // Reserved Configuration range
    /// Unused start marker for other indices (`0x0800_0000`).
    OtherStartUnused = 0x0800_0000,
    /// Reference: `OMX_OTHER_PARAM_PORTFORMATTYPE`.
    ParamOtherPortFormat,
    /// Reference: `OMX_OTHER_CONFIG_POWERTYPE`.
    ConfigOtherPower,
    /// Reference: `OMX_OTHER_CONFIG_STATSTYPE`.
    ConfigOtherStats,

    // Reserved Time range
    /// Unused start marker for time indices (`0x0900_0000`).
    TimeStartUnused = 0x0900_0000,
    /// Reference: `OMX_TIME_CONFIG_SCALETYPE`.
    ConfigTimeScale,
    /// Reference: `OMX_TIME_CONFIG_CLOCKSTATETYPE`.
    ConfigTimeClockState,
    /// Reference: `OMX_TIME_CONFIG_ACTIVEREFCLOCKTYPE`.
    ConfigTimeActiveRefClock,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE` (read only).
    ConfigTimeCurrentMediaTime,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE` (read only).
    ConfigTimeCurrentWallTime,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE` (write only).
    ConfigTimeCurrentAudioReference,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE` (write only).
    ConfigTimeCurrentVideoReference,
    /// Reference: `OMX_TIME_CONFIG_MEDIATIMEREQUESTTYPE` (write only).
    ConfigTimeMediaTimeRequest,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE` (write only).
    ConfigTimeClientStartTime,
    /// Reference: `OMX_TIME_CONFIG_TIMESTAMPTYPE`.
    ConfigTimePosition,
    /// Reference: `OMX_TIME_CONFIG_SEEKMODETYPE`.
    ConfigTimeSeekMode,

    /// Reserved region for introducing Khronos Standard Extensions (`0x6F00_0000`).
    KhronosExtensions = 0x6F00_0000,
    /// Vendor specific start marker (`0x7F00_0000`).
    ///
    /// Vendor-specific structures lie in `0x7F00_0000..=0x7FFF_FFFE`.
    VendorStartUnused = 0x7F00_0000,

    /// Maximum sentinel value (`0x7FFF_FFFF`).
    Max = 0x7FFF_FFFF,
}

/// C-compatible type alias matching `OMX_INDEXTYPE` in `OMX_Index.h`.
#[allow(non_camel_case_types)]
pub type OMX_INDEXTYPE = OmxIndexType;

// Exact C enum constant aliases matching `OMX_Index.h`.
#[allow(non_upper_case_globals)]
pub const OMX_IndexComponentStartUnused: OmxIndexType = OmxIndexType::ComponentStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamPriorityMgmt: OmxIndexType = OmxIndexType::ParamPriorityMgmt;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioInit: OmxIndexType = OmxIndexType::ParamAudioInit;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamImageInit: OmxIndexType = OmxIndexType::ParamImageInit;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoInit: OmxIndexType = OmxIndexType::ParamVideoInit;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamOtherInit: OmxIndexType = OmxIndexType::ParamOtherInit;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamNumAvailableStreams: OmxIndexType = OmxIndexType::ParamNumAvailableStreams;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamActiveStream: OmxIndexType = OmxIndexType::ParamActiveStream;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamSuspensionPolicy: OmxIndexType = OmxIndexType::ParamSuspensionPolicy;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamComponentSuspended: OmxIndexType = OmxIndexType::ParamComponentSuspended;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCapturing: OmxIndexType = OmxIndexType::ConfigCapturing;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCaptureMode: OmxIndexType = OmxIndexType::ConfigCaptureMode;
#[allow(non_upper_case_globals)]
pub const OMX_IndexAutoPauseAfterCapture: OmxIndexType = OmxIndexType::AutoPauseAfterCapture;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamContentURI: OmxIndexType = OmxIndexType::ParamContentUri;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCustomContentPipe: OmxIndexType = OmxIndexType::ParamCustomContentPipe;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamDisableResourceConcealment: OmxIndexType =
    OmxIndexType::ParamDisableResourceConcealment;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigMetadataItemCount: OmxIndexType = OmxIndexType::ConfigMetadataItemCount;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigContainerNodeCount: OmxIndexType = OmxIndexType::ConfigContainerNodeCount;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigMetadataItem: OmxIndexType = OmxIndexType::ConfigMetadataItem;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCounterNodeID: OmxIndexType = OmxIndexType::ConfigCounterNodeId;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamMetadataFilterType: OmxIndexType = OmxIndexType::ParamMetadataFilterType;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamMetadataKeyFilter: OmxIndexType = OmxIndexType::ParamMetadataKeyFilter;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigPriorityMgmt: OmxIndexType = OmxIndexType::ConfigPriorityMgmt;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamStandardComponentRole: OmxIndexType =
    OmxIndexType::ParamStandardComponentRole;

#[allow(non_upper_case_globals)]
pub const OMX_IndexPortStartUnused: OmxIndexType = OmxIndexType::PortStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamPortDefinition: OmxIndexType = OmxIndexType::ParamPortDefinition;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCompBufferSupplier: OmxIndexType = OmxIndexType::ParamCompBufferSupplier;
#[allow(non_upper_case_globals)]
pub const OMX_IndexReservedStartUnused: OmxIndexType = OmxIndexType::ReservedStartUnused;

#[allow(non_upper_case_globals)]
pub const OMX_IndexAudioStartUnused: OmxIndexType = OmxIndexType::AudioStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioPortFormat: OmxIndexType = OmxIndexType::ParamAudioPortFormat;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioPcm: OmxIndexType = OmxIndexType::ParamAudioPcm;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioAac: OmxIndexType = OmxIndexType::ParamAudioAac;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioRa: OmxIndexType = OmxIndexType::ParamAudioRa;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioMp3: OmxIndexType = OmxIndexType::ParamAudioMp3;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioAdpcm: OmxIndexType = OmxIndexType::ParamAudioAdpcm;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioG723: OmxIndexType = OmxIndexType::ParamAudioG723;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioG729: OmxIndexType = OmxIndexType::ParamAudioG729;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioAmr: OmxIndexType = OmxIndexType::ParamAudioAmr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioWma: OmxIndexType = OmxIndexType::ParamAudioWma;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioSbc: OmxIndexType = OmxIndexType::ParamAudioSbc;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioMidi: OmxIndexType = OmxIndexType::ParamAudioMidi;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioGsm_FR: OmxIndexType = OmxIndexType::ParamAudioGsmFr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioMidiLoadUserSound: OmxIndexType =
    OmxIndexType::ParamAudioMidiLoadUserSound;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioG726: OmxIndexType = OmxIndexType::ParamAudioG726;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioGsm_EFR: OmxIndexType = OmxIndexType::ParamAudioGsmEfr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioGsm_HR: OmxIndexType = OmxIndexType::ParamAudioGsmHr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioPdc_FR: OmxIndexType = OmxIndexType::ParamAudioPdcFr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioPdc_EFR: OmxIndexType = OmxIndexType::ParamAudioPdcEfr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioPdc_HR: OmxIndexType = OmxIndexType::ParamAudioPdcHr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioTdma_FR: OmxIndexType = OmxIndexType::ParamAudioTdmaFr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioTdma_EFR: OmxIndexType = OmxIndexType::ParamAudioTdmaEfr;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioQcelp8: OmxIndexType = OmxIndexType::ParamAudioQcelp8;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioQcelp13: OmxIndexType = OmxIndexType::ParamAudioQcelp13;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioEvrc: OmxIndexType = OmxIndexType::ParamAudioEvrc;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioSmv: OmxIndexType = OmxIndexType::ParamAudioSmv;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamAudioVorbis: OmxIndexType = OmxIndexType::ParamAudioVorbis;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiImmediateEvent: OmxIndexType =
    OmxIndexType::ConfigAudioMidiImmediateEvent;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiControl: OmxIndexType = OmxIndexType::ConfigAudioMidiControl;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiSoundBankProgram: OmxIndexType =
    OmxIndexType::ConfigAudioMidiSoundBankProgram;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiStatus: OmxIndexType = OmxIndexType::ConfigAudioMidiStatus;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiMetaEvent: OmxIndexType = OmxIndexType::ConfigAudioMidiMetaEvent;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMidiMetaEventData: OmxIndexType =
    OmxIndexType::ConfigAudioMidiMetaEventData;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioVolume: OmxIndexType = OmxIndexType::ConfigAudioVolume;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioBalance: OmxIndexType = OmxIndexType::ConfigAudioBalance;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioChannelMute: OmxIndexType = OmxIndexType::ConfigAudioChannelMute;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioMute: OmxIndexType = OmxIndexType::ConfigAudioMute;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioLoudness: OmxIndexType = OmxIndexType::ConfigAudioLoudness;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioEchoCancelation: OmxIndexType =
    OmxIndexType::ConfigAudioEchoCancelation;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioNoiseReduction: OmxIndexType =
    OmxIndexType::ConfigAudioNoiseReduction;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioBass: OmxIndexType = OmxIndexType::ConfigAudioBass;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioTreble: OmxIndexType = OmxIndexType::ConfigAudioTreble;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioStereoWidening: OmxIndexType =
    OmxIndexType::ConfigAudioStereoWidening;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioChorus: OmxIndexType = OmxIndexType::ConfigAudioChorus;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioEqualizer: OmxIndexType = OmxIndexType::ConfigAudioEqualizer;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioReverberation: OmxIndexType = OmxIndexType::ConfigAudioReverberation;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigAudioChannelVolume: OmxIndexType = OmxIndexType::ConfigAudioChannelVolume;

#[allow(non_upper_case_globals)]
pub const OMX_IndexImageStartUnused: OmxIndexType = OmxIndexType::ImageStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamImagePortFormat: OmxIndexType = OmxIndexType::ParamImagePortFormat;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamFlashControl: OmxIndexType = OmxIndexType::ParamFlashControl;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigFocusControl: OmxIndexType = OmxIndexType::ConfigFocusControl;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamQFactor: OmxIndexType = OmxIndexType::ParamQFactor;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamQuantizationTable: OmxIndexType = OmxIndexType::ParamQuantizationTable;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamHuffmanTable: OmxIndexType = OmxIndexType::ParamHuffmanTable;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigFlashControl: OmxIndexType = OmxIndexType::ConfigFlashControl;

#[allow(non_upper_case_globals)]
pub const OMX_IndexVideoStartUnused: OmxIndexType = OmxIndexType::VideoStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoPortFormat: OmxIndexType = OmxIndexType::ParamVideoPortFormat;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoQuantization: OmxIndexType = OmxIndexType::ParamVideoQuantization;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoFastUpdate: OmxIndexType = OmxIndexType::ParamVideoFastUpdate;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoBitrate: OmxIndexType = OmxIndexType::ParamVideoBitrate;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoMotionVector: OmxIndexType = OmxIndexType::ParamVideoMotionVector;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoIntraRefresh: OmxIndexType = OmxIndexType::ParamVideoIntraRefresh;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoErrorCorrection: OmxIndexType =
    OmxIndexType::ParamVideoErrorCorrection;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoVBSMC: OmxIndexType = OmxIndexType::ParamVideoVbsmc;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoMpeg2: OmxIndexType = OmxIndexType::ParamVideoMpeg2;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoMpeg4: OmxIndexType = OmxIndexType::ParamVideoMpeg4;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoWmv: OmxIndexType = OmxIndexType::ParamVideoWmv;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoRv: OmxIndexType = OmxIndexType::ParamVideoRv;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoAvc: OmxIndexType = OmxIndexType::ParamVideoAvc;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoH263: OmxIndexType = OmxIndexType::ParamVideoH263;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoProfileLevelQuerySupported: OmxIndexType =
    OmxIndexType::ParamVideoProfileLevelQuerySupported;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoProfileLevelCurrent: OmxIndexType =
    OmxIndexType::ParamVideoProfileLevelCurrent;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoBitrate: OmxIndexType = OmxIndexType::ConfigVideoBitrate;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoFramerate: OmxIndexType = OmxIndexType::ConfigVideoFramerate;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoIntraVOPRefresh: OmxIndexType =
    OmxIndexType::ConfigVideoIntraVopRefresh;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoIntraMBRefresh: OmxIndexType =
    OmxIndexType::ConfigVideoIntraMbRefresh;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoMBErrorReporting: OmxIndexType =
    OmxIndexType::ConfigVideoMbErrorReporting;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoMacroblocksPerFrame: OmxIndexType =
    OmxIndexType::ParamVideoMacroblocksPerFrame;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoMacroBlockErrorMap: OmxIndexType =
    OmxIndexType::ConfigVideoMacroBlockErrorMap;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamVideoSliceFMO: OmxIndexType = OmxIndexType::ParamVideoSliceFmo;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoAVCIntraPeriod: OmxIndexType =
    OmxIndexType::ConfigVideoAvcIntraPeriod;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigVideoNalSize: OmxIndexType = OmxIndexType::ConfigVideoNalSize;

#[allow(non_upper_case_globals)]
pub const OMX_IndexCommonStartUnused: OmxIndexType = OmxIndexType::CommonStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCommonDeblocking: OmxIndexType = OmxIndexType::ParamCommonDeblocking;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCommonSensorMode: OmxIndexType = OmxIndexType::ParamCommonSensorMode;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCommonInterleave: OmxIndexType = OmxIndexType::ParamCommonInterleave;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonColorFormatConversion: OmxIndexType =
    OmxIndexType::ConfigCommonColorFormatConversion;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonScale: OmxIndexType = OmxIndexType::ConfigCommonScale;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonImageFilter: OmxIndexType = OmxIndexType::ConfigCommonImageFilter;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonColorEnhancement: OmxIndexType =
    OmxIndexType::ConfigCommonColorEnhancement;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonColorKey: OmxIndexType = OmxIndexType::ConfigCommonColorKey;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonColorBlend: OmxIndexType = OmxIndexType::ConfigCommonColorBlend;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonFrameStabilisation: OmxIndexType =
    OmxIndexType::ConfigCommonFrameStabilisation;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonRotate: OmxIndexType = OmxIndexType::ConfigCommonRotate;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonMirror: OmxIndexType = OmxIndexType::ConfigCommonMirror;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonOutputPosition: OmxIndexType =
    OmxIndexType::ConfigCommonOutputPosition;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonInputCrop: OmxIndexType = OmxIndexType::ConfigCommonInputCrop;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonOutputCrop: OmxIndexType = OmxIndexType::ConfigCommonOutputCrop;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonDigitalZoom: OmxIndexType = OmxIndexType::ConfigCommonDigitalZoom;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonOpticalZoom: OmxIndexType = OmxIndexType::ConfigCommonOpticalZoom;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonWhiteBalance: OmxIndexType = OmxIndexType::ConfigCommonWhiteBalance;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonExposure: OmxIndexType = OmxIndexType::ConfigCommonExposure;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonContrast: OmxIndexType = OmxIndexType::ConfigCommonContrast;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonBrightness: OmxIndexType = OmxIndexType::ConfigCommonBrightness;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonBacklight: OmxIndexType = OmxIndexType::ConfigCommonBacklight;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonGamma: OmxIndexType = OmxIndexType::ConfigCommonGamma;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonSaturation: OmxIndexType = OmxIndexType::ConfigCommonSaturation;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonLightness: OmxIndexType = OmxIndexType::ConfigCommonLightness;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonExclusionRect: OmxIndexType =
    OmxIndexType::ConfigCommonExclusionRect;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonDithering: OmxIndexType = OmxIndexType::ConfigCommonDithering;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonPlaneBlend: OmxIndexType = OmxIndexType::ConfigCommonPlaneBlend;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonExposureValue: OmxIndexType =
    OmxIndexType::ConfigCommonExposureValue;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonOutputSize: OmxIndexType = OmxIndexType::ConfigCommonOutputSize;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamCommonExtraQuantData: OmxIndexType =
    OmxIndexType::ParamCommonExtraQuantData;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonFocusRegion: OmxIndexType = OmxIndexType::ConfigCommonFocusRegion;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonFocusStatus: OmxIndexType = OmxIndexType::ConfigCommonFocusStatus;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigCommonTransitionEffect: OmxIndexType =
    OmxIndexType::ConfigCommonTransitionEffect;

#[allow(non_upper_case_globals)]
pub const OMX_IndexOtherStartUnused: OmxIndexType = OmxIndexType::OtherStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexParamOtherPortFormat: OmxIndexType = OmxIndexType::ParamOtherPortFormat;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigOtherPower: OmxIndexType = OmxIndexType::ConfigOtherPower;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigOtherStats: OmxIndexType = OmxIndexType::ConfigOtherStats;

#[allow(non_upper_case_globals)]
pub const OMX_IndexTimeStartUnused: OmxIndexType = OmxIndexType::TimeStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeScale: OmxIndexType = OmxIndexType::ConfigTimeScale;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeClockState: OmxIndexType = OmxIndexType::ConfigTimeClockState;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeActiveRefClock: OmxIndexType = OmxIndexType::ConfigTimeActiveRefClock;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeCurrentMediaTime: OmxIndexType =
    OmxIndexType::ConfigTimeCurrentMediaTime;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeCurrentWallTime: OmxIndexType =
    OmxIndexType::ConfigTimeCurrentWallTime;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeCurrentAudioReference: OmxIndexType =
    OmxIndexType::ConfigTimeCurrentAudioReference;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeCurrentVideoReference: OmxIndexType =
    OmxIndexType::ConfigTimeCurrentVideoReference;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeMediaTimeRequest: OmxIndexType =
    OmxIndexType::ConfigTimeMediaTimeRequest;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeClientStartTime: OmxIndexType =
    OmxIndexType::ConfigTimeClientStartTime;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimePosition: OmxIndexType = OmxIndexType::ConfigTimePosition;
#[allow(non_upper_case_globals)]
pub const OMX_IndexConfigTimeSeekMode: OmxIndexType = OmxIndexType::ConfigTimeSeekMode;

#[allow(non_upper_case_globals)]
pub const OMX_IndexKhronosExtensions: OmxIndexType = OmxIndexType::KhronosExtensions;
#[allow(non_upper_case_globals)]
pub const OMX_IndexVendorStartUnused: OmxIndexType = OmxIndexType::VendorStartUnused;
#[allow(non_upper_case_globals)]
pub const OMX_IndexMax: OmxIndexType = OmxIndexType::Max;

impl OmxIndexType {
    /// Returns the raw 32-bit OpenMAX IL discriminant value.
    #[inline]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Converts a raw 32-bit OpenMAX IL index into a known [`OmxIndexType`] variant.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0x0100_0000 => Some(Self::ComponentStartUnused),
            0x0100_0001 => Some(Self::ParamPriorityMgmt),
            0x0100_0002 => Some(Self::ParamAudioInit),
            0x0100_0003 => Some(Self::ParamImageInit),
            0x0100_0004 => Some(Self::ParamVideoInit),
            0x0100_0005 => Some(Self::ParamOtherInit),
            0x0100_0006 => Some(Self::ParamNumAvailableStreams),
            0x0100_0007 => Some(Self::ParamActiveStream),
            0x0100_0008 => Some(Self::ParamSuspensionPolicy),
            0x0100_0009 => Some(Self::ParamComponentSuspended),
            0x0100_000A => Some(Self::ConfigCapturing),
            0x0100_000B => Some(Self::ConfigCaptureMode),
            0x0100_000C => Some(Self::AutoPauseAfterCapture),
            0x0100_000D => Some(Self::ParamContentUri),
            0x0100_000E => Some(Self::ParamCustomContentPipe),
            0x0100_000F => Some(Self::ParamDisableResourceConcealment),
            0x0100_0010 => Some(Self::ConfigMetadataItemCount),
            0x0100_0011 => Some(Self::ConfigContainerNodeCount),
            0x0100_0012 => Some(Self::ConfigMetadataItem),
            0x0100_0013 => Some(Self::ConfigCounterNodeId),
            0x0100_0014 => Some(Self::ParamMetadataFilterType),
            0x0100_0015 => Some(Self::ParamMetadataKeyFilter),
            0x0100_0016 => Some(Self::ConfigPriorityMgmt),
            0x0100_0017 => Some(Self::ParamStandardComponentRole),

            0x0200_0000 => Some(Self::PortStartUnused),
            0x0200_0001 => Some(Self::ParamPortDefinition),
            0x0200_0002 => Some(Self::ParamCompBufferSupplier),
            0x0300_0000 => Some(Self::ReservedStartUnused),

            0x0400_0000 => Some(Self::AudioStartUnused),
            0x0400_0001 => Some(Self::ParamAudioPortFormat),
            0x0400_0002 => Some(Self::ParamAudioPcm),
            0x0400_0003 => Some(Self::ParamAudioAac),
            0x0400_0004 => Some(Self::ParamAudioRa),
            0x0400_0005 => Some(Self::ParamAudioMp3),
            0x0400_0006 => Some(Self::ParamAudioAdpcm),
            0x0400_0007 => Some(Self::ParamAudioG723),
            0x0400_0008 => Some(Self::ParamAudioG729),
            0x0400_0009 => Some(Self::ParamAudioAmr),
            0x0400_000A => Some(Self::ParamAudioWma),
            0x0400_000B => Some(Self::ParamAudioSbc),
            0x0400_000C => Some(Self::ParamAudioMidi),
            0x0400_000D => Some(Self::ParamAudioGsmFr),
            0x0400_000E => Some(Self::ParamAudioMidiLoadUserSound),
            0x0400_000F => Some(Self::ParamAudioG726),
            0x0400_0010 => Some(Self::ParamAudioGsmEfr),
            0x0400_0011 => Some(Self::ParamAudioGsmHr),
            0x0400_0012 => Some(Self::ParamAudioPdcFr),
            0x0400_0013 => Some(Self::ParamAudioPdcEfr),
            0x0400_0014 => Some(Self::ParamAudioPdcHr),
            0x0400_0015 => Some(Self::ParamAudioTdmaFr),
            0x0400_0016 => Some(Self::ParamAudioTdmaEfr),
            0x0400_0017 => Some(Self::ParamAudioQcelp8),
            0x0400_0018 => Some(Self::ParamAudioQcelp13),
            0x0400_0019 => Some(Self::ParamAudioEvrc),
            0x0400_001A => Some(Self::ParamAudioSmv),
            0x0400_001B => Some(Self::ParamAudioVorbis),
            0x0400_001C => Some(Self::ConfigAudioMidiImmediateEvent),
            0x0400_001D => Some(Self::ConfigAudioMidiControl),
            0x0400_001E => Some(Self::ConfigAudioMidiSoundBankProgram),
            0x0400_001F => Some(Self::ConfigAudioMidiStatus),
            0x0400_0020 => Some(Self::ConfigAudioMidiMetaEvent),
            0x0400_0021 => Some(Self::ConfigAudioMidiMetaEventData),
            0x0400_0022 => Some(Self::ConfigAudioVolume),
            0x0400_0023 => Some(Self::ConfigAudioBalance),
            0x0400_0024 => Some(Self::ConfigAudioChannelMute),
            0x0400_0025 => Some(Self::ConfigAudioMute),
            0x0400_0026 => Some(Self::ConfigAudioLoudness),
            0x0400_0027 => Some(Self::ConfigAudioEchoCancelation),
            0x0400_0028 => Some(Self::ConfigAudioNoiseReduction),
            0x0400_0029 => Some(Self::ConfigAudioBass),
            0x0400_002A => Some(Self::ConfigAudioTreble),
            0x0400_002B => Some(Self::ConfigAudioStereoWidening),
            0x0400_002C => Some(Self::ConfigAudioChorus),
            0x0400_002D => Some(Self::ConfigAudioEqualizer),
            0x0400_002E => Some(Self::ConfigAudioReverberation),
            0x0400_002F => Some(Self::ConfigAudioChannelVolume),

            0x0500_0000 => Some(Self::ImageStartUnused),
            0x0500_0001 => Some(Self::ParamImagePortFormat),
            0x0500_0002 => Some(Self::ParamFlashControl),
            0x0500_0003 => Some(Self::ConfigFocusControl),
            0x0500_0004 => Some(Self::ParamQFactor),
            0x0500_0005 => Some(Self::ParamQuantizationTable),
            0x0500_0006 => Some(Self::ParamHuffmanTable),
            0x0500_0007 => Some(Self::ConfigFlashControl),

            0x0600_0000 => Some(Self::VideoStartUnused),
            0x0600_0001 => Some(Self::ParamVideoPortFormat),
            0x0600_0002 => Some(Self::ParamVideoQuantization),
            0x0600_0003 => Some(Self::ParamVideoFastUpdate),
            0x0600_0004 => Some(Self::ParamVideoBitrate),
            0x0600_0005 => Some(Self::ParamVideoMotionVector),
            0x0600_0006 => Some(Self::ParamVideoIntraRefresh),
            0x0600_0007 => Some(Self::ParamVideoErrorCorrection),
            0x0600_0008 => Some(Self::ParamVideoVbsmc),
            0x0600_0009 => Some(Self::ParamVideoMpeg2),
            0x0600_000A => Some(Self::ParamVideoMpeg4),
            0x0600_000B => Some(Self::ParamVideoWmv),
            0x0600_000C => Some(Self::ParamVideoRv),
            0x0600_000D => Some(Self::ParamVideoAvc),
            0x0600_000E => Some(Self::ParamVideoH263),
            0x0600_000F => Some(Self::ParamVideoProfileLevelQuerySupported),
            0x0600_0010 => Some(Self::ParamVideoProfileLevelCurrent),
            0x0600_0011 => Some(Self::ConfigVideoBitrate),
            0x0600_0012 => Some(Self::ConfigVideoFramerate),
            0x0600_0013 => Some(Self::ConfigVideoIntraVopRefresh),
            0x0600_0014 => Some(Self::ConfigVideoIntraMbRefresh),
            0x0600_0015 => Some(Self::ConfigVideoMbErrorReporting),
            0x0600_0016 => Some(Self::ParamVideoMacroblocksPerFrame),
            0x0600_0017 => Some(Self::ConfigVideoMacroBlockErrorMap),
            0x0600_0018 => Some(Self::ParamVideoSliceFmo),
            0x0600_0019 => Some(Self::ConfigVideoAvcIntraPeriod),
            0x0600_001A => Some(Self::ConfigVideoNalSize),

            0x0700_0000 => Some(Self::CommonStartUnused),
            0x0700_0001 => Some(Self::ParamCommonDeblocking),
            0x0700_0002 => Some(Self::ParamCommonSensorMode),
            0x0700_0003 => Some(Self::ParamCommonInterleave),
            0x0700_0004 => Some(Self::ConfigCommonColorFormatConversion),
            0x0700_0005 => Some(Self::ConfigCommonScale),
            0x0700_0006 => Some(Self::ConfigCommonImageFilter),
            0x0700_0007 => Some(Self::ConfigCommonColorEnhancement),
            0x0700_0008 => Some(Self::ConfigCommonColorKey),
            0x0700_0009 => Some(Self::ConfigCommonColorBlend),
            0x0700_000A => Some(Self::ConfigCommonFrameStabilisation),
            0x0700_000B => Some(Self::ConfigCommonRotate),
            0x0700_000C => Some(Self::ConfigCommonMirror),
            0x0700_000D => Some(Self::ConfigCommonOutputPosition),
            0x0700_000E => Some(Self::ConfigCommonInputCrop),
            0x0700_000F => Some(Self::ConfigCommonOutputCrop),
            0x0700_0010 => Some(Self::ConfigCommonDigitalZoom),
            0x0700_0011 => Some(Self::ConfigCommonOpticalZoom),
            0x0700_0012 => Some(Self::ConfigCommonWhiteBalance),
            0x0700_0013 => Some(Self::ConfigCommonExposure),
            0x0700_0014 => Some(Self::ConfigCommonContrast),
            0x0700_0015 => Some(Self::ConfigCommonBrightness),
            0x0700_0016 => Some(Self::ConfigCommonBacklight),
            0x0700_0017 => Some(Self::ConfigCommonGamma),
            0x0700_0018 => Some(Self::ConfigCommonSaturation),
            0x0700_0019 => Some(Self::ConfigCommonLightness),
            0x0700_001A => Some(Self::ConfigCommonExclusionRect),
            0x0700_001B => Some(Self::ConfigCommonDithering),
            0x0700_001C => Some(Self::ConfigCommonPlaneBlend),
            0x0700_001D => Some(Self::ConfigCommonExposureValue),
            0x0700_001E => Some(Self::ConfigCommonOutputSize),
            0x0700_001F => Some(Self::ParamCommonExtraQuantData),
            0x0700_0020 => Some(Self::ConfigCommonFocusRegion),
            0x0700_0021 => Some(Self::ConfigCommonFocusStatus),
            0x0700_0022 => Some(Self::ConfigCommonTransitionEffect),

            0x0800_0000 => Some(Self::OtherStartUnused),
            0x0800_0001 => Some(Self::ParamOtherPortFormat),
            0x0800_0002 => Some(Self::ConfigOtherPower),
            0x0800_0003 => Some(Self::ConfigOtherStats),

            0x0900_0000 => Some(Self::TimeStartUnused),
            0x0900_0001 => Some(Self::ConfigTimeScale),
            0x0900_0002 => Some(Self::ConfigTimeClockState),
            0x0900_0003 => Some(Self::ConfigTimeActiveRefClock),
            0x0900_0004 => Some(Self::ConfigTimeCurrentMediaTime),
            0x0900_0005 => Some(Self::ConfigTimeCurrentWallTime),
            0x0900_0006 => Some(Self::ConfigTimeCurrentAudioReference),
            0x0900_0007 => Some(Self::ConfigTimeCurrentVideoReference),
            0x0900_0008 => Some(Self::ConfigTimeMediaTimeRequest),
            0x0900_0009 => Some(Self::ConfigTimeClientStartTime),
            0x0900_000A => Some(Self::ConfigTimePosition),
            0x0900_000B => Some(Self::ConfigTimeSeekMode),

            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the canonical OpenMAX IL C enumerator name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ComponentStartUnused => "OMX_IndexComponentStartUnused",
            Self::ParamPriorityMgmt => "OMX_IndexParamPriorityMgmt",
            Self::ParamAudioInit => "OMX_IndexParamAudioInit",
            Self::ParamImageInit => "OMX_IndexParamImageInit",
            Self::ParamVideoInit => "OMX_IndexParamVideoInit",
            Self::ParamOtherInit => "OMX_IndexParamOtherInit",
            Self::ParamNumAvailableStreams => "OMX_IndexParamNumAvailableStreams",
            Self::ParamActiveStream => "OMX_IndexParamActiveStream",
            Self::ParamSuspensionPolicy => "OMX_IndexParamSuspensionPolicy",
            Self::ParamComponentSuspended => "OMX_IndexParamComponentSuspended",
            Self::ConfigCapturing => "OMX_IndexConfigCapturing",
            Self::ConfigCaptureMode => "OMX_IndexConfigCaptureMode",
            Self::AutoPauseAfterCapture => "OMX_IndexAutoPauseAfterCapture",
            Self::ParamContentUri => "OMX_IndexParamContentURI",
            Self::ParamCustomContentPipe => "OMX_IndexParamCustomContentPipe",
            Self::ParamDisableResourceConcealment => "OMX_IndexParamDisableResourceConcealment",
            Self::ConfigMetadataItemCount => "OMX_IndexConfigMetadataItemCount",
            Self::ConfigContainerNodeCount => "OMX_IndexConfigContainerNodeCount",
            Self::ConfigMetadataItem => "OMX_IndexConfigMetadataItem",
            Self::ConfigCounterNodeId => "OMX_IndexConfigCounterNodeID",
            Self::ParamMetadataFilterType => "OMX_IndexParamMetadataFilterType",
            Self::ParamMetadataKeyFilter => "OMX_IndexParamMetadataKeyFilter",
            Self::ConfigPriorityMgmt => "OMX_IndexConfigPriorityMgmt",
            Self::ParamStandardComponentRole => "OMX_IndexParamStandardComponentRole",

            Self::PortStartUnused => "OMX_IndexPortStartUnused",
            Self::ParamPortDefinition => "OMX_IndexParamPortDefinition",
            Self::ParamCompBufferSupplier => "OMX_IndexParamCompBufferSupplier",
            Self::ReservedStartUnused => "OMX_IndexReservedStartUnused",

            Self::AudioStartUnused => "OMX_IndexAudioStartUnused",
            Self::ParamAudioPortFormat => "OMX_IndexParamAudioPortFormat",
            Self::ParamAudioPcm => "OMX_IndexParamAudioPcm",
            Self::ParamAudioAac => "OMX_IndexParamAudioAac",
            Self::ParamAudioRa => "OMX_IndexParamAudioRa",
            Self::ParamAudioMp3 => "OMX_IndexParamAudioMp3",
            Self::ParamAudioAdpcm => "OMX_IndexParamAudioAdpcm",
            Self::ParamAudioG723 => "OMX_IndexParamAudioG723",
            Self::ParamAudioG729 => "OMX_IndexParamAudioG729",
            Self::ParamAudioAmr => "OMX_IndexParamAudioAmr",
            Self::ParamAudioWma => "OMX_IndexParamAudioWma",
            Self::ParamAudioSbc => "OMX_IndexParamAudioSbc",
            Self::ParamAudioMidi => "OMX_IndexParamAudioMidi",
            Self::ParamAudioGsmFr => "OMX_IndexParamAudioGsm_FR",
            Self::ParamAudioMidiLoadUserSound => "OMX_IndexParamAudioMidiLoadUserSound",
            Self::ParamAudioG726 => "OMX_IndexParamAudioG726",
            Self::ParamAudioGsmEfr => "OMX_IndexParamAudioGsm_EFR",
            Self::ParamAudioGsmHr => "OMX_IndexParamAudioGsm_HR",
            Self::ParamAudioPdcFr => "OMX_IndexParamAudioPdc_FR",
            Self::ParamAudioPdcEfr => "OMX_IndexParamAudioPdc_EFR",
            Self::ParamAudioPdcHr => "OMX_IndexParamAudioPdc_HR",
            Self::ParamAudioTdmaFr => "OMX_IndexParamAudioTdma_FR",
            Self::ParamAudioTdmaEfr => "OMX_IndexParamAudioTdma_EFR",
            Self::ParamAudioQcelp8 => "OMX_IndexParamAudioQcelp8",
            Self::ParamAudioQcelp13 => "OMX_IndexParamAudioQcelp13",
            Self::ParamAudioEvrc => "OMX_IndexParamAudioEvrc",
            Self::ParamAudioSmv => "OMX_IndexParamAudioSmv",
            Self::ParamAudioVorbis => "OMX_IndexParamAudioVorbis",
            Self::ConfigAudioMidiImmediateEvent => "OMX_IndexConfigAudioMidiImmediateEvent",
            Self::ConfigAudioMidiControl => "OMX_IndexConfigAudioMidiControl",
            Self::ConfigAudioMidiSoundBankProgram => "OMX_IndexConfigAudioMidiSoundBankProgram",
            Self::ConfigAudioMidiStatus => "OMX_IndexConfigAudioMidiStatus",
            Self::ConfigAudioMidiMetaEvent => "OMX_IndexConfigAudioMidiMetaEvent",
            Self::ConfigAudioMidiMetaEventData => "OMX_IndexConfigAudioMidiMetaEventData",
            Self::ConfigAudioVolume => "OMX_IndexConfigAudioVolume",
            Self::ConfigAudioBalance => "OMX_IndexConfigAudioBalance",
            Self::ConfigAudioChannelMute => "OMX_IndexConfigAudioChannelMute",
            Self::ConfigAudioMute => "OMX_IndexConfigAudioMute",
            Self::ConfigAudioLoudness => "OMX_IndexConfigAudioLoudness",
            Self::ConfigAudioEchoCancelation => "OMX_IndexConfigAudioEchoCancelation",
            Self::ConfigAudioNoiseReduction => "OMX_IndexConfigAudioNoiseReduction",
            Self::ConfigAudioBass => "OMX_IndexConfigAudioBass",
            Self::ConfigAudioTreble => "OMX_IndexConfigAudioTreble",
            Self::ConfigAudioStereoWidening => "OMX_IndexConfigAudioStereoWidening",
            Self::ConfigAudioChorus => "OMX_IndexConfigAudioChorus",
            Self::ConfigAudioEqualizer => "OMX_IndexConfigAudioEqualizer",
            Self::ConfigAudioReverberation => "OMX_IndexConfigAudioReverberation",
            Self::ConfigAudioChannelVolume => "OMX_IndexConfigAudioChannelVolume",

            Self::ImageStartUnused => "OMX_IndexImageStartUnused",
            Self::ParamImagePortFormat => "OMX_IndexParamImagePortFormat",
            Self::ParamFlashControl => "OMX_IndexParamFlashControl",
            Self::ConfigFocusControl => "OMX_IndexConfigFocusControl",
            Self::ParamQFactor => "OMX_IndexParamQFactor",
            Self::ParamQuantizationTable => "OMX_IndexParamQuantizationTable",
            Self::ParamHuffmanTable => "OMX_IndexParamHuffmanTable",
            Self::ConfigFlashControl => "OMX_IndexConfigFlashControl",

            Self::VideoStartUnused => "OMX_IndexVideoStartUnused",
            Self::ParamVideoPortFormat => "OMX_IndexParamVideoPortFormat",
            Self::ParamVideoQuantization => "OMX_IndexParamVideoQuantization",
            Self::ParamVideoFastUpdate => "OMX_IndexParamVideoFastUpdate",
            Self::ParamVideoBitrate => "OMX_IndexParamVideoBitrate",
            Self::ParamVideoMotionVector => "OMX_IndexParamVideoMotionVector",
            Self::ParamVideoIntraRefresh => "OMX_IndexParamVideoIntraRefresh",
            Self::ParamVideoErrorCorrection => "OMX_IndexParamVideoErrorCorrection",
            Self::ParamVideoVbsmc => "OMX_IndexParamVideoVBSMC",
            Self::ParamVideoMpeg2 => "OMX_IndexParamVideoMpeg2",
            Self::ParamVideoMpeg4 => "OMX_IndexParamVideoMpeg4",
            Self::ParamVideoWmv => "OMX_IndexParamVideoWmv",
            Self::ParamVideoRv => "OMX_IndexParamVideoRv",
            Self::ParamVideoAvc => "OMX_IndexParamVideoAvc",
            Self::ParamVideoH263 => "OMX_IndexParamVideoH263",
            Self::ParamVideoProfileLevelQuerySupported => {
                "OMX_IndexParamVideoProfileLevelQuerySupported"
            }
            Self::ParamVideoProfileLevelCurrent => "OMX_IndexParamVideoProfileLevelCurrent",
            Self::ConfigVideoBitrate => "OMX_IndexConfigVideoBitrate",
            Self::ConfigVideoFramerate => "OMX_IndexConfigVideoFramerate",
            Self::ConfigVideoIntraVopRefresh => "OMX_IndexConfigVideoIntraVOPRefresh",
            Self::ConfigVideoIntraMbRefresh => "OMX_IndexConfigVideoIntraMBRefresh",
            Self::ConfigVideoMbErrorReporting => "OMX_IndexConfigVideoMBErrorReporting",
            Self::ParamVideoMacroblocksPerFrame => "OMX_IndexParamVideoMacroblocksPerFrame",
            Self::ConfigVideoMacroBlockErrorMap => "OMX_IndexConfigVideoMacroBlockErrorMap",
            Self::ParamVideoSliceFmo => "OMX_IndexParamVideoSliceFMO",
            Self::ConfigVideoAvcIntraPeriod => "OMX_IndexConfigVideoAVCIntraPeriod",
            Self::ConfigVideoNalSize => "OMX_IndexConfigVideoNalSize",

            Self::CommonStartUnused => "OMX_IndexCommonStartUnused",
            Self::ParamCommonDeblocking => "OMX_IndexParamCommonDeblocking",
            Self::ParamCommonSensorMode => "OMX_IndexParamCommonSensorMode",
            Self::ParamCommonInterleave => "OMX_IndexParamCommonInterleave",
            Self::ConfigCommonColorFormatConversion => {
                "OMX_IndexConfigCommonColorFormatConversion"
            }
            Self::ConfigCommonScale => "OMX_IndexConfigCommonScale",
            Self::ConfigCommonImageFilter => "OMX_IndexConfigCommonImageFilter",
            Self::ConfigCommonColorEnhancement => "OMX_IndexConfigCommonColorEnhancement",
            Self::ConfigCommonColorKey => "OMX_IndexConfigCommonColorKey",
            Self::ConfigCommonColorBlend => "OMX_IndexConfigCommonColorBlend",
            Self::ConfigCommonFrameStabilisation => "OMX_IndexConfigCommonFrameStabilisation",
            Self::ConfigCommonRotate => "OMX_IndexConfigCommonRotate",
            Self::ConfigCommonMirror => "OMX_IndexConfigCommonMirror",
            Self::ConfigCommonOutputPosition => "OMX_IndexConfigCommonOutputPosition",
            Self::ConfigCommonInputCrop => "OMX_IndexConfigCommonInputCrop",
            Self::ConfigCommonOutputCrop => "OMX_IndexConfigCommonOutputCrop",
            Self::ConfigCommonDigitalZoom => "OMX_IndexConfigCommonDigitalZoom",
            Self::ConfigCommonOpticalZoom => "OMX_IndexConfigCommonOpticalZoom",
            Self::ConfigCommonWhiteBalance => "OMX_IndexConfigCommonWhiteBalance",
            Self::ConfigCommonExposure => "OMX_IndexConfigCommonExposure",
            Self::ConfigCommonContrast => "OMX_IndexConfigCommonContrast",
            Self::ConfigCommonBrightness => "OMX_IndexConfigCommonBrightness",
            Self::ConfigCommonBacklight => "OMX_IndexConfigCommonBacklight",
            Self::ConfigCommonGamma => "OMX_IndexConfigCommonGamma",
            Self::ConfigCommonSaturation => "OMX_IndexConfigCommonSaturation",
            Self::ConfigCommonLightness => "OMX_IndexConfigCommonLightness",
            Self::ConfigCommonExclusionRect => "OMX_IndexConfigCommonExclusionRect",
            Self::ConfigCommonDithering => "OMX_IndexConfigCommonDithering",
            Self::ConfigCommonPlaneBlend => "OMX_IndexConfigCommonPlaneBlend",
            Self::ConfigCommonExposureValue => "OMX_IndexConfigCommonExposureValue",
            Self::ConfigCommonOutputSize => "OMX_IndexConfigCommonOutputSize",
            Self::ParamCommonExtraQuantData => "OMX_IndexParamCommonExtraQuantData",
            Self::ConfigCommonFocusRegion => "OMX_IndexConfigCommonFocusRegion",
            Self::ConfigCommonFocusStatus => "OMX_IndexConfigCommonFocusStatus",
            Self::ConfigCommonTransitionEffect => "OMX_IndexConfigCommonTransitionEffect",

            Self::OtherStartUnused => "OMX_IndexOtherStartUnused",
            Self::ParamOtherPortFormat => "OMX_IndexParamOtherPortFormat",
            Self::ConfigOtherPower => "OMX_IndexConfigOtherPower",
            Self::ConfigOtherStats => "OMX_IndexConfigOtherStats",

            Self::TimeStartUnused => "OMX_IndexTimeStartUnused",
            Self::ConfigTimeScale => "OMX_IndexConfigTimeScale",
            Self::ConfigTimeClockState => "OMX_IndexConfigTimeClockState",
            Self::ConfigTimeActiveRefClock => "OMX_IndexConfigTimeActiveRefClock",
            Self::ConfigTimeCurrentMediaTime => "OMX_IndexConfigTimeCurrentMediaTime",
            Self::ConfigTimeCurrentWallTime => "OMX_IndexConfigTimeCurrentWallTime",
            Self::ConfigTimeCurrentAudioReference => "OMX_IndexConfigTimeCurrentAudioReference",
            Self::ConfigTimeCurrentVideoReference => "OMX_IndexConfigTimeCurrentVideoReference",
            Self::ConfigTimeMediaTimeRequest => "OMX_IndexConfigTimeMediaTimeRequest",
            Self::ConfigTimeClientStartTime => "OMX_IndexConfigTimeClientStartTime",
            Self::ConfigTimePosition => "OMX_IndexConfigTimePosition",
            Self::ConfigTimeSeekMode => "OMX_IndexConfigTimeSeekMode",

            Self::KhronosExtensions => "OMX_IndexKhronosExtensions",
            Self::VendorStartUnused => "OMX_IndexVendorStartUnused",
            Self::Max => "OMX_IndexMax",
        }
    }

    /// Looks up an [`OmxIndexType`] by its canonical OpenMAX IL C enumerator name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "OMX_IndexComponentStartUnused" => Some(Self::ComponentStartUnused),
            "OMX_IndexParamPriorityMgmt" => Some(Self::ParamPriorityMgmt),
            "OMX_IndexParamAudioInit" => Some(Self::ParamAudioInit),
            "OMX_IndexParamImageInit" => Some(Self::ParamImageInit),
            "OMX_IndexParamVideoInit" => Some(Self::ParamVideoInit),
            "OMX_IndexParamOtherInit" => Some(Self::ParamOtherInit),
            "OMX_IndexParamNumAvailableStreams" => Some(Self::ParamNumAvailableStreams),
            "OMX_IndexParamActiveStream" => Some(Self::ParamActiveStream),
            "OMX_IndexParamSuspensionPolicy" => Some(Self::ParamSuspensionPolicy),
            "OMX_IndexParamComponentSuspended" => Some(Self::ParamComponentSuspended),
            "OMX_IndexConfigCapturing" => Some(Self::ConfigCapturing),
            "OMX_IndexConfigCaptureMode" => Some(Self::ConfigCaptureMode),
            "OMX_IndexAutoPauseAfterCapture" => Some(Self::AutoPauseAfterCapture),
            "OMX_IndexParamContentURI" => Some(Self::ParamContentUri),
            "OMX_IndexParamCustomContentPipe" => Some(Self::ParamCustomContentPipe),
            "OMX_IndexParamDisableResourceConcealment" => {
                Some(Self::ParamDisableResourceConcealment)
            }
            "OMX_IndexConfigMetadataItemCount" => Some(Self::ConfigMetadataItemCount),
            "OMX_IndexConfigContainerNodeCount" => Some(Self::ConfigContainerNodeCount),
            "OMX_IndexConfigMetadataItem" => Some(Self::ConfigMetadataItem),
            "OMX_IndexConfigCounterNodeID" => Some(Self::ConfigCounterNodeId),
            "OMX_IndexParamMetadataFilterType" => Some(Self::ParamMetadataFilterType),
            "OMX_IndexParamMetadataKeyFilter" => Some(Self::ParamMetadataKeyFilter),
            "OMX_IndexConfigPriorityMgmt" => Some(Self::ConfigPriorityMgmt),
            "OMX_IndexParamStandardComponentRole" => Some(Self::ParamStandardComponentRole),

            "OMX_IndexPortStartUnused" => Some(Self::PortStartUnused),
            "OMX_IndexParamPortDefinition" => Some(Self::ParamPortDefinition),
            "OMX_IndexParamCompBufferSupplier" => Some(Self::ParamCompBufferSupplier),
            "OMX_IndexReservedStartUnused" => Some(Self::ReservedStartUnused),

            "OMX_IndexAudioStartUnused" => Some(Self::AudioStartUnused),
            "OMX_IndexParamAudioPortFormat" => Some(Self::ParamAudioPortFormat),
            "OMX_IndexParamAudioPcm" => Some(Self::ParamAudioPcm),
            "OMX_IndexParamAudioAac" => Some(Self::ParamAudioAac),
            "OMX_IndexParamAudioRa" => Some(Self::ParamAudioRa),
            "OMX_IndexParamAudioMp3" => Some(Self::ParamAudioMp3),
            "OMX_IndexParamAudioAdpcm" => Some(Self::ParamAudioAdpcm),
            "OMX_IndexParamAudioG723" => Some(Self::ParamAudioG723),
            "OMX_IndexParamAudioG729" => Some(Self::ParamAudioG729),
            "OMX_IndexParamAudioAmr" => Some(Self::ParamAudioAmr),
            "OMX_IndexParamAudioWma" => Some(Self::ParamAudioWma),
            "OMX_IndexParamAudioSbc" => Some(Self::ParamAudioSbc),
            "OMX_IndexParamAudioMidi" => Some(Self::ParamAudioMidi),
            "OMX_IndexParamAudioGsm_FR" => Some(Self::ParamAudioGsmFr),
            "OMX_IndexParamAudioMidiLoadUserSound" => Some(Self::ParamAudioMidiLoadUserSound),
            "OMX_IndexParamAudioG726" => Some(Self::ParamAudioG726),
            "OMX_IndexParamAudioGsm_EFR" => Some(Self::ParamAudioGsmEfr),
            "OMX_IndexParamAudioGsm_HR" => Some(Self::ParamAudioGsmHr),
            "OMX_IndexParamAudioPdc_FR" => Some(Self::ParamAudioPdcFr),
            "OMX_IndexParamAudioPdc_EFR" => Some(Self::ParamAudioPdcEfr),
            "OMX_IndexParamAudioPdc_HR" => Some(Self::ParamAudioPdcHr),
            "OMX_IndexParamAudioTdma_FR" => Some(Self::ParamAudioTdmaFr),
            "OMX_IndexParamAudioTdma_EFR" => Some(Self::ParamAudioTdmaEfr),
            "OMX_IndexParamAudioQcelp8" => Some(Self::ParamAudioQcelp8),
            "OMX_IndexParamAudioQcelp13" => Some(Self::ParamAudioQcelp13),
            "OMX_IndexParamAudioEvrc" => Some(Self::ParamAudioEvrc),
            "OMX_IndexParamAudioSmv" => Some(Self::ParamAudioSmv),
            "OMX_IndexParamAudioVorbis" => Some(Self::ParamAudioVorbis),
            "OMX_IndexConfigAudioMidiImmediateEvent" => Some(Self::ConfigAudioMidiImmediateEvent),
            "OMX_IndexConfigAudioMidiControl" => Some(Self::ConfigAudioMidiControl),
            "OMX_IndexConfigAudioMidiSoundBankProgram" => {
                Some(Self::ConfigAudioMidiSoundBankProgram)
            }
            "OMX_IndexConfigAudioMidiStatus" => Some(Self::ConfigAudioMidiStatus),
            "OMX_IndexConfigAudioMidiMetaEvent" => Some(Self::ConfigAudioMidiMetaEvent),
            "OMX_IndexConfigAudioMidiMetaEventData" => Some(Self::ConfigAudioMidiMetaEventData),
            "OMX_IndexConfigAudioVolume" => Some(Self::ConfigAudioVolume),
            "OMX_IndexConfigAudioBalance" => Some(Self::ConfigAudioBalance),
            "OMX_IndexConfigAudioChannelMute" => Some(Self::ConfigAudioChannelMute),
            "OMX_IndexConfigAudioMute" => Some(Self::ConfigAudioMute),
            "OMX_IndexConfigAudioLoudness" => Some(Self::ConfigAudioLoudness),
            "OMX_IndexConfigAudioEchoCancelation" => Some(Self::ConfigAudioEchoCancelation),
            "OMX_IndexConfigAudioNoiseReduction" => Some(Self::ConfigAudioNoiseReduction),
            "OMX_IndexConfigAudioBass" => Some(Self::ConfigAudioBass),
            "OMX_IndexConfigAudioTreble" => Some(Self::ConfigAudioTreble),
            "OMX_IndexConfigAudioStereoWidening" => Some(Self::ConfigAudioStereoWidening),
            "OMX_IndexConfigAudioChorus" => Some(Self::ConfigAudioChorus),
            "OMX_IndexConfigAudioEqualizer" => Some(Self::ConfigAudioEqualizer),
            "OMX_IndexConfigAudioReverberation" => Some(Self::ConfigAudioReverberation),
            "OMX_IndexConfigAudioChannelVolume" => Some(Self::ConfigAudioChannelVolume),

            "OMX_IndexImageStartUnused" => Some(Self::ImageStartUnused),
            "OMX_IndexParamImagePortFormat" => Some(Self::ParamImagePortFormat),
            "OMX_IndexParamFlashControl" => Some(Self::ParamFlashControl),
            "OMX_IndexConfigFocusControl" => Some(Self::ConfigFocusControl),
            "OMX_IndexParamQFactor" => Some(Self::ParamQFactor),
            "OMX_IndexParamQuantizationTable" => Some(Self::ParamQuantizationTable),
            "OMX_IndexParamHuffmanTable" => Some(Self::ParamHuffmanTable),
            "OMX_IndexConfigFlashControl" => Some(Self::ConfigFlashControl),

            "OMX_IndexVideoStartUnused" => Some(Self::VideoStartUnused),
            "OMX_IndexParamVideoPortFormat" => Some(Self::ParamVideoPortFormat),
            "OMX_IndexParamVideoQuantization" => Some(Self::ParamVideoQuantization),
            "OMX_IndexParamVideoFastUpdate" => Some(Self::ParamVideoFastUpdate),
            "OMX_IndexParamVideoBitrate" => Some(Self::ParamVideoBitrate),
            "OMX_IndexParamVideoMotionVector" => Some(Self::ParamVideoMotionVector),
            "OMX_IndexParamVideoIntraRefresh" => Some(Self::ParamVideoIntraRefresh),
            "OMX_IndexParamVideoErrorCorrection" => Some(Self::ParamVideoErrorCorrection),
            "OMX_IndexParamVideoVBSMC" => Some(Self::ParamVideoVbsmc),
            "OMX_IndexParamVideoMpeg2" => Some(Self::ParamVideoMpeg2),
            "OMX_IndexParamVideoMpeg4" => Some(Self::ParamVideoMpeg4),
            "OMX_IndexParamVideoWmv" => Some(Self::ParamVideoWmv),
            "OMX_IndexParamVideoRv" => Some(Self::ParamVideoRv),
            "OMX_IndexParamVideoAvc" => Some(Self::ParamVideoAvc),
            "OMX_IndexParamVideoH263" => Some(Self::ParamVideoH263),
            "OMX_IndexParamVideoProfileLevelQuerySupported" => {
                Some(Self::ParamVideoProfileLevelQuerySupported)
            }
            "OMX_IndexParamVideoProfileLevelCurrent" => Some(Self::ParamVideoProfileLevelCurrent),
            "OMX_IndexConfigVideoBitrate" => Some(Self::ConfigVideoBitrate),
            "OMX_IndexConfigVideoFramerate" => Some(Self::ConfigVideoFramerate),
            "OMX_IndexConfigVideoIntraVOPRefresh" => Some(Self::ConfigVideoIntraVopRefresh),
            "OMX_IndexConfigVideoIntraMBRefresh" => Some(Self::ConfigVideoIntraMbRefresh),
            "OMX_IndexConfigVideoMBErrorReporting" => Some(Self::ConfigVideoMbErrorReporting),
            "OMX_IndexParamVideoMacroblocksPerFrame" => Some(Self::ParamVideoMacroblocksPerFrame),
            "OMX_IndexConfigVideoMacroBlockErrorMap" => Some(Self::ConfigVideoMacroBlockErrorMap),
            "OMX_IndexParamVideoSliceFMO" => Some(Self::ParamVideoSliceFmo),
            "OMX_IndexConfigVideoAVCIntraPeriod" => Some(Self::ConfigVideoAvcIntraPeriod),
            "OMX_IndexConfigVideoNalSize" => Some(Self::ConfigVideoNalSize),

            "OMX_IndexCommonStartUnused" => Some(Self::CommonStartUnused),
            "OMX_IndexParamCommonDeblocking" => Some(Self::ParamCommonDeblocking),
            "OMX_IndexParamCommonSensorMode" => Some(Self::ParamCommonSensorMode),
            "OMX_IndexParamCommonInterleave" => Some(Self::ParamCommonInterleave),
            "OMX_IndexConfigCommonColorFormatConversion" => {
                Some(Self::ConfigCommonColorFormatConversion)
            }
            "OMX_IndexConfigCommonScale" => Some(Self::ConfigCommonScale),
            "OMX_IndexConfigCommonImageFilter" => Some(Self::ConfigCommonImageFilter),
            "OMX_IndexConfigCommonColorEnhancement" => Some(Self::ConfigCommonColorEnhancement),
            "OMX_IndexConfigCommonColorKey" => Some(Self::ConfigCommonColorKey),
            "OMX_IndexConfigCommonColorBlend" => Some(Self::ConfigCommonColorBlend),
            "OMX_IndexConfigCommonFrameStabilisation" => {
                Some(Self::ConfigCommonFrameStabilisation)
            }
            "OMX_IndexConfigCommonRotate" => Some(Self::ConfigCommonRotate),
            "OMX_IndexConfigCommonMirror" => Some(Self::ConfigCommonMirror),
            "OMX_IndexConfigCommonOutputPosition" => Some(Self::ConfigCommonOutputPosition),
            "OMX_IndexConfigCommonInputCrop" => Some(Self::ConfigCommonInputCrop),
            "OMX_IndexConfigCommonOutputCrop" => Some(Self::ConfigCommonOutputCrop),
            "OMX_IndexConfigCommonDigitalZoom" => Some(Self::ConfigCommonDigitalZoom),
            "OMX_IndexConfigCommonOpticalZoom" => Some(Self::ConfigCommonOpticalZoom),
            "OMX_IndexConfigCommonWhiteBalance" => Some(Self::ConfigCommonWhiteBalance),
            "OMX_IndexConfigCommonExposure" => Some(Self::ConfigCommonExposure),
            "OMX_IndexConfigCommonContrast" => Some(Self::ConfigCommonContrast),
            "OMX_IndexConfigCommonBrightness" => Some(Self::ConfigCommonBrightness),
            "OMX_IndexConfigCommonBacklight" => Some(Self::ConfigCommonBacklight),
            "OMX_IndexConfigCommonGamma" => Some(Self::ConfigCommonGamma),
            "OMX_IndexConfigCommonSaturation" => Some(Self::ConfigCommonSaturation),
            "OMX_IndexConfigCommonLightness" => Some(Self::ConfigCommonLightness),
            "OMX_IndexConfigCommonExclusionRect" => Some(Self::ConfigCommonExclusionRect),
            "OMX_IndexConfigCommonDithering" => Some(Self::ConfigCommonDithering),
            "OMX_IndexConfigCommonPlaneBlend" => Some(Self::ConfigCommonPlaneBlend),
            "OMX_IndexConfigCommonExposureValue" => Some(Self::ConfigCommonExposureValue),
            "OMX_IndexConfigCommonOutputSize" => Some(Self::ConfigCommonOutputSize),
            "OMX_IndexParamCommonExtraQuantData" => Some(Self::ParamCommonExtraQuantData),
            "OMX_IndexConfigCommonFocusRegion" => Some(Self::ConfigCommonFocusRegion),
            "OMX_IndexConfigCommonFocusStatus" => Some(Self::ConfigCommonFocusStatus),
            "OMX_IndexConfigCommonTransitionEffect" => Some(Self::ConfigCommonTransitionEffect),

            "OMX_IndexOtherStartUnused" => Some(Self::OtherStartUnused),
            "OMX_IndexParamOtherPortFormat" => Some(Self::ParamOtherPortFormat),
            "OMX_IndexConfigOtherPower" => Some(Self::ConfigOtherPower),
            "OMX_IndexConfigOtherStats" => Some(Self::ConfigOtherStats),

            "OMX_IndexTimeStartUnused" => Some(Self::TimeStartUnused),
            "OMX_IndexConfigTimeScale" => Some(Self::ConfigTimeScale),
            "OMX_IndexConfigTimeClockState" => Some(Self::ConfigTimeClockState),
            "OMX_IndexConfigTimeActiveRefClock" => Some(Self::ConfigTimeActiveRefClock),
            "OMX_IndexConfigTimeCurrentMediaTime" => Some(Self::ConfigTimeCurrentMediaTime),
            "OMX_IndexConfigTimeCurrentWallTime" => Some(Self::ConfigTimeCurrentWallTime),
            "OMX_IndexConfigTimeCurrentAudioReference" => {
                Some(Self::ConfigTimeCurrentAudioReference)
            }
            "OMX_IndexConfigTimeCurrentVideoReference" => {
                Some(Self::ConfigTimeCurrentVideoReference)
            }
            "OMX_IndexConfigTimeMediaTimeRequest" => Some(Self::ConfigTimeMediaTimeRequest),
            "OMX_IndexConfigTimeClientStartTime" => Some(Self::ConfigTimeClientStartTime),
            "OMX_IndexConfigTimePosition" => Some(Self::ConfigTimePosition),
            "OMX_IndexConfigTimeSeekMode" => Some(Self::ConfigTimeSeekMode),

            "OMX_IndexKhronosExtensions" => Some(Self::KhronosExtensions),
            "OMX_IndexVendorStartUnused" => Some(Self::VendorStartUnused),
            "OMX_IndexMax" => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the OpenMAX IL parameter/config structure name documented for this index.
    pub const fn reference_struct(self) -> Option<&'static str> {
        match self {
            Self::ComponentStartUnused
            | Self::PortStartUnused
            | Self::ReservedStartUnused
            | Self::AudioStartUnused
            | Self::ImageStartUnused
            | Self::VideoStartUnused
            | Self::CommonStartUnused
            | Self::OtherStartUnused
            | Self::TimeStartUnused
            | Self::KhronosExtensions
            | Self::VendorStartUnused
            | Self::Max => None,

            Self::ParamPriorityMgmt => Some("OMX_PRIORITYMGMTTYPE"),
            Self::ParamAudioInit => Some("OMX_PORT_PARAM_TYPE"),
            Self::ParamImageInit => Some("OMX_PORT_PARAM_TYPE"),
            Self::ParamVideoInit => Some("OMX_PORT_PARAM_TYPE"),
            Self::ParamOtherInit => Some("OMX_PORT_PARAM_TYPE"),
            Self::ParamNumAvailableStreams => Some("OMX_PARAM_U32TYPE"),
            Self::ParamActiveStream => Some("OMX_PARAM_U32TYPE"),
            Self::ParamSuspensionPolicy => Some("OMX_PARAM_SUSPENSIONPOLICYTYPE"),
            Self::ParamComponentSuspended => Some("OMX_PARAM_SUSPENSIONTYPE"),
            Self::ConfigCapturing => Some("OMX_CONFIG_BOOLEANTYPE"),
            Self::ConfigCaptureMode => Some("OMX_CONFIG_CAPTUREMODETYPE"),
            Self::AutoPauseAfterCapture => Some("OMX_CONFIG_BOOLEANTYPE"),
            Self::ParamContentUri => Some("OMX_PARAM_CONTENTURITYPE"),
            Self::ParamCustomContentPipe => Some("OMX_PARAM_CONTENTPIPETYPE"),
            Self::ParamDisableResourceConcealment => Some("OMX_RESOURCECONCEALMENTTYPE"),
            Self::ConfigMetadataItemCount => Some("OMX_CONFIG_METADATAITEMCOUNTTYPE"),
            Self::ConfigContainerNodeCount => Some("OMX_CONFIG_CONTAINERNODECOUNTTYPE"),
            Self::ConfigMetadataItem => Some("OMX_CONFIG_METADATAITEMTYPE"),
            Self::ConfigCounterNodeId => Some("OMX_CONFIG_CONTAINERNODEIDTYPE"),
            Self::ParamMetadataFilterType => Some("OMX_PARAM_METADATAFILTERTYPE"),
            Self::ParamMetadataKeyFilter => Some("OMX_PARAM_METADATAFILTERTYPE"),
            Self::ConfigPriorityMgmt => Some("OMX_PRIORITYMGMTTYPE"),
            Self::ParamStandardComponentRole => Some("OMX_PARAM_COMPONENTROLETYPE"),

            Self::ParamPortDefinition => Some("OMX_PARAM_PORTDEFINITIONTYPE"),
            Self::ParamCompBufferSupplier => Some("OMX_PARAM_BUFFERSUPPLIERTYPE"),

            Self::ParamAudioPortFormat => Some("OMX_AUDIO_PARAM_PORTFORMATTYPE"),
            Self::ParamAudioPcm => Some("OMX_AUDIO_PARAM_PCMMODETYPE"),
            Self::ParamAudioAac => Some("OMX_AUDIO_PARAM_AACPROFILETYPE"),
            Self::ParamAudioRa => Some("OMX_AUDIO_PARAM_RATYPE"),
            Self::ParamAudioMp3 => Some("OMX_AUDIO_PARAM_MP3TYPE"),
            Self::ParamAudioAdpcm => Some("OMX_AUDIO_PARAM_ADPCMTYPE"),
            Self::ParamAudioG723 => Some("OMX_AUDIO_PARAM_G723TYPE"),
            Self::ParamAudioG729 => Some("OMX_AUDIO_PARAM_G729TYPE"),
            Self::ParamAudioAmr => Some("OMX_AUDIO_PARAM_AMRTYPE"),
            Self::ParamAudioWma => Some("OMX_AUDIO_PARAM_WMATYPE"),
            Self::ParamAudioSbc => Some("OMX_AUDIO_PARAM_SBCTYPE"),
            Self::ParamAudioMidi => Some("OMX_AUDIO_PARAM_MIDITYPE"),
            Self::ParamAudioGsmFr => Some("OMX_AUDIO_PARAM_GSMFRTYPE"),
            Self::ParamAudioMidiLoadUserSound => Some("OMX_AUDIO_PARAM_MIDILOADUSERSOUNDTYPE"),
            Self::ParamAudioG726 => Some("OMX_AUDIO_PARAM_G726TYPE"),
            Self::ParamAudioGsmEfr => Some("OMX_AUDIO_PARAM_GSMEFRTYPE"),
            Self::ParamAudioGsmHr => Some("OMX_AUDIO_PARAM_GSMHRTYPE"),
            Self::ParamAudioPdcFr => Some("OMX_AUDIO_PARAM_PDCFRTYPE"),
            Self::ParamAudioPdcEfr => Some("OMX_AUDIO_PARAM_PDCEFRTYPE"),
            Self::ParamAudioPdcHr => Some("OMX_AUDIO_PARAM_PDCHRTYPE"),
            Self::ParamAudioTdmaFr => Some("OMX_AUDIO_PARAM_TDMAFRTYPE"),
            Self::ParamAudioTdmaEfr => Some("OMX_AUDIO_PARAM_TDMAEFRTYPE"),
            Self::ParamAudioQcelp8 => Some("OMX_AUDIO_PARAM_QCELP8TYPE"),
            Self::ParamAudioQcelp13 => Some("OMX_AUDIO_PARAM_QCELP13TYPE"),
            Self::ParamAudioEvrc => Some("OMX_AUDIO_PARAM_EVRCTYPE"),
            Self::ParamAudioSmv => Some("OMX_AUDIO_PARAM_SMVTYPE"),
            Self::ParamAudioVorbis => Some("OMX_AUDIO_PARAM_VORBISTYPE"),
            Self::ConfigAudioMidiImmediateEvent => Some("OMX_AUDIO_CONFIG_MIDIIMMEDIATEEVENTTYPE"),
            Self::ConfigAudioMidiControl => Some("OMX_AUDIO_CONFIG_MIDICONTROLTYPE"),
            Self::ConfigAudioMidiSoundBankProgram => {
                Some("OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE")
            }
            Self::ConfigAudioMidiStatus => Some("OMX_AUDIO_CONFIG_MIDISTATUSTYPE"),
            Self::ConfigAudioMidiMetaEvent => Some("OMX_AUDIO_CONFIG_MIDIMETAEVENTTYPE"),
            Self::ConfigAudioMidiMetaEventData => Some("OMX_AUDIO_CONFIG_MIDIMETAEVENTDATATYPE"),
            Self::ConfigAudioVolume => Some("OMX_AUDIO_CONFIG_VOLUMETYPE"),
            Self::ConfigAudioBalance => Some("OMX_AUDIO_CONFIG_BALANCETYPE"),
            Self::ConfigAudioChannelMute => Some("OMX_AUDIO_CONFIG_CHANNELMUTETYPE"),
            Self::ConfigAudioMute => Some("OMX_AUDIO_CONFIG_MUTETYPE"),
            Self::ConfigAudioLoudness => Some("OMX_AUDIO_CONFIG_LOUDNESSTYPE"),
            Self::ConfigAudioEchoCancelation => Some("OMX_AUDIO_CONFIG_ECHOCANCELATIONTYPE"),
            Self::ConfigAudioNoiseReduction => Some("OMX_AUDIO_CONFIG_NOISEREDUCTIONTYPE"),
            Self::ConfigAudioBass => Some("OMX_AUDIO_CONFIG_BASSTYPE"),
            Self::ConfigAudioTreble => Some("OMX_AUDIO_CONFIG_TREBLETYPE"),
            Self::ConfigAudioStereoWidening => Some("OMX_AUDIO_CONFIG_STEREOWIDENINGTYPE"),
            Self::ConfigAudioChorus => Some("OMX_AUDIO_CONFIG_CHORUSTYPE"),
            Self::ConfigAudioEqualizer => Some("OMX_AUDIO_CONFIG_EQUALIZERTYPE"),
            Self::ConfigAudioReverberation => Some("OMX_AUDIO_CONFIG_REVERBERATIONTYPE"),
            Self::ConfigAudioChannelVolume => Some("OMX_AUDIO_CONFIG_CHANNELVOLUMETYPE"),

            Self::ParamImagePortFormat => Some("OMX_IMAGE_PARAM_PORTFORMATTYPE"),
            Self::ParamFlashControl => Some("OMX_IMAGE_PARAM_FLASHCONTROLTYPE"),
            Self::ConfigFocusControl => Some("OMX_IMAGE_CONFIG_FOCUSCONTROLTYPE"),
            Self::ParamQFactor => Some("OMX_IMAGE_PARAM_QFACTORTYPE"),
            Self::ParamQuantizationTable => Some("OMX_IMAGE_PARAM_QUANTIZATIONTABLETYPE"),
            Self::ParamHuffmanTable => Some("OMX_IMAGE_PARAM_HUFFMANTTABLETYPE"),
            Self::ConfigFlashControl => Some("OMX_IMAGE_PARAM_FLASHCONTROLTYPE"),

            Self::ParamVideoPortFormat => Some("OMX_VIDEO_PARAM_PORTFORMATTYPE"),
            Self::ParamVideoQuantization => Some("OMX_VIDEO_PARAM_QUANTIZATIONTYPE"),
            Self::ParamVideoFastUpdate => Some("OMX_VIDEO_PARAM_VIDEOFASTUPDATETYPE"),
            Self::ParamVideoBitrate => Some("OMX_VIDEO_PARAM_BITRATETYPE"),
            Self::ParamVideoMotionVector => Some("OMX_VIDEO_PARAM_MOTIONVECTORTYPE"),
            Self::ParamVideoIntraRefresh => Some("OMX_VIDEO_PARAM_INTRAREFRESHTYPE"),
            Self::ParamVideoErrorCorrection => Some("OMX_VIDEO_PARAM_ERRORCORRECTIONTYPE"),
            Self::ParamVideoVbsmc => Some("OMX_VIDEO_PARAM_VBSMCTYPE"),
            Self::ParamVideoMpeg2 => Some("OMX_VIDEO_PARAM_MPEG2TYPE"),
            Self::ParamVideoMpeg4 => Some("OMX_VIDEO_PARAM_MPEG4TYPE"),
            Self::ParamVideoWmv => Some("OMX_VIDEO_PARAM_WMVTYPE"),
            Self::ParamVideoRv => Some("OMX_VIDEO_PARAM_RVTYPE"),
            Self::ParamVideoAvc => Some("OMX_VIDEO_PARAM_AVCTYPE"),
            Self::ParamVideoH263 => Some("OMX_VIDEO_PARAM_H263TYPE"),
            Self::ParamVideoProfileLevelQuerySupported => {
                Some("OMX_VIDEO_PARAM_PROFILELEVELTYPE")
            }
            Self::ParamVideoProfileLevelCurrent => Some("OMX_VIDEO_PARAM_PROFILELEVELTYPE"),
            Self::ConfigVideoBitrate => Some("OMX_VIDEO_CONFIG_BITRATETYPE"),
            Self::ConfigVideoFramerate => Some("OMX_CONFIG_FRAMERATETYPE"),
            Self::ConfigVideoIntraVopRefresh => Some("OMX_CONFIG_INTRAREFRESHVOPTYPE"),
            Self::ConfigVideoIntraMbRefresh => Some("OMX_CONFIG_MACROBLOCKERRORMAPTYPE"),
            Self::ConfigVideoMbErrorReporting => Some("OMX_CONFIG_MBERRORREPORTINGTYPE"),
            Self::ParamVideoMacroblocksPerFrame => Some("OMX_PARAM_MACROBLOCKSTYPE"),
            Self::ConfigVideoMacroBlockErrorMap => Some("OMX_CONFIG_MACROBLOCKERRORMAPTYPE"),
            Self::ParamVideoSliceFmo => Some("OMX_VIDEO_PARAM_AVCSLICEFMO"),
            Self::ConfigVideoAvcIntraPeriod => Some("OMX_VIDEO_CONFIG_AVCINTRAPERIOD"),
            Self::ConfigVideoNalSize => Some("OMX_VIDEO_CONFIG_NALSIZE"),

            Self::ParamCommonDeblocking => Some("OMX_PARAM_DEBLOCKINGTYPE"),
            Self::ParamCommonSensorMode => Some("OMX_PARAM_SENSORMODETYPE"),
            Self::ParamCommonInterleave => Some("OMX_PARAM_INTERLEAVETYPE"),
            Self::ConfigCommonColorFormatConversion => Some("OMX_CONFIG_COLORCONVERSIONTYPE"),
            Self::ConfigCommonScale => Some("OMX_CONFIG_SCALEFACTORTYPE"),
            Self::ConfigCommonImageFilter => Some("OMX_CONFIG_IMAGEFILTERTYPE"),
            Self::ConfigCommonColorEnhancement => Some("OMX_CONFIG_COLORENHANCEMENTTYPE"),
            Self::ConfigCommonColorKey => Some("OMX_CONFIG_COLORKEYTYPE"),
            Self::ConfigCommonColorBlend => Some("OMX_CONFIG_COLORBLENDTYPE"),
            Self::ConfigCommonFrameStabilisation => Some("OMX_CONFIG_FRAMESTABTYPE"),
            Self::ConfigCommonRotate => Some("OMX_CONFIG_ROTATIONTYPE"),
            Self::ConfigCommonMirror => Some("OMX_CONFIG_MIRRORTYPE"),
            Self::ConfigCommonOutputPosition => Some("OMX_CONFIG_POINTTYPE"),
            Self::ConfigCommonInputCrop => Some("OMX_CONFIG_RECTTYPE"),
            Self::ConfigCommonOutputCrop => Some("OMX_CONFIG_RECTTYPE"),
            Self::ConfigCommonDigitalZoom => Some("OMX_CONFIG_SCALEFACTORTYPE"),
            Self::ConfigCommonOpticalZoom => Some("OMX_CONFIG_SCALEFACTORTYPE"),
            Self::ConfigCommonWhiteBalance => Some("OMX_CONFIG_WHITEBALCONTROLTYPE"),
            Self::ConfigCommonExposure => Some("OMX_CONFIG_EXPOSURECONTROLTYPE"),
            Self::ConfigCommonContrast => Some("OMX_CONFIG_CONTRASTTYPE"),
            Self::ConfigCommonBrightness => Some("OMX_CONFIG_BRIGHTNESSTYPE"),
            Self::ConfigCommonBacklight => Some("OMX_CONFIG_BACKLIGHTTYPE"),
            Self::ConfigCommonGamma => Some("OMX_CONFIG_GAMMATYPE"),
            Self::ConfigCommonSaturation => Some("OMX_CONFIG_SATURATIONTYPE"),
            Self::ConfigCommonLightness => Some("OMX_CONFIG_LIGHTNESSTYPE"),
            Self::ConfigCommonExclusionRect => Some("OMX_CONFIG_RECTTYPE"),
            Self::ConfigCommonDithering => Some("OMX_CONFIG_DITHERTYPE"),
            Self::ConfigCommonPlaneBlend => Some("OMX_CONFIG_PLANEBLENDTYPE"),
            Self::ConfigCommonExposureValue => Some("OMX_CONFIG_EXPOSUREVALUETYPE"),
            Self::ConfigCommonOutputSize => Some("OMX_FRAMESIZETYPE"),
            Self::ParamCommonExtraQuantData => Some("OMX_OTHER_EXTRADATATYPE"),
            Self::ConfigCommonFocusRegion => Some("OMX_CONFIG_FOCUSREGIONTYPE"),
            Self::ConfigCommonFocusStatus => Some("OMX_PARAM_FOCUSSTATUSTYPE"),
            Self::ConfigCommonTransitionEffect => Some("OMX_CONFIG_TRANSITIONEFFECTTYPE"),

            Self::ParamOtherPortFormat => Some("OMX_OTHER_PARAM_PORTFORMATTYPE"),
            Self::ConfigOtherPower => Some("OMX_OTHER_CONFIG_POWERTYPE"),
            Self::ConfigOtherStats => Some("OMX_OTHER_CONFIG_STATSTYPE"),

            Self::ConfigTimeScale => Some("OMX_TIME_CONFIG_SCALETYPE"),
            Self::ConfigTimeClockState => Some("OMX_TIME_CONFIG_CLOCKSTATETYPE"),
            Self::ConfigTimeActiveRefClock => Some("OMX_TIME_CONFIG_ACTIVEREFCLOCKTYPE"),
            Self::ConfigTimeCurrentMediaTime => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimeCurrentWallTime => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimeCurrentAudioReference => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimeCurrentVideoReference => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimeMediaTimeRequest => Some("OMX_TIME_CONFIG_MEDIATIMEREQUESTTYPE"),
            Self::ConfigTimeClientStartTime => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimePosition => Some("OMX_TIME_CONFIG_TIMESTAMPTYPE"),
            Self::ConfigTimeSeekMode => Some("OMX_TIME_CONFIG_SEEKMODETYPE"),
        }
    }

    /// Returns the domain / index partition this enumerator belongs to.
    pub const fn domain(self) -> OmxIndexDomain {
        let raw = self.as_u32();
        if raw == Self::Max.as_u32() {
            OmxIndexDomain::Max
        } else if raw >= Self::VendorStartUnused.as_u32() {
            OmxIndexDomain::Vendor
        } else if raw >= Self::KhronosExtensions.as_u32() {
            OmxIndexDomain::KhronosExtensions
        } else {
            match raw & 0xFF00_0000 {
                0x0100_0000 => OmxIndexDomain::Component,
                0x0200_0000 => OmxIndexDomain::Port,
                0x0300_0000 => OmxIndexDomain::Reserved,
                0x0400_0000 => OmxIndexDomain::Audio,
                0x0500_0000 => OmxIndexDomain::Image,
                0x0600_0000 => OmxIndexDomain::Video,
                0x0700_0000 => OmxIndexDomain::Common,
                0x0800_0000 => OmxIndexDomain::Other,
                0x0900_0000 => OmxIndexDomain::Time,
                _ => OmxIndexDomain::Reserved,
            }
        }
    }

    /// Returns `true` if this variant is a non-operational domain start/sentinel marker.
    pub const fn is_start_marker(self) -> bool {
        matches!(
            self,
            Self::ComponentStartUnused
                | Self::PortStartUnused
                | Self::ReservedStartUnused
                | Self::AudioStartUnused
                | Self::ImageStartUnused
                | Self::VideoStartUnused
                | Self::CommonStartUnused
                | Self::OtherStartUnused
                | Self::TimeStartUnused
                | Self::KhronosExtensions
                | Self::VendorStartUnused
                | Self::Max
        )
    }

    /// Returns `true` if this index is used with `OMX_GetParameter` / `OMX_SetParameter`.
    pub const fn is_param(self) -> bool {
        !self.is_start_marker() && !self.is_config()
    }

    /// Returns `true` if this index is used with `OMX_GetConfig` / `OMX_SetConfig`.
    pub const fn is_config(self) -> bool {
        matches!(
            self,
            Self::ConfigCapturing
                | Self::ConfigCaptureMode
                | Self::AutoPauseAfterCapture
                | Self::ConfigMetadataItemCount
                | Self::ConfigContainerNodeCount
                | Self::ConfigMetadataItem
                | Self::ConfigCounterNodeId
                | Self::ConfigPriorityMgmt
                | Self::ConfigAudioMidiImmediateEvent
                | Self::ConfigAudioMidiControl
                | Self::ConfigAudioMidiSoundBankProgram
                | Self::ConfigAudioMidiStatus
                | Self::ConfigAudioMidiMetaEvent
                | Self::ConfigAudioMidiMetaEventData
                | Self::ConfigAudioVolume
                | Self::ConfigAudioBalance
                | Self::ConfigAudioChannelMute
                | Self::ConfigAudioMute
                | Self::ConfigAudioLoudness
                | Self::ConfigAudioEchoCancelation
                | Self::ConfigAudioNoiseReduction
                | Self::ConfigAudioBass
                | Self::ConfigAudioTreble
                | Self::ConfigAudioStereoWidening
                | Self::ConfigAudioChorus
                | Self::ConfigAudioEqualizer
                | Self::ConfigAudioReverberation
                | Self::ConfigAudioChannelVolume
                | Self::ConfigFocusControl
                | Self::ConfigFlashControl
                | Self::ConfigVideoBitrate
                | Self::ConfigVideoFramerate
                | Self::ConfigVideoIntraVopRefresh
                | Self::ConfigVideoIntraMbRefresh
                | Self::ConfigVideoMbErrorReporting
                | Self::ConfigVideoMacroBlockErrorMap
                | Self::ConfigVideoAvcIntraPeriod
                | Self::ConfigVideoNalSize
                | Self::ConfigCommonColorFormatConversion
                | Self::ConfigCommonScale
                | Self::ConfigCommonImageFilter
                | Self::ConfigCommonColorEnhancement
                | Self::ConfigCommonColorKey
                | Self::ConfigCommonColorBlend
                | Self::ConfigCommonFrameStabilisation
                | Self::ConfigCommonRotate
                | Self::ConfigCommonMirror
                | Self::ConfigCommonOutputPosition
                | Self::ConfigCommonInputCrop
                | Self::ConfigCommonOutputCrop
                | Self::ConfigCommonDigitalZoom
                | Self::ConfigCommonOpticalZoom
                | Self::ConfigCommonWhiteBalance
                | Self::ConfigCommonExposure
                | Self::ConfigCommonContrast
                | Self::ConfigCommonBrightness
                | Self::ConfigCommonBacklight
                | Self::ConfigCommonGamma
                | Self::ConfigCommonSaturation
                | Self::ConfigCommonLightness
                | Self::ConfigCommonExclusionRect
                | Self::ConfigCommonDithering
                | Self::ConfigCommonPlaneBlend
                | Self::ConfigCommonExposureValue
                | Self::ConfigCommonOutputSize
                | Self::ConfigCommonFocusRegion
                | Self::ConfigCommonFocusStatus
                | Self::ConfigCommonTransitionEffect
                | Self::ConfigOtherPower
                | Self::ConfigOtherStats
                | Self::ConfigTimeScale
                | Self::ConfigTimeClockState
                | Self::ConfigTimeActiveRefClock
                | Self::ConfigTimeCurrentMediaTime
                | Self::ConfigTimeCurrentWallTime
                | Self::ConfigTimeCurrentAudioReference
                | Self::ConfigTimeCurrentVideoReference
                | Self::ConfigTimeMediaTimeRequest
                | Self::ConfigTimeClientStartTime
                | Self::ConfigTimePosition
                | Self::ConfigTimeSeekMode
        )
    }

    /// Returns `true` if `raw` lies within the Khronos standard extension range
    /// (`0x6F00_0000..0x7F00_0000`).
    #[inline]
    pub const fn is_khronos_extension_raw(raw: u32) -> bool {
        raw >= Self::KhronosExtensions.as_u32() && raw < Self::VendorStartUnused.as_u32()
    }

    /// Returns `true` if `raw` lies within the vendor-specific index range
    /// (`0x7F00_0000..=0x7FFF_FFFE`).
    #[inline]
    pub const fn is_vendor_raw(raw: u32) -> bool {
        raw >= Self::VendorStartUnused.as_u32() && raw <= OMX_INDEX_VENDOR_END
    }
}

impl From<OmxIndexType> for u32 {
    #[inline]
    fn from(value: OmxIndexType) -> Self {
        value.as_u32()
    }
}

impl TryFrom<u32> for OmxIndexType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown OMX_INDEXTYPE value: 0x{value:08X}")))
    }
}

impl fmt::Display for OmxIndexType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Decoded OpenMAX IL index covering standard indices, Khronos extensions, and vendor indices.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxIndexRef {
    Standard(OmxIndexType),
    KhronosExtension(u32),
    Vendor(u32),
}

impl OmxIndexRef {
    /// Returns the raw 32-bit OpenMAX IL index value.
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Standard(idx) => idx.as_u32(),
            Self::KhronosExtension(raw) | Self::Vendor(raw) => raw,
        }
    }
}

impl TryFrom<u32> for OmxIndexRef {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        if let Some(std_idx) = OmxIndexType::from_u32(value) {
            if std_idx == OmxIndexType::KhronosExtensions {
                return Ok(Self::KhronosExtension(value));
            }
            if std_idx == OmxIndexType::VendorStartUnused {
                return Ok(Self::Vendor(value));
            }
            return Ok(Self::Standard(std_idx));
        }
        if OmxIndexType::is_khronos_extension_raw(value) {
            return Ok(Self::KhronosExtension(value));
        }
        if OmxIndexType::is_vendor_raw(value) {
            return Ok(Self::Vendor(value));
        }
        Err(VlcError::InvalidArg(format!(
            "invalid OpenMAX IL index: 0x{value:08X}"
        )))
    }
}

impl fmt::Display for OmxIndexRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Standard(idx) => f.write_str(idx.name()),
            Self::KhronosExtension(raw) => write!(f, "OMX_IndexKhronosExtension(0x{raw:08X})"),
            Self::Vendor(raw) => write!(f, "OMX_IndexVendor(0x{raw:08X})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_and_c_aliases_match_upstream_header() {
        assert_eq!(OMX_IndexComponentStartUnused.as_u32(), 0x0100_0000);
        assert_eq!(OMX_IndexParamStandardComponentRole.as_u32(), 0x0100_0017);
        assert_eq!(OMX_IndexPortStartUnused.as_u32(), 0x0200_0000);
        assert_eq!(OMX_IndexParamCompBufferSupplier.as_u32(), 0x0200_0002);
        assert_eq!(OMX_IndexReservedStartUnused.as_u32(), 0x0300_0000);
        assert_eq!(OMX_IndexAudioStartUnused.as_u32(), 0x0400_0000);
        assert_eq!(OMX_IndexConfigAudioChannelVolume.as_u32(), 0x0400_002F);
        assert_eq!(OMX_IndexImageStartUnused.as_u32(), 0x0500_0000);
        assert_eq!(OMX_IndexConfigFlashControl.as_u32(), 0x0500_0007);
        assert_eq!(OMX_IndexVideoStartUnused.as_u32(), 0x0600_0000);
        assert_eq!(OMX_IndexConfigVideoNalSize.as_u32(), 0x0600_001A);
        assert_eq!(OMX_IndexCommonStartUnused.as_u32(), 0x0700_0000);
        assert_eq!(OMX_IndexConfigCommonTransitionEffect.as_u32(), 0x0700_0022);
        assert_eq!(OMX_IndexOtherStartUnused.as_u32(), 0x0800_0000);
        assert_eq!(OMX_IndexConfigOtherStats.as_u32(), 0x0800_0003);
        assert_eq!(OMX_IndexTimeStartUnused.as_u32(), 0x0900_0000);
        assert_eq!(OMX_IndexConfigTimeSeekMode.as_u32(), 0x0900_000B);
        assert_eq!(OMX_IndexKhronosExtensions.as_u32(), 0x6F00_0000);
        assert_eq!(OMX_IndexVendorStartUnused.as_u32(), 0x7F00_0000);
        assert_eq!(OMX_IndexMax.as_u32(), 0x7FFF_FFFF);
    }

    #[test]
    fn roundtrip_from_u32_and_name_across_all_ranges() {
        let ranges = [
            0x0100_0000..=0x0100_0017,
            0x0200_0000..=0x0200_0002,
            0x0300_0000..=0x0300_0000,
            0x0400_0000..=0x0400_002F,
            0x0500_0000..=0x0500_0007,
            0x0600_0000..=0x0600_001A,
            0x0700_0000..=0x0700_0022,
            0x0800_0000..=0x0800_0003,
            0x0900_0000..=0x0900_000B,
        ];
        let mut count = 0usize;
        for range in ranges {
            for raw in range {
                let idx = OmxIndexType::try_from(raw).expect("valid standard OMX index");
                assert_eq!(idx.as_u32(), raw);
                assert_eq!(OmxIndexType::from_name(idx.name()), Some(idx));
                assert_ne!(idx.is_start_marker(), idx.reference_struct().is_some());
                count += 1;
            }
        }
        assert_eq!(count, 162);
        assert!(OmxIndexType::try_from(0x0100_0018).is_err());
        assert!(OmxIndexType::try_from(0x8000_0000).is_err());
    }

    #[test]
    fn index_ref_classifies_extensions_and_vendor_ranges() {
        assert_eq!(
            OmxIndexRef::try_from(0x0600_000D).unwrap(),
            OmxIndexRef::Standard(OmxIndexType::ParamVideoAvc)
        );
        assert_eq!(
            OmxIndexRef::try_from(0x6F00_0042).unwrap(),
            OmxIndexRef::KhronosExtension(0x6F00_0042)
        );
        assert_eq!(
            OmxIndexRef::try_from(0x7F00_0100).unwrap(),
            OmxIndexRef::Vendor(0x7F00_0100)
        );
        assert_eq!(
            OmxIndexRef::try_from(OMX_INDEX_VENDOR_END).unwrap(),
            OmxIndexRef::Vendor(OMX_INDEX_VENDOR_END)
        );
        assert_eq!(
            OmxIndexRef::try_from(0x7FFF_FFFF).unwrap(),
            OmxIndexRef::Standard(OmxIndexType::Max)
        );
        assert!(OmxIndexRef::try_from(0x8000_0000).is_err());
    }

    #[test]
    fn domain_and_param_config_classification_are_consistent() {
        assert_eq!(
            OmxIndexType::ParamPortDefinition.domain(),
            OmxIndexDomain::Port
        );
        assert!(OmxIndexType::ParamPortDefinition.is_param());
        assert!(!OmxIndexType::ParamPortDefinition.is_config());
        assert_eq!(
            OmxIndexType::ParamPortDefinition.reference_struct(),
            Some("OMX_PARAM_PORTDEFINITIONTYPE")
        );

        assert_eq!(
            OmxIndexType::ConfigCommonInputCrop.domain(),
            OmxIndexDomain::Common
        );
        assert!(OmxIndexType::ConfigCommonInputCrop.is_config());
        assert!(!OmxIndexType::ConfigCommonInputCrop.is_param());
        assert_eq!(
            OmxIndexType::ConfigCommonInputCrop.reference_struct(),
            Some("OMX_CONFIG_RECTTYPE")
        );

        assert!(OmxIndexType::AutoPauseAfterCapture.is_config());
        assert!(OmxIndexType::AudioStartUnused.is_start_marker());
        assert!(!OmxIndexType::AudioStartUnused.is_param());
        assert!(!OmxIndexType::AudioStartUnused.is_config());
    }
}
