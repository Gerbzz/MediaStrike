//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/test.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/test/test.hpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides the adaptive demuxer unit-test assertion helpers (`DoExpect`,
//! `Expect`) and the test-suite entry-point declarations (`Inheritables_test`
//! through `SegmentTracker_test`).

use std::fmt;
use std::io::{self, Write};

use crate::prelude::*;

/// Upstream C++ header include guard identifier (`#ifndef ADAPTIVE_TEST_H`).
pub const ADAPTIVE_TEST_HEADER_GUARD: &str = "ADAPTIVE_TEST_H";

/// Error produced when a `DoExpect` / `Expect` assertion fails.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AdaptiveTestFailure {
    pub context: String,
    pub line: u32,
}

impl AdaptiveTestFailure {
    /// Creates a new failure record for the given context and source line.
    pub fn new(context: impl Into<String>, line: u32) -> Self {
        Self {
            context: context.into(),
            line,
        }
    }

    /// Formats the diagnostic line matching upstream `std::cerr` output:
    /// `<context>: failed  line <line>`.
    pub fn diagnostic(&self) -> String {
        format_expect_failure(&self.context, self.line)
    }
}

impl fmt::Display for AdaptiveTestFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: failed  line {}", self.context, self.line)
    }
}

impl std::error::Error for AdaptiveTestFailure {}

impl From<AdaptiveTestFailure> for VlcError {
    fn from(err: AdaptiveTestFailure) -> Self {
        Self::Generic(err.to_string())
    }
}

/// Formats an assertion failure message identically to upstream `DoExpect`:
/// `testcontext << ": failed " " line " << testline`.
pub fn format_expect_failure(context: &str, line: u32) -> String {
    format!("{context}: failed  line {line}")
}

/// Evaluates `cond` and writes the upstream diagnostic to `err` on failure,
/// returning `Err(AdaptiveTestFailure)` instead of throwing a C++ exception.
pub fn do_expect_with_writer<W: Write>(
    cond: bool,
    context: &str,
    line: u32,
    err: &mut W,
) -> Result<(), AdaptiveTestFailure> {
    if cond {
        return Ok(());
    }
    let _ = writeln!(err, "{}", format_expect_failure(context, line));
    Err(AdaptiveTestFailure::new(context, line))
}

/// Evaluates `cond` and reports failures to `stderr`, mirroring `DoExpect`.
pub fn do_expect(cond: bool, context: &str, line: u32) -> Result<(), AdaptiveTestFailure> {
    let mut stderr = io::stderr();
    do_expect_with_writer(cond, context, line, &mut stderr)
}

/// Evaluates `cond` and converts any [`AdaptiveTestFailure`] into [`VlcError`].
pub fn expect_vlc(cond: bool, context: &str, line: u32) -> VlcResult<()> {
    do_expect(cond, context, line).map_err(VlcError::from)
}

/// Evaluates a condition with explicit context and line number (`DoExpect`).
#[allow(unused_macros)]
macro_rules! do_expect_cond {
    ($testcond:expr, $testcontext:expr, $testline:expr) => {
        do_expect($testcond, $testcontext, $testline)
    };
}

/// Evaluates a condition using the current module path and source line (`Expect`).
#[allow(unused_macros)]
macro_rules! expect {
    ($testcond:expr) => {
        do_expect_cond!($testcond, module_path!(), line!())
    };
}

/// Identifiers for all 13 test entry points declared in `modules/demux/adaptive/test/test.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdaptiveTestCase {
    Inheritables,
    TemplatedUri,
    SegmentBase,
    SegmentList,
    SegmentTemplate,
    Timeline,
    Conversions,
    M3U8MasterPlaylist,
    M3U8Playlist,
    CommandsQueue,
    BufferingLogic,
    FakeEsOut,
    SegmentTracker,
}

impl AdaptiveTestCase {
    /// All test cases in exact upstream declaration order.
    pub const ALL: [Self; 13] = [
        Self::Inheritables,
        Self::TemplatedUri,
        Self::SegmentBase,
        Self::SegmentList,
        Self::SegmentTemplate,
        Self::Timeline,
        Self::Conversions,
        Self::M3U8MasterPlaylist,
        Self::M3U8Playlist,
        Self::CommandsQueue,
        Self::BufferingLogic,
        Self::FakeEsOut,
        Self::SegmentTracker,
    ];

    /// Returns the exact C/C++ symbol name declared in `test.hpp`.
    pub const fn c_name(self) -> &'static str {
        match self {
            Self::Inheritables => "Inheritables_test",
            Self::TemplatedUri => "TemplatedUri_test",
            Self::SegmentBase => "SegmentBase_test",
            Self::SegmentList => "SegmentList_test",
            Self::SegmentTemplate => "SegmentTemplate_test",
            Self::Timeline => "Timeline_test",
            Self::Conversions => "Conversions_test",
            Self::M3U8MasterPlaylist => "M3U8MasterPlaylist_test",
            Self::M3U8Playlist => "M3U8Playlist_test",
            Self::CommandsQueue => "CommandsQueue_test",
            Self::BufferingLogic => "BufferingLogic_test",
            Self::FakeEsOut => "FakeEsOut_test",
            Self::SegmentTracker => "SegmentTracker_test",
        }
    }

    /// Resolves an [`AdaptiveTestCase`] from its C/C++ symbol name.
    pub fn from_c_name(name: &str) -> Option<Self> {
        match name {
            "Inheritables_test" => Some(Self::Inheritables),
            "TemplatedUri_test" => Some(Self::TemplatedUri),
            "SegmentBase_test" => Some(Self::SegmentBase),
            "SegmentList_test" => Some(Self::SegmentList),
            "SegmentTemplate_test" => Some(Self::SegmentTemplate),
            "Timeline_test" => Some(Self::Timeline),
            "Conversions_test" => Some(Self::Conversions),
            "M3U8MasterPlaylist_test" => Some(Self::M3U8MasterPlaylist),
            "M3U8Playlist_test" => Some(Self::M3U8Playlist),
            "CommandsQueue_test" => Some(Self::CommandsQueue),
            "BufferingLogic_test" => Some(Self::BufferingLogic),
            "FakeEsOut_test" => Some(Self::FakeEsOut),
            "SegmentTracker_test" => Some(Self::SegmentTracker),
            _ => None,
        }
    }
}

impl fmt::Display for AdaptiveTestCase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.c_name())
    }
}

/// Pure-Rust interface mirroring the 13 test function prototypes declared in
/// `modules/demux/adaptive/test/test.hpp`.
pub trait AdaptiveTestSuite {
    fn inheritables_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn templated_uri_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn segment_base_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn segment_list_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn segment_template_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn timeline_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn conversions_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn m3u8_master_playlist_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn m3u8_playlist_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn commands_queue_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn buffering_logic_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn fake_es_out_test(&mut self) -> Result<(), AdaptiveTestFailure>;
    fn segment_tracker_test(&mut self) -> Result<(), AdaptiveTestFailure>;

    /// Dispatches a single [`AdaptiveTestCase`] to its corresponding test method.
    fn run_case(&mut self, case: AdaptiveTestCase) -> Result<(), AdaptiveTestFailure> {
        match case {
            AdaptiveTestCase::Inheritables => self.inheritables_test(),
            AdaptiveTestCase::TemplatedUri => self.templated_uri_test(),
            AdaptiveTestCase::SegmentBase => self.segment_base_test(),
            AdaptiveTestCase::SegmentList => self.segment_list_test(),
            AdaptiveTestCase::SegmentTemplate => self.segment_template_test(),
            AdaptiveTestCase::Timeline => self.timeline_test(),
            AdaptiveTestCase::Conversions => self.conversions_test(),
            AdaptiveTestCase::M3U8MasterPlaylist => self.m3u8_master_playlist_test(),
            AdaptiveTestCase::M3U8Playlist => self.m3u8_playlist_test(),
            AdaptiveTestCase::CommandsQueue => self.commands_queue_test(),
            AdaptiveTestCase::BufferingLogic => self.buffering_logic_test(),
            AdaptiveTestCase::FakeEsOut => self.fake_es_out_test(),
            AdaptiveTestCase::SegmentTracker => self.segment_tracker_test(),
        }
    }
}

/// Summary report produced after executing an [`AdaptiveTestSuite`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AdaptiveTestReport {
    pub passed: usize,
    pub failed: usize,
    pub failures: Vec<(AdaptiveTestCase, AdaptiveTestFailure)>,
}

impl AdaptiveTestReport {
    /// Returns `true` when all executed test cases succeeded.
    pub fn is_success(&self) -> bool {
        self.failed == 0
    }

    /// Returns a C-compatible process exit code (`0` on pass, `1` on failure).
    pub fn exit_code(&self) -> i32 {
        if self.is_success() { 0 } else { 1 }
    }
}

/// Executes every test case in [`AdaptiveTestCase::ALL`], writing failure
/// diagnostics to `out`.
pub fn run_adaptive_test_suite_with_writer<S: AdaptiveTestSuite, W: Write>(
    suite: &mut S,
    out: &mut W,
) -> AdaptiveTestReport {
    let mut report = AdaptiveTestReport::default();
    for case in AdaptiveTestCase::ALL {
        match suite.run_case(case) {
            Ok(()) => {
                report.passed += 1;
            }
            Err(err) => {
                let _ = writeln!(out, "{case}: {err}");
                report.failed += 1;
                report.failures.push((case, err));
            }
        }
    }
    report
}

/// Executes every test case in [`AdaptiveTestCase::ALL`], writing failure
/// diagnostics to `stderr`.
pub fn run_adaptive_test_suite<S: AdaptiveTestSuite>(suite: &mut S) -> AdaptiveTestReport {
    let mut stderr = io::stderr();
    run_adaptive_test_suite_with_writer(suite, &mut stderr)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSuite {
        fail_case: Option<AdaptiveTestCase>,
    }

    impl MockSuite {
        fn check(&self, case: AdaptiveTestCase) -> Result<(), AdaptiveTestFailure> {
            let mut sink = Vec::new();
            do_expect_with_writer(self.fail_case != Some(case), case.c_name(), 99, &mut sink)
        }
    }

    impl AdaptiveTestSuite for MockSuite {
        fn inheritables_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::Inheritables)
        }
        fn templated_uri_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::TemplatedUri)
        }
        fn segment_base_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::SegmentBase)
        }
        fn segment_list_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::SegmentList)
        }
        fn segment_template_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::SegmentTemplate)
        }
        fn timeline_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::Timeline)
        }
        fn conversions_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::Conversions)
        }
        fn m3u8_master_playlist_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::M3U8MasterPlaylist)
        }
        fn m3u8_playlist_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::M3U8Playlist)
        }
        fn commands_queue_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::CommandsQueue)
        }
        fn buffering_logic_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::BufferingLogic)
        }
        fn fake_es_out_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::FakeEsOut)
        }
        fn segment_tracker_test(&mut self) -> Result<(), AdaptiveTestFailure> {
            self.check(AdaptiveTestCase::SegmentTracker)
        }
    }

    #[test]
    fn do_expect_formats_upstream_diagnostic() {
        let mut buf = Vec::new();
        assert!(do_expect_with_writer(true, "Timeline_test", 10, &mut buf).is_ok());
        assert!(buf.is_empty());

        let err = do_expect_with_writer(false, "Timeline_test", 42, &mut buf).unwrap_err();
        assert_eq!(err.context, "Timeline_test");
        assert_eq!(err.line, 42);
        assert_eq!(err.diagnostic(), "Timeline_test: failed  line 42");
        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "Timeline_test: failed  line 42\n"
        );

        let vlc_err: VlcError = err.into();
        assert_eq!(
            vlc_err,
            VlcError::Generic("Timeline_test: failed  line 42".to_string())
        );
    }

    #[test]
    fn expect_macro_passes_and_captures_line() {
        assert!(expect!(1 + 1 == 2).is_ok());
        let expected_line = line!() + 1;
        let err = expect!(false).unwrap_err();
        assert_eq!(err.line, expected_line);
        assert!(!err.context.is_empty());
    }

    #[test]
    fn test_case_catalog_roundtrip() {
        assert_eq!(AdaptiveTestCase::ALL.len(), 13);
        assert_eq!(AdaptiveTestCase::ALL[0].c_name(), "Inheritables_test");
        assert_eq!(AdaptiveTestCase::ALL[12].c_name(), "SegmentTracker_test");
        for case in AdaptiveTestCase::ALL {
            assert_eq!(AdaptiveTestCase::from_c_name(case.c_name()), Some(case));
            assert_eq!(case.to_string(), case.c_name());
        }
        assert_eq!(AdaptiveTestCase::from_c_name("Unknown_test"), None);
    }

    #[test]
    fn suite_runner_reports_pass_and_failure() {
        let mut passing = MockSuite { fail_case: None };
        let mut out = Vec::new();
        let ok_report = run_adaptive_test_suite_with_writer(&mut passing, &mut out);
        assert!(ok_report.is_success());
        assert_eq!(ok_report.exit_code(), 0);
        assert_eq!(ok_report.passed, 13);
        assert_eq!(ok_report.failed, 0);
        assert!(out.is_empty());

        let mut failing = MockSuite {
            fail_case: Some(AdaptiveTestCase::BufferingLogic),
        };
        let fail_report = run_adaptive_test_suite_with_writer(&mut failing, &mut out);
        assert!(!fail_report.is_success());
        assert_eq!(fail_report.exit_code(), 1);
        assert_eq!(fail_report.passed, 12);
        assert_eq!(fail_report.failed, 1);
        assert_eq!(fail_report.failures.len(), 1);
        assert_eq!(fail_report.failures[0].0, AdaptiveTestCase::BufferingLogic);
        let log = String::from_utf8(out).unwrap();
        assert!(log.contains("BufferingLogic_test: BufferingLogic_test: failed  line 99"));
    }
}
