//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/dvb.c`
//! (LinuxTV `dvb-utils` zap `channels.conf` playlist demuxer).
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/dvb.c`
//! - Copyright (C) 2005-2012 VLC authors and VideoLAN (Gildas Bazin)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::io::BufRead;

use crate::prelude::*;

/// Maximum number of bytes peeked by `Import_DVB` when probing a stream.
pub const DVB_PEEK_MAX_BYTES: usize = 1023;

/// Mapping from LinuxTV `FEC_*` suffix (without `"FEC_"`) to VLC MRL FEC value.
pub const FEC_TABLE: &[(&str, &str)] = &[
    ("1_2", "1/2"),
    ("2_3", "2/3"),
    ("3_4", "3/4"),
    ("4_5", "4/5"),
    ("5_6", "5/6"),
    ("6_7", "6/7"),
    ("7_8", "7/8"),
    ("8_9", "8/9"),
    ("9_10", "9/10"),
    ("AUTO", ""),
    ("NONE", "0"),
];

/// Mapping from LinuxTV modulation string to VLC MRL modulation value.
pub const MODULATION_TABLE: &[(&str, &str)] = &[
    ("8VSB", "8VSB"),
    ("APSK_16", "16APSK"),
    ("APSK_32", "32APSK"),
    ("DQPSK", "DQPSK"),
    ("PSK_8", "8PSK"),
    ("QPSK", "QPSK"),
    ("QAM_128", "128QAM"),
    ("QAM_16", "16QAM"),
    ("QAM_256", "256QAM"),
    ("QAM_32", "32QAM"),
    ("QAM_64", "64QAM"),
    ("QAM_AUTO", "QAM"),
    ("VSB_16", "16VSB"),
    ("VSB_8", "8VSB"),
];

/// Mapping from LinuxTV `GUARD_INTERVAL_*` suffix (without `"GUARD_INTERVAL_"`)
/// to VLC MRL guard interval value.
pub const GUARD_INTERVAL_TABLE: &[(&str, &str)] = &[
    ("19_128", "19/128"),
    ("19_256", "19/256"),
    ("1_128", "1/128"),
    ("1_16", "1/16"),
    ("1_32", "1/32"),
    ("1_4", "1/4"),
    ("1_8", "1/8"),
    ("AUTO", ""),
];

/// Broadcast delivery standard recognized by the `channels.conf` parser.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DvbStandard {
    DvbS,
    DvbC,
    DvbT,
    Atsc,
}

/// Spectral inversion mode (`INVERSION_AUTO`, `INVERSION_OFF`, `INVERSION_ON`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SpectralInversion {
    Auto = -1,
    Off = 0,
    On = 1,
}

impl SpectralInversion {
    /// Parses the `"INVERSION_*"` field from a `channels.conf` entry.
    pub fn parse(s: &str) -> Option<Self> {
        let suffix = s.strip_prefix("INVERSION_")?;
        match suffix {
            "AUTO" => Some(Self::Auto),
            "OFF" => Some(Self::Off),
            "ON" => Some(Self::On),
            _ => None,
        }
    }

    /// Returns the integer representation used in VLC DVB MRLs (`-1`, `0`, `1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// A parsed playlist item produced from a `channels.conf` line.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbChannelItem {
    pub name: String,
    pub mrl: String,
    pub options: Vec<String>,
    pub standard: DvbStandard,
    pub program_id: u16,
}

impl DvbChannelItem {
    /// Converts this channel entry into a [`VlcMeta`] record with title and URL.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("title", &self.name);
        meta.set("url", &self.mrl);
        meta.set("program", self.program_id.to_string());
        meta
    }
}

/// Parses a `"FEC_*"` token into its VLC MRL representation (`ParseFEC`).
pub fn parse_fec(s: &str) -> Option<&'static str> {
    let suffix = s.strip_prefix("FEC_")?;
    FEC_TABLE
        .iter()
        .find(|&&(dvb, _)| dvb == suffix)
        .map(|&(_, vlc)| vlc)
}

/// Parses a modulation token into its VLC MRL representation (`ParseModulation`).
pub fn parse_modulation(s: &str) -> Option<&'static str> {
    MODULATION_TABLE
        .iter()
        .find(|&&(dvb, _)| dvb == s)
        .map(|&(_, vlc)| vlc)
}

/// Parses a `"GUARD_INTERVAL_*"` token into its VLC MRL representation (`ParseGuard`).
pub fn parse_guard(s: &str) -> Option<&'static str> {
    let suffix = s.strip_prefix("GUARD_INTERVAL_")?;
    GUARD_INTERVAL_TABLE
        .iter()
        .find(|&&(dvb, _)| dvb == suffix)
        .map(|&(_, vlc)| vlc)
}

/// Mirrors VLC's `EnsureUTF8`: retains valid UTF-8 sequences and replaces each
/// invalid byte sequence with `'?'`.
pub fn ensure_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    if let Ok(valid) = std::str::from_utf8(&rest[..valid_up_to]) {
                        out.push_str(valid);
                    }
                }
                out.push('?');
                let skip = err.error_len().unwrap_or(1);
                rest = &rest[valid_up_to + skip..];
            }
        }
    }
    out
}

/// Checks whether a stream URI or file path ends with the given extension
/// (case-insensitive, ignoring `?query` or `#fragment`), matching `stream_HasExtension`.
pub fn stream_has_extension(uri: &str, ext: &str) -> bool {
    let base = uri.split(['?', '#']).next().unwrap_or(uri);
    if base.len() < ext.len() {
        return false;
    }
    let tail = &base[base.len() - ext.len()..];
    tail.eq_ignore_ascii_case(ext)
}

/// Parses a strict non-negative base-10 integer (matching `strtoul(s, &end, 10)`
/// with `*end == '\0'` and rejecting empty strings).
fn parse_strict_u64(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

/// Parses a leading integer prefix in the style of C `atoi`, returning `0` if
/// no leading decimal digits are present.
fn c_atoi_prefix(s: &str) -> i32 {
    let trimmed = s.trim_start_matches(|c: char| {
        matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
    });
    let (neg, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    let mut val: i32 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        let d = (b - b'0') as i32;
        val = val
            .saturating_mul(10)
            .saturating_add(if neg { -d } else { d });
    }
    val
}

/// Parses a single `channels.conf` line into a [`DvbChannelItem`] (`ParseLine`).
///
/// Supports DVB-S, DVB-C, DVB-T, and ATSC `dvb-utils` zap `channels.conf` syntax.
/// Leading `' '`, `'\t'`, and `'\r'` characters and trailing `'\r'` / `'\n'`
/// line endings are stripped; comment lines starting with `'#'` return `None`.
pub fn parse_line(raw_line: &str) -> Option<DvbChannelItem> {
    let trimmed = raw_line
        .trim_start_matches([' ', '\t', '\r'])
        .trim_end_matches(['\r', '\n']);

    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }

    let mut fields = trimmed.split(':');

    // Channel cute name
    let name = fields.next()?.to_owned();

    // Central frequency
    let freq = parse_strict_u64(fields.next()?)?;

    // Tuning parameters discriminator
    let param = fields.next()?;

    let (standard, mrl) = if param == "h" || param == "v" {
        // DVB-S
        let polarization = param.to_ascii_uppercase();
        // TODO: sat no.
        let _sat_no = fields.next()?;
        let rate_k = parse_strict_u64(fields.next()?)?;
        let rate = rate_k.checked_mul(1000)?;
        let freq_hz = freq.checked_mul(1_000_000)?;
        (
            DvbStandard::DvbS,
            format!("dvb-s://frequency={freq_hz}:polarization={polarization}:srate={rate}"),
        )
    } else if let Some(inversion) = SpectralInversion::parse(param) {
        // DVB-C or DVB-T
        let inv = inversion.as_i32();
        let next_field = fields.next()?;
        if let Some(bw_rest) = next_field.strip_prefix("BANDWIDTH_") {
            // DVB-T
            let bandwidth = c_atoi_prefix(bw_rest).max(0) as u32;
            let hp = parse_fec(fields.next()?)?;
            let lp = parse_fec(fields.next()?)?;
            let modulation = parse_modulation(fields.next()?)?;

            let xmit_field = fields.next()?;
            let xmit_rest = xmit_field.strip_prefix("TRANSMISSION_MODE_")?;
            let mut xmit = c_atoi_prefix(xmit_rest);
            if xmit == 0 {
                xmit = -1; // AUTO
            }

            let guard = parse_guard(fields.next()?)?;

            let hier_field = fields.next()?;
            let hier_rest = hier_field.strip_prefix("HIERARCHY_")?;
            let hierarchy = if hier_rest == "AUTO" {
                -1
            } else {
                c_atoi_prefix(hier_rest)
            };

            (
                DvbStandard::DvbT,
                format!(
                    "dvb-t://frequency={freq}:inversion={inv}:bandwidth={bandwidth}:\
                     code-rate-hp={hp}:code-rate-lp={lp}:modulation={modulation}:\
                     transmission={xmit}:guard={guard}:hierarchy={hierarchy}"
                ),
            )
        } else {
            // DVB-C (upstream `dvb.c` wrote `inversion:%d`; fixed here to `inversion=`)
            let rate = parse_strict_u64(next_field)?;
            let fec = parse_fec(fields.next()?)?;
            let modulation = parse_modulation(fields.next()?)?;
            (
                DvbStandard::DvbC,
                format!(
                    "dvb-c://frequency={freq}:inversion={inv}:srate={rate}:\
                     fec={fec}:modulation={modulation}"
                ),
            )
        }
    } else {
        // ATSC
        let modulation = parse_modulation(param)?;
        (
            DvbStandard::Atsc,
            format!("atsc://frequency={freq}:modulation={modulation}"),
        )
    };

    // Video PID (skipped)
    let _vpid = fields.next()?;
    // Audio PID (skipped)
    let _apid = fields.next()?;
    // Service ID (SID)
    let sid_u64 = parse_strict_u64(fields.next()?)?;
    let sid = u16::try_from(sid_u64).ok()?;

    let sid_opt = format!("program={sid}");

    Some(DvbChannelItem {
        name,
        mrl,
        options: vec![sid_opt],
        standard,
        program_id: sid,
    })
}

/// Probes peeked stream bytes to determine whether the input is a valid
/// `channels.conf` playlist (`Import_DVB`).
pub fn import_dvb_probe(
    peek: &[u8],
    has_conf_ext: bool,
    force: bool,
) -> VlcResult<DvbChannelItem> {
    if !has_conf_ext && !force {
        return Err(VlcError::Generic(
            "stream does not have .conf extension".to_owned(),
        ));
    }

    let window_len = peek.len().min(DVB_PEEK_MAX_BYTES);
    if window_len == 0 {
        return Err(VlcError::Generic("empty stream".to_owned()));
    }

    let window = &peek[..window_len];
    let eol = window
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| VlcError::Generic("no newline within probe window".to_owned()))?;

    let first_line = ensure_utf8(&window[..eol]);
    parse_line(&first_line)
        .ok_or_else(|| VlcError::Generic("first line is not a valid channels.conf entry".to_owned()))
}

/// Parses an entire `channels.conf` stream line-by-line (`ReadDir`).
///
/// Comment and malformed lines are skipped, matching upstream behavior.
pub fn read_dir<R: BufRead>(mut reader: R) -> VlcResult<Vec<DvbChannelItem>> {
    let mut items = Vec::new();
    let mut buf = Vec::new();

    loop {
        buf.clear();
        let n = reader
            .read_until(b'\n', &mut buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        let line = ensure_utf8(&buf);
        if let Some(item) = parse_line(&line) {
            items.push(item);
        }
    }

    Ok(items)
}

/// Convenience helper parsing an in-memory UTF-8 `channels.conf` document.
pub fn read_dir_str(content: &str) -> Vec<DvbChannelItem> {
    content.lines().filter_map(parse_line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn lookup_tables_fec_modulation_guard() {
        assert_eq!(parse_fec("FEC_1_2"), Some("1/2"));
        assert_eq!(parse_fec("FEC_9_10"), Some("9/10"));
        assert_eq!(parse_fec("FEC_AUTO"), Some(""));
        assert_eq!(parse_fec("FEC_NONE"), Some("0"));
        assert_eq!(parse_fec("1_2"), None);

        assert_eq!(parse_modulation("QAM_64"), Some("64QAM"));
        assert_eq!(parse_modulation("QPSK"), Some("QPSK"));
        assert_eq!(parse_modulation("PSK_8"), Some("8PSK"));
        assert_eq!(parse_modulation("8VSB"), Some("8VSB"));
        assert_eq!(parse_modulation("UNKNOWN"), None);

        assert_eq!(parse_guard("GUARD_INTERVAL_19_128"), Some("19/128"));
        assert_eq!(parse_guard("GUARD_INTERVAL_AUTO"), Some(""));
        assert_eq!(parse_guard("1_8"), None);
    }

    #[test]
    fn parse_dvbs_dvbc_dvbt_atsc_lines() {
        let dvbs = parse_line("Das Erste:11836:h:0:27500:101:102:28106").unwrap();
        assert_eq!(dvbs.standard, DvbStandard::DvbS);
        assert_eq!(dvbs.name, "Das Erste");
        assert_eq!(
            dvbs.mrl,
            "dvb-s://frequency=11836000000:polarization=H:srate=27500000"
        );
        assert_eq!(dvbs.options, vec!["program=28106"]);
        assert_eq!(dvbs.program_id, 28106);

        let dvbc =
            parse_line("ZDF:394000000:INVERSION_AUTO:6900000:FEC_NONE:QAM_64:110:120:28006")
                .unwrap();
        assert_eq!(dvbc.standard, DvbStandard::DvbC);
        assert_eq!(
            dvbc.mrl,
            "dvb-c://frequency=394000000:inversion=-1:srate=6900000:fec=0:modulation=64QAM"
        );
        assert_eq!(dvbc.options, vec!["program=28006"]);

        let dvbt = parse_line(
            "ARTE:538000000:INVERSION_AUTO:BANDWIDTH_8_MHZ:FEC_2_3:FEC_1_2:QAM_64:TRANSMISSION_MODE_8K:GUARD_INTERVAL_1_32:HIERARCHY_NONE:201:202:514",
        )
        .unwrap();
        assert_eq!(dvbt.standard, DvbStandard::DvbT);
        assert_eq!(
            dvbt.mrl,
            "dvb-t://frequency=538000000:inversion=-1:bandwidth=8:code-rate-hp=2/3:code-rate-lp=1/2:modulation=64QAM:transmission=8:guard=1/32:hierarchy=0"
        );
        assert_eq!(dvbt.options, vec!["program=514"]);

        let atsc = parse_line("KTVU-DT:653000000:8VSB:49:52:3").unwrap();
        assert_eq!(atsc.standard, DvbStandard::Atsc);
        assert_eq!(atsc.mrl, "atsc://frequency=653000000:modulation=8VSB");
        assert_eq!(atsc.options, vec!["program=3"]);
    }

    #[test]
    fn reject_comments_invalid_sid_and_overflow() {
        assert_eq!(parse_line("  \t# comment line"), None);
        assert_eq!(parse_line(""), None);
        // SID > 65535 must fail
        assert_eq!(parse_line("BadSID:653000000:8VSB:49:52:65536"), None);
        // Non-numeric frequency must fail
        assert_eq!(parse_line("BadFreq:653MHz:8VSB:49:52:3"), None);
        // Missing SID field must fail
        assert_eq!(parse_line("Short:653000000:8VSB:49:52"), None);
    }

    #[test]
    fn probe_and_read_dir_behavior() {
        let playlist = b"# header comment\n\
            KTVU-DT:653000000:8VSB:49:52:3\r\n\
            # skip me\n\
            KNTV-HD:207000000:8VSB:65:68:1\n";

        // Comment on first line causes Import_DVB probe to reject, matching upstream
        assert!(import_dvb_probe(playlist, true, false).is_err());

        let valid_first = b"KTVU-DT:653000000:8VSB:49:52:3\nKNTV-HD:207000000:8VSB:65:68:1\n";
        assert!(import_dvb_probe(valid_first, false, false).is_err());
        assert!(import_dvb_probe(valid_first, false, true).is_ok());
        let probed = import_dvb_probe(valid_first, true, false).unwrap();
        assert_eq!(probed.name, "KTVU-DT");
        assert_eq!(probed.to_meta().get("program"), Some("3"));

        let items = read_dir(Cursor::new(&playlist[..])).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "KTVU-DT");
        assert_eq!(items[1].name, "KNTV-HD");
        assert!(stream_has_extension("file:///etc/channels.CONF?foo=1", ".conf"));
        assert!(!stream_has_extension("file:///etc/channels.m3u", ".conf"));
    }

    #[test]
    fn ensure_utf8_replaces_invalid_bytes() {
        let raw = b"Ch\xffnel";
        assert_eq!(ensure_utf8(raw), "Ch?nel");
    }
}
