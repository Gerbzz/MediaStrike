//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/test.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/test/test.cpp`
//! - Copyright (C) 2018-2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{self, Write};

use crate::prelude::*;

/// Upstream VLC module identifier (`extern const char vlc_module_name[] = "foobar";`).
pub const VLC_MODULE_NAME: &str = "foobar";

/// Ordered list of adaptive module test suites executed by upstream `main()`.
pub const ADAPTIVE_TEST_SUITES: [&str; 13] = [
    "FakeEsOut",
    "Inheritables",
    "SegmentBase",
    "SegmentList",
    "SegmentTemplate",
    "Timeline",
    "Conversions",
    "TemplatedUri",
    "BufferingLogic",
    "CommandsQueue",
    "M3U8MasterPlaylist",
    "M3U8Playlist",
    "SegmentTracker",
];

/// Signature of a single adaptive C/C++ test entry point (`int <Suite>_test()`).
pub type AdaptiveTestFn = fn() -> i32;

/// Named adaptive test suite descriptor.
#[derive(Debug, Copy, Clone)]
pub struct AdaptiveTestEntry {
    pub name: &'static str,
    pub func: AdaptiveTestFn,
}

impl AdaptiveTestEntry {
    pub const fn new(name: &'static str, func: AdaptiveTestFn) -> Self {
        Self { name, func }
    }
}

/// Complete set of 13 adaptive test suites wired into upstream `main()`.
#[derive(Debug, Copy, Clone)]
pub struct AdaptiveTestSuites {
    pub fake_es_out: AdaptiveTestFn,
    pub inheritables: AdaptiveTestFn,
    pub segment_base: AdaptiveTestFn,
    pub segment_list: AdaptiveTestFn,
    pub segment_template: AdaptiveTestFn,
    pub timeline: AdaptiveTestFn,
    pub conversions: AdaptiveTestFn,
    pub templated_uri: AdaptiveTestFn,
    pub buffering_logic: AdaptiveTestFn,
    pub commands_queue: AdaptiveTestFn,
    pub m3u8_master_playlist: AdaptiveTestFn,
    pub m3u8_playlist: AdaptiveTestFn,
    pub segment_tracker: AdaptiveTestFn,
}

impl AdaptiveTestSuites {
    /// Returns the 13 suites in the exact execution order of upstream `main()`.
    pub const fn entries(&self) -> [AdaptiveTestEntry; 13] {
        [
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[0], self.fake_es_out),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[1], self.inheritables),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[2], self.segment_base),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[3], self.segment_list),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[4], self.segment_template),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[5], self.timeline),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[6], self.conversions),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[7], self.templated_uri),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[8], self.buffering_logic),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[9], self.commands_queue),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[10], self.m3u8_master_playlist),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[11], self.m3u8_playlist),
            AdaptiveTestEntry::new(ADAPTIVE_TEST_SUITES[12], self.segment_tracker),
        ]
    }

    /// Runs all 13 suites in order, writing `"Testing <Name>\n"` to `stderr`,
    /// short-circuiting on the first non-zero result and returning `0` or `1`
    /// identically to C++ `TEST(A) || TEST(B) || ...`.
    pub fn run_all(&self) -> i32 {
        let mut stderr = io::stderr().lock();
        self.run_all_with_writer(&mut stderr)
    }

    /// Same as [`Self::run_all`], writing diagnostic lines to `writer`.
    pub fn run_all_with_writer<W: Write>(&self, writer: &mut W) -> i32 {
        run_entries_with_writer(&self.entries(), writer)
    }

    /// Runs all 13 suites with short-circuiting, returning `VlcResult<()>` with
    /// context on the failing suite.
    pub fn run_all_checked<W: Write>(&self, writer: &mut W) -> VlcResult<()> {
        run_entries_checked(&self.entries(), writer)
    }
}

/// Mirrors the upstream `TEST(func)` macro:
/// logs `"Testing <name>\n"` to `stderr` and invokes `func()`.
pub fn run_test<F>(name: &str, func: F) -> i32
where
    F: FnOnce() -> i32,
{
    let mut stderr = io::stderr().lock();
    run_test_with_writer(name, func, &mut stderr)
}

/// Writer-parameterized version of [`run_test`] for deterministic output capture.
pub fn run_test_with_writer<F, W>(name: &str, func: F, writer: &mut W) -> i32
where
    F: FnOnce() -> i32,
    W: Write,
{
    let _ = writeln!(writer, "Testing {name}");
    let _ = writer.flush();
    func()
}

/// Executes a slice of [`AdaptiveTestEntry`] items with C++ `||` short-circuit
/// semantics: returns `0` if every test returns `0`, or `1` on the first
/// non-zero return without running subsequent entries.
pub fn run_entries_with_writer<W: Write>(entries: &[AdaptiveTestEntry], writer: &mut W) -> i32 {
    for entry in entries {
        if run_test_with_writer(entry.name, entry.func, writer) != 0 {
            return 1;
        }
    }
    0
}

/// Checked variant of [`run_entries_with_writer`] returning `Err(VlcError::Generic(_))`
/// with the failing suite name and exit code.
pub fn run_entries_checked<W: Write>(
    entries: &[AdaptiveTestEntry],
    writer: &mut W,
) -> VlcResult<()> {
    for entry in entries {
        let code = run_test_with_writer(entry.name, entry.func, writer);
        if code != 0 {
            return Err(VlcError::Generic(format!(
                "adaptive test '{}' failed with code {code}",
                entry.name
            )));
        }
    }
    Ok(())
}

/// Rust counterpart of upstream `int main()`.
pub fn main_runner(suites: &AdaptiveTestSuites) -> i32 {
    suites.run_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn pass() -> i32 {
        0
    }

    fn fail() -> i32 {
        2
    }

    static CALL_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn count_pass() -> i32 {
        CALL_COUNTER.fetch_add(1, Ordering::SeqCst);
        0
    }

    fn count_fail() -> i32 {
        CALL_COUNTER.fetch_add(1, Ordering::SeqCst);
        1
    }

    fn all_passing_suites() -> AdaptiveTestSuites {
        AdaptiveTestSuites {
            fake_es_out: pass,
            inheritables: pass,
            segment_base: pass,
            segment_list: pass,
            segment_template: pass,
            timeline: pass,
            conversions: pass,
            templated_uri: pass,
            buffering_logic: pass,
            commands_queue: pass,
            m3u8_master_playlist: pass,
            m3u8_playlist: pass,
            segment_tracker: pass,
        }
    }

    #[test]
    fn test_module_name_and_suite_order() {
        assert_eq!(VLC_MODULE_NAME, "foobar");
        assert_eq!(ADAPTIVE_TEST_SUITES.len(), 13);
        assert_eq!(ADAPTIVE_TEST_SUITES[0], "FakeEsOut");
        assert_eq!(ADAPTIVE_TEST_SUITES[12], "SegmentTracker");

        let suites = all_passing_suites();
        let entries = suites.entries();
        for (entry, expected_name) in entries.iter().zip(ADAPTIVE_TEST_SUITES.iter()) {
            assert_eq!(entry.name, *expected_name);
        }
    }

    #[test]
    fn test_run_all_passes_and_logs_all_suites() {
        let suites = all_passing_suites();
        let mut log = Vec::new();
        let code = suites.run_all_with_writer(&mut log);
        assert_eq!(code, 0);

        let text = String::from_utf8(log).expect("UTF-8 test log");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 13);
        assert_eq!(lines[0], "Testing FakeEsOut");
        assert_eq!(lines[6], "Testing Conversions");
        assert_eq!(lines[12], "Testing SegmentTracker");
    }

    #[test]
    fn test_short_circuit_on_first_failure() {
        CALL_COUNTER.store(0, Ordering::SeqCst);
        let mut suites = all_passing_suites();
        suites.fake_es_out = count_pass;
        suites.inheritables = count_pass;
        suites.segment_base = count_fail;
        suites.segment_list = count_pass;
        suites.segment_tracker = count_pass;

        let mut log = Vec::new();
        let code = suites.run_all_with_writer(&mut log);
        assert_eq!(code, 1);
        assert_eq!(CALL_COUNTER.load(Ordering::SeqCst), 3);

        let text = String::from_utf8(log).expect("UTF-8 test log");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            vec![
                "Testing FakeEsOut",
                "Testing Inheritables",
                "Testing SegmentBase"
            ]
        );
    }

    #[test]
    fn test_run_entries_checked_reports_failing_suite() {
        let entries = [
            AdaptiveTestEntry::new("FakeEsOut", pass),
            AdaptiveTestEntry::new("Timeline", fail),
            AdaptiveTestEntry::new("SegmentTracker", pass),
        ];
        let mut log = Vec::new();
        let err = run_entries_checked(&entries, &mut log).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("adaptive test 'Timeline' failed with code 2".to_string())
        );
    }
}
