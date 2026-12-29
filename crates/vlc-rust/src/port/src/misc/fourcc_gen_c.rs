//! Pure-Rust port of `videolan/vlc` `src/misc/fourcc_gen.c` (FourCC preprocessor).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/misc/fourcc_gen.c`
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! This module ports the VLC FourCC table preprocessor that resolves
//! canonical FourCC classes (`B(...)`) and aliases (`E(...)` / `A(...)`),
//! validates mapping integrity and alias uniqueness, sorts entries by alias,
//! and emits C `fourcc_mapping` / `fourcc_desc` tables as well as structured
//! Rust lookup tables.

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::prelude::*;

/// Maximum fixed description buffer length in upstream `struct fourcc_desc::desc[52]`.
pub const FOURCC_DESC_MAX_LEN: usize = 52;

/// C preamble emitted by `main()` in `src/misc/fourcc_gen.c`.
pub const FOURCC_GENERATED_PREAMBLE: &str = "\
/* This file is generated automatically. DO NOT EDIT! */\n\
struct fourcc_mapping {\n\
    union { unsigned char alias_str[4]; vlc_fourcc_t alias; };\n\
    union { unsigned char fourcc_str[4]; vlc_fourcc_t fourcc; };\n\
};\n\
struct fourcc_desc {\n\
    union { unsigned char alias_str[4]; vlc_fourcc_t alias; };\n\
    const char desc[52];\n\
};\n";

/// Constructs a 4-byte FourCC array matching `#define VLC_FOURCC(a,b,c,d) { a, b, c, d }`.
#[inline]
pub const fn vlc_fourcc_bytes(a: u8, b: u8, c: u8, d: u8) -> [u8; 4] {
    [a, b, c, d]
}

/// Static input entry matching `staticentry_t` in `src/misc/fourcc_gen.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StaticEntry {
    /// `true` for a canonical base class (`B(...)`), `false` for an alias/entry (`E(...)`/`A(...)`).
    pub klass: bool,
    /// Four-character code bytes.
    pub fourcc: [u8; 4],
    /// Optional human-readable description string.
    pub description: Option<&'static str>,
}

impl StaticEntry {
    /// Equivalent to `#define B(fcc, dsc) { true, fcc, dsc }`.
    #[inline]
    pub const fn base(fourcc: [u8; 4], description: Option<&'static str>) -> Self {
        Self {
            klass: true,
            fourcc,
            description,
        }
    }

    /// Equivalent to `#define E(sfcc, dsc) { false, sfcc, dsc }`.
    #[inline]
    pub const fn entry(fourcc: [u8; 4], description: Option<&'static str>) -> Self {
        Self {
            klass: false,
            fourcc,
            description,
        }
    }

    /// Equivalent to `#define A(sfcc) E(sfcc, NULL)`.
    #[inline]
    pub const fn alias(fourcc: [u8; 4]) -> Self {
        Self::entry(fourcc, None)
    }

    /// Returns the `fourcc` bytes wrapped as a `VlcFourcc`.
    #[inline]
    pub const fn as_vlc_fourcc(&self) -> VlcFourcc {
        VlcFourcc::from_bytes(self.fourcc)
    }
}

/// Resolved FourCC entry matching `struct entry` in `src/misc/fourcc_gen.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FourccEntry {
    /// Canonical FourCC for the enclosing class.
    pub fourcc: [u8; 4],
    /// Alias FourCC (may equal `fourcc` for the base entry itself).
    pub alias: [u8; 4],
    /// Optional description string.
    pub desc: Option<&'static str>,
}

impl FourccEntry {
    /// Compares two entries identically to `cmp_entry()` in `src/misc/fourcc_gen.c`:
    /// unsigned byte comparison on `alias`, breaking ties with `fourcc`.
    #[inline]
    pub fn cmp_entry(a: &Self, b: &Self) -> Ordering {
        a.alias.cmp(&b.alias).then_with(|| a.fourcc.cmp(&b.fourcc))
    }
}

impl Ord for FourccEntry {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        Self::cmp_entry(self, other)
    }
}

impl PartialOrd for FourccEntry {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Output mapping record matching generated `struct fourcc_mapping`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FourccMapping {
    pub alias: [u8; 4],
    pub fourcc: [u8; 4],
}

impl FourccMapping {
    #[inline]
    pub const fn alias_fourcc(&self) -> VlcFourcc {
        VlcFourcc::from_bytes(self.alias)
    }

    #[inline]
    pub const fn canonical_fourcc(&self) -> VlcFourcc {
        VlcFourcc::from_bytes(self.fourcc)
    }
}

/// Output description record matching generated `struct fourcc_desc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FourccDesc {
    pub alias: [u8; 4],
    pub desc: &'static str,
}

impl FourccDesc {
    #[inline]
    pub const fn alias_fourcc(&self) -> VlcFourcc {
        VlcFourcc::from_bytes(self.alias)
    }
}

/// Result of processing a single `staticentry_t` list via [`process_list`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProcessedFourccList {
    pub name: String,
    pub entry_count: usize,
    pub mappings: Vec<FourccMapping>,
    pub descriptions: Vec<FourccDesc>,
    pub c_output: String,
}

impl ProcessedFourccList {
    /// Looks up the canonical FourCC for an alias using binary search on the sorted mappings.
    pub fn resolve_alias(&self, alias: [u8; 4]) -> Option<[u8; 4]> {
        self.mappings
            .binary_search_by(|m| m.alias.cmp(&alias))
            .ok()
            .map(|idx| self.mappings[idx].fourcc)
    }

    /// Looks up the description for a FourCC/alias using binary search on the sorted descriptions.
    pub fn lookup_description(&self, alias: [u8; 4]) -> Option<&'static str> {
        self.descriptions
            .binary_search_by(|d| d.alias.cmp(&alias))
            .ok()
            .map(|idx| self.descriptions[idx].desc)
    }
}

/// Formats 4 bytes lossily for error diagnostics (`%.4s`-style).
fn format_fourcc_4(bytes: [u8; 4]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '?'
            }
        })
        .collect()
}

/// Ports `cmp_entry(const void *a, const void *b)` from `src/misc/fourcc_gen.c`.
#[inline]
pub fn cmp_entry(a: &FourccEntry, b: &FourccEntry) -> Ordering {
    FourccEntry::cmp_entry(a, b)
}

/// Ports `process_list(const char *name, const staticentry_t *list, size_t n)`
/// from `src/misc/fourcc_gen.c`.
///
/// Resolves each entry's canonical class, sorts by `(alias, fourcc)`, rejects
/// unmapped leading entries and conflicting alias-to-canonical mappings, and
/// emits both structured tables (`mappings`, `descriptions`) and the C array
/// definitions (`c_output`).
pub fn process_list(name: &str, list: &[StaticEntry]) -> VlcResult<ProcessedFourccList> {
    let n = list.len();
    let mut entries = Vec::with_capacity(n);
    let mut klass: Option<&StaticEntry> = None;

    for item in list {
        if item.klass {
            klass = Some(item);
        }

        let current_klass = match klass {
            Some(k) => k,
            None => {
                return Err(VlcError::InvalidArg(format!(
                    "Error: FourCC \"{}\" not mapped!",
                    format_fourcc_4(item.fourcc)
                )));
            }
        };

        entries.push(FourccEntry {
            fourcc: current_klass.fourcc,
            alias: item.fourcc,
            desc: item.description,
        });
    }

    entries.sort_by(cmp_entry);

    let mut conflicts = Vec::new();
    for i in 1..n {
        if entries[i - 1].alias == entries[i].alias && entries[i - 1].fourcc != entries[i].fourcc {
            conflicts.push(format!(
                "Error: FourCC alias \"{}\" conflict: \"{}\" and \"{}\"",
                format_fourcc_4(entries[i].alias),
                format_fourcc_4(entries[i - 1].fourcc),
                format_fourcc_4(entries[i].fourcc),
            ));
        }
    }

    if !conflicts.is_empty() {
        return Err(VlcError::InvalidArg(conflicts.join("\n")));
    }

    let mut mappings = Vec::new();
    let mut descriptions = Vec::new();
    let mut c_output = String::new();

    let _ = writeln!(
        c_output,
        "static const struct fourcc_mapping mapping_{name}[] = {{"
    );
    for entry in &entries {
        if entry.fourcc == entry.alias {
            continue;
        }
        mappings.push(FourccMapping {
            alias: entry.alias,
            fourcc: entry.fourcc,
        });
        let _ = writeln!(
            c_output,
            "    {{ {{ {{ 0x{:02x}, 0x{:02x}, 0x{:02x}, 0x{:02x} }} }}, \
             {{ {{ 0x{:02x}, 0x{:02x}, 0x{:02x}, 0x{:02x} }} }} }},",
            entry.alias[0],
            entry.alias[1],
            entry.alias[2],
            entry.alias[3],
            entry.fourcc[0],
            entry.fourcc[1],
            entry.fourcc[2],
            entry.fourcc[3],
        );
    }
    c_output.push_str("};\n");

    let _ = writeln!(
        c_output,
        "static const struct fourcc_desc desc_{name}[] = {{"
    );
    for entry in &entries {
        let Some(desc) = entry.desc else {
            continue;
        };
        descriptions.push(FourccDesc {
            alias: entry.alias,
            desc,
        });
        let _ = writeln!(
            c_output,
            "    {{ {{ {{ 0x{:02x}, 0x{:02x}, 0x{:02x}, 0x{:02x} }} }}, \"{desc}\" }},",
            entry.alias[0], entry.alias[1], entry.alias[2], entry.alias[3],
        );
    }
    c_output.push_str("};\n");

    Ok(ProcessedFourccList {
        name: name.to_owned(),
        entry_count: n,
        mappings,
        descriptions,
        c_output,
    })
}

/// Ports `main(void)` from `src/misc/fourcc_gen.c`, generating the C header
/// preamble followed by `video`, `audio`, and `spu` mapping and description tables.
pub fn generate_fourcc_tables_c(
    video: &[StaticEntry],
    audio: &[StaticEntry],
    spu: &[StaticEntry],
) -> VlcResult<String> {
    let video_res = process_list("video", video)?;
    let audio_res = process_list("audio", audio)?;
    let spu_res = process_list("spu", spu)?;

    let mut out = String::with_capacity(
        FOURCC_GENERATED_PREAMBLE.len()
            + video_res.c_output.len()
            + audio_res.c_output.len()
            + spu_res.c_output.len(),
    );
    out.push_str(FOURCC_GENERATED_PREAMBLE);
    out.push_str(&video_res.c_output);
    out.push_str(&audio_res.c_output);
    out.push_str(&spu_res.c_output);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_sorts_and_emits_c_tables() {
        let list = [
            StaticEntry::base(*b"h264", Some("H264 - MPEG-4 AVC (part 10)")),
            StaticEntry::alias(*b"avc1"),
            StaticEntry::entry(*b"X264", Some("H264 - MPEG-4 AVC (x264)")),
        ];

        let processed = process_list("video", &list).expect("valid fourcc list");
        assert_eq!(processed.entry_count, 3);
        // Base entry (h264 -> h264) is omitted from mappings; sorted order puts X264 before avc1.
        assert_eq!(
            processed.mappings,
            vec![
                FourccMapping {
                    alias: *b"X264",
                    fourcc: *b"h264",
                },
                FourccMapping {
                    alias: *b"avc1",
                    fourcc: *b"h264",
                },
            ]
        );
        // Descriptions include entries with Some(desc), sorted by alias: X264 then h264.
        assert_eq!(
            processed.descriptions,
            vec![
                FourccDesc {
                    alias: *b"X264",
                    desc: "H264 - MPEG-4 AVC (x264)",
                },
                FourccDesc {
                    alias: *b"h264",
                    desc: "H264 - MPEG-4 AVC (part 10)",
                },
            ]
        );
        assert_eq!(processed.resolve_alias(*b"avc1"), Some(*b"h264"));
        assert_eq!(processed.resolve_alias(*b"h264"), None);
        assert_eq!(
            processed.lookup_description(*b"h264"),
            Some("H264 - MPEG-4 AVC (part 10)")
        );
        assert!(
            processed
                .c_output
                .contains("static const struct fourcc_mapping mapping_video[] = {")
        );
        assert!(
            processed
                .c_output
                .contains("{ { { 0x61, 0x76, 0x63, 0x31 } }, { { 0x68, 0x32, 0x36, 0x34 } } },")
        );
    }

    #[test]
    fn rejects_unmapped_leading_entry() {
        let list = [
            StaticEntry::alias(*b"avc1"),
            StaticEntry::base(*b"h264", None),
        ];

        let err = process_list("video", &list).expect_err("must reject unmapped entry");
        assert!(matches!(err, VlcError::InvalidArg(msg) if msg.contains("avc1") && msg.contains("not mapped")));
    }

    #[test]
    fn rejects_conflicting_alias_mapping_but_allows_same_canonical_repeat() {
        let conflicting = [
            StaticEntry::base(*b"h264", None),
            StaticEntry::alias(*b"dup1"),
            StaticEntry::base(*b"hevc", None),
            StaticEntry::alias(*b"dup1"),
        ];
        let err = process_list("video", &conflicting).expect_err("must reject alias conflict");
        assert!(matches!(
            err,
            VlcError::InvalidArg(msg) if msg.contains("dup1") && msg.contains("h264") && msg.contains("hevc")
        ));

        let non_conflicting = [
            StaticEntry::base(*b"h264", Some("H264")),
            StaticEntry::alias(*b"same"),
            StaticEntry::alias(*b"same"),
        ];
        let ok = process_list("video", &non_conflicting).expect("same canonical fourcc is allowed");
        assert_eq!(ok.mappings.len(), 2);
    }

    #[test]
    fn generates_full_preamble_and_all_three_categories() {
        let video = [StaticEntry::base(*b"mp4v", Some("MPEG-4 Video"))];
        let audio = [
            StaticEntry::base(*b"mp4a", Some("MPEG AAC Audio")),
            StaticEntry::alias(*b"aac "),
        ];
        let spu = [StaticEntry::base(*b"subt", Some("Text subtitles"))];

        let generated = generate_fourcc_tables_c(&video, &audio, &spu).expect("valid tables");
        assert!(generated.starts_with("/* This file is generated automatically. DO NOT EDIT! */"));
        assert!(generated.contains("mapping_video[]"));
        assert!(generated.contains("desc_video[]"));
        assert!(generated.contains("mapping_audio[]"));
        assert!(generated.contains("desc_audio[]"));
        assert!(generated.contains("mapping_spu[]"));
        assert!(generated.contains("desc_spu[]"));
        assert_eq!(vlc_fourcc_bytes(b'm', b'p', b'4', b'a'), *b"mp4a");
        assert_eq!(
            StaticEntry::base(*b"mp4a", None).as_vlc_fourcc(),
            VlcFourcc::from_bytes(*b"mp4a")
        );
    }
}
