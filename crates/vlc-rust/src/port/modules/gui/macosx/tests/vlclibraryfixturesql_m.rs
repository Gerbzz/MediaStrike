//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryFixtureSQL.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCLibraryFixtureSQL.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Provides isolated SQL mutation request parsing, natural string collation
//! (`FILENAME` and `UTF8_NATURAL`), bind-parameter validation, transactional
//! execution orchestration, and JSON response serialization for medialibrary
//! fixture tests.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

use crate::prelude::*;

/// Busy timeout in milliseconds configured on opened fixture databases.
pub const BUSY_TIMEOUT_MS: i32 = 5000;

/// Collation name used by MediaLibrary 0.15 filename indexes.
pub const COLLATION_FILENAME: &str = "FILENAME";

/// Collation name used by MediaLibrary 0.15 title/natural-order indexes.
pub const COLLATION_UTF8_NATURAL: &str = "UTF8_NATURAL";

/// SQL statement enabling foreign key enforcement on the fixture connection.
pub const PRAGMA_FOREIGN_KEYS_ON: &str = "PRAGMA foreign_keys = ON";

/// SQL statement enabling recursive triggers on the fixture connection.
pub const PRAGMA_RECURSIVE_TRIGGERS_ON: &str = "PRAGMA recursive_triggers = ON";

/// SQL statement starting an immediate write transaction.
pub const SQL_BEGIN_IMMEDIATE: &str = "BEGIN IMMEDIATE";

/// SQL statement committing the fixture transaction.
pub const SQL_COMMIT: &str = "COMMIT";

/// SQL statement rolling back the fixture transaction on error.
pub const SQL_ROLLBACK: &str = "ROLLBACK";

/// Error returned when a top-level request object or JSON payload is invalid.
pub const ERR_INVALID_REQUEST: &str = "Invalid fixture SQL request";

/// Error returned when a statement entry is malformed.
pub const ERR_INVALID_STATEMENT_REQUEST: &str = "Invalid fixture SQL statement request";

/// Error returned when a statement's bind parameter count disagrees with `parameters`.
pub const ERR_PARAMETER_COUNT_MISMATCH: &str =
    "Fixture SQL parameter count does not match the statement";

/// Error returned when a bind parameter has an unsupported JSON type.
pub const ERR_UNSUPPORTED_PARAMETER_TYPE: &str = "Unsupported fixture SQL parameter type";

/// Fallback error when opening the SQLite database fails without a message.
pub const ERR_OPEN_DATABASE_FAILED: &str = "Could not open fixture database";

/// Error returned when closing the SQLite database fails after a commit.
pub const ERR_CLOSE_DATABASE_FAILED: &str = "Could not close fixture database";

/// Fallback error when an operation fails with no more specific error text.
pub const ERR_OPERATION_FAILED: &str = "Fixture SQL operation failed";

/// Callback signature matching SQLite's UTF-8 collation comparator.
pub type CollationFn = fn(&[u8], &[u8]) -> i32;

/// Supported SQL bind parameter values in fixture requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlParameter {
    /// 64-bit signed integer (`sqlite3_bind_int64`).
    Int(i64),
    /// UTF-8 text string (`sqlite3_bind_text`).
    Text(String),
    /// SQL `NULL` (`sqlite3_bind_null`).
    Null,
}

/// A single parameterized SQL statement within a fixture mutation request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureSqlStatement {
    pub sql: String,
    pub parameters: Vec<SqlParameter>,
    pub minimum_changes: i64,
}

/// Top-level fixture SQL request decoded from stdin JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureSqlRequest {
    pub database: String,
    pub statements: Vec<FixtureSqlStatement>,
}

/// JSON response returned on stdout by the fixture SQL helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureSqlResponse {
    pub success: bool,
    pub error: Option<String>,
}

impl FixtureSqlResponse {
    /// Constructs a successful response (`{"success":true}`).
    pub fn ok() -> Self {
        Self {
            success: true,
            error: None,
        }
    }

    /// Constructs a failure response (`{"success":false,"error":...}`).
    pub fn failure(message: impl Into<String>) -> Self {
        let msg = message.into();
        let error = if msg.is_empty() {
            ERR_OPERATION_FAILED.to_string()
        } else {
            msg
        };
        Self {
            success: false,
            error: Some(error),
        }
    }

    /// Serializes the response into compact JSON matching `NSJSONSerialization`.
    pub fn to_json_string(&self) -> String {
        if self.success {
            "{\"success\":true}".to_string()
        } else {
            let err = self.error.as_deref().unwrap_or(ERR_OPERATION_FAILED);
            format!("{{\"success\":false,\"error\":{}}}", json_escape_string(err))
        }
    }
}

/// Database connection abstraction mirroring the SQLite C API calls used by
/// `VLCLibraryFixtureSQL.m`.
pub trait FixtureSqlDatabase {
    fn set_busy_timeout(&mut self, timeout_ms: i32) -> VlcResult<()>;
    fn create_collation(&mut self, name: &str, comparator: CollationFn) -> VlcResult<()>;
    fn exec(&mut self, sql: &str) -> VlcResult<()>;
    fn execute_prepared(&mut self, sql: &str, parameters: &[SqlParameter]) -> VlcResult<i64>;
    fn close(self) -> VlcResult<()>
    where
        Self: Sized;
}

/// Opener abstraction mirroring `sqlite3_open_v2(..., SQLITE_OPEN_READWRITE, NULL)`.
pub trait FixtureSqlOpener {
    type Db<'a>: FixtureSqlDatabase
    where
        Self: 'a;

    fn open_readwrite(&mut self, path: &str) -> VlcResult<Self::Db<'_>>;
}

/// MediaLibrary 0.15 natural ordering comparator for both filename and title indexes.
///
/// Compares strings numerically, breaking ties by accents/diacritics and then case:
/// 1. Numeric + case-insensitive + diacritic-insensitive
/// 2. Numeric + case-insensitive (diacritic-sensitive)
/// 3. Numeric + case-sensitive + diacritic-sensitive
pub fn compare_natural(lhs: &str, rhs: &str) -> Ordering {
    let pass1 = compare_natural_with_options(lhs, rhs, true, true);
    if pass1 != Ordering::Equal {
        return pass1;
    }
    let pass2 = compare_natural_with_options(lhs, rhs, true, false);
    if pass2 != Ordering::Equal {
        return pass2;
    }
    compare_natural_with_options(lhs, rhs, false, false)
}

/// Byte-slice wrapper matching the C `CompareNatural` callback signature.
pub fn compare_natural_bytes(lhs: &[u8], rhs: &[u8]) -> i32 {
    let left = String::from_utf8_lossy(lhs);
    let right = String::from_utf8_lossy(rhs);
    match compare_natural(&left, &right) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NaturalSegment {
    Number(String),
    Char(char),
}

fn compare_natural_with_options(
    lhs: &str,
    rhs: &str,
    case_insensitive: bool,
    diacritic_insensitive: bool,
) -> Ordering {
    let left = tokenize_natural(lhs, case_insensitive, diacritic_insensitive);
    let right = tokenize_natural(rhs, case_insensitive, diacritic_insensitive);

    let min_len = left.len().min(right.len());
    for i in 0..min_len {
        let ord = match (&left[i], &right[i]) {
            (NaturalSegment::Number(a), NaturalSegment::Number(b)) => compare_numeric_strings(a, b),
            (NaturalSegment::Number(a), NaturalSegment::Char(b)) => {
                let first = a.chars().next().unwrap_or('0');
                first.cmp(b)
            }
            (NaturalSegment::Char(a), NaturalSegment::Number(b)) => {
                let first = b.chars().next().unwrap_or('0');
                a.cmp(&first)
            }
            (NaturalSegment::Char(a), NaturalSegment::Char(b)) => a.cmp(b),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    left.len().cmp(&right.len())
}

fn compare_numeric_strings(lhs: &str, rhs: &str) -> Ordering {
    let a = lhs.trim_start_matches('0');
    let b = rhs.trim_start_matches('0');
    match a.len().cmp(&b.len()) {
        Ordering::Equal => a.cmp(b),
        non_eq => non_eq,
    }
}

fn tokenize_natural(
    input: &str,
    case_insensitive: bool,
    diacritic_insensitive: bool,
) -> Vec<NaturalSegment> {
    let mut segments = Vec::new();
    let mut digits = String::new();

    for raw_ch in input.chars() {
        if raw_ch.is_ascii_digit() {
            digits.push(raw_ch);
            continue;
        }
        if !digits.is_empty() {
            segments.push(NaturalSegment::Number(std::mem::take(&mut digits)));
        }

        let Some(base_ch) = (if diacritic_insensitive {
            strip_diacritic(raw_ch)
        } else {
            Some(raw_ch)
        }) else {
            continue;
        };

        if case_insensitive {
            for lower_ch in base_ch.to_lowercase() {
                segments.push(NaturalSegment::Char(lower_ch));
            }
        } else {
            segments.push(NaturalSegment::Char(base_ch));
        }
    }

    if !digits.is_empty() {
        segments.push(NaturalSegment::Number(digits));
    }

    segments
}

fn is_combining_mark(ch: char) -> bool {
    matches!(
        ch,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

fn strip_diacritic(ch: char) -> Option<char> {
    if is_combining_mark(ch) {
        return None;
    }
    let mapped = match ch {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => 'A',
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'Ď' | 'Đ' => 'D',
        'ď' | 'đ' => 'd',
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 'E',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => 'G',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'Ĥ' | 'Ħ' => 'H',
        'ĥ' | 'ħ' => 'h',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => 'I',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'Ĵ' => 'J',
        'ĵ' => 'j',
        'Ķ' => 'K',
        'ķ' => 'k',
        'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => 'L',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' => 'N',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => 'O',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'Ŕ' | 'Ŗ' | 'Ř' => 'R',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => 'S',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'Ţ' | 'Ť' | 'Ŧ' => 'T',
        'ţ' | 'ť' | 'ŧ' => 't',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 'U',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'Ŵ' => 'W',
        'ŵ' => 'w',
        'Ý' | 'Ÿ' | 'Ŷ' => 'Y',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'Ź' | 'Ż' | 'Ž' => 'Z',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    };
    Some(mapped)
}

/// Counts SQLite bind parameter slots in an SQL statement, mirroring
/// `sqlite3_bind_parameter_count`.
///
/// Recognizes `?`, `?NNN`, `:name`, `@name`, and `$name` outside string
/// literals, quoted identifiers, and SQL comments.
pub fn count_sql_parameters(sql: &str) -> usize {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut next_index = 1usize;
    let mut max_index = 0usize;
    let mut named: HashMap<String, usize> = HashMap::new();

    while i < len {
        match bytes[i] {
            b'\'' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'\'' {
                        if i + 1 < len && bytes[i + 1] == b'\'' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'"' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'"' {
                        if i + 1 < len && bytes[i + 1] == b'"' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'`' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'`' {
                        if i + 1 < len && bytes[i + 1] == b'`' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            b'[' => {
                i += 1;
                while i < len && bytes[i] != b']' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
            }
            b'-' if i + 1 < len && bytes[i + 1] == b'-' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'?' => {
                i += 1;
                let start = i;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > start {
                    if let Ok(num) = sql[start..i].parse::<usize>() {
                        if num > 0 {
                            max_index = max_index.max(num);
                            next_index = next_index.max(num + 1);
                        }
                    }
                } else {
                    max_index = max_index.max(next_index);
                    next_index += 1;
                }
            }
            b':' | b'@' | b'$' => {
                let start = i;
                i += 1;
                let name_start = i;
                while i < len && is_sqlite_param_char(bytes[i]) {
                    i += 1;
                }
                if i > name_start {
                    let key = &sql[start..i];
                    if !named.contains_key(key) {
                        named.insert(key.to_string(), next_index);
                        max_index = max_index.max(next_index);
                        next_index += 1;
                    }
                }
            }
            _ => {
                i += 1;
            }
        }
    }

    max_index
}

fn is_sqlite_param_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80
}

/// Executes a single prepared statement against an open fixture database,
/// validating bind parameter count and minimum affected row count.
pub fn execute_statement<D: FixtureSqlDatabase>(
    database: &mut D,
    statement: &FixtureSqlStatement,
) -> Result<(), String> {
    let expected_params = count_sql_parameters(&statement.sql);
    if expected_params != statement.parameters.len() {
        return Err(ERR_PARAMETER_COUNT_MISMATCH.to_string());
    }

    let changes = database
        .execute_prepared(&statement.sql, &statement.parameters)
        .map_err(format_vlc_error)?;

    if changes < statement.minimum_changes {
        return Err(format!(
            "Fixture SQL changed {} rows, expected at least {}",
            changes, statement.minimum_changes
        ));
    }

    Ok(())
}

/// Executes an entire fixture SQL request inside an immediate transaction with
/// MediaLibrary collations and pragmas enabled.
pub fn execute_request<O: FixtureSqlOpener>(
    opener: &mut O,
    request: &FixtureSqlRequest,
) -> FixtureSqlResponse {
    if request.database.is_empty() || request.statements.is_empty() {
        return FixtureSqlResponse::failure(ERR_INVALID_REQUEST);
    }

    let mut database = match opener.open_readwrite(&request.database) {
        Ok(db) => db,
        Err(err) => {
            let msg = format_vlc_error(err);
            return FixtureSqlResponse::failure(if msg.is_empty() {
                ERR_OPEN_DATABASE_FAILED.to_string()
            } else {
                msg
            });
        }
    };

    let mut error: Option<String> = None;

    let setup_result = database
        .set_busy_timeout(BUSY_TIMEOUT_MS)
        .and_then(|()| database.create_collation(COLLATION_FILENAME, compare_natural_bytes))
        .and_then(|()| database.create_collation(COLLATION_UTF8_NATURAL, compare_natural_bytes))
        .and_then(|()| database.exec(PRAGMA_FOREIGN_KEYS_ON))
        .and_then(|()| database.exec(PRAGMA_RECURSIVE_TRIGGERS_ON))
        .and_then(|()| database.exec(SQL_BEGIN_IMMEDIATE));

    if let Err(err) = setup_result {
        error = Some(format_vlc_error(err));
    }

    if error.is_none() {
        for (index, statement) in request.statements.iter().enumerate() {
            if let Err(stmt_err) = execute_statement(&mut database, statement) {
                error = Some(format!("Statement {}: {}", index + 1, stmt_err));
                break;
            }
        }
    }

    if error.is_none() {
        if let Err(commit_err) = database.exec(SQL_COMMIT) {
            error = Some(format_vlc_error(commit_err));
        }
    }

    if error.is_some() {
        let _ = database.exec(SQL_ROLLBACK);
    }

    let close_res = database.close();
    if error.is_none() && close_res.is_err() {
        error = Some(ERR_CLOSE_DATABASE_FAILED.to_string());
    }

    match error {
        None => FixtureSqlResponse::ok(),
        Some(msg) => FixtureSqlResponse::failure(msg),
    }
}

fn format_vlc_error(err: VlcError) -> String {
    match err {
        VlcError::Generic(msg)
        | VlcError::NotFound(msg)
        | VlcError::Unsupported(msg)
        | VlcError::InvalidArg(msg)
        | VlcError::Io(msg) => msg,
        other => other.to_string(),
    }
}

/// Minimal RFC-8259 JSON value representation for zero-dependency parsing.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            Self::Object(entries) => Some(entries),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            Self::Float(f) => Some(*f as i64),
            Self::Bool(b) => Some(i64::from(*b)),
            _ => None,
        }
    }

    fn get(&self, key: &str) -> Option<&JsonValue> {
        let entries = self.as_object()?;
        entries
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

struct JsonParser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            src: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len()
            && matches!(self.src[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn parse_root(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        let val = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.src.len() {
            return Err("Trailing characters after JSON payload".to_string());
        }
        Ok(val)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(b) => Err(format!("Unexpected byte 0x{:02x} in JSON", b)),
            None => Err("Unexpected end of JSON input".to_string()),
        }
    }

    fn parse_literal(&mut self, expected: &[u8], value: JsonValue) -> Result<JsonValue, String> {
        if self.src[self.pos..].starts_with(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err("Invalid JSON literal".to_string())
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("Expected '\"'".to_string());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.src.len() {
            let b = self.src[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .src
                    .get(self.pos)
                    .ok_or_else(|| "Unterminated escape in JSON string".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.pos + 1 >= self.src.len()
                                || self.src[self.pos] != b'\\'
                                || self.src[self.pos + 1] != b'u'
                            {
                                return Err("Unpaired high surrogate in JSON string".to_string());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("Invalid low surrogate in JSON string".to_string());
                            }
                            let combined =
                                0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            let ch = char::from_u32(combined)
                                .ok_or_else(|| "Invalid Unicode scalar value".to_string())?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(code as u32)
                                .ok_or_else(|| "Invalid Unicode scalar value".to_string())?;
                            out.push(ch);
                        }
                    }
                    _ => return Err("Invalid escape sequence in JSON string".to_string()),
                }
            } else if b < 0x20 {
                return Err("Unescaped control character in JSON string".to_string());
            } else {
                let rest = std::str::from_utf8(&self.src[self.pos..])
                    .map_err(|_| "Invalid UTF-8 in JSON string".to_string())?;
                let ch = rest
                    .chars()
                    .next()
                    .ok_or_else(|| "Unexpected end of JSON string".to_string())?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("Unterminated JSON string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.src.len() {
            return Err("Incomplete \\uXXXX escape".to_string());
        }
        let hex = std::str::from_utf8(&self.src[self.pos..self.pos + 4])
            .map_err(|_| "Invalid hex escape".to_string())?;
        self.pos += 4;
        u16::from_str_radix(hex, 16).map_err(|_| "Invalid hex digits in \\uXXXX".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err("Invalid JSON number".to_string()),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("Invalid fractional part in JSON number".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("Invalid exponent in JSON number".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        let slice = std::str::from_utf8(&self.src[start..self.pos])
            .map_err(|_| "Invalid UTF-8 in JSON number".to_string())?;
        if is_float {
            let f = slice
                .parse::<f64>()
                .map_err(|_| "Failed to parse JSON float".to_string())?;
            Ok(JsonValue::Float(f))
        } else if let Ok(n) = slice.parse::<i64>() {
            Ok(JsonValue::Int(n))
        } else {
            let f = slice
                .parse::<f64>()
                .map_err(|_| "Failed to parse large JSON integer".to_string())?;
            Ok(JsonValue::Float(f))
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err("Expected ',' or ']' in JSON array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("Expected ':' in JSON object".to_string());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                _ => return Err("Expected ',' or '}' in JSON object".to_string()),
            }
        }
    }
}

/// Parses a UTF-8 JSON document into [`JsonValue`].
pub fn parse_json(input: &str) -> Result<JsonValue, String> {
    JsonParser::new(input).parse_root()
}

fn json_escape_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Decodes a [`FixtureSqlRequest`] from JSON text, reproducing the exact
/// validation error messages of `VLCLibraryFixtureSQL.m`.
pub fn parse_fixture_request_json(input: &str) -> Result<FixtureSqlRequest, String> {
    let root = parse_json(input)?;
    if root.as_object().is_none() {
        return Err(ERR_INVALID_REQUEST.to_string());
    }

    let database = root
        .get("database")
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let statements_val = root.get("statements").and_then(JsonValue::as_array);
    let Some(statement_values) = statements_val else {
        return Err(ERR_INVALID_REQUEST.to_string());
    };
    if database.is_empty() || statement_values.is_empty() {
        return Err(ERR_INVALID_REQUEST.to_string());
    }

    let mut statements = Vec::with_capacity(statement_values.len());
    for (idx, stmt_val) in statement_values.iter().enumerate() {
        match parse_statement_json(stmt_val) {
            Ok(stmt) => statements.push(stmt),
            Err(err) => {
                return Err(format!("Statement {}: {}", idx + 1, err));
            }
        }
    }

    Ok(FixtureSqlRequest {
        database: database.to_string(),
        statements,
    })
}

fn parse_statement_json(value: &JsonValue) -> Result<FixtureSqlStatement, String> {
    if value.as_object().is_none() {
        return Err(ERR_INVALID_STATEMENT_REQUEST.to_string());
    }
    let Some(sql) = value.get("sql").and_then(JsonValue::as_str) else {
        return Err(ERR_INVALID_STATEMENT_REQUEST.to_string());
    };
    let Some(params_val) = value.get("parameters").and_then(JsonValue::as_array) else {
        return Err(ERR_INVALID_STATEMENT_REQUEST.to_string());
    };
    let Some(minimum_changes) = value.get("minimumChanges").and_then(JsonValue::as_i64) else {
        return Err(ERR_INVALID_STATEMENT_REQUEST.to_string());
    };

    let mut parameters = Vec::with_capacity(params_val.len());
    for param in params_val {
        match param {
            JsonValue::Int(n) => parameters.push(SqlParameter::Int(*n)),
            JsonValue::Float(f) => parameters.push(SqlParameter::Int(*f as i64)),
            JsonValue::Bool(b) => parameters.push(SqlParameter::Int(i64::from(*b))),
            JsonValue::String(s) => parameters.push(SqlParameter::Text(s.clone())),
            JsonValue::Null => parameters.push(SqlParameter::Null),
            JsonValue::Array(_) | JsonValue::Object(_) => {
                return Err(ERR_UNSUPPORTED_PARAMETER_TYPE.to_string());
            }
        }
    }

    Ok(FixtureSqlStatement {
        sql: sql.to_string(),
        parameters,
        minimum_changes,
    })
}

/// Processes a JSON request string against `opener` and returns `(response_json, success)`.
pub fn process_json_request<O: FixtureSqlOpener>(
    opener: &mut O,
    input_json: &str,
) -> (String, bool) {
    let response = match parse_fixture_request_json(input_json) {
        Ok(request) => execute_request(opener, &request),
        Err(err) => FixtureSqlResponse::failure(err),
    };
    let success = response.success;
    (response.to_json_string(), success)
}

/// Runs the fixture SQL stdio entrypoint over arbitrary `Read`/`Write` streams,
/// returning `true` for `EXIT_SUCCESS` and `false` for `EXIT_FAILURE`.
pub fn run_stdio<O: FixtureSqlOpener, R: Read, W: Write>(
    opener: &mut O,
    reader: &mut R,
    writer: &mut W,
) -> VlcResult<bool> {
    let mut input = String::new();
    reader
        .read_to_string(&mut input)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    let (response_json, success) = process_json_request(opener, &input);
    writer
        .write_all(response_json.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(success)
}

/// Pure-Rust in-memory fixture database implementation useful for unit testing
/// and validating fixture SQL request orchestration without linking `sqlite3`.
#[derive(Debug, Default)]
pub struct MockFixtureSqlState {
    pub valid_paths: HashSet<String>,
    pub busy_timeout_ms: Option<i32>,
    pub registered_collations: Vec<String>,
    pub executed_sql: Vec<String>,
    pub executed_statements: Vec<(String, Vec<SqlParameter>)>,
    pub in_transaction: bool,
    pub committed: bool,
    pub rolled_back: bool,
    pub closed: bool,
    pub fail_on_close: bool,
    pub changes_per_statement: Vec<VlcResult<i64>>,
    statement_cursor: usize,
}

impl MockFixtureSqlState {
    /// Creates an empty mock state accepting the given database path.
    pub fn with_database(path: impl Into<String>) -> Self {
        let mut valid_paths = HashSet::new();
        valid_paths.insert(path.into());
        Self {
            valid_paths,
            ..Self::default()
        }
    }

    /// Queues the simulated `sqlite3_changes()` or error result for the next statement.
    pub fn push_statement_result(&mut self, result: VlcResult<i64>) {
        self.changes_per_statement.push(result);
    }
}

/// Opener backed by a shared mutable reference to [`MockFixtureSqlState`].
pub struct MockFixtureSqlOpener<'a> {
    pub state: &'a mut MockFixtureSqlState,
}

/// Open database handle backed by [`MockFixtureSqlState`].
pub struct MockFixtureSqlDb<'a> {
    state: &'a mut MockFixtureSqlState,
}

impl FixtureSqlOpener for MockFixtureSqlOpener<'_> {
    type Db<'b>
        = MockFixtureSqlDb<'b>
    where
        Self: 'b;

    fn open_readwrite(&mut self, path: &str) -> VlcResult<Self::Db<'_>> {
        if !self.state.valid_paths.contains(path) {
            return Err(VlcError::NotFound(ERR_OPEN_DATABASE_FAILED.to_string()));
        }
        Ok(MockFixtureSqlDb { state: self.state })
    }
}

impl FixtureSqlDatabase for MockFixtureSqlDb<'_> {
    fn set_busy_timeout(&mut self, timeout_ms: i32) -> VlcResult<()> {
        self.state.busy_timeout_ms = Some(timeout_ms);
        Ok(())
    }

    fn create_collation(&mut self, name: &str, _comparator: CollationFn) -> VlcResult<()> {
        self.state.registered_collations.push(name.to_string());
        Ok(())
    }

    fn exec(&mut self, sql: &str) -> VlcResult<()> {
        self.state.executed_sql.push(sql.to_string());
        match sql {
            SQL_BEGIN_IMMEDIATE => self.state.in_transaction = true,
            SQL_COMMIT => {
                self.state.in_transaction = false;
                self.state.committed = true;
            }
            SQL_ROLLBACK => {
                self.state.in_transaction = false;
                self.state.rolled_back = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn execute_prepared(&mut self, sql: &str, parameters: &[SqlParameter]) -> VlcResult<i64> {
        self.state
            .executed_statements
            .push((sql.to_string(), parameters.to_vec()));
        let idx = self.state.statement_cursor;
        self.state.statement_cursor += 1;
        match self.state.changes_per_statement.get(idx) {
            Some(res) => res.clone(),
            None => Ok(1),
        }
    }

    fn close(self) -> VlcResult<()> {
        self.state.closed = true;
        if self.state.fail_on_close {
            Err(VlcError::Io(ERR_CLOSE_DATABASE_FAILED.to_string()))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn natural_ordering_numeric_diacritic_and_case_tiebreakers() {
        assert_eq!(compare_natural("track 2", "track 10"), Ordering::Less);
        assert_eq!(compare_natural("track 10", "track 2"), Ordering::Greater);

        // Diacritic-insensitive pass ties, so accent breaks the tie.
        assert_eq!(compare_natural("Cafe", "Café"), Ordering::Less);
        assert_eq!(compare_natural("Café", "cafe"), Ordering::Greater);

        // Case breaks ties only when diacritics also match.
        assert_eq!(compare_natural("Album", "album"), Ordering::Less);
        assert_eq!(compare_natural("album", "album"), Ordering::Equal);

        assert_eq!(compare_natural_bytes(b"ep2", b"ep10"), -1);
        assert_eq!(compare_natural_bytes(b"same", b"same"), 0);
    }

    #[test]
    fn sql_parameter_counting_ignores_literals_and_comments() {
        let sql = "UPDATE Media SET title = '? not a param', notes = \"@nope\" \
                   /* :ignored */ -- $ignored\n \
                   WHERE id = ? AND folder_id = ?2 AND name = :name AND tag = :name";
        assert_eq!(count_sql_parameters(sql), 3);
        assert_eq!(count_sql_parameters("DELETE FROM Folder WHERE id = ?1"), 1);
    }

    #[test]
    fn stdio_request_commits_and_registers_collations_and_pragmas() {
        let db_path = "/tmp/medialibrary_fixture.sqlite";
        let mut state = MockFixtureSqlState::with_database(db_path);
        state.push_statement_result(Ok(2));
        state.push_statement_result(Ok(1));

        let input = r#"{
            "database": "/tmp/medialibrary_fixture.sqlite",
            "statements": [
                {
                    "sql": "UPDATE Media SET title = ? WHERE id_media = ?",
                    "parameters": ["Updated Title", 42],
                    "minimumChanges": 1
                },
                {
                    "sql": "DELETE FROM Thumbnail WHERE id_thumbnail = ?",
                    "parameters": [null],
                    "minimumChanges": 1
                }
            ]
        }"#;

        let mut opener = MockFixtureSqlOpener { state: &mut state };
        let mut reader = Cursor::new(input.as_bytes());
        let mut output = Vec::new();
        let ok = run_stdio(&mut opener, &mut reader, &mut output).expect("stdio run succeeds");

        assert!(ok);
        assert_eq!(String::from_utf8(output).unwrap(), "{\"success\":true}");
        assert_eq!(state.busy_timeout_ms, Some(BUSY_TIMEOUT_MS));
        assert_eq!(
            state.registered_collations,
            vec![
                COLLATION_FILENAME.to_string(),
                COLLATION_UTF8_NATURAL.to_string()
            ]
        );
        assert_eq!(
            state.executed_sql,
            vec![
                PRAGMA_FOREIGN_KEYS_ON,
                PRAGMA_RECURSIVE_TRIGGERS_ON,
                SQL_BEGIN_IMMEDIATE,
                SQL_COMMIT,
            ]
        );
        assert!(state.committed);
        assert!(!state.rolled_back);
        assert!(state.closed);
    }

    #[test]
    fn insufficient_changes_triggers_rollback_and_formatted_error() {
        let db_path = "/tmp/medialibrary_fixture.sqlite";
        let mut state = MockFixtureSqlState::with_database(db_path);
        state.push_statement_result(Ok(0));

        let input = r#"{
            "database": "/tmp/medialibrary_fixture.sqlite",
            "statements": [
                {
                    "sql": "UPDATE Media SET title = ? WHERE id_media = ?",
                    "parameters": ["Title", 99],
                    "minimumChanges": 1
                }
            ]
        }"#;

        let mut opener = MockFixtureSqlOpener { state: &mut state };
        let (resp_json, ok) = process_json_request(&mut opener, input);

        assert!(!ok);
        assert!(state.rolled_back);
        assert!(!state.committed);
        assert!(state.closed);
        assert_eq!(
            resp_json,
            "{\"success\":false,\"error\":\"Statement 1: Fixture SQL changed 0 rows, expected at least 1\"}"
        );
    }

    #[test]
    fn parameter_count_and_invalid_json_validation() {
        let mut state = MockFixtureSqlState::with_database("/tmp/fixture.db");
        let mut opener = MockFixtureSqlOpener { state: &mut state };

        let bad_json = "{not valid";
        let (resp1, ok1) = process_json_request(&mut opener, bad_json);
        assert!(!ok1);
        assert!(resp1.contains("\"success\":false"));

        let mismatch_json = r#"{
            "database": "/tmp/fixture.db",
            "statements": [
                {
                    "sql": "UPDATE Media SET title = ? WHERE id_media = ?",
                    "parameters": ["OnlyOne"],
                    "minimumChanges": 1
                }
            ]
        }"#;
        let (resp2, ok2) = process_json_request(&mut opener, mismatch_json);
        assert!(!ok2);
        assert_eq!(
            resp2,
            "{\"success\":false,\"error\":\"Statement 1: Fixture SQL parameter count does not match the statement\"}"
        );
        assert!(state.rolled_back);
    }
}
