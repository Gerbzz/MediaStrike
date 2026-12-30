//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCMacOSXTestDefaults.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCMacOSXTestDefaults.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides an in-memory `NSUserDefaults`-compatible preference store
//! (`VLCMacOSXTestDefaults`) used to isolate macOS GUI unit tests from persistent
//! system preferences.

use std::collections::HashMap;

use crate::prelude::*;

/// Default suite name used by `VLCMacOSXTestDefaults` (`org.videolan.VLCMacOSXTests`).
pub const VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME: &str = "org.videolan.VLCMacOSXTests";

/// Typed preference value stored in [`VLCMacOSXTestDefaults`], modeling the
/// property-list types accepted by `NSUserDefaults`.
#[derive(Debug, Clone, PartialEq)]
pub enum TestDefaultValue {
    Bool(bool),
    Integer(i64),
    Float(f32),
    Double(f64),
    String(String),
    StringArray(Vec<String>),
    Data(Vec<u8>),
}

impl TestDefaultValue {
    /// Converts this preference value into a `bool` following `NSUserDefaults` /
    /// Cocoa `boolValue` coercion rules.
    pub fn as_bool(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Integer(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::Double(d) => *d != 0.0,
            Self::String(s) => parse_cocoa_bool(s),
            Self::StringArray(_) | Self::Data(_) => false,
        }
    }

    /// Converts this preference value into an `i64` following `NSUserDefaults` /
    /// Cocoa `integerValue` coercion rules.
    pub fn as_integer(&self) -> i64 {
        match self {
            Self::Bool(b) => i64::from(*b),
            Self::Integer(i) => *i,
            Self::Float(f) => *f as i64,
            Self::Double(d) => *d as i64,
            Self::String(s) => s.trim().parse::<i64>().unwrap_or(0),
            Self::StringArray(_) | Self::Data(_) => 0,
        }
    }

    /// Converts this preference value into an `f32` following `NSUserDefaults` /
    /// Cocoa `floatValue` coercion rules.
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
            Self::String(s) => s.trim().parse::<f32>().unwrap_or(0.0),
            Self::StringArray(_) | Self::Data(_) => 0.0,
        }
    }

    /// Converts this preference value into an `f64` following `NSUserDefaults` /
    /// Cocoa `doubleValue` coercion rules.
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
            Self::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
            Self::StringArray(_) | Self::Data(_) => 0.0,
        }
    }

    /// Returns the underlying string slice if this value is [`TestDefaultValue::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns the underlying string slice array if this value is [`TestDefaultValue::StringArray`].
    pub fn as_string_array(&self) -> Option<&[String]> {
        match self {
            Self::StringArray(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// Converts this preference value to a [`VlcValue`] when representable.
    pub fn to_vlc_value(&self) -> VlcResult<VlcValue> {
        match self {
            Self::Bool(b) => Ok(VlcValue::Bool(*b)),
            Self::Integer(i) => Ok(VlcValue::Int(*i)),
            Self::Float(f) => Ok(VlcValue::Float(*f)),
            Self::Double(d) => Ok(VlcValue::Float(*d as f32)),
            Self::String(s) => Ok(VlcValue::String(s.clone())),
            Self::StringArray(_) | Self::Data(_) => Err(VlcError::BadVar),
        }
    }
}

impl From<bool> for TestDefaultValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for TestDefaultValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for TestDefaultValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<f32> for TestDefaultValue {
    fn from(value: f32) -> Self {
        Self::Float(value)
    }
}

impl From<f64> for TestDefaultValue {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<&str> for TestDefaultValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for TestDefaultValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<Vec<String>> for TestDefaultValue {
    fn from(value: Vec<String>) -> Self {
        Self::StringArray(value)
    }
}

impl From<Vec<u8>> for TestDefaultValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Data(value)
    }
}

impl TryFrom<VlcValue> for TestDefaultValue {
    type Error = VlcError;

    fn try_from(value: VlcValue) -> VlcResult<Self> {
        match value {
            VlcValue::Bool(b) => Ok(Self::Bool(b)),
            VlcValue::Int(i) => Ok(Self::Integer(i)),
            VlcValue::Float(f) => Ok(Self::Float(f)),
            VlcValue::String(s) => Ok(Self::String(s)),
            VlcValue::Coords { .. } | VlcValue::Void => Err(VlcError::BadVar),
        }
    }
}

fn parse_cocoa_bool(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    let trimmed = trimmed.strip_prefix('+').unwrap_or(trimmed);
    let trimmed = trimmed.strip_prefix('-').unwrap_or(trimmed);
    let mut chars = trimmed.chars();
    match chars.next() {
        Some('Y' | 'y' | 'T' | 't') => true,
        Some('1'..='9') => true,
        _ => false,
    }
}

/// In-memory preferences store mirroring `@interface VLCMacOSXTestDefaults : NSUserDefaults`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMacOSXTestDefaults {
    suite_name: String,
    values: HashMap<String, TestDefaultValue>,
}

impl Default for VLCMacOSXTestDefaults {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCMacOSXTestDefaults {
    /// Creates an empty in-memory defaults store bound to [`VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME`].
    pub fn new() -> Self {
        Self::with_suite_name(VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME)
    }

    /// Creates an empty in-memory defaults store with a custom suite name.
    pub fn with_suite_name(suite_name: impl Into<String>) -> Self {
        Self {
            suite_name: suite_name.into(),
            values: HashMap::new(),
        }
    }

    /// Returns the suite name associated with this defaults store.
    pub fn suite_name(&self) -> &str {
        &self.suite_name
    }

    /// Returns the raw stored value for `key` (`objectForKey:`).
    pub fn object_for_key(&self, key: &str) -> Option<&TestDefaultValue> {
        self.values.get(key)
    }

    /// Returns the string array for `key` if present and typed as `StringArray` (`stringArrayForKey:`).
    pub fn string_array_for_key(&self, key: &str) -> Option<&[String]> {
        self.values.get(key).and_then(TestDefaultValue::as_string_array)
    }

    /// Returns the string for `key` if present and typed as `String` (`stringForKey:`).
    pub fn string_for_key(&self, key: &str) -> Option<&str> {
        self.values.get(key).and_then(TestDefaultValue::as_str)
    }

    /// Returns the boolean representation for `key`, or `false` if absent (`boolForKey:`).
    pub fn bool_for_key(&self, key: &str) -> bool {
        self.values
            .get(key)
            .is_some_and(TestDefaultValue::as_bool)
    }

    /// Returns the integer representation for `key`, or `0` if absent (`integerForKey:`).
    pub fn integer_for_key(&self, key: &str) -> i64 {
        self.values
            .get(key)
            .map_or(0, TestDefaultValue::as_integer)
    }

    /// Returns the single-precision float representation for `key`, or `0.0` if absent (`floatForKey:`).
    pub fn float_for_key(&self, key: &str) -> f32 {
        self.values
            .get(key)
            .map_or(0.0, TestDefaultValue::as_float)
    }

    /// Returns the double-precision float representation for `key`, or `0.0` if absent (`doubleForKey:`).
    pub fn double_for_key(&self, key: &str) -> f64 {
        self.values
            .get(key)
            .map_or(0.0, TestDefaultValue::as_double)
    }

    /// Inserts or replaces the value for `key` (`setObject:forKey:`).
    pub fn set_object(&mut self, value: impl Into<TestDefaultValue>, key: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    /// Sets a boolean value for `key` (`setBool:forKey:`).
    pub fn set_bool(&mut self, value: bool, key: impl Into<String>) {
        self.set_object(TestDefaultValue::Bool(value), key);
    }

    /// Sets an integer value for `key` (`setInteger:forKey:`).
    pub fn set_integer(&mut self, value: i64, key: impl Into<String>) {
        self.set_object(TestDefaultValue::Integer(value), key);
    }

    /// Sets a single-precision float value for `key` (`setFloat:forKey:`).
    pub fn set_float(&mut self, value: f32, key: impl Into<String>) {
        self.set_object(TestDefaultValue::Float(value), key);
    }

    /// Sets a double-precision float value for `key` (`setDouble:forKey:`).
    pub fn set_double(&mut self, value: f64, key: impl Into<String>) {
        self.set_object(TestDefaultValue::Double(value), key);
    }

    /// Sets a string value for `key`.
    pub fn set_string(&mut self, value: impl Into<String>, key: impl Into<String>) {
        self.set_object(TestDefaultValue::String(value.into()), key);
    }

    /// Sets a string array value for `key`.
    pub fn set_string_array(&mut self, value: Vec<String>, key: impl Into<String>) {
        self.set_object(TestDefaultValue::StringArray(value), key);
    }

    /// Removes `key` from the in-memory dictionary, returning the previous value if any (`removeObjectForKey:`).
    pub fn remove_object_for_key(&mut self, key: &str) -> Option<TestDefaultValue> {
        self.values.remove(key)
    }

    /// Registers default entries without overwriting any keys already set (`registerDefaults:`).
    pub fn register_defaults<I, K, V>(&mut self, defaults: I)
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<TestDefaultValue>,
    {
        for (key, value) in defaults {
            self.values.entry(key.into()).or_insert_with(|| value.into());
        }
    }

    /// Returns `true` if `key` is present in the store.
    pub fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// Returns the number of keys stored.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if no keys are stored.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Removes all stored entries.
    pub fn clear(&mut self) {
        self.values.clear();
    }

    /// Returns a read-only view of all stored key/value pairs (`dictionaryRepresentation`).
    pub fn dictionary_representation(&self) -> &HashMap<String, TestDefaultValue> {
        &self.values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_suite_and_missing_key_fallbacks() {
        let defaults = VLCMacOSXTestDefaults::new();
        assert_eq!(defaults.suite_name(), VLC_MACOSX_TEST_DEFAULTS_SUITE_NAME);
        assert!(defaults.is_empty());
        assert_eq!(defaults.object_for_key("missing"), None);
        assert_eq!(defaults.string_for_key("missing"), None);
        assert_eq!(defaults.string_array_for_key("missing"), None);
        assert!(!defaults.bool_for_key("missing"));
        assert_eq!(defaults.integer_for_key("missing"), 0);
        assert_eq!(defaults.float_for_key("missing"), 0.0);
        assert_eq!(defaults.double_for_key("missing"), 0.0);
    }

    #[test]
    fn typed_setters_getters_and_removal() {
        let mut defaults = VLCMacOSXTestDefaults::new();
        defaults.set_bool(true, "autoPlay");
        defaults.set_integer(42, "volume");
        defaults.set_float(1.5, "playbackRate");
        defaults.set_double(2.25, "aspectRatio");
        defaults.set_string("Dark", "theme");
        defaults.set_string_array(vec!["a".into(), "b".into()], "recentFiles");

        assert_eq!(defaults.len(), 6);
        assert!(defaults.bool_for_key("autoPlay"));
        assert_eq!(defaults.integer_for_key("volume"), 42);
        assert_eq!(defaults.float_for_key("playbackRate"), 1.5);
        assert_eq!(defaults.double_for_key("aspectRatio"), 2.25);
        assert_eq!(defaults.string_for_key("theme"), Some("Dark"));
        assert_eq!(
            defaults.string_array_for_key("recentFiles"),
            Some(&["a".to_string(), "b".to_string()][..])
        );

        let removed = defaults.remove_object_for_key("volume");
        assert_eq!(removed, Some(TestDefaultValue::Integer(42)));
        assert!(!defaults.contains_key("volume"));
        assert_eq!(defaults.integer_for_key("volume"), 0);
    }

    #[test]
    fn register_defaults_preserves_existing_values() {
        let mut defaults = VLCMacOSXTestDefaults::new();
        defaults.set_integer(99, "volume");
        defaults.register_defaults([
            ("volume", TestDefaultValue::from(50_i64)),
            ("muted", TestDefaultValue::from(true)),
            ("language", TestDefaultValue::from("en")),
        ]);

        assert_eq!(defaults.integer_for_key("volume"), 99);
        assert!(defaults.bool_for_key("muted"));
        assert_eq!(defaults.string_for_key("language"), Some("en"));
    }

    #[test]
    fn coercion_and_vlc_value_interop() {
        let mut defaults = VLCMacOSXTestDefaults::new();
        defaults.set_string("YES", "flagYes");
        defaults.set_string("0", "flagZero");
        defaults.set_string(" 123 ", "numStr");
        defaults.set_object(TestDefaultValue::Data(vec![1, 2, 3]), "blob");

        assert!(defaults.bool_for_key("flagYes"));
        assert!(!defaults.bool_for_key("flagZero"));
        assert_eq!(defaults.integer_for_key("numStr"), 123);
        assert_eq!(defaults.string_for_key("blob"), None);
        assert_eq!(defaults.string_array_for_key("flagYes"), None);

        let vlc_val = defaults
            .object_for_key("numStr")
            .expect("numStr present")
            .to_vlc_value()
            .expect("string converts to VlcValue");
        assert_eq!(vlc_val, VlcValue::String(" 123 ".to_owned()));

        let converted = TestDefaultValue::try_from(VlcValue::Int(7)).expect("int converts");
        assert_eq!(converted, TestDefaultValue::Integer(7));
        assert_eq!(
            TestDefaultValue::try_from(VlcValue::Void),
            Err(VlcError::BadVar)
        );
    }
}
