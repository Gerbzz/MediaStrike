//! Pure-Rust port of `videolan/vlc` `modules/gui/eject.c` — CD/DVD-ROM ejection handling functions.
//!
//! Upstream provenance:
//! - File: `modules/gui/eject.c`
//! - Copyright (C) 2001-2011 the VideoLAN team
//! - Authors: Julien Blache (Linux), Jon Lech Johansen (Darwin), Gildas Bazin (Win32)
//! - License: GPL-2.0-or-later

use std::fmt;

use crate::prelude::*;

/// SCSI CDB opcode: Allow Medium Removal (`ALLOW_MEDIUM_REMOVAL` in `<scsi/scsi.h>`).
pub const ALLOW_MEDIUM_REMOVAL: u8 = 0x1E;

/// SCSI CDB opcode: Start/Stop Unit (`START_STOP` in `<scsi/scsi.h>`).
pub const START_STOP: u8 = 0x1B;

/// `START_STOP` byte-4 parameter: start / spin up unit.
pub const START_STOP_START: u8 = 1;

/// `START_STOP` byte-4 parameter: LoEj=1, Start=0 (eject medium).
pub const START_STOP_EJECT: u8 = 2;

/// Fixed command buffer size in `struct sdata` (`char cmd[256]`).
pub const SCSI_CMD_LEN: usize = 256;

/// Linux `<scsi/scsi_ioctl.h>` `SCSI_IOCTL_SEND_COMMAND` request code.
pub const SCSI_IOCTL_SEND_COMMAND: u32 = 0x0001;

/// Linux `<linux/cdrom.h>` `CDROMEJECT` ioctl request code.
pub const CDROMEJECT: u32 = 0x5309;

/// Linux `<linux/fs.h>` / `<sys/mount.h>` `BLKRRPART` ioctl request code.
pub const BLKRRPART: u32 = 0x125F;

/// POSIX `O_RDONLY` flag used with `vlc_open`.
pub const O_RDONLY_FLAG: u32 = 0x0000;

/// POSIX `O_NONBLOCK` flag used with `vlc_open` on Linux/BSD.
pub const O_NONBLOCK_FLAG: u32 = 0x0800;

/// Win32 MCI command: `MCI_OPEN`.
pub const MCI_OPEN: u32 = 0x0803;

/// Win32 MCI command: `MCI_CLOSE`.
pub const MCI_CLOSE: u32 = 0x0804;

/// Win32 MCI command: `MCI_SET`.
pub const MCI_SET: u32 = 0x080D;

/// Win32 MCI open flag: `MCI_OPEN_TYPE`.
pub const MCI_OPEN_TYPE: u32 = 0x0000_2000;

/// Win32 MCI open flag: `MCI_OPEN_ELEMENT`.
pub const MCI_OPEN_ELEMENT: u32 = 0x0000_0200;

/// Win32 MCI open flag: `MCI_OPEN_TYPE_ID`.
pub const MCI_OPEN_TYPE_ID: u32 = 0x0000_1000;

/// Win32 MCI open flag: `MCI_OPEN_SHAREABLE`.
pub const MCI_OPEN_SHAREABLE: u32 = 0x0000_0100;

/// Win32 MCI set flag: `MCI_SET_DOOR_OPEN`.
pub const MCI_SET_DOOR_OPEN: u32 = 0x0000_0100;

/// Win32 MCI flag: `MCI_WAIT`.
pub const MCI_WAIT: u32 = 0x0000_0002;

/// Win32 MCI device type: `MCI_DEVTYPE_CD_AUDIO`.
pub const MCI_DEVTYPE_CD_AUDIO: u32 = 516;

/// Combined MCI open flags used by `intf_Eject` on Win32.
pub const WIN32_MCI_OPEN_FLAGS: u32 =
    MCI_OPEN_TYPE | MCI_OPEN_TYPE_ID | MCI_OPEN_ELEMENT | MCI_OPEN_SHAREABLE;

/// Linux `struct sdata` passed to `SCSI_IOCTL_SEND_COMMAND` in `EjectSCSI`.
#[derive(Clone, Eq, PartialEq)]
pub struct ScsiIoctlData {
    pub inlen: i32,
    pub outlen: i32,
    pub cmd: [u8; SCSI_CMD_LEN],
}

impl Default for ScsiIoctlData {
    fn default() -> Self {
        Self {
            inlen: 0,
            outlen: 0,
            cmd: [0u8; SCSI_CMD_LEN],
        }
    }
}

impl fmt::Debug for ScsiIoctlData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScsiIoctlData")
            .field("inlen", &self.inlen)
            .field("outlen", &self.outlen)
            .field("cdb6", &self.cdb6())
            .finish()
    }
}

impl ScsiIoctlData {
    /// Creates a zeroed SCSI ioctl command packet.
    pub const fn new() -> Self {
        Self {
            inlen: 0,
            outlen: 0,
            cmd: [0u8; SCSI_CMD_LEN],
        }
    }

    /// Builds the 6-byte `ALLOW_MEDIUM_REMOVAL` command (`cmd = [0x1E, 0, 0, 0, 0, 0]`).
    pub const fn allow_medium_removal() -> Self {
        let mut pkt = Self::new();
        pkt.cmd[0] = ALLOW_MEDIUM_REMOVAL;
        pkt
    }

    /// Builds the 6-byte `START_STOP` command (`cmd = [0x1B, 0, 0, 0, param, 0]`).
    pub const fn start_stop(param: u8) -> Self {
        let mut pkt = Self::new();
        pkt.cmd[0] = START_STOP;
        pkt.cmd[4] = param;
        pkt
    }

    /// Returns the 6-byte SCSI Command Descriptor Block (CDB) prefix.
    pub const fn cdb6(&self) -> [u8; 6] {
        [
            self.cmd[0],
            self.cmd[1],
            self.cmd[2],
            self.cmd[3],
            self.cmd[4],
            self.cmd[5],
        ]
    }
}

/// Win32 `MCI_OPEN_PARMSA` equivalent for opening a CD/DVD drive via MCI.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MciOpenParams {
    pub device_id: u32,
    pub device_type_id: u32,
    pub element_name: String,
    pub flags: u32,
}

/// Diagnostic log level matching VLC's `msg_Warn` and `msg_Err` calls in `eject.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EjectLogLevel {
    Warn,
    Err,
}

/// Recorded log message emitted during an eject operation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EjectLogEntry {
    pub level: EjectLogLevel,
    pub message: String,
}

/// Target platform branch mirroring the preprocessor `#if` structure in `eject.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EjectPlatform {
    Win32,
    Linux,
    DvdIoctl,
    Unsupported,
}

impl EjectPlatform {
    /// Returns the compile-time host platform classification matching `eject.c`.
    pub const fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Win32
        }
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            Self::Unsupported
        }
    }
}

/// Safe platform I/O abstraction for optical disc ejection (`eject.c`).
pub trait EjectDeviceIo {
    /// Mirrors `vlc_open(psz_device, O_RDONLY | O_NONBLOCK)`.
    fn open_device(&mut self, device: &str, flags: u32) -> VlcResult<i32>;

    /// Mirrors `vlc_close(fd)`.
    fn close_device(&mut self, fd: i32);

    /// Mirrors `ioctl(fd, CDROMEJECT, 0)`.
    fn ioctl_cdrom_eject(&mut self, fd: i32) -> VlcResult<()>;

    /// Mirrors `ioctl(fd, SCSI_IOCTL_SEND_COMMAND, &scsi_cmd)`.
    fn ioctl_scsi_send_command(&mut self, fd: i32, cmd: &ScsiIoctlData) -> VlcResult<()>;

    /// Mirrors `ioctl(fd, BLKRRPART)`.
    fn ioctl_blkrrpart(&mut self, fd: i32) -> VlcResult<()>;

    /// Mirrors `mciSendCommandA(0, MCI_OPEN, flags, &op)`.
    fn mci_open(&mut self, params: &mut MciOpenParams) -> VlcResult<()>;

    /// Mirrors `mciSendCommand(op.wDeviceID, MCI_SET, MCI_SET_DOOR_OPEN, 0)`.
    fn mci_set_door_open(&mut self, device_id: u32) -> VlcResult<()>;

    /// Mirrors `mciSendCommand(op.wDeviceID, MCI_CLOSE, MCI_WAIT, 0)`.
    fn mci_close(&mut self, device_id: u32) -> VlcResult<()>;

    /// Mirrors `msg_Warn` / `msg_Err`.
    fn log(&mut self, level: EjectLogLevel, message: String);
}

/// Recorded operation performed against an [`EjectDeviceIo`] backend.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EjectIoOp {
    Open { device: String, flags: u32, fd: i32 },
    Close { fd: i32 },
    CdromEject { fd: i32 },
    ScsiSend { fd: i32, cdb6: [u8; 6] },
    BlkRrPart { fd: i32 },
    MciOpen { element_name: String, flags: u32, device_id: u32 },
    MciSetDoorOpen { device_id: u32 },
    MciClose { device_id: u32 },
}

/// Deterministic in-memory [`EjectDeviceIo`] backend for testing and dry-run verification.
#[derive(Debug, Clone)]
pub struct SimulatedEjectBackend {
    pub next_fd: i32,
    pub next_mci_id: u32,
    pub fail_open: bool,
    pub fail_cdrom_eject: bool,
    /// 1-based index of the SCSI command in `EjectSCSI` to fail (`1..=3`), if any.
    pub fail_scsi_step: Option<usize>,
    pub fail_blkrrpart: bool,
    pub fail_mci_open: bool,
    pub ops: Vec<EjectIoOp>,
    pub logs: Vec<EjectLogEntry>,
    scsi_step_counter: usize,
}

impl Default for SimulatedEjectBackend {
    fn default() -> Self {
        Self {
            next_fd: 3,
            next_mci_id: 1,
            fail_open: false,
            fail_cdrom_eject: false,
            fail_scsi_step: None,
            fail_blkrrpart: false,
            fail_mci_open: false,
            ops: Vec::new(),
            logs: Vec::new(),
            scsi_step_counter: 0,
        }
    }
}

impl EjectDeviceIo for SimulatedEjectBackend {
    fn open_device(&mut self, device: &str, flags: u32) -> VlcResult<i32> {
        if self.fail_open {
            return Err(VlcError::Io(format!("failed to open {device}")));
        }
        let fd = self.next_fd;
        self.next_fd += 1;
        self.ops.push(EjectIoOp::Open {
            device: device.to_string(),
            flags,
            fd,
        });
        Ok(fd)
    }

    fn close_device(&mut self, fd: i32) {
        self.ops.push(EjectIoOp::Close { fd });
    }

    fn ioctl_cdrom_eject(&mut self, fd: i32) -> VlcResult<()> {
        self.ops.push(EjectIoOp::CdromEject { fd });
        if self.fail_cdrom_eject {
            Err(VlcError::Generic("CDROMEJECT ioctl failed".to_string()))
        } else {
            Ok(())
        }
    }

    fn ioctl_scsi_send_command(&mut self, fd: i32, cmd: &ScsiIoctlData) -> VlcResult<()> {
        self.scsi_step_counter += 1;
        self.ops.push(EjectIoOp::ScsiSend {
            fd,
            cdb6: cmd.cdb6(),
        });
        if self.fail_scsi_step == Some(self.scsi_step_counter) {
            Err(VlcError::Generic(format!(
                "SCSI_IOCTL_SEND_COMMAND failed at step {}",
                self.scsi_step_counter
            )))
        } else {
            Ok(())
        }
    }

    fn ioctl_blkrrpart(&mut self, fd: i32) -> VlcResult<()> {
        self.ops.push(EjectIoOp::BlkRrPart { fd });
        if self.fail_blkrrpart {
            Err(VlcError::Generic("BLKRRPART ioctl failed".to_string()))
        } else {
            Ok(())
        }
    }

    fn mci_open(&mut self, params: &mut MciOpenParams) -> VlcResult<()> {
        if self.fail_mci_open {
            return Err(VlcError::Generic("MCI_OPEN failed".to_string()));
        }
        let device_id = self.next_mci_id;
        self.next_mci_id += 1;
        params.device_id = device_id;
        self.ops.push(EjectIoOp::MciOpen {
            element_name: params.element_name.clone(),
            flags: params.flags,
            device_id,
        });
        Ok(())
    }

    fn mci_set_door_open(&mut self, device_id: u32) -> VlcResult<()> {
        self.ops.push(EjectIoOp::MciSetDoorOpen { device_id });
        Ok(())
    }

    fn mci_close(&mut self, device_id: u32) -> VlcResult<()> {
        self.ops.push(EjectIoOp::MciClose { device_id });
        Ok(())
    }

    fn log(&mut self, level: EjectLogLevel, message: String) {
        self.logs.push(EjectLogEntry { level, message });
    }
}

/// Formats the Win32 MCI drive element string (`"X:"`) from `psz_device` (`psz_drive[0] = psz_device[0]`).
pub fn format_win32_drive(device: &str) -> VlcResult<String> {
    let first = device
        .chars()
        .next()
        .ok_or_else(|| VlcError::InvalidArg("device path must not be empty".to_string()))?;
    if !first.is_ascii_alphabetic() {
        return Err(VlcError::InvalidArg(format!(
            "invalid Win32 drive letter in device {device:?}"
        )));
    }
    Ok(format!("{first}:"))
}

/// Constructs the `MCI_OPEN_PARMSA` descriptor used on Win32.
pub fn build_win32_mci_open(device: &str) -> VlcResult<MciOpenParams> {
    let element_name = format_win32_drive(device)?;
    Ok(MciOpenParams {
        device_id: 0,
        device_type_id: MCI_DEVTYPE_CD_AUDIO,
        element_name,
        flags: WIN32_MCI_OPEN_FLAGS,
    })
}

/// Returns the 3 SCSI CDB packets sent in order by `EjectSCSI`.
pub const fn build_scsi_eject_sequence() -> [ScsiIoctlData; 3] {
    [
        ScsiIoctlData::allow_medium_removal(),
        ScsiIoctlData::start_stop(START_STOP_START),
        ScsiIoctlData::start_stop(START_STOP_EJECT),
    ]
}

/// Ejects the CD/DVD using SCSI commands (`EjectSCSI` in `modules/gui/eject.c`).
pub fn eject_scsi<B: EjectDeviceIo>(backend: &mut B, fd: i32) -> VlcResult<()> {
    for scsi_cmd in build_scsi_eject_sequence() {
        backend.ioctl_scsi_send_command(fd, &scsi_cmd)?;
    }

    // Force kernel to reread partition table when new disc inserted;
    // upstream eject.c ignores the return value of ioctl(i_fd, BLKRRPART).
    let _ = backend.ioctl_blkrrpart(fd);
    Ok(())
}

/// Ejects the optical disc in `device` using the supplied platform and backend (`intf_Eject`).
pub fn intf_eject_with_backend<B: EjectDeviceIo>(
    backend: &mut B,
    platform: EjectPlatform,
    device: &str,
) -> VlcResult<()> {
    match platform {
        EjectPlatform::Win32 => {
            let mut op = build_win32_mci_open(device)?;
            backend.mci_open(&mut op)?;
            let _ = backend.mci_set_door_open(op.device_id);
            let _ = backend.mci_close(op.device_id);
            Ok(())
        }
        EjectPlatform::Linux | EjectPlatform::DvdIoctl => {
            let fd = match backend.open_device(device, O_RDONLY_FLAG | O_NONBLOCK_FLAG) {
                Ok(fd) => fd,
                Err(_) => {
                    backend.log(
                        EjectLogLevel::Err,
                        format!("could not open device {device}"),
                    );
                    return Err(VlcError::Generic(format!("could not open device {device}")));
                }
            };

            let eject_res = if platform == EjectPlatform::Linux {
                match backend.ioctl_cdrom_eject(fd) {
                    Ok(()) => Ok(()),
                    Err(_) => eject_scsi(backend, fd),
                }
            } else {
                backend.ioctl_cdrom_eject(fd)
            };

            if eject_res.is_err() {
                backend.log(EjectLogLevel::Err, format!("could not eject {device}"));
                backend.close_device(fd);
                return Err(VlcError::Generic(format!("could not eject {device}")));
            }

            backend.close_device(fd);
            Ok(())
        }
        EjectPlatform::Unsupported => {
            backend.log(
                EjectLogLevel::Warn,
                "CD-Rom ejection unsupported on this platform".to_string(),
            );
            Err(VlcError::Unsupported(
                "CD-Rom ejection unsupported on this platform".to_string(),
            ))
        }
    }
}

/// Validates and prepares optical disc ejection for the current host platform.
///
/// Because safe pure Rust (`crate::prelude::*` + `std`) cannot issue raw OS `ioctl` or
/// Win32 `mciSendCommandA` syscalls without `unsafe` FFI, callers with a live device handle
/// should supply a platform [`EjectDeviceIo`] implementation to [`intf_eject_with_backend`].
pub fn intf_eject(device: &str) -> VlcResult<()> {
    if device.is_empty() {
        return Err(VlcError::InvalidArg(
            "device path must not be empty".to_string(),
        ));
    }

    match EjectPlatform::current() {
        EjectPlatform::Win32 => {
            let _ = build_win32_mci_open(device)?;
            Err(VlcError::Unsupported(
                "Win32 MCI eject requires a native EjectDeviceIo backend".to_string(),
            ))
        }
        EjectPlatform::Linux | EjectPlatform::DvdIoctl => Err(VlcError::Unsupported(
            "POSIX ioctl eject requires a native EjectDeviceIo backend".to_string(),
        )),
        EjectPlatform::Unsupported => Err(VlcError::Unsupported(
            "CD-Rom ejection unsupported on this platform".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scsi_command_packets() {
        let seq = build_scsi_eject_sequence();
        assert_eq!(seq[0].inlen, 0);
        assert_eq!(seq[0].outlen, 0);
        assert_eq!(seq[0].cdb6(), [ALLOW_MEDIUM_REMOVAL, 0, 0, 0, 0, 0]);
        assert_eq!(seq[1].cdb6(), [START_STOP, 0, 0, 0, START_STOP_START, 0]);
        assert_eq!(seq[2].cdb6(), [START_STOP, 0, 0, 0, START_STOP_EJECT, 0]);
    }

    #[test]
    fn test_linux_atapi_eject_success() {
        let mut backend = SimulatedEjectBackend::default();
        intf_eject_with_backend(&mut backend, EjectPlatform::Linux, "/dev/sr0")
            .expect("ATAPI eject should succeed");

        assert_eq!(
            backend.ops,
            vec![
                EjectIoOp::Open {
                    device: "/dev/sr0".to_string(),
                    flags: O_RDONLY_FLAG | O_NONBLOCK_FLAG,
                    fd: 3,
                },
                EjectIoOp::CdromEject { fd: 3 },
                EjectIoOp::Close { fd: 3 },
            ]
        );
        assert!(backend.logs.is_empty());
    }

    #[test]
    fn test_linux_atapi_fallback_to_scsi_success() {
        let mut backend = SimulatedEjectBackend {
            fail_cdrom_eject: true,
            fail_blkrrpart: true, // Ignored per upstream eject.c
            ..Default::default()
        };

        intf_eject_with_backend(&mut backend, EjectPlatform::Linux, "/dev/cdrom")
            .expect("SCSI fallback should succeed even if BLKRRPART fails");

        assert_eq!(
            backend.ops,
            vec![
                EjectIoOp::Open {
                    device: "/dev/cdrom".to_string(),
                    flags: O_RDONLY_FLAG | O_NONBLOCK_FLAG,
                    fd: 3,
                },
                EjectIoOp::CdromEject { fd: 3 },
                EjectIoOp::ScsiSend {
                    fd: 3,
                    cdb6: [ALLOW_MEDIUM_REMOVAL, 0, 0, 0, 0, 0],
                },
                EjectIoOp::ScsiSend {
                    fd: 3,
                    cdb6: [START_STOP, 0, 0, 0, 1, 0],
                },
                EjectIoOp::ScsiSend {
                    fd: 3,
                    cdb6: [START_STOP, 0, 0, 0, 2, 0],
                },
                EjectIoOp::BlkRrPart { fd: 3 },
                EjectIoOp::Close { fd: 3 },
            ]
        );
    }

    #[test]
    fn test_linux_scsi_failure_closes_fd_and_logs() {
        let mut backend = SimulatedEjectBackend {
            fail_cdrom_eject: true,
            fail_scsi_step: Some(2),
            ..Default::default()
        };

        let err = intf_eject_with_backend(&mut backend, EjectPlatform::Linux, "/dev/sr1")
            .expect_err("step 2 SCSI failure must abort eject");

        assert_eq!(err, VlcError::Generic("could not eject /dev/sr1".to_string()));
        assert_eq!(backend.ops.last(), Some(&EjectIoOp::Close { fd: 3 }));
        assert_eq!(
            backend.logs,
            vec![EjectLogEntry {
                level: EjectLogLevel::Err,
                message: "could not eject /dev/sr1".to_string(),
            }]
        );
    }

    #[test]
    fn test_win32_mci_sequence_and_unsupported_platform() {
        let mut backend = SimulatedEjectBackend::default();
        intf_eject_with_backend(&mut backend, EjectPlatform::Win32, "D:\\VIDEO_TS")
            .expect("Win32 MCI eject should succeed");

        assert_eq!(
            backend.ops,
            vec![
                EjectIoOp::MciOpen {
                    element_name: "D:".to_string(),
                    flags: WIN32_MCI_OPEN_FLAGS,
                    device_id: 1,
                },
                EjectIoOp::MciSetDoorOpen { device_id: 1 },
                EjectIoOp::MciClose { device_id: 1 },
            ]
        );

        assert!(format_win32_drive("").is_err());
        assert!(format_win32_drive("1:").is_err());

        let err = intf_eject_with_backend(&mut backend, EjectPlatform::Unsupported, "/dev/sr0")
            .expect_err("unsupported platform should return error");
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(
            backend.logs.last(),
            Some(&EjectLogEntry {
                level: EjectLogLevel::Warn,
                message: "CD-Rom ejection unsupported on this platform".to_string(),
            })
        );
    }
}
