//! DirectX Generic Video Acceleration (DXVA) GPU/driver decoder blocklist.
//!
//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/dxva_blocklist.c`.
//!
//! Original C provenance:
//! - Copyright © 2018 VLC authors and VideoLAN, VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[allow(unused_imports)]
use crate::prelude::*;

/// PCI vendor ID for Intel GPUs (`GPU_MANUFACTURER_INTEL` in `dxgi_fmt.h`).
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;

/// Windows/DXVA GUID representation (`GUID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct DxvaGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl DxvaGuid {
    /// Constructs a `DxvaGuid` from its standard 32-16-16-64 components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Compares two GUIDs for equality (equivalent to `IsEqualGUID`).
    pub const fn is_equal(&self, other: &Self) -> bool {
        self.data1 == other.data1
            && self.data2 == other.data2
            && self.data3 == other.data3
            && self.data4[0] == other.data4[0]
            && self.data4[1] == other.data4[1]
            && self.data4[2] == other.data4[2]
            && self.data4[3] == other.data4[3]
            && self.data4[4] == other.data4[4]
            && self.data4[5] == other.data4[5]
            && self.data4[6] == other.data4[6]
            && self.data4[7] == other.data4[7]
    }
}

pub const DXVA2_ModeMPEG2_VLD: DxvaGuid = DxvaGuid::new(
    0xee27417f,
    0x5e28,
    0x4e65,
    [0xbe, 0xea, 0x1d, 0x26, 0xb5, 0x08, 0xad, 0xc9],
);
pub const DXVA_ModeMPEG2and1_VLD: DxvaGuid = DxvaGuid::new(
    0x86695f12,
    0x340e,
    0x4f04,
    [0x9f, 0xd3, 0x92, 0x53, 0xdd, 0x32, 0x74, 0x60],
);
pub const DXVA_ModeH264_E: DxvaGuid = DxvaGuid::new(
    0x1b81be68,
    0xa0c7,
    0x11d3,
    [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
);
pub const DXVA_ModeH264_F: DxvaGuid = DxvaGuid::new(
    0x1b81be69,
    0xa0c7,
    0x11d3,
    [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
);
pub const DXVA_Intel_H264_NoFGT_ClearVideo: DxvaGuid = DxvaGuid::new(
    0x604F8E68,
    0x4951,
    0x4c54,
    [0x88, 0xFE, 0xAB, 0xD2, 0x5C, 0x15, 0xB3, 0xD6],
);
pub const DXVA_ModeH264_VLD_WithFMOASO_NoFGT: DxvaGuid = DxvaGuid::new(
    0xd5f04ff9,
    0x3418,
    0x45d8,
    [0x95, 0x61, 0x32, 0xa7, 0x6a, 0xae, 0x2d, 0xdd],
);
pub const DXVA_ModeH264_VLD_NoFGT_Flash: DxvaGuid = DxvaGuid::new(
    0x4245F676,
    0x2BBC,
    0x4166,
    [0xa0, 0xBB, 0x54, 0xE7, 0xB8, 0x49, 0xC3, 0x80],
);
pub const DXVA_ModeVC1_D: DxvaGuid = DxvaGuid::new(
    0x1b81beA3,
    0xa0c7,
    0x11d3,
    [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
);
pub const DXVA_ModeVC1_D2010: DxvaGuid = DxvaGuid::new(
    0x1b81bea4,
    0xa0c7,
    0x11d3,
    [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
);
pub const DXVA_ModeHEVC_VLD_Main10: DxvaGuid = DxvaGuid::new(
    0x107af0e0,
    0xef1a,
    0x4d19,
    [0xab, 0xa8, 0x67, 0xa1, 0x63, 0x07, 0x3d, 0x13],
);
pub const DXVA_ModeHEVC_VLD_Main: DxvaGuid = DxvaGuid::new(
    0x5b11d51b,
    0x2f4c,
    0x4452,
    [0xbc, 0xc3, 0x09, 0xf2, 0xa1, 0x16, 0x0c, 0xc0],
);
pub const DXVA_ModeVP9_VLD_Profile0: DxvaGuid = DxvaGuid::new(
    0x463707f8,
    0xa1d0,
    0x4585,
    [0x87, 0x6d, 0x83, 0xaa, 0x6d, 0x60, 0xb8, 0x9e],
);
pub const DXVA_ModeVP9_VLD_10bit_Profile2: DxvaGuid = DxvaGuid::new(
    0xa4c749ef,
    0x6ecf,
    0x48aa,
    [0x84, 0x48, 0x50, 0xa7, 0xa1, 0x16, 0x5f, 0xf7],
);

/// Minimal `vlc_object` state checked by `directx_va_canUseDecoder`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VlcVaObj {
    pub force: bool,
}

/// Minimal `vlc_va_t` descriptor used to evaluate DXVA decoder blocklist rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VlcVa {
    pub obj: VlcVaObj,
}

/// Driver-version rule for a blocklisted `(deviceID, decoder)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverTestCommand {
    /// Block the decoder regardless of driver version.
    BLAnyDriver,
    /// Block the decoder when `driver_build < driver_build_threshold`.
    /// (`driver_build` is the first driver version known to work.)
    BLBelowBuild,
}

/// Blocklist entry pairing a PCI device ID with blocked decoder GUIDs and driver rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoderBlocklistEntry {
    pub device_id: u32,
    pub decoder_list: &'static [&'static DxvaGuid],
    pub cmd: DriverTestCommand,
    pub driver_build: u32,
}

/// Vendor-level GPU decoder blocklist table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuVendorBlocklist {
    pub vendor: u32,
    pub devices: &'static [DecoderBlocklistEntry],
}

/// Decoders disabled on Intel GPUs with hybrid HEVC decoding (`NoHEVC`).
pub static NoHEVC: &[&DxvaGuid] = &[
    &DXVA_ModeHEVC_VLD_Main,
    &DXVA_ModeHEVC_VLD_Main10,
];

/// All DXVA decoders disabled on legacy GPUs (`AnyDecoder`).
pub static AnyDecoder: &[&DxvaGuid] = &[
    &DXVA2_ModeMPEG2_VLD,
    &DXVA_ModeMPEG2and1_VLD,
    &DXVA_ModeH264_E,
    &DXVA_ModeH264_F,
    &DXVA_Intel_H264_NoFGT_ClearVideo,
    &DXVA_ModeH264_VLD_WithFMOASO_NoFGT,
    &DXVA_ModeH264_VLD_NoFGT_Flash,
    &DXVA_ModeVC1_D,
    &DXVA_ModeVC1_D2010,
    &DXVA_ModeHEVC_VLD_Main,
    &DXVA_ModeHEVC_VLD_Main10,
    &DXVA_ModeVP9_VLD_Profile0,
    &DXVA_ModeVP9_VLD_10bit_Profile2,
];

const fn intel_entry(
    device_id: u32,
    decoder_list: &'static [&'static DxvaGuid],
) -> DecoderBlocklistEntry {
    DecoderBlocklistEntry {
        device_id,
        decoder_list,
        cmd: DriverTestCommand::BLAnyDriver,
        driver_build: 0,
    }
}

/// Blocklisted Intel GPU PCI device IDs (`IntelDevices`).
pub static IntelDevices: &[DecoderBlocklistEntry] = &[
    // Intel Broadwell GPUs with hybrid HEVC
    intel_entry(0x1606, NoHEVC), // HD Graphics
    intel_entry(0x160E, NoHEVC), // HD Graphics
    intel_entry(0x1612, NoHEVC), // HD Graphics 5600
    intel_entry(0x1616, NoHEVC), // HD Graphics 5500
    intel_entry(0x161A, NoHEVC), // HD Graphics P5700
    intel_entry(0x161E, NoHEVC), // HD Graphics 5300
    intel_entry(0x1622, NoHEVC), // Iris Pro Graphics 6200
    intel_entry(0x1626, NoHEVC), // HD Graphics 6000
    intel_entry(0x162A, NoHEVC), // Iris Pro Graphics P6300
    intel_entry(0x162B, NoHEVC), // Iris Graphics 6100

    intel_entry(0x0402, NoHEVC), // HD Graphics
    intel_entry(0x0406, NoHEVC), // HD Graphics
    intel_entry(0x040A, NoHEVC), // HD Graphics
    intel_entry(0x0412, NoHEVC), // HD Graphics 4600
    intel_entry(0x0416, NoHEVC), // HD Graphics 4600
    intel_entry(0x041E, NoHEVC), // HD Graphics 4400
    intel_entry(0x041A, NoHEVC), // HD Graphics P4600/P4700

    intel_entry(0x0A06, NoHEVC), // HD Graphics
    intel_entry(0x0A0E, NoHEVC), // HD Graphics
    intel_entry(0x0A16, NoHEVC), // HD Graphics Family
    intel_entry(0x0A1E, NoHEVC), // HD Graphics Family
    intel_entry(0x0A26, NoHEVC), // HD Graphics 5000
    intel_entry(0x0A2E, NoHEVC), // Iris(TM) Graphics 5100

    intel_entry(0x0D22, NoHEVC), // Iris(TM) Pro Graphics 5200
    intel_entry(0x0D26, NoHEVC), // Iris(TM) Pro Graphics 5200

    // Intel Eaglelake/GMA X4500 too old to decode properly
    intel_entry(0x2A42, AnyDecoder), // Mobile Intel(R) 4 Series Express Chipset Family
    intel_entry(0x2A43, AnyDecoder), // Mobile Intel(R) 4 Series Express Chipset Family
    intel_entry(0x2E02, AnyDecoder), // Intel(R) 4 Series Internal Chipset
    intel_entry(0x2E03, AnyDecoder), // Intel(R) 4 Series Internal Chipset
    intel_entry(0x2E12, AnyDecoder), // Intel(R) Q45/Q43 Express Chipset
    intel_entry(0x2E13, AnyDecoder), // Intel(R) Q45/Q43 Express Chipset
    intel_entry(0x2E22, AnyDecoder), // Intel(R) G45/G43 Express Chipset
    intel_entry(0x2E23, AnyDecoder), // Intel(R) G45/G43 Express Chipset
    intel_entry(0x2E32, AnyDecoder), // Intel(R) G41 Express Chipset
    intel_entry(0x2E33, AnyDecoder), // Intel(R) G41 Express Chipset
    intel_entry(0x2E42, AnyDecoder), // Intel(R) B43 Express Chipset
    intel_entry(0x2E43, AnyDecoder), // Intel(R) B43 Express Chipset
    intel_entry(0x2E92, AnyDecoder), // Intel(R) B43 Express Chipset
    intel_entry(0x2E93, AnyDecoder), // Intel(R) B43 Express Chipset

    intel_entry(0x29D3, AnyDecoder), // Intel(R) Q33 Express Chipset Family
    intel_entry(0x29D2, AnyDecoder), // Intel(R) Q33 Express Chipset Family
    intel_entry(0x29B3, AnyDecoder), // Intel(R) Q35 Express Chipset Family
    intel_entry(0x29B2, AnyDecoder), // Intel(R) Q35 Express Chipset Family
    intel_entry(0x29C3, AnyDecoder), // Intel(R) G33/G31 Express Chipset Family
    intel_entry(0x29C2, AnyDecoder), // Intel(R) G33/G31 Express Chipset Family
    intel_entry(0x2A13, AnyDecoder), // Mobile Intel(R) 965 Express Chipset Family
    intel_entry(0x2A12, AnyDecoder), // Mobile Intel(R) 965 Express Chipset Family
    intel_entry(0x2A03, AnyDecoder), // Mobile Intel(R) 965 Express Chipset Family
    intel_entry(0x2A02, AnyDecoder), // Mobile Intel(R) 965 Express Chipset Family
    intel_entry(0x2973, AnyDecoder), // Intel(R)  946GZ Express Chipset Family
    intel_entry(0x2972, AnyDecoder), // Intel(R)  946GZ Express Chipset Family
    intel_entry(0x29A3, AnyDecoder), // Intel(R)  G965 Express Chipset Family
    intel_entry(0x29A2, AnyDecoder), // Intel(R)  G965 Express Chipset Family
    intel_entry(0x2993, AnyDecoder), // Intel(R)  Q965/Q963 Express Chipset Family
    intel_entry(0x2992, AnyDecoder), // Intel(R)  Q965/Q963 Express Chipset Family
    intel_entry(0x2983, AnyDecoder), // Intel(R)  G35 Express Chipset Family
    intel_entry(0x2982, AnyDecoder), // Intel(R)  G35 Express Chipset Family
    intel_entry(0x2772, AnyDecoder), // Intel(R) 82945G Express Chipset Family
    intel_entry(0x2776, AnyDecoder), // Intel(R) 82945G Express Chipset Family
    intel_entry(0x27A2, AnyDecoder), // Mobile Intel(R) 945 Express Chipset Family
    intel_entry(0x27A6, AnyDecoder), // Mobile Intel(R) 945 Express Chipset Family
    intel_entry(0x27AE, AnyDecoder), // Mobile Intel(R) 945 Express Chipset Family
];

/// Global GPU decoder blocklist indexed by PCI vendor ID (`gpu_blacklist`).
pub static gpu_blacklist: &[GpuVendorBlocklist] = &[GpuVendorBlocklist {
    vendor: GPU_MANUFACTURER_INTEL,
    devices: IntelDevices,
}];

/// Checks whether a given DXVA decoder GUID is allowed on `(vendor_id, device_id, driver_build)`.
///
/// Mirrors `directx_va_canUseDecoder` in `modules/codec/avcodec/dxva_blocklist.c`
/// over an explicit blocklist slice.
pub fn can_use_decoder_with_list(
    va: &VlcVa,
    vendor_id: u32,
    device_id: u32,
    codec: &DxvaGuid,
    driver_build: u32,
    blacklist: &[GpuVendorBlocklist],
) -> bool {
    if va.obj.force {
        return true;
    }

    for vendor_entry in blacklist {
        if vendor_entry.vendor == vendor_id {
            for device in vendor_entry.devices {
                if device.device_id == 0 {
                    break;
                }
                if device.device_id == device_id {
                    for &guid in device.decoder_list {
                        if codec.is_equal(guid) {
                            match device.cmd {
                                DriverTestCommand::BLAnyDriver => return false,
                                DriverTestCommand::BLBelowBuild => {
                                    if driver_build < device.driver_build {
                                        return false;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    return true;
                }
            }
            break;
        }
    }

    true
}

/// Checks whether a DXVA decoder GUID may be used on the specified GPU and driver build.
///
/// Exact pure-Rust counterpart to C `directx_va_canUseDecoder`.
pub fn directx_va_canUseDecoder(
    va: &VlcVa,
    vendor_id: u32,
    device_id: u32,
    codec: &DxvaGuid,
    driver_build: u32,
) -> bool {
    can_use_decoder_with_list(va, vendor_id, device_id, codec, driver_build, gpu_blacklist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadwell_blocks_hevc_only_unless_forced() {
        let va = VlcVa::default();
        let va_forced = VlcVa {
            obj: VlcVaObj { force: true },
        };

        assert!(!directx_va_canUseDecoder(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x1616,
            &DXVA_ModeHEVC_VLD_Main,
            0,
        ));
        assert!(!directx_va_canUseDecoder(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x0D26,
            &DXVA_ModeHEVC_VLD_Main10,
            9999,
        ));
        assert!(directx_va_canUseDecoder(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x1616,
            &DXVA_ModeH264_E,
            0,
        ));
        assert!(directx_va_canUseDecoder(
            &va_forced,
            GPU_MANUFACTURER_INTEL,
            0x1616,
            &DXVA_ModeHEVC_VLD_Main,
            0,
        ));
    }

    #[test]
    fn legacy_intel_gma_blocks_all_listed_decoders() {
        let va = VlcVa::default();

        for guid in AnyDecoder {
            assert!(
                !directx_va_canUseDecoder(
                    &va,
                    GPU_MANUFACTURER_INTEL,
                    0x2A42,
                    guid,
                    5000,
                ),
                "expected {guid:?} to be blocked on 0x2A42"
            );
        }
        assert_eq!(IntelDevices.len(), 62);
    }

    #[test]
    fn unknown_vendor_or_device_is_allowed() {
        let va = VlcVa::default();

        assert!(directx_va_canUseDecoder(
            &va,
            0x10DE,
            0x1616,
            &DXVA_ModeHEVC_VLD_Main,
            0,
        ));
        assert!(directx_va_canUseDecoder(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x9999,
            &DXVA_ModeHEVC_VLD_Main,
            0,
        ));
    }

    #[test]
    fn below_build_rule_checks_driver_threshold() {
        static TEST_DECODERS: &[&DxvaGuid] = &[&DXVA_ModeVP9_VLD_Profile0];
        static TEST_DEVICES: &[DecoderBlocklistEntry] = &[DecoderBlocklistEntry {
            device_id: 0x1234,
            decoder_list: TEST_DECODERS,
            cmd: DriverTestCommand::BLBelowBuild,
            driver_build: 4500,
        }];
        static TEST_LIST: &[GpuVendorBlocklist] = &[GpuVendorBlocklist {
            vendor: GPU_MANUFACTURER_INTEL,
            devices: TEST_DEVICES,
        }];

        let va = VlcVa::default();
        assert!(!can_use_decoder_with_list(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x1234,
            &DXVA_ModeVP9_VLD_Profile0,
            4499,
            TEST_LIST,
        ));
        assert!(can_use_decoder_with_list(
            &va,
            GPU_MANUFACTURER_INTEL,
            0x1234,
            &DXVA_ModeVP9_VLD_Profile0,
            4500,
            TEST_LIST,
        ));
    }
}
