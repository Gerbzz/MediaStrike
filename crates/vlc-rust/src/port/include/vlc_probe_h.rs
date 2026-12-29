//! Pure-Rust port of `videolan/vlc` `include/vlc_probe.h` (service probing interface).
//!
//! Upstream provenance:
//! - Source: `include/vlc_probe.h` (and companion `src/misc/probe.c` semantics)
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines structures, status codes, and safe helpers to run-time probe VLC
//! extensions/services and accumulate probed entries without unsafe pointers.

use crate::prelude::*;

/// Status code returned by a probe module to request that probing continue
/// to remaining modules (`#define VLC_PROBE_CONTINUE VLC_EGENERIC`).
///
/// In upstream `include/vlc_common.h`, `VLC_EGENERIC` is `INT_MIN`.
pub const VLC_PROBE_CONTINUE: i32 = i32::MIN;

/// Status code returned by a probe module to halt probing immediately
/// (`#define VLC_PROBE_STOP VLC_SUCCESS`).
pub const VLC_PROBE_STOP: i32 = 0;

/// Typed representation of the probe callback return status (`VLC_PROBE_CONTINUE`
/// vs `VLC_PROBE_STOP`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProbeStatus {
    /// Continue probing subsequent modules (`VLC_PROBE_CONTINUE`).
    Continue,
    /// Stop probing immediately (`VLC_PROBE_STOP`).
    Stop,
}

impl ProbeStatus {
    /// Converts this status into the upstream C integer code.
    pub const fn as_code(self) -> i32 {
        match self {
            Self::Continue => VLC_PROBE_CONTINUE,
            Self::Stop => VLC_PROBE_STOP,
        }
    }

    /// Parses an upstream integer status code into [`ProbeStatus`].
    pub fn from_code(code: i32) -> VlcResult<Self> {
        match code {
            VLC_PROBE_CONTINUE => Ok(Self::Continue),
            VLC_PROBE_STOP => Ok(Self::Stop),
            other => Err(VlcError::InvalidArg(format!(
                "invalid vlc_probe status code: {other}"
            ))),
        }
    }

    /// Returns `true` if probing should continue to the next module.
    pub const fn is_continue(self) -> bool {
        matches!(self, Self::Continue)
    }

    /// Returns `true` if probing should halt immediately.
    pub const fn is_stop(self) -> bool {
        matches!(self, Self::Stop)
    }
}

/// Lightweight safe metadata corresponding to `struct vlc_object_t` embedded at
/// the head of `struct vlc_probe_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProbeObject {
    /// Object type name (upstream `"probe"`).
    pub object_type: String,
    /// Optional parent object identifier or name.
    pub parent: Option<String>,
    /// Capability currently being probed, if any.
    pub capability: Option<String>,
}

impl Default for ProbeObject {
    fn default() -> Self {
        Self {
            object_type: String::from("probe"),
            parent: None,
            capability: None,
        }
    }
}

impl ProbeObject {
    /// Creates a new probe object header with optional parent and capability.
    pub fn new(parent: Option<&str>, capability: Option<&str>) -> Self {
        Self {
            object_type: String::from("probe"),
            parent: parent.map(str::to_owned),
            capability: capability.map(str::to_owned),
        }
    }
}

/// Safe pure-Rust equivalent of `struct vlc_probe_t`.
///
/// Stores a contiguous byte buffer (`list`) of `count` fixed-size entries
/// appended via [`vlc_probe_add`] / [`VlcProbe::add`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcProbe {
    /// Embedded VLC object metadata (`struct vlc_object_t obj`).
    pub obj: ProbeObject,
    /// Contiguous byte buffer holding all probed items (`void *list`).
    pub list: Vec<u8>,
    /// Number of items stored in `list` (`size_t count`).
    pub count: usize,
    /// Fixed byte size of each entry once the first entry is added.
    record_len: Option<usize>,
}

impl VlcProbe {
    /// Creates an empty [`VlcProbe`] context.
    pub fn new(parent: Option<&str>, capability: Option<&str>) -> Self {
        Self {
            obj: ProbeObject::new(parent, capability),
            list: Vec::new(),
            count: 0,
            record_len: None,
        }
    }

    /// Returns the fixed byte stride of stored records, if at least one record
    /// has been added.
    pub const fn record_len(&self) -> Option<usize> {
        self.record_len
    }

    /// Appends a fixed-size byte record to the probe list, mirroring
    /// `vlc_probe_add(vlc_probe_t *obj, const void *data, size_t len)`.
    pub fn add(&mut self, data: &[u8]) -> VlcResult<()> {
        let len = data.len();
        if let Some(expected) = self.record_len
            && expected != len
        {
            return Err(VlcError::InvalidArg(format!(
                "vlc_probe_add record size mismatch: expected {expected} bytes, got {len}"
            )));
        }

        let new_count = self.count.checked_add(1).ok_or(VlcError::NoMem)?;
        let _new_total = new_count.checked_mul(len).ok_or(VlcError::NoMem)?;

        self.list.try_reserve(len).map_err(|_| VlcError::NoMem)?;
        self.list.extend_from_slice(data);
        self.record_len = Some(len);
        self.count = new_count;
        Ok(())
    }

    /// Returns the `index`-th record slice if `index < self.count`.
    pub fn get(&self, index: usize) -> Option<&[u8]> {
        if index >= self.count {
            return None;
        }
        let len = self.record_len?;
        let start = index.checked_mul(len)?;
        let end = start.checked_add(len)?;
        self.list.get(start..end)
    }

    /// Returns all appended records as slices of length `record_len`.
    pub fn records(&self) -> Vec<&[u8]> {
        let Some(len) = self.record_len else {
            return Vec::new();
        };
        if len == 0 {
            return vec![&[]; self.count];
        }
        self.list.chunks_exact(len).take(self.count).collect()
    }

    /// Consumes the probe context and returns `(list, count)`.
    pub fn into_raw(self) -> (Vec<u8>, usize) {
        (self.list, self.count)
    }
}

/// Appends `data` to `obj->list` and increments `obj->count`, mirroring
/// `static inline int vlc_probe_add(vlc_probe_t *obj, const void *data, size_t len)`.
pub fn vlc_probe_add(obj: &mut VlcProbe, data: &[u8]) -> VlcResult<()> {
    obj.add(data)
}

/// Appends the first `len` bytes of `data` to `obj->list` and increments
/// `obj->count`, mirroring the explicit `(obj, data, len)` C signature.
pub fn vlc_probe_add_len(obj: &mut VlcProbe, data: &[u8], len: usize) -> VlcResult<()> {
    let slice = data.get(..len).ok_or_else(|| {
        VlcError::InvalidArg(format!(
            "vlc_probe_add_len: buffer length {} is smaller than requested {len}",
            data.len()
        ))
    })?;
    obj.add(slice)
}

/// Strongly typed pure-Rust probe collector for Rust callers that hold typed
/// extension descriptors `T` instead of raw byte arrays.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TypedVlcProbe<T> {
    /// Embedded VLC object metadata.
    pub obj: ProbeObject,
    /// Accumulated probe entries.
    pub list: Vec<T>,
}

impl<T> Default for TypedVlcProbe<T> {
    fn default() -> Self {
        Self {
            obj: ProbeObject::default(),
            list: Vec::new(),
        }
    }
}

impl<T> TypedVlcProbe<T> {
    /// Creates an empty typed probe collector.
    pub fn new(parent: Option<&str>, capability: Option<&str>) -> Self {
        Self {
            obj: ProbeObject::new(parent, capability),
            list: Vec::new(),
        }
    }

    /// Appends one typed entry, returning `VlcError::NoMem` if allocation fails.
    pub fn add(&mut self, item: T) -> VlcResult<()> {
        self.list.try_reserve(1).map_err(|_| VlcError::NoMem)?;
        self.list.push(item);
        Ok(())
    }

    /// Returns the number of accumulated entries.
    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// Consumes the probe and returns the collected entries.
    pub fn into_list(self) -> Vec<T> {
        self.list
    }
}

/// Outcome of running [`vlc_probe`] across capability candidates.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcProbeOutcome {
    /// Raw concatenated probe payload bytes (`void *` return value in C).
    pub list: Vec<u8>,
    /// Number of entries appended (`*pcount` in C).
    pub count: usize,
    /// Fixed byte size of each record if any entries were added.
    pub record_len: Option<usize>,
    /// `true` if a module returned [`ProbeStatus::Stop`] (`VLC_PROBE_STOP`).
    pub halted: bool,
}

/// Probes runtime service candidates matching `capability`, mirroring
/// `void *vlc_probe(vlc_object_t *, const char *, size_t *)`.
///
/// Each prober in `probers` is invoked sequentially until either all probers
/// return [`ProbeStatus::Continue`] (`VLC_PROBE_CONTINUE`) or a prober returns
/// [`ProbeStatus::Stop`] (`VLC_PROBE_STOP`), at which point probing halts and
/// the accumulated entries are returned.
pub fn vlc_probe<I, F>(
    parent: Option<&str>,
    capability: &str,
    probers: I,
) -> VlcResult<VlcProbeOutcome>
where
    I: IntoIterator<Item = F>,
    F: FnMut(&mut VlcProbe) -> VlcResult<ProbeStatus>,
{
    if capability.is_empty() {
        return Err(VlcError::InvalidArg(String::from(
            "vlc_probe capability must not be empty",
        )));
    }

    let mut probe = VlcProbe::new(parent, Some(capability));
    let mut halted = false;

    for mut prober in probers {
        match prober(&mut probe)? {
            ProbeStatus::Continue => {}
            ProbeStatus::Stop => {
                halted = true;
                break;
            }
        }
    }

    let record_len = probe.record_len();
    let (list, count) = probe.into_raw();
    Ok(VlcProbeOutcome {
        list,
        count,
        record_len,
        halted,
    })
}

/// Typed variant of [`vlc_probe`] accumulating `Vec<T>` across candidate probers.
pub fn vlc_probe_typed<T, I, F>(
    parent: Option<&str>,
    capability: &str,
    probers: I,
) -> VlcResult<(Vec<T>, bool)>
where
    I: IntoIterator<Item = F>,
    F: FnMut(&mut TypedVlcProbe<T>) -> VlcResult<ProbeStatus>,
{
    if capability.is_empty() {
        return Err(VlcError::InvalidArg(String::from(
            "vlc_probe_typed capability must not be empty",
        )));
    }

    let mut probe = TypedVlcProbe::new(parent, Some(capability));
    let mut halted = false;

    for mut prober in probers {
        match prober(&mut probe)? {
            ProbeStatus::Continue => {}
            ProbeStatus::Stop => {
                halted = true;
                break;
            }
        }
    }

    Ok((probe.into_list(), halted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn test_probe_constants_and_status_conversion() {
        assert_eq!(VLC_PROBE_CONTINUE, i32::MIN);
        assert_eq!(VLC_PROBE_STOP, 0);
        assert_ne!(VLC_PROBE_CONTINUE, VLC_PROBE_STOP);

        assert_eq!(ProbeStatus::Continue.as_code(), VLC_PROBE_CONTINUE);
        assert_eq!(ProbeStatus::Stop.as_code(), VLC_PROBE_STOP);
        assert!(ProbeStatus::Continue.is_continue());
        assert!(!ProbeStatus::Continue.is_stop());
        assert!(ProbeStatus::Stop.is_stop());
        assert!(!ProbeStatus::Stop.is_continue());

        assert_eq!(
            ProbeStatus::from_code(VLC_PROBE_CONTINUE),
            Ok(ProbeStatus::Continue)
        );
        assert_eq!(ProbeStatus::from_code(VLC_PROBE_STOP), Ok(ProbeStatus::Stop));
        assert!(matches!(
            ProbeStatus::from_code(-1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_vlc_probe_add_records_and_stride_checks() {
        let mut probe = VlcProbe::new(Some("libvlc"), Some("services_probe"));
        assert_eq!(probe.obj.object_type, "probe");
        assert_eq!(probe.obj.parent.as_deref(), Some("libvlc"));
        assert_eq!(probe.obj.capability.as_deref(), Some("services_probe"));
        assert_eq!(probe.count, 0);
        assert_eq!(probe.record_len(), None);
        assert_eq!(probe.get(0), None);

        vlc_probe_add(&mut probe, &[1, 2, 3, 4]).expect("first record should succeed");
        vlc_probe_add_len(&mut probe, &[5, 6, 7, 8, 99], 4)
            .expect("second record with len=4 should succeed");

        assert_eq!(probe.count, 2);
        assert_eq!(probe.record_len(), Some(4));
        assert_eq!(probe.get(0), Some(&[1, 2, 3, 4][..]));
        assert_eq!(probe.get(1), Some(&[5, 6, 7, 8][..]));
        assert_eq!(probe.get(2), None);
        assert_eq!(probe.records(), vec![&[1, 2, 3, 4][..], &[5, 6, 7, 8][..]]);

        // Mismatched record length must be rejected.
        let err = vlc_probe_add(&mut probe, &[9, 10]).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Requesting more bytes than buffer provides must be rejected.
        let err_len = vlc_probe_add_len(&mut probe, &[1, 2], 4).unwrap_err();
        assert!(matches!(err_len, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_vlc_probe_continue_and_stop_state_machine() {
        let third_called = Cell::new(false);

        let p1 = |probe: &mut VlcProbe| -> VlcResult<ProbeStatus> {
            vlc_probe_add(probe, b"modA")?;
            Ok(ProbeStatus::Continue)
        };
        let p2 = |probe: &mut VlcProbe| -> VlcResult<ProbeStatus> {
            vlc_probe_add(probe, b"modB")?;
            Ok(ProbeStatus::Stop)
        };
        let p3 = |probe: &mut VlcProbe| -> VlcResult<ProbeStatus> {
            third_called.set(true);
            vlc_probe_add(probe, b"modC")?;
            Ok(ProbeStatus::Continue)
        };

        let probers: Vec<Box<dyn FnMut(&mut VlcProbe) -> VlcResult<ProbeStatus> + '_>> =
            vec![Box::new(p1), Box::new(p2), Box::new(p3)];

        let outcome =
            vlc_probe(Some("root"), "audio_probe", probers).expect("probing should succeed");

        assert!(outcome.halted);
        assert!(!third_called.get());
        assert_eq!(outcome.count, 2);
        assert_eq!(outcome.record_len, Some(4));
        assert_eq!(outcome.list, b"modAmodB");
    }

    #[test]
    fn test_typed_vlc_probe_and_empty_capability_error() {
        #[derive(Debug, Clone, Eq, PartialEq)]
        struct ServiceDesc {
            name: &'static str,
            priority: u8,
        }

        let empty: [fn(&mut VlcProbe) -> VlcResult<ProbeStatus>; 0] = [];
        let err = vlc_probe(None, "", empty).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let probers: [fn(&mut TypedVlcProbe<ServiceDesc>) -> VlcResult<ProbeStatus>; 2] = [
            |probe: &mut TypedVlcProbe<ServiceDesc>| -> VlcResult<ProbeStatus> {
                probe.add(ServiceDesc {
                    name: "upnp",
                    priority: 10,
                })?;
                Ok(ProbeStatus::Continue)
            },
            |probe: &mut TypedVlcProbe<ServiceDesc>| -> VlcResult<ProbeStatus> {
                probe.add(ServiceDesc {
                    name: "sap",
                    priority: 20,
                })?;
                Ok(ProbeStatus::Continue)
            },
        ];

        let (items, halted) = vlc_probe_typed(Some("playlist"), "services_discovery", probers)
            .expect("typed probing should succeed");
        assert!(!halted);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "upnp");
        assert_eq!(items[1].priority, 20);
    }
}
