//! Pure-Rust port of `videolan/vlc` `modules/access/dvb/scan_list.h`
//! (with accompanying DVB scan enums from `modules/access/dvb/scan.h` and
//! parser/list-management contract from `modules/access/dvb/scan_list.c`).
//!
//! Upstream provenance:
//! - File: `modules/access/dvb/scan_list.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::prelude::*;

/// Packs a `(numerator, denominator)` pair into the upstream `make_tuple(a, b)`
/// integer representation used by [`ScanCoderate`] and [`ScanGuard`].
pub const fn make_tuple(a: u16, b: u16) -> i32 {
    ((a as i32) << 16) | (b as i32)
}

/// DVB/ISDB delivery system (`scan_delivery_t` from `scan.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanDelivery {
    #[default]
    Unknown = 0,
    DvbT = 1,
    DvbT2 = 2,
    DvbS = 3,
    DvbS2 = 4,
    DvbC = 5,
    IsdbT = 6,
}

/// Transponder modulation scheme (`scan_modulation_t` from `scan.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanModulation {
    #[default]
    Auto = 0x00,
    Qam16 = 0x01,
    Qam32 = 0x02,
    Qam64 = 0x03,
    Qam128 = 0x04,
    Qam256 = 0x05,
    Qam4Nr = 0x06,
    QamAuto = 0x07,
    Psk8 = 0x08,
    Qpsk = 0x09,
    Dqpsk = 0x0a,
    Apsk16 = 0x0b,
    Apsk32 = 0x0c,
    Vsb8 = 0x0d,
    Vsb16 = 0x0e,
}

/// Forward error correction code rate (`scan_coderate_t` from `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanCoderate {
    #[default]
    Auto,
    None,
    Rate1_2,
    Rate2_3,
    Rate3_4,
    Rate3_5,
    Rate4_5,
    Rate5_6,
    Rate7_8,
    Rate8_9,
    Rate9_10,
    Custom(u16, u16),
}

impl ScanCoderate {
    pub const AUTO_RAW: i32 = -1;
    pub const NONE_RAW: i32 = 0;

    /// Converts a `(numerator, denominator)` pair into a [`ScanCoderate`].
    pub const fn from_tuple(a: u16, b: u16) -> Self {
        match (a, b) {
            (0, 0) => Self::None,
            (1, 2) => Self::Rate1_2,
            (2, 3) => Self::Rate2_3,
            (3, 4) => Self::Rate3_4,
            (3, 5) => Self::Rate3_5,
            (4, 5) => Self::Rate4_5,
            (5, 6) => Self::Rate5_6,
            (7, 8) => Self::Rate7_8,
            (8, 9) => Self::Rate8_9,
            (9, 10) => Self::Rate9_10,
            _ => Self::Custom(a, b),
        }
    }

    /// Converts to the upstream C integer representation (`SCAN_CODERATE_*`).
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Auto => Self::AUTO_RAW,
            Self::None => Self::NONE_RAW,
            Self::Rate1_2 => make_tuple(1, 2),
            Self::Rate2_3 => make_tuple(2, 3),
            Self::Rate3_4 => make_tuple(3, 4),
            Self::Rate3_5 => make_tuple(3, 5),
            Self::Rate4_5 => make_tuple(4, 5),
            Self::Rate5_6 => make_tuple(5, 6),
            Self::Rate7_8 => make_tuple(7, 8),
            Self::Rate8_9 => make_tuple(8, 9),
            Self::Rate9_10 => make_tuple(9, 10),
            Self::Custom(a, b) => make_tuple(a, b),
        }
    }

    /// Converts from the upstream C integer representation (`SCAN_CODERATE_*`).
    pub const fn from_raw(raw: i32) -> Self {
        if raw < 0 {
            Self::Auto
        } else if raw == 0 {
            Self::None
        } else {
            let a = ((raw >> 16) & 0xffff) as u16;
            let b = (raw & 0xffff) as u16;
            Self::from_tuple(a, b)
        }
    }
}

/// OFDM guard interval (`scan_guard_t` from `scan.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanGuard {
    #[default]
    Auto,
    Interval1_4,
    Interval1_8,
    Interval1_16,
    Interval1_32,
    Interval1_128,
    Interval19_128,
    Interval19_256,
    Custom(u16, u16),
}

impl ScanGuard {
    pub const AUTO_RAW: i32 = 0;

    /// Converts a `(numerator, denominator)` pair into a [`ScanGuard`].
    pub const fn from_tuple(a: u16, b: u16) -> Self {
        match (a, b) {
            (0, 0) => Self::Auto,
            (1, 4) => Self::Interval1_4,
            (1, 8) => Self::Interval1_8,
            (1, 16) => Self::Interval1_16,
            (1, 32) => Self::Interval1_32,
            (1, 128) => Self::Interval1_128,
            (19, 128) => Self::Interval19_128,
            (19, 256) => Self::Interval19_256,
            _ => Self::Custom(a, b),
        }
    }

    /// Converts to the upstream C integer representation (`SCAN_GUARD_INTERVAL_*`).
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Auto => Self::AUTO_RAW,
            Self::Interval1_4 => make_tuple(1, 4),
            Self::Interval1_8 => make_tuple(1, 8),
            Self::Interval1_16 => make_tuple(1, 16),
            Self::Interval1_32 => make_tuple(1, 32),
            Self::Interval1_128 => make_tuple(1, 128),
            Self::Interval19_128 => make_tuple(19, 128),
            Self::Interval19_256 => make_tuple(19, 256),
            Self::Custom(a, b) => make_tuple(a, b),
        }
    }

    /// Converts from the upstream C integer representation (`SCAN_GUARD_INTERVAL_*`).
    pub const fn from_raw(raw: i32) -> Self {
        if raw <= 0 {
            Self::Auto
        } else {
            let a = ((raw >> 16) & 0xffff) as u16;
            let b = (raw & 0xffff) as u16;
            Self::from_tuple(a, b)
        }
    }
}

/// Satellite transponder polarization (`scan_polarization_t` from `scan.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScanPolarization {
    #[default]
    None = 0,
    Horizontal = b'H',
    CircLeft = b'L',
    CircRight = b'R',
    Vertical = b'V',
}

/// Transponder scan list entry (`scan_list_entry_t` from `scan_list.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScanListEntry {
    /// Channel or transponder name (`psz_channel`).
    pub channel: Option<String>,
    /// Center frequency in Hz or kHz depending on list format (`i_freq`).
    pub freq: u32,
    /// Channel bandwidth in Hz (`i_bw`).
    pub bw: u32,
    /// Symbol rate (`i_rate`).
    pub rate: u32,

    pub modulation: ScanModulation,
    pub coderate_lp: ScanCoderate,
    pub coderate_hp: ScanCoderate,
    pub inner_fec: ScanCoderate,
    pub guard_interval: ScanGuard,
    pub delivery: ScanDelivery,
    pub polarization: ScanPolarization,

    /// Next entry in the singly-linked list (`p_next`).
    pub next: Option<Box<ScanListEntry>>,
}

impl ScanListEntry {
    /// Creates a new entry initialized with upstream `scan_list_entry_New()` defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates whether this entry has the minimum required tuning parameters
    /// for its [`ScanDelivery`] system (`scan_list_entry_validate()`).
    pub fn is_valid(&self) -> bool {
        match self.delivery {
            ScanDelivery::DvbS | ScanDelivery::DvbS2 | ScanDelivery::DvbC => {
                self.freq != 0 && self.rate != 0
            }
            ScanDelivery::DvbT | ScanDelivery::DvbT2 | ScanDelivery::IsdbT => {
                self.freq != 0 && self.bw != 0
            }
            ScanDelivery::Unknown => false,
        }
    }
}

impl Drop for ScanListEntry {
    fn drop(&mut self) {
        // Iteratively drain `next` to avoid recursive stack overflow on long lists.
        let mut current = self.next.take();
        while let Some(mut node) = current {
            current = node.next.take();
        }
    }
}

/// Releases all entries in a linked list (`scan_list_entries_release()`).
pub fn scan_list_entries_release(mut list: Option<Box<ScanListEntry>>) {
    while let Some(mut node) = list {
        list = node.next.take();
    }
}

/// Collects a linked list of [`ScanListEntry`] items into a `Vec` in list order,
/// clearing each entry's `next` pointer.
pub fn scan_list_entries_to_vec(mut list: Option<Box<ScanListEntry>>) -> Vec<ScanListEntry> {
    let mut entries = Vec::new();
    while let Some(mut node) = list {
        list = node.next.take();
        entries.push(*node);
    }
    entries
}

fn entries_to_linked_list(entries: Vec<ScanListEntry>) -> (Option<Box<ScanListEntry>>, usize) {
    let count = entries.len();
    let mut head: Option<Box<ScanListEntry>> = None;
    for mut entry in entries.into_iter().rev() {
        entry.next = head;
        head = Some(Box::new(entry));
    }
    (head, count)
}

fn strip_token(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= (' ' as u32) && c != '\0')
}

fn parse_c_uint(s: &str) -> u32 {
    let s = s.trim_start();
    let (neg, digits) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return 0;
    }
    let val = digits[..end].parse::<i64>().unwrap_or(0);
    if neg {
        val.wrapping_neg() as u32
    } else {
        val as u32
    }
}

fn parse_ratio_u16(s: &str) -> Option<(u16, u16)> {
    let (lhs, rhs) = s.split_once('/')?;
    let a = parse_leading_u16(lhs.trim_start())?;
    let b = parse_leading_u16(rhs.trim_start())?;
    Some((a, b))
}

fn parse_leading_u16(s: &str) -> Option<u16> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    s[..end].parse::<u16>().ok()
}

fn parse_fec(s: &str) -> ScanCoderate {
    if s == "NONE" {
        return ScanCoderate::None;
    }
    if let Some((a, b)) = parse_ratio_u16(s) {
        return ScanCoderate::from_tuple(a, b);
    }
    ScanCoderate::Auto
}

fn parse_guard(s: &str) -> ScanGuard {
    if s != "AUTO" {
        if let Some((a, b)) = parse_ratio_u16(s) {
            return ScanGuard::from_tuple(a, b);
        }
    }
    ScanGuard::Auto
}

fn split_kv_line(line: &str) -> Option<(&str, &str)> {
    let (raw_key, raw_val) = line.split_once('=')?;
    let key = strip_token(raw_key);
    let val = strip_token(raw_val);
    if key.is_empty() || val.is_empty() {
        return None;
    }
    Some((key, val))
}

fn dvbv5_entry_fill(entry: &mut ScanListEntry, line: &str) {
    let Some((key, value)) = split_kv_line(line) else {
        return;
    };

    if key.eq_ignore_ascii_case("FREQUENCY") {
        entry.freq = parse_c_uint(value);
    } else if key.eq_ignore_ascii_case("BANDWIDTH_HZ") {
        entry.bw = parse_c_uint(value);
    } else if key.eq_ignore_ascii_case("DELIVERY_SYSTEM") {
        if value.eq_ignore_ascii_case("DVBT") {
            entry.delivery = ScanDelivery::DvbT;
        } else if value.eq_ignore_ascii_case("DVBT2") {
            entry.delivery = ScanDelivery::DvbT2;
        } else if value.eq_ignore_ascii_case("DVBS") {
            entry.delivery = ScanDelivery::DvbS;
        } else if value.eq_ignore_ascii_case("DVBS2") {
            entry.delivery = ScanDelivery::DvbS2;
        } else if value.eq_ignore_ascii_case("DVBC/ANNEX_A") {
            entry.delivery = ScanDelivery::DvbC;
        } else if value.eq_ignore_ascii_case("ISDBT") {
            entry.delivery = ScanDelivery::IsdbT;
        }
    } else if key.eq_ignore_ascii_case("MODULATION") {
        entry.modulation = match value.to_ascii_uppercase().as_str() {
            "APSK/16" => ScanModulation::Apsk16,
            "APSK/32" => ScanModulation::Apsk32,
            "DQPSK" => ScanModulation::Dqpsk,
            "PSK/8" => ScanModulation::Psk8,
            "QAM/4_NR" => ScanModulation::Qam4Nr,
            "QAM/16" => ScanModulation::Qam16,
            "QAM/32" => ScanModulation::Qam32,
            "QAM/64" => ScanModulation::Qam64,
            "QAM/128" => ScanModulation::Qam128,
            "QAM/256" => ScanModulation::Qam256,
            "QAM/AUTO" => ScanModulation::QamAuto,
            "QPSK" => ScanModulation::Qpsk,
            "VSB/8" => ScanModulation::Vsb8,
            "VSB/16" => ScanModulation::Vsb16,
            _ => ScanModulation::Auto,
        };
    } else if key.eq_ignore_ascii_case("POLARIZATION") {
        if value.eq_ignore_ascii_case("VERTICAL") {
            entry.polarization = ScanPolarization::Vertical;
        } else {
            entry.polarization = ScanPolarization::Horizontal;
        }
    } else if key.eq_ignore_ascii_case("SYMBOL_RATE") {
        entry.rate = parse_c_uint(value);
    } else if key.eq_ignore_ascii_case("INNER_FEC") {
        entry.inner_fec = parse_fec(value);
    } else if key.eq_ignore_ascii_case("CODE_RATE_HP") {
        entry.coderate_hp = parse_fec(value);
    } else if key.eq_ignore_ascii_case("CODE_RATE_LP") {
        entry.coderate_lp = parse_fec(value);
    } else if key.eq_ignore_ascii_case("GUARD_INTERVAL") {
        entry.guard_interval = parse_guard(value);
    }
}

/// Parses a DVBv5 scan list from an in-memory UTF-8 string.
pub fn scan_list_dvbv5_parse(input: &str) -> (Option<Box<ScanListEntry>>, usize) {
    let mut entries = Vec::new();
    let mut current: Option<ScanListEntry> = None;
    let mut has_error = false;

    for raw_line in input.lines() {
        let p = raw_line.trim_start_matches([' ', '\t']);
        if p.is_empty() || p.starts_with('#') {
            continue;
        }

        if let Some(after_open) = p.strip_prefix('[') {
            if let Some(prev) = current.take() {
                if prev.is_valid() {
                    entries.push(prev);
                }
            }
            if let Some(end) = after_open.find(']') {
                let name = strip_token(&after_open[..end]);
                let mut next_entry = ScanListEntry::new();
                next_entry.channel = Some(name.to_string());
                current = Some(next_entry);
            } else {
                has_error = true;
                break;
            }
        } else if let Some(entry) = current.as_mut() {
            dvbv5_entry_fill(entry, p);
        }
    }

    if !has_error {
        if let Some(last) = current.take() {
            if last.is_valid() {
                entries.push(last);
            }
        }
    }

    entries_to_linked_list(entries)
}

/// Parses a DVBv3 satellite scan list from an in-memory UTF-8 string.
pub fn scan_list_dvbv3_parse(input: &str) -> (Option<Box<ScanListEntry>>, usize) {
    let mut entries = Vec::new();

    for raw_line in input.lines() {
        let mut tokens = raw_line.split([' ', '\t']).filter(|t| !t.is_empty());
        let mut entry = ScanListEntry::new();

        let Some(delivery_tok) = tokens.next() else {
            continue;
        };
        if delivery_tok == "S" {
            entry.delivery = ScanDelivery::DvbS;
        } else if delivery_tok == "S2" {
            entry.delivery = ScanDelivery::DvbS2;
        }

        if entry.delivery == ScanDelivery::DvbS || entry.delivery == ScanDelivery::DvbS2 {
            if let Some(freq_tok) = tokens.next() {
                entry.freq = parse_c_uint(freq_tok);
                if let Some(pol_tok) = tokens.next() {
                    entry.polarization = if pol_tok.eq_ignore_ascii_case("H") {
                        ScanPolarization::Horizontal
                    } else {
                        ScanPolarization::Vertical
                    };
                    if let Some(rate_tok) = tokens.next() {
                        entry.rate = parse_c_uint(rate_tok);
                        if let Some(fec_tok) = tokens.next() {
                            entry.inner_fec = parse_fec(fec_tok);
                        }
                    }
                }
            }
        }

        if entry.is_valid() {
            entries.push(entry);
        }
    }

    entries_to_linked_list(entries)
}

fn read_text_file(source: &Path) -> VlcResult<String> {
    let file = File::open(source).map_err(|e| {
        VlcError::Io(format!("failed to open scan list file ({}): {e}", source.display()))
    })?;
    let mut reader = BufReader::new(file);
    let mut content = String::new();
    reader.read_to_string(&mut content).map_err(|e| {
        VlcError::Io(format!("failed to read scan list file ({}): {e}", source.display()))
    })?;
    Ok(content)
}

/// Loads a DVBv5 scan list from `source` (`scan_list_dvbv5_load()`).
pub fn scan_list_dvbv5_load(
    source: impl AsRef<Path>,
) -> VlcResult<(Option<Box<ScanListEntry>>, usize)> {
    let content = read_text_file(source.as_ref())?;
    Ok(scan_list_dvbv5_parse(&content))
}

/// Loads a DVBv3 scan list from `source` (`scan_list_dvbv3_load()`).
pub fn scan_list_dvbv3_load(
    source: impl AsRef<Path>,
) -> VlcResult<(Option<Box<ScanListEntry>>, usize)> {
    let content = read_text_file(source.as_ref())?;
    Ok(scan_list_dvbv3_parse(&content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tuple_and_enum_defaults() {
        assert_eq!(make_tuple(1, 2), (1 << 16) | 2);
        assert_eq!(ScanCoderate::Rate3_4.to_raw(), make_tuple(3, 4));
        assert_eq!(ScanCoderate::from_raw(-1), ScanCoderate::Auto);
        assert_eq!(ScanCoderate::from_raw(0), ScanCoderate::None);
        assert_eq!(
            ScanCoderate::from_raw(make_tuple(5, 6)),
            ScanCoderate::Rate5_6
        );
        assert_eq!(
            ScanGuard::from_raw(make_tuple(19, 128)),
            ScanGuard::Interval19_128
        );
        assert_eq!(ScanPolarization::Horizontal as u8, b'H');
        assert_eq!(ScanPolarization::Vertical as u8, b'V');

        let entry = ScanListEntry::new();
        assert_eq!(entry.coderate_hp, ScanCoderate::Auto);
        assert_eq!(entry.coderate_lp, ScanCoderate::Auto);
        assert_eq!(entry.inner_fec, ScanCoderate::Auto);
        assert_eq!(entry.modulation, ScanModulation::Auto);
        assert_eq!(entry.delivery, ScanDelivery::Unknown);
        assert!(!entry.is_valid());
    }

    #[test]
    fn test_dvbv5_parse_and_validation() {
        let input = "\
# Comment line
[  CH1  ]
DELIVERY_SYSTEM = DVBT2
FREQUENCY = 474000000
BANDWIDTH_HZ = 8000000
MODULATION = QAM/256
CODE_RATE_HP = 3/4
CODE_RATE_LP = NONE
GUARD_INTERVAL = 1/16

[INVALID_MISSING_BW]
DELIVERY_SYSTEM = DVBT
FREQUENCY = 506000000

[SAT1]
DELIVERY_SYSTEM = DVBS2
FREQUENCY = 12551500
POLARIZATION = VERTICAL
SYMBOL_RATE = 22000000
INNER_FEC = 5/6
MODULATION = PSK/8
";
        let (head, count) = scan_list_dvbv5_parse(input);
        assert_eq!(count, 2);

        let entries = scan_list_entries_to_vec(head);
        assert_eq!(entries.len(), 2);

        assert_eq!(entries[0].channel.as_deref(), Some("CH1"));
        assert_eq!(entries[0].delivery, ScanDelivery::DvbT2);
        assert_eq!(entries[0].freq, 474_000_000);
        assert_eq!(entries[0].bw, 8_000_000);
        assert_eq!(entries[0].modulation, ScanModulation::Qam256);
        assert_eq!(entries[0].coderate_hp, ScanCoderate::Rate3_4);
        assert_eq!(entries[0].coderate_lp, ScanCoderate::None);
        assert_eq!(entries[0].guard_interval, ScanGuard::Interval1_16);

        assert_eq!(entries[1].channel.as_deref(), Some("SAT1"));
        assert_eq!(entries[1].delivery, ScanDelivery::DvbS2);
        assert_eq!(entries[1].freq, 12_551_500);
        assert_eq!(entries[1].polarization, ScanPolarization::Vertical);
        assert_eq!(entries[1].rate, 22_000_000);
        assert_eq!(entries[1].inner_fec, ScanCoderate::Rate5_6);
        assert_eq!(entries[1].modulation, ScanModulation::Psk8);
    }

    #[test]
    fn test_dvbv3_parse_and_release() {
        let input = "\
S 10714000 H 22000000 5/6 AUTO QPSK
S2 11023000 v 23000000 3/4 AUTO 8PSK 0
# ignored invalid line
T 474000000
";
        let (head, count) = scan_list_dvbv3_parse(input);
        assert_eq!(count, 2);

        let first = head.as_ref().expect("first entry");
        assert_eq!(first.delivery, ScanDelivery::DvbS);
        assert_eq!(first.freq, 10_714_000);
        assert_eq!(first.polarization, ScanPolarization::Horizontal);
        assert_eq!(first.rate, 22_000_000);
        assert_eq!(first.inner_fec, ScanCoderate::Rate5_6);

        let second = first.next.as_ref().expect("second entry");
        assert_eq!(second.delivery, ScanDelivery::DvbS2);
        assert_eq!(second.freq, 11_023_000);
        assert_eq!(second.polarization, ScanPolarization::Vertical);
        assert_eq!(second.rate, 23_000_000);
        assert_eq!(second.inner_fec, ScanCoderate::Rate3_4);
        assert!(second.next.is_none());

        scan_list_entries_release(head);
    }

    #[test]
    fn test_dvbv5_unclosed_header_and_missing_file_error() {
        let input = "\
[GOOD]
DELIVERY_SYSTEM = DVBC/ANNEX_A
FREQUENCY = 346000000
SYMBOL_RATE = 6900000
[UNCLOSED
FREQUENCY = 123
";
        let (head, count) = scan_list_dvbv5_parse(input);
        assert_eq!(count, 1);
        let entries = scan_list_entries_to_vec(head);
        assert_eq!(entries[0].delivery, ScanDelivery::DvbC);
        assert_eq!(entries[0].channel.as_deref(), Some("GOOD"));

        let err = scan_list_dvbv5_load("__nonexistent_scan_list_file__.conf").unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
    }
}
