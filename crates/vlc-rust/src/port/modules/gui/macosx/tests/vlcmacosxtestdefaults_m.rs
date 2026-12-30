//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCMacOSXTestDefaults.m`.
//!
//! Upstream file: `modules/gui/macosx/tests/VLCMacOSXTestDefaults.m` (~104 LOC)
//! Upstream copyright: Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Provides an in-memory user-defaults store (`VLCMacOSXTestDefaults`) mirroring
//! the macOS UI test `NSUserDefaults` subclass used to isolate preferences in tests.

use std::collections::HashMap;

use crate::prelude::*;

/// Default suite name passed to `-[NSUserDefaults initWithSuiteName:]` in upstream.
pub const VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME: &str = "org.videolan.VLCMacOSXTests";

/// Dynamically typed value stored in [`VlcMacOsxTestDefaults`].
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultsValue {
    Bool(bool),
    Integer(i64),
    Float(f32),
    Double(f64),
    String(String),
    Array(Vec<DefaultsValue>),
    Dictionary(HashMap<String, DefaultsValue>),
    Data(Vec<u8>),
}

impl DefaultsValue {
    /// Converts the value according to Foundation `-[NSObject boolValue]` semantics.
    pub fn as_bool(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Integer(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::Double(d) => *d != 0.0,
            Self::String(s) => parse_objc_bool(s),
            Self::Array(_) | Self::Dictionary(_) | Self::Data(_) => false,
        }
    }

    /// Converts the value according to Foundation `-[NSObject integerValue]` semantics.
    pub fn as_integer(&self) -> i64 {
        match self {
            Self::Bool(b) => i64::from(*b),
            Self::Integer(i) => *i,
            Self::Float(f) => *f as i64,
            Self::Double(d) => *d as i64,
            Self::String(s) => parse_objc_integer(s),
            Self::Array(_) | Self::Dictionary(_) | Self::Data(_) => 0,
        }
    }

    /// Converts the value according to Foundation `-[NSObject floatValue]` semantics.
    pub fn as_float(&self) -> f32 {
        match self {
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Integer(i) => *i as f32,
            Self::Float(f) => *f,
            Self::Double(d) => *d as f32,
            Self::String(s) => parse_objc_float(s),
            Self::Array(_) | Self::Dictionary(_) | Self::Data(_) => 0.0,
        }
    }

    /// Converts the value according to Foundation `-[NSObject doubleValue]` semantics.
    pub fn as_double(&self) -> f64 {
        match self {
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Integer(i) => *i as f64,
            Self::Float(f) => f64::from(*f),
            Self::Double(d) => *d,
            Self::String(s) => parse_objc_double(s),
            Self::Array(_) | Self::Dictionary(_) | Self::Data(_) => 0.0,
        }
    }

    /// Returns the string slice if this value is [`DefaultsValue::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

impl From<bool> for DefaultsValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for DefaultsValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for DefaultsValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<f32> for DefaultsValue {
    fn from(value: f32) -> Self {
        Self::Float(value)
    }
}

impl From<f64> for DefaultsValue {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<String> for DefaultsValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for DefaultsValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<Vec<String>> for DefaultsValue {
    fn from(value: Vec<String>) -> Self {
        Self::Array(value.into_iter().map(DefaultsValue::String).collect())
    }
}

impl From<Vec<DefaultsValue>> for DefaultsValue {
    fn from(value: Vec<DefaultsValue>) -> Self {
        Self::Array(value)
    }
}

impl From<HashMap<String, DefaultsValue>> for DefaultsValue {
    fn from(value: HashMap<String, DefaultsValue>) -> Self {
        Self::Dictionary(value)
    }
}

impl From<Vec<u8>> for DefaultsValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Data(value)
    }
}

impl TryFrom<VlcValue> for DefaultsValue {
    type Error = VlcError;

    fn try_from(value: VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Bool(b) => Ok(Self::Bool(b)),
            VlcValue::Int(i) => Ok(Self::Integer(i)),
            VlcValue::Float(f) => Ok(Self::Float(f)),
            VlcValue::String(s) => Ok(Self::String(s)),
            VlcValue::Coords { .. } | VlcValue::Void => Err(VlcError::Unsupported(
                "VlcValue::Coords and VlcValue::Void are not representable in VLCMacOSXTestDefaults"
                    .to_owned(),
            )),
        }
    }
}

/// In-memory preferences store for macOS UI tests (`VLCMacOSXTestDefaults`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMacOsxTestDefaults {
    suite_name: String,
    values: HashMap<String, DefaultsValue>,
}

/// Upstream Objective-C type alias for [`VlcMacOsxTestDefaults`].
pub type VLCMacOSXTestDefaults = VlcMacOsxTestDefaults;

impl Default for VlcMacOsxTestDefaults {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMacOsxTestDefaults {
    /// Creates an empty in-memory defaults store initialized with
    /// [`VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME`].
    pub fn new() -> Self {
        Self {
            suite_name: VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME.to_owned(),
            values: HashMap::new(),
        }
    }

    /// Creates an empty in-memory defaults store with a custom suite name.
    pub fn with_suite_name(suite_name: impl Into<String>) -> Self {
        Self {
            suite_name: suite_name.into(),
            values: HashMap::new(),
        }
    }

    /// Returns the suite name associated with this defaults instance.
    pub fn suite_name(&self) -> &str {
        &self.suite_name
    }

    /// Returns the number of stored preference entries.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if no preference entries are currently stored.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults objectForKey:]`.
    pub fn object_for_key(&self, key: &str) -> Option<&DefaultsValue> {
        self.values.get(key)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults stringArrayForKey:]`.
    ///
    /// Returns `None` if the key is missing, not an array, or if any array
    /// element is not a string.
    pub fn string_array_for_key(&self, key: &str) -> Option<Vec<&str>> {
        let DefaultsValue::Array(items) = self.object_for_key(key)? else {
            return None;
        };
        let mut strings = Vec::with_capacity(items.len());
        for element in items {
            strings.push(element.as_str()?);
        }
        Some(strings)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults stringForKey:]`.
    pub fn string_for_key(&self, key: &str) -> Option<&str> {
        self.object_for_key(key).and_then(DefaultsValue::as_str)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults boolForKey:]`.
    pub fn bool_for_key(&self, key: &str) -> bool {
        self.object_for_key(key)
            .is_some_and(DefaultsValue::as_bool)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults integerForKey:]`.
    pub fn integer_for_key(&self, key: &str) -> i64 {
        self.object_for_key(key)
            .map_or(0, DefaultsValue::as_integer)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults floatForKey:]`.
    pub fn float_for_key(&self, key: &str) -> f32 {
        self.object_for_key(key)
            .map_or(0.0, DefaultsValue::as_float)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults doubleForKey:]`.
    pub fn double_for_key(&self, key: &str) -> f64 {
        self.object_for_key(key)
            .map_or(0.0, DefaultsValue::as_double)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults setObject:forKey:]`.
    ///
    /// Passing `None` removes the key, matching Objective-C subscripting
    /// `self.values[key] = nil`.
    pub fn set_object(&mut self, value: Option<DefaultsValue>, key: impl Into<String>) {
        let key = key.into();
        match value {
            Some(val) => {
                self.values.insert(key, val);
            }
            None => {
                self.values.remove(&key);
            }
        }
    }

    /// Convenience helper to store a non-null preference value for `key`.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<DefaultsValue>) {
        self.values.insert(key.into(), value.into());
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults removeObjectForKey:]`.
    pub fn remove_object_for_key(&mut self, key: &str) -> Option<DefaultsValue> {
        self.values.remove(key)
    }

    /// Equivalent to `-[VLCMacOSXTestDefaults registerDefaults:]`.
    ///
    /// Inserts each `(key, value)` pair only if `key` is not already present.
    pub fn register_defaults<I, K>(&mut self, values: I)
    where
        I: IntoIterator<Item = (K, DefaultsValue)>,
        K: Into<String>,
    {
        for (key, value) in values {
            self.values.entry(key.into()).or_insert(value);
        }
    }
}

fn parse_objc_bool(s: &str) -> bool {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if matches!(first, 'Y' | 'y' | 'T' | 't') {
        return true;
    }

    let rest = if matches!(first, '+' | '-') {
        chars.as_str()
    } else {
        trimmed
    };

    for ch in rest.chars() {
        if ch == '0' {
            continue;
        }
        return matches!(ch, '1'..='9');
    }
    false
}

fn parse_objc_integer(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return 0;
    }

    let mut idx = 0;
    let negative = match bytes[0] {
        b'-' => {
            idx = 1;
            true
        }
        b'+' => {
            idx = 1;
            false
        }
        _ => false,
    };

    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return 0;
    }

    match trimmed[..idx].parse::<i64>() {
        Ok(val) => val,
        Err(_) => {
            if negative {
                i64::MIN
            } else {
                i64::MAX
            }
        }
    }
}

fn scan_float_prefix(s: &str) -> Option<&str> {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut idx = 0;
    if matches!(bytes[0], b'+' | b'-') {
        idx += 1;
    }

    let mut saw_digit = false;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        saw_digit = true;
        idx += 1;
    }
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            saw_digit = true;
            idx += 1;
        }
    }
    if !saw_digit {
        return None;
    }

    if idx < bytes.len() && matches!(bytes[idx], b'e' | b'E') {
        let exp_start = idx;
        idx += 1;
        if idx < bytes.len() && matches!(bytes[idx], b'+' | b'-') {
            idx += 1;
        }
        let exp_digits_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == exp_digits_start {
            idx = exp_start;
        }
    }

    Some(&trimmed[..idx])
}

fn parse_objc_float(s: &str) -> f32 {
    scan_float_prefix(s)
        .and_then(|prefix| prefix.parse::<f32>().ok())
        .unwrap_or(0.0)
}

fn parse_objc_double(s: &str) -> f64 {
    scan_float_prefix(s)
        .and_then(|prefix| prefix.parse::<f64>().ok())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_suite_and_basic_crud() {
        let mut defaults = VlcMacOsxTestDefaults::new();
        assert_eq!(defaults.suite_name(), VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME);
        assert!(defaults.is_empty());

        defaults.set("username", "vlc_user");
        defaults.set("volume", 75_i64);
        assert_eq!(defaults.string_for_key("username"), Some("vlc_user"));
        assert_eq!(defaults.integer_for_key("volume"), 75);
        assert_eq!(defaults.string_for_key("volume"), None);

        let removed = defaults.remove_object_for_key("username");
        assert_eq!(removed, Some(DefaultsValue::String("vlc_user".to_owned())));
        assert_eq!(defaults.object_for_key("username"), None);

        defaults.set_object(None, "volume");
        assert!(defaults.is_empty());
    }

    #[test]
    fn string_array_requires_all_string_elements() {
        let mut defaults = VlcMacOsxTestDefaults::new();
        defaults.set("empty", Vec::<String>::new());
        defaults.set("valid", vec!["a".to_owned(), "b".to_owned()]);
        defaults.set(
            "mixed",
            vec![
                DefaultsValue::String("a".to_owned()),
                DefaultsValue::Integer(42),
            ],
        );
        defaults.set("not_array", "hello");

        assert_eq!(defaults.string_array_for_key("empty"), Some(vec![]));
        assert_eq!(
            defaults.string_array_for_key("valid"),
            Some(vec!["a", "b"])
        );
        assert_eq!(defaults.string_array_for_key("mixed"), None);
        assert_eq!(defaults.string_array_for_key("not_array"), None);
        assert_eq!(defaults.string_array_for_key("missing"), None);
    }

    #[test]
    fn register_defaults_preserves_existing_values() {
        let mut defaults = VlcMacOsxTestDefaults::new();
        defaults.set("existing", "override");

        defaults.register_defaults([
            ("existing", DefaultsValue::from("default")),
            ("fresh_bool", DefaultsValue::from(true)),
            ("fresh_double", DefaultsValue::from(1.5_f64)),
        ]);

        assert_eq!(defaults.string_for_key("existing"), Some("override"));
        assert!(defaults.bool_for_key("fresh_bool"));
        assert!((defaults.double_for_key("fresh_double") - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn scalar_coercions_match_foundation_semantics() {
        let mut defaults = VlcMacOsxTestDefaults::new();
        defaults.set("bool_yes", "  YES");
        defaults.set("bool_zero", "000");
        defaults.set("bool_neg", "-1");
        defaults.set("int_prefix", "  -42px");
        defaults.set("float_str", " 3.25e1abc");

        assert!(defaults.bool_for_key("bool_yes"));
        assert!(!defaults.bool_for_key("bool_zero"));
        assert!(defaults.bool_for_key("bool_neg"));
        assert!(!defaults.bool_for_key("missing"));

        assert_eq!(defaults.integer_for_key("int_prefix"), -42);
        assert_eq!(defaults.integer_for_key("missing"), 0);

        assert!((defaults.float_for_key("float_str") - 32.5_f32).abs() < 1e-6);
        assert!((defaults.double_for_key("float_str") - 32.5_f64).abs() < 1e-12);
    }
}
