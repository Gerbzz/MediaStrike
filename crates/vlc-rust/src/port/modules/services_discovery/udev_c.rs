//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/udev.c`.
//!
//! Original C header and provenance:
//! - File: `modules/services_discovery/udev.c` ("List of multimedia devices for VLC media player")
//! - Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Ports the udev-based services discovery module for Video4Linux (`v4l`),
//! ALSA capture (`alsa`), and optical discs (`disc`), including module probing,
//! `\xHH` udev property decoding, subsystem MRL/name extraction, and the
//! `dev_t`-keyed device tree add/remove/change state machine.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Input item duration indicating an indefinite/live source (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = VLC_TICK_INVALID;

/// Input item flag indicating a local item (`ITEM_LOCAL`).
pub const ITEM_LOCAL: u32 = 1;

/// VLC probe return code indicating probing should continue (`VLC_PROBE_CONTINUE`).
pub const VLC_PROBE_CONTINUE: i32 = 0;

/// Services discovery category (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    /// Physical / local hardware devices (`SD_CAT_DEVICES`).
    Devices,
    /// Local network services (`SD_CAT_LAN`).
    Lan,
    /// Internet services (`SD_CAT_INTERNET`).
    Internet,
    /// My computer / local folders (`SD_CAT_MYCOMPUTER`).
    MyComputer,
}

/// Input item type (`enum input_item_type_e` subset used by `udev.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    /// Unknown item (`ITEM_TYPE_UNKNOWN`).
    Unknown,
    /// Optical disc (`ITEM_TYPE_DISC`).
    Disc,
    /// Capture / hardware card (`ITEM_TYPE_CARD`).
    Card,
}

/// Entry registered by `vlc_sd_probe_Open`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdProbeEntry {
    pub name: &'static str,
    pub longname: &'static str,
    pub category: SdCategory,
}

/// Descriptor for a `services_discovery` module or submodule in `udev.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UdevModuleDescriptor {
    pub kind: UdevSubsysKind,
    pub shortname: &'static str,
    pub description: &'static str,
    pub shortcuts: &'static [&'static str],
    pub capability: &'static str,
    pub score: i32,
}

/// Supported udev subsystems in `udev.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UdevSubsysKind {
    /// Video4Linux (`"video4linux"`).
    V4l,
    /// Advanced Linux Sound Architecture (`"sound"`).
    Alsa,
    /// Optical discs (`"block"`).
    Disc,
}

impl UdevSubsysKind {
    /// Returns the Linux udev subsystem name matched by the monitor and enumerator.
    pub const fn subsystem_name(self) -> &'static str {
        match self {
            Self::V4l => "video4linux",
            Self::Alsa => "sound",
            Self::Disc => "block",
        }
    }

    /// Returns the human-readable description from `udev.c`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::V4l => "Video capture",
            Self::Alsa => "Audio capture",
            Self::Disc => "Discs",
        }
    }

    /// Returns the VLC input item type created for devices in this subsystem.
    pub const fn item_type(self) -> InputItemType {
        match self {
            Self::V4l | Self::Alsa => InputItemType::Card,
            Self::Disc => InputItemType::Disc,
        }
    }

    /// Returns the static module descriptor for this subsystem.
    pub const fn descriptor(self) -> UdevModuleDescriptor {
        match self {
            Self::V4l => UdevModuleDescriptor {
                kind: Self::V4l,
                shortname: "Video capture",
                description: "Video capture (Video4Linux)",
                shortcuts: &["v4l", "video"],
                capability: "services_discovery",
                score: 0,
            },
            Self::Alsa => UdevModuleDescriptor {
                kind: Self::Alsa,
                shortname: "Audio capture",
                description: "Audio capture (ALSA)",
                shortcuts: &["alsa", "audio"],
                capability: "services_discovery",
                score: 0,
            },
            Self::Disc => UdevModuleDescriptor {
                kind: Self::Disc,
                shortname: "Discs",
                description: "Discs",
                shortcuts: &["disc"],
                capability: "services_discovery",
                score: 0,
            },
        }
    }
}

/// Returns all module/submodule descriptors declared by `udev.c`.
pub const fn udev_module_descriptors() -> [UdevModuleDescriptor; 3] {
    [
        UdevSubsysKind::V4l.descriptor(),
        UdevSubsysKind::Alsa.descriptor(),
        UdevSubsysKind::Disc.descriptor(),
    ]
}

/// Ports `vlc_sd_probe_Open` using caller-supplied environment capabilities.
///
/// Mirrors the C logic:
/// - If udev/netlink monitoring is unavailable (`udev_monitor_available == false`),
///   no entries are added.
/// - Always registers `"v4l"` and `"disc"` under `SdCategory::Devices`.
/// - Registers `"alsa"` only when `alsa_compiled` is true and `"pulselist"`
///   does not exist (`!has_pulselist`).
pub fn vlc_sd_probe_open(
    udev_monitor_available: bool,
    alsa_compiled: bool,
    has_pulselist: bool,
) -> (i32, Vec<SdProbeEntry>) {
    let mut entries = Vec::new();
    if udev_monitor_available {
        entries.push(SdProbeEntry {
            name: "v4l",
            longname: "Video capture",
            category: SdCategory::Devices,
        });
        if alsa_compiled && !has_pulselist {
            entries.push(SdProbeEntry {
                name: "alsa",
                longname: "Audio capture",
                category: SdCategory::Devices,
            });
        }
        entries.push(SdProbeEntry {
            name: "disc",
            longname: "Discs",
            category: SdCategory::Devices,
        });
    }
    (VLC_PROBE_CONTINUE, entries)
}

/// Udev netlink device action (`udev_device_get_action`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum UdevAction {
    #[default]
    None,
    Add,
    Remove,
    Change,
    Other(String),
}

impl UdevAction {
    /// Parses a udev action string (`"add"`, `"remove"`, `"change"`).
    pub fn from_action_str(s: &str) -> Self {
        match s {
            "add" => Self::Add,
            "remove" => Self::Remove,
            "change" => Self::Change,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// Pure-Rust representation of `struct udev_device`.
///
/// Properties are stored in insertion order so iteration matches
/// `udev_device_get_properties_list_entry` while still supporting key lookup.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UdevDevice {
    pub devnum: u64,
    pub subsystem: Option<String>,
    pub syspath: Option<String>,
    pub devpath: Option<String>,
    pub devnode: Option<String>,
    pub action: UdevAction,
    properties: Vec<(String, String)>,
}

impl UdevDevice {
    /// Creates a new device descriptor with the given `dev_t` number.
    pub fn new(devnum: u64) -> Self {
        Self {
            devnum,
            ..Self::default()
        }
    }

    /// Builder helper to set `subsystem`.
    pub fn with_subsystem(mut self, subsystem: impl Into<String>) -> Self {
        self.subsystem = Some(subsystem.into());
        self
    }

    /// Builder helper to set `syspath`.
    pub fn with_syspath(mut self, syspath: impl Into<String>) -> Self {
        self.syspath = Some(syspath.into());
        self
    }

    /// Builder helper to set `devpath`.
    pub fn with_devpath(mut self, devpath: impl Into<String>) -> Self {
        self.devpath = Some(devpath.into());
        self
    }

    /// Builder helper to set `devnode`.
    pub fn with_devnode(mut self, devnode: impl Into<String>) -> Self {
        self.devnode = Some(devnode.into());
        self
    }

    /// Builder helper to set `action`.
    pub fn with_action(mut self, action: UdevAction) -> Self {
        self.action = action;
        self
    }

    /// Sets or updates a udev property (`udev_device_get_property_value`).
    pub fn set_property(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, existing)) = self.properties.iter_mut().find(|(k, _)| k == &key) {
            *existing = value;
        } else {
            self.properties.push((key, value));
        }
    }

    /// Builder helper to add a udev property.
    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.set_property(key, value);
        self
    }

    /// Looks up a udev property value (`udev_device_get_property_value`).
    pub fn property(&self, name: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Iterates properties in list order (`udev_device_get_properties_list_entry`).
    pub fn properties(&self) -> impl Iterator<Item = (&str, &str)> {
        self.properties
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Pure-Rust representation of `input_item_t` produced by `AddDevice`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: u64,
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub flags: u32,
}

/// Event emitted to the services discovery consumer when items are added or removed.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SdEvent {
    AddItem(InputItem),
    RemoveItem { id: u64, mrl: String },
}

/// Entry stored in the `devnum`-ordered tree (`struct device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DeviceEntry {
    pub devnum: u64,
    pub item: InputItem,
    pub attached: bool,
}

/// Optional ALSA card/device friendly-name resolver (replaces `snd_ctl_open` +
/// `snd_ctl_pcm_info` when no system `libasound` handle is bound).
#[derive(Debug, Clone, Default)]
pub struct AlsaNameResolver {
    names: BTreeMap<(u32, u32), String>,
}

impl AlsaNameResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a PCM capture name for `(card, device)` (e.g. `hw:<card>`).
    pub fn insert(&mut self, card: u32, device: u32, name: impl Into<String>) {
        self.names.insert((card, device), name.into());
    }

    /// Resolves the PCM capture name for `(card, device)`.
    pub fn resolve(&self, card: u32, device: u32) -> Option<&str> {
        self.names.get(&(card, device)).map(|s| s.as_str())
    }
}

/// Compares two `dev_t` device numbers (`cmpdev` in `udev.c`).
pub fn cmp_dev(a: u64, b: u64) -> std::cmp::Ordering {
    a.cmp(&b)
}

/// Converts a hexadecimal digit character to its integer value (`hex` in `udev.c`).
pub const fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c + 10 - b'A'),
        b'a'..=b'f' => Some(c + 10 - b'a'),
        _ => None,
    }
}

/// Decodes a udev `\xHH`-encoded byte slice (`decode` in `udev.c`).
pub fn decode_bytes(enc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(enc.len());
    let mut i = 0;
    while i < enc.len() {
        if i + 3 < enc.len() && enc[i] == b'\\' && enc[i + 1] == b'x' {
            if let (Some(h1), Some(h2)) = (hex_digit(enc[i + 2]), hex_digit(enc[i + 3])) {
                out.push((h1 << 4) | h2);
                i += 4;
                continue;
            }
        }
        out.push(enc[i]);
        i += 1;
    }
    out
}

/// Decodes a udev hexadecimal-encoded property string (`decode` in `udev.c`).
pub fn decode(enc: &str) -> String {
    let bytes = decode_bytes(enc.as_bytes());
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Decodes a named property from a `UdevDevice` (`decode_property` in `udev.c`).
pub fn decode_property(dev: &UdevDevice, name: &str) -> Option<String> {
    dev.property(name).map(decode)
}

/// C-compatible `atoi` helper used for udev numeric properties (`ID_CDROM_MEDIA_*`).
pub fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return 0;
    }
    let mut neg = false;
    if bytes[i] == b'-' {
        neg = true;
        i += 1;
    } else if bytes[i] == b'+' {
        i += 1;
    }
    let mut acc: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        acc = acc.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    let signed = if neg { -acc } else { acc };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Converts a local filesystem path and URI scheme into a URI (`vlc_path2uri` in `disc_get_mrl`).
pub fn path_to_uri(path: &str, scheme: &str) -> String {
    let mut out = String::with_capacity(scheme.len() + 3 + path.len());
    out.push_str(scheme);
    out.push_str("://");
    if !path.starts_with('/') {
        out.push('/');
    }
    for &b in path.as_bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

/* ========================= Video4Linux support ========================= */

/// Checks if the V4L device reports legacy V4L1 (`v4l_is_legacy`).
pub fn v4l_is_legacy(dev: &UdevDevice) -> bool {
    dev.property("ID_V4L_VERSION") == Some("1")
}

/// Checks if the V4L device has capture capability (`v4l_can_capture`).
pub fn v4l_can_capture(dev: &UdevDevice) -> bool {
    dev.property("ID_V4L_CAPABILITIES")
        .is_some_and(|caps| caps.contains(":capture:"))
}

/// Returns the V4L2 MRL (`v4l2://<devnode>`) for capture-capable V4L2 devices (`v4l_get_mrl`).
pub fn v4l_get_mrl(dev: &UdevDevice) -> Option<String> {
    if v4l_is_legacy(dev) || !v4l_can_capture(dev) {
        return None;
    }
    dev.devnode.as_deref().map(|node| format!("v4l2://{node}"))
}

/// Returns the V4L device product name (`v4l_get_name`).
pub fn v4l_get_name(dev: &UdevDevice) -> Option<String> {
    dev.property("ID_V4L_PRODUCT").map(str::to_owned)
}

/* ============================= ALSA support ============================ */

/// Parses ALSA `(card, device)` from a udev `devpath` ending in `/pcmC%uD%uc` (`alsa_get_device`).
pub fn alsa_get_device(dev: &UdevDevice) -> Option<(u32, u32)> {
    let devpath = dev.devpath.as_deref()?;
    let slash_idx = devpath.rfind('/')?;
    let leaf = &devpath[slash_idx..];
    let rest = leaf.strip_prefix("/pcmC")?;

    let card_end = rest.bytes().position(|b| !b.is_ascii_digit())?;
    if card_end == 0 {
        return None;
    }
    let card: u32 = rest[..card_end].parse().ok()?;
    let after_card = rest[card_end..].strip_prefix('D')?;

    let dev_end = after_card.bytes().position(|b| !b.is_ascii_digit())?;
    if dev_end == 0 {
        return None;
    }
    let device: u32 = after_card[..dev_end].parse().ok()?;
    let stream_type = after_card.as_bytes().get(dev_end).copied()?;
    if stream_type != b'c' {
        return None;
    }
    Some((card, device))
}

/// Returns the ALSA MRL (`alsa://plughw:<card>,<device>`) (`alsa_get_mrl`).
pub fn alsa_get_mrl(dev: &UdevDevice) -> Option<String> {
    let (card, device) = alsa_get_device(dev)?;
    Some(format!("alsa://plughw:{card},{device}"))
}

/// Returns the ALSA capture device name (`alsa_get_name`).
pub fn alsa_get_name(dev: &UdevDevice, resolver: Option<&AlsaNameResolver>) -> Option<String> {
    let (card, device) = alsa_get_device(dev)?;
    if let Some(res) = resolver {
        if let Some(name) = res.resolve(card, device) {
            return Some(name.to_owned());
        }
    }
    None
}

/* ============================= Discs support =========================== */

/// Returns the optical disc MRL (`cdda://`, `dvd://`, `bluray://`) (`disc_get_mrl`).
///
/// If `ID_CDROM` is set and `ID_CDROM_MEDIA_STATE` is missing, `needs_probe` is
/// set to `true` (corresponding to `vlc_open(node, O_RDONLY); vlc_close(fd);`)
/// and `None` is returned.
pub fn disc_get_mrl_with_probe(dev: &UdevDevice) -> (Option<String>, bool) {
    if dev.property("ID_CDROM").is_none() {
        return (None, false);
    }

    let Some(state) = dev.property("ID_CDROM_MEDIA_STATE") else {
        return (None, dev.devnode.is_some());
    };
    if state == "blank" {
        return (None, false);
    }

    let mut scheme: Option<&'static str> = None;
    if dev
        .property("ID_CDROM_MEDIA_TRACK_COUNT_AUDIO")
        .is_some_and(|v| c_atoi(v) != 0)
    {
        scheme = Some("cdda");
    }
    if dev
        .property("ID_CDROM_MEDIA_DVD")
        .is_some_and(|v| c_atoi(v) != 0)
    {
        scheme = Some("dvd");
    }
    if dev
        .property("ID_CDROM_MEDIA_BD")
        .is_some_and(|v| c_atoi(v) != 0)
    {
        scheme = Some("bluray");
    }

    let Some(scheme) = scheme else {
        return (None, false);
    };
    let Some(node) = dev.devnode.as_deref() else {
        return (None, false);
    };
    (Some(path_to_uri(node, scheme)), false)
}

/// Returns the optical disc MRL (`disc_get_mrl`).
pub fn disc_get_mrl(dev: &UdevDevice) -> Option<String> {
    disc_get_mrl_with_probe(dev).0
}

/// Returns the optical disc display name (`"<label> (<category>)"`) (`disc_get_name`).
pub fn disc_get_name(dev: &UdevDevice) -> Option<String> {
    let mut cat: Option<&'static str> = None;
    for (propname, value) in dev.properties() {
        let Some(suffix) = propname.strip_prefix("ID_CDROM_MEDIA_") else {
            continue;
        };
        if c_atoi(value) == 0 {
            continue;
        }
        if suffix.starts_with("CD") {
            cat = Some("CD");
        } else if suffix.starts_with("DVD") {
            cat = Some("DVD");
        } else if suffix.starts_with("BD") {
            cat = Some("Blu-ray");
        } else if suffix.starts_with("HDDVD") {
            cat = Some("HD DVD");
        }
        if cat.is_some() {
            break;
        }
    }

    let category = cat.unwrap_or("Unknown type");
    let label = decode_property(dev, "ID_FS_LABEL_ENC")?;
    Some(format!("{label} ({category})"))
}

/* ==================== Services Discovery State Machine ================= */

/// Pure-Rust udev services discovery state machine (`services_discovery_t` +
/// `services_discovery_sys_t` in `udev.c`).
#[derive(Debug, Clone)]
pub struct UdevServicesDiscovery {
    subsys: UdevSubsysKind,
    description: &'static str,
    devices: BTreeMap<u64, DeviceEntry>,
    next_item_id: u64,
    alsa_resolver: AlsaNameResolver,
    events: Vec<SdEvent>,
    probed_nodes: Vec<String>,
    monitor_active: bool,
}

impl UdevServicesDiscovery {
    /// Opens a udev services discovery instance for the specified subsystem (`Open`,
    /// `OpenV4L`, `OpenALSA`, `OpenDisc`).
    pub fn open(subsys: UdevSubsysKind) -> Self {
        Self {
            subsys,
            description: subsys.description(),
            devices: BTreeMap::new(),
            next_item_id: 1,
            alsa_resolver: AlsaNameResolver::new(),
            events: Vec::new(),
            probed_nodes: Vec::new(),
            monitor_active: true,
        }
    }

    /// Opens the Video4Linux discovery instance (`OpenV4L`).
    pub fn open_v4l() -> Self {
        Self::open(UdevSubsysKind::V4l)
    }

    /// Opens the ALSA capture discovery instance (`OpenALSA`).
    pub fn open_alsa() -> Self {
        Self::open(UdevSubsysKind::Alsa)
    }

    /// Opens the optical discs discovery instance (`OpenDisc`).
    pub fn open_disc() -> Self {
        Self::open(UdevSubsysKind::Disc)
    }

    /// Returns the active subsystem kind.
    pub const fn subsys(&self) -> UdevSubsysKind {
        self.subsys
    }

    /// Returns the localized description string set on `sd->description`.
    pub const fn description(&self) -> &'static str {
        self.description
    }

    /// Returns whether the netlink monitor state is active.
    pub const fn is_monitor_active(&self) -> bool {
        self.monitor_active
    }

    /// Sets the ALSA control name resolver used by `alsa_get_name`.
    pub fn set_alsa_resolver(&mut self, resolver: AlsaNameResolver) {
        self.alsa_resolver = resolver;
    }

    /// Mutable access to the ALSA control name resolver.
    pub fn alsa_resolver_mut(&mut self) -> &mut AlsaNameResolver {
        &mut self.alsa_resolver
    }

    /// Extracts the MRL for `dev` according to the active subsystem.
    pub fn extract_mrl(&mut self, dev: &UdevDevice) -> Option<String> {
        match self.subsys {
            UdevSubsysKind::V4l => v4l_get_mrl(dev),
            UdevSubsysKind::Alsa => alsa_get_mrl(dev),
            UdevSubsysKind::Disc => {
                let (mrl, needs_probe) = disc_get_mrl_with_probe(dev);
                if needs_probe {
                    if let Some(node) = dev.devnode.as_ref() {
                        self.probed_nodes.push(node.clone());
                    }
                }
                mrl
            }
        }
    }

    /// Extracts the display name for `dev` according to the active subsystem.
    pub fn extract_name(&self, dev: &UdevDevice) -> Option<String> {
        match self.subsys {
            UdevSubsysKind::V4l => v4l_get_name(dev),
            UdevSubsysKind::Alsa => alsa_get_name(dev, Some(&self.alsa_resolver)),
            UdevSubsysKind::Disc => disc_get_name(dev),
        }
    }

    /// Adds or replaces a udev device (`AddDevice`).
    ///
    /// Returns `Ok(true)` if an item was added, `Ok(false)` if the device yielded
    /// no MRL for this subsystem.
    pub fn add_device(&mut self, dev: &UdevDevice) -> VlcResult<bool> {
        let Some(mrl) = self.extract_mrl(dev) else {
            return Ok(false);
        };
        let name = self.extract_name(dev).unwrap_or_else(|| mrl.clone());
        let item = InputItem {
            id: self.next_item_id,
            mrl,
            name,
            duration: INPUT_DURATION_INDEFINITE,
            item_type: self.subsys.item_type(),
            flags: ITEM_LOCAL,
        };
        self.next_item_id = self.next_item_id.saturating_add(1);

        if let Some(existing) = self.devices.remove(&dev.devnum) {
            if existing.attached {
                self.events.push(SdEvent::RemoveItem {
                    id: existing.item.id,
                    mrl: existing.item.mrl,
                });
            }
        }

        self.events.push(SdEvent::AddItem(item.clone()));
        self.devices.insert(
            dev.devnum,
            DeviceEntry {
                devnum: dev.devnum,
                item,
                attached: true,
            },
        );
        Ok(true)
    }

    /// Removes a udev device by `devnum` if present (`RemoveDevice`).
    pub fn remove_device(&mut self, dev: &UdevDevice) -> bool {
        if let Some(existing) = self.devices.remove(&dev.devnum) {
            if existing.attached {
                self.events.push(SdEvent::RemoveItem {
                    id: existing.item.id,
                    mrl: existing.item.mrl,
                });
            }
            true
        } else {
            false
        }
    }

    /// Enumerates an initial batch of devices (`udev_enumerate_scan_devices` loop in `Open`).
    pub fn enumerate_devices<'a, I>(&mut self, devices: I) -> VlcResult<usize>
    where
        I: IntoIterator<Item = &'a UdevDevice>,
    {
        let mut added = 0usize;
        for dev in devices {
            if let Some(subsys) = dev.subsystem.as_deref() {
                if subsys != self.subsys.subsystem_name() {
                    continue;
                }
            }
            if self.add_device(dev)? {
                added += 1;
            }
        }
        Ok(added)
    }

    /// Handles a single udev monitor event (`Run` loop in `udev.c`).
    pub fn handle_event(&mut self, dev: &UdevDevice) -> VlcResult<()> {
        match dev.action {
            UdevAction::Add => {
                let _ = self.add_device(dev)?;
            }
            UdevAction::Remove => {
                let _ = self.remove_device(dev);
            }
            UdevAction::Change => {
                let _ = self.remove_device(dev);
                let _ = self.add_device(dev)?;
            }
            UdevAction::None | UdevAction::Other(_) => {}
        }
        Ok(())
    }

    /// Processes a sequence of udev monitor events.
    pub fn process_events<'a, I>(&mut self, events: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = &'a UdevDevice>,
    {
        for dev in events {
            self.handle_event(dev)?;
        }
        Ok(())
    }

    /// Releases all tracked devices and stops monitoring (`Close` + `tdestroy`).
    pub fn close(&mut self) {
        self.monitor_active = false;
        let old_devices = std::mem::take(&mut self.devices);
        for (_, entry) in old_devices {
            if entry.attached {
                self.events.push(SdEvent::RemoveItem {
                    id: entry.item.id,
                    mrl: entry.item.mrl,
                });
            }
        }
    }

    /// Returns the currently active `DeviceEntry` map ordered by `devnum`.
    pub fn devices(&self) -> &BTreeMap<u64, DeviceEntry> {
        &self.devices
    }

    /// Looks up an active device entry by `devnum`.
    pub fn find_device(&self, devnum: u64) -> Option<&DeviceEntry> {
        self.devices.get(&devnum)
    }

    /// Drains accumulated `SdEvent` notifications.
    pub fn drain_events(&mut self) -> Vec<SdEvent> {
        std::mem::take(&mut self.events)
    }

    /// Returns device nodes that triggered an optical-disc probe (`O_RDONLY` open).
    pub fn probed_nodes(&self) -> &[String] {
        &self.probed_nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_udev_hex_escapes() {
        assert_eq!(decode(r"My\x20Disc\x21"), "My Disc!");
        assert_eq!(decode(r"Caf\xc3\xa9"), "Café");
        // Incomplete or invalid \x sequences remain literal.
        assert_eq!(decode(r"Bad\xZZ\x1"), r"Bad\xZZ\x1");
    }

    #[test]
    fn test_v4l_and_alsa_mrl_and_name_extraction() {
        let v4l_dev = UdevDevice::new(81)
            .with_devnode("/dev/video0")
            .with_property("ID_V4L_VERSION", "2")
            .with_property("ID_V4L_CAPABILITIES", ":capture:streaming:")
            .with_property("ID_V4L_PRODUCT", "HD Pro Webcam");
        assert_eq!(v4l_get_mrl(&v4l_dev).as_deref(), Some("v4l2:///dev/video0"));
        assert_eq!(v4l_get_name(&v4l_dev).as_deref(), Some("HD Pro Webcam"));

        let legacy_v4l = v4l_dev.clone().with_property("ID_V4L_VERSION", "1");
        assert_eq!(v4l_get_mrl(&legacy_v4l), None);

        let alsa_cap = UdevDevice::new(116)
            .with_devpath("/devices/pci0000:00/sound/card2/pcmC2D1c");
        assert_eq!(alsa_get_device(&alsa_cap), Some((2, 1)));
        assert_eq!(alsa_get_mrl(&alsa_cap).as_deref(), Some("alsa://plughw:2,1"));

        let alsa_play = UdevDevice::new(117)
            .with_devpath("/devices/pci0000:00/sound/card2/pcmC2D0p");
        assert_eq!(alsa_get_device(&alsa_play), None);
        assert_eq!(alsa_get_mrl(&alsa_play), None);
    }

    #[test]
    fn test_disc_mrl_name_and_probe() {
        let blank_disc = UdevDevice::new(1100)
            .with_devnode("/dev/sr0")
            .with_property("ID_CDROM", "1")
            .with_property("ID_CDROM_MEDIA_STATE", "blank");
        assert_eq!(disc_get_mrl(&blank_disc), None);

        let unprobed = UdevDevice::new(1101)
            .with_devnode("/dev/sr1")
            .with_property("ID_CDROM", "1");
        assert_eq!(disc_get_mrl_with_probe(&unprobed), (None, true));

        let bd_disc = UdevDevice::new(1102)
            .with_devnode("/dev/sr0")
            .with_property("ID_CDROM", "1")
            .with_property("ID_CDROM_MEDIA_STATE", "complete")
            .with_property("ID_CDROM_MEDIA_BD", "1")
            .with_property("ID_FS_LABEL_ENC", r"Movie\x20Disc");
        assert_eq!(disc_get_mrl(&bd_disc).as_deref(), Some("bluray:///dev/sr0"));
        assert_eq!(disc_get_name(&bd_disc).as_deref(), Some("Movie Disc (Blu-ray)"));
    }

    #[test]
    fn test_discovery_state_machine_and_probe() {
        let (rc, probe_entries) = vlc_sd_probe_open(true, true, false);
        assert_eq!(rc, VLC_PROBE_CONTINUE);
        assert_eq!(probe_entries.len(), 3);
        assert_eq!(probe_entries[1].name, "alsa");

        let (_, no_alsa) = vlc_sd_probe_open(true, true, true);
        assert_eq!(no_alsa.len(), 2);

        let mut sd = UdevServicesDiscovery::open_alsa();
        sd.alsa_resolver_mut().insert(1, 0, "USB Mic");

        let add_dev = UdevDevice::new(500)
            .with_action(UdevAction::Add)
            .with_devpath("/sound/card1/pcmC1D0c");
        sd.handle_event(&add_dev).unwrap();
        assert_eq!(sd.devices().len(), 1);
        assert_eq!(sd.find_device(500).unwrap().item.name, "USB Mic");

        let change_dev = UdevDevice::new(500)
            .with_action(UdevAction::Change)
            .with_devpath("/sound/card1/pcmC1D0c");
        sd.alsa_resolver_mut().insert(1, 0, "USB Mic Pro");
        sd.handle_event(&change_dev).unwrap();
        assert_eq!(sd.find_device(500).unwrap().item.name, "USB Mic Pro");

        let remove_dev = UdevDevice::new(500).with_action(UdevAction::Remove);
        sd.handle_event(&remove_dev).unwrap();
        assert!(sd.devices().is_empty());

        let events = sd.drain_events();
        assert_eq!(events.len(), 4);
        assert!(matches!(events[0], SdEvent::AddItem(_)));
        assert!(matches!(events[1], SdEvent::RemoveItem { .. }));
        assert!(matches!(events[2], SdEvent::AddItem(_)));
        assert!(matches!(events[3], SdEvent::RemoveItem { .. }));

        sd.close();
        assert!(!sd.is_monitor_active());
    }
}
