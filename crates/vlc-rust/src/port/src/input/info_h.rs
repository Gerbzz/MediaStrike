//! Pure-Rust port of `videolan/vlc` `src/input/info.h`.
//!
//! Upstream provenance:
//! - Source: `src/input/info.h` (with struct layouts from `include/vlc_input_item.h`)
//! - Copyright (C) 2010 Laurent Aimar (`<fenrir _AT_ videolan _DOT_ org>`)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides `Info` (`info_t`) and `InfoCategory` (`info_category_t`) management
//! helpers for input item metadata categories in safe, idiomatic Rust.

use std::fmt;

use crate::prelude::*;

/// Single named metadata entry inside an [`InfoCategory`] (`struct info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// Name of this info entry (`psz_name`).
    pub name: String,
    /// Optional value of this info entry (`psz_value`, initially `None`).
    pub value: Option<String>,
}

/// C-style alias matching upstream `info_t`.
#[allow(non_camel_case_types)]
pub type info_t = Info;

impl Info {
    /// Creates a new [`Info`] entry with the given `name` and no value (`None`).
    ///
    /// Mirrors `info_New(name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
        }
    }

    /// Creates a new [`Info`] entry with both `name` and `value`.
    pub fn with_value(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
        }
    }

    /// Returns the entry name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the entry value, if set.
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// Sets or replaces the entry value.
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = Some(value.into());
    }

    /// Clears the entry value back to `None`.
    pub fn clear_value(&mut self) {
        self.value = None;
    }
}

/// Named collection of [`Info`] entries (`struct info_category_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoCategory {
    /// Name of this category (`psz_name`).
    pub name: String,
    /// Ordered list of info entries in this category (`infos`).
    pub infos: Vec<Info>,
}

/// C-style alias matching upstream `info_category_t`.
#[allow(non_camel_case_types)]
pub type info_category_t = InfoCategory;

impl InfoCategory {
    /// Creates a new empty [`InfoCategory`] with the given `name`.
    ///
    /// Mirrors `info_category_New(name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            infos: Vec::new(),
        }
    }

    /// Returns `true` if this category is hidden (its name starts with `'.'`).
    ///
    /// Mirrors `info_category_IsHidden(cat)` from `include/vlc_input_item.h`.
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    /// Finds the first [`Info`] entry with matching `name`.
    ///
    /// Mirrors `info_category_FindInfo(cat, name)`.
    pub fn find_info(&self, name: &str) -> Option<&Info> {
        self.infos.iter().find(|info| info.name == name)
    }

    /// Finds the first [`Info`] entry with matching `name` for mutation.
    pub fn find_info_mut(&mut self, name: &str) -> Option<&mut Info> {
        self.infos.iter_mut().find(|info| info.name == name)
    }

    /// Replaces any existing entry sharing `info.name`, then appends `info` at the end.
    ///
    /// Mirrors `info_category_ReplaceInfo(cat, info)`: removes the previous entry
    /// with the same name (if any) and appends the new entry to the tail of `infos`.
    pub fn replace_info(&mut self, info: Info) {
        if let Some(pos) = self
            .infos
            .iter()
            .position(|existing| existing.name == info.name)
        {
            self.infos.remove(pos);
        }
        self.infos.push(info);
    }

    /// Adds or updates an entry using [`std::fmt::Arguments`], returning a mutable reference.
    ///
    /// Mirrors `info_category_VaAddInfo(cat, name, format, args)`:
    /// - If an entry with `name` already exists, updates its value in place.
    /// - Otherwise, creates a new entry and appends it to `infos`.
    pub fn add_info_fmt(&mut self, name: impl Into<String>, args: fmt::Arguments<'_>) -> &mut Info {
        let formatted = fmt::format(args);
        self.add_info(name, formatted)
    }

    /// Adds or updates an entry with a string value, returning a mutable reference.
    ///
    /// Mirrors `info_category_AddInfo(cat, name, ...)` for pre-formatted string values.
    pub fn add_info(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Info {
        let name = name.into();
        let value = value.into();
        if let Some(pos) = self.infos.iter().position(|info| info.name == name) {
            self.infos[pos].value = Some(value);
            &mut self.infos[pos]
        } else {
            self.infos.push(Info::with_value(name, value));
            let last = self.infos.len() - 1;
            &mut self.infos[last]
        }
    }

    /// Removes the first [`Info`] entry matching `name`.
    ///
    /// Mirrors `info_category_DeleteInfo(cat, name)`: returns `Ok(())` (`VLC_SUCCESS`)
    /// if removed, or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if not found.
    pub fn delete_info(&mut self, name: &str) -> VlcResult<()> {
        if let Some(pos) = self.infos.iter().position(|info| info.name == name) {
            self.infos.remove(pos);
            Ok(())
        } else {
            Err(VlcError::Generic(format!("info '{name}' not found")))
        }
    }

    /// Removes all [`Info`] entries from this category.
    pub fn clear(&mut self) {
        self.infos.clear();
    }

    /// Returns the number of [`Info`] entries in this category.
    pub fn len(&self) -> usize {
        self.infos.len()
    }

    /// Returns `true` if this category contains no [`Info`] entries.
    pub fn is_empty(&self) -> bool {
        self.infos.is_empty()
    }

    /// Iterates over the [`Info`] entries in insertion order.
    pub fn iter(&self) -> std::slice::Iter<'_, Info> {
        self.infos.iter()
    }

    /// Mutably iterates over the [`Info`] entries in insertion order.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Info> {
        self.infos.iter_mut()
    }
}

impl IntoIterator for InfoCategory {
    type Item = Info;
    type IntoIter = std::vec::IntoIter<Info>;

    fn into_iter(self) -> Self::IntoIter {
        self.infos.into_iter()
    }
}

impl<'a> IntoIterator for &'a InfoCategory {
    type Item = &'a Info;
    type IntoIter = std::slice::Iter<'a, Info>;

    fn into_iter(self) -> Self::IntoIter {
        self.infos.iter()
    }
}

impl<'a> IntoIterator for &'a mut InfoCategory {
    type Item = &'a mut Info;
    type IntoIter = std::slice::IterMut<'a, Info>;

    fn into_iter(self) -> Self::IntoIter {
        self.infos.iter_mut()
    }
}

/// Functional wrapper mirroring `info_New(name)`.
pub fn info_new(name: impl Into<String>) -> Info {
    Info::new(name)
}

/// Functional wrapper mirroring `info_Delete(i)` (explicit RAII drop).
pub fn info_delete(_info: Info) {}

/// Functional wrapper mirroring `info_category_New(name)`.
pub fn info_category_new(name: impl Into<String>) -> InfoCategory {
    InfoCategory::new(name)
}

/// Functional wrapper mirroring `info_category_FindInfo(cat, name)`.
pub fn info_category_find_info<'a>(cat: &'a InfoCategory, name: &str) -> Option<&'a Info> {
    cat.find_info(name)
}

/// Mutable lookup helper complementary to [`info_category_find_info`].
pub fn info_category_find_info_mut<'a>(
    cat: &'a mut InfoCategory,
    name: &str,
) -> Option<&'a mut Info> {
    cat.find_info_mut(name)
}

/// Functional wrapper mirroring `info_category_ReplaceInfo(cat, info)`.
pub fn info_category_replace_info(cat: &mut InfoCategory, info: Info) {
    cat.replace_info(info);
}

/// Functional wrapper mirroring `info_category_VaAddInfo(cat, name, format, args)`.
pub fn info_category_va_add_info<'a>(
    cat: &'a mut InfoCategory,
    name: impl Into<String>,
    args: fmt::Arguments<'_>,
) -> &'a mut Info {
    cat.add_info_fmt(name, args)
}

/// Functional wrapper mirroring `info_category_AddInfo(cat, name, ...)`.
pub fn info_category_add_info<'a>(
    cat: &'a mut InfoCategory,
    name: impl Into<String>,
    value: impl Into<String>,
) -> &'a mut Info {
    cat.add_info(name, value)
}

/// Functional wrapper mirroring `info_category_DeleteInfo(cat, name)`.
pub fn info_category_delete_info(cat: &mut InfoCategory, name: &str) -> VlcResult<()> {
    cat.delete_info(name)
}

/// Functional wrapper mirroring `info_category_Delete(cat)` (explicit RAII drop).
pub fn info_category_delete(_cat: InfoCategory) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_new_and_category_new() {
        let mut info = info_new("Codec");
        assert_eq!(info.name(), "Codec");
        assert_eq!(info.value(), None);
        info.set_value("H.264");
        assert_eq!(info.value(), Some("H.264"));
        info.clear_value();
        assert_eq!(info.value(), None);
        info_delete(info);

        let cat = info_category_new("Stream 0");
        assert_eq!(cat.name, "Stream 0");
        assert!(cat.is_empty());
        assert!(!cat.is_hidden());

        let hidden = InfoCategory::new(".hidden");
        assert!(hidden.is_hidden());

        let empty = InfoCategory::new("");
        assert!(!empty.is_hidden());
        info_category_delete(cat);
    }

    #[test]
    fn add_info_inserts_and_updates_in_place() {
        let mut cat = InfoCategory::new("Audio");
        info_category_add_info(&mut cat, "Codec", "AAC");
        info_category_va_add_info(&mut cat, "Sample rate", format_args!("{} Hz", 48_000));
        info_category_add_info(&mut cat, "Channels", "Stereo");

        // Updating an existing entry preserves its original position in the list.
        let updated = cat.add_info_fmt("Sample rate", format_args!("{} Hz", 44_100));
        assert_eq!(updated.value(), Some("44100 Hz"));

        let pairs: Vec<(&str, Option<&str>)> =
            cat.iter().map(|i| (i.name(), i.value())).collect();
        assert_eq!(
            pairs,
            vec![
                ("Codec", Some("AAC")),
                ("Sample rate", Some("44100 Hz")),
                ("Channels", Some("Stereo")),
            ]
        );
    }

    #[test]
    fn replace_info_removes_old_and_appends() {
        let mut cat = InfoCategory::new("Video");
        cat.add_info("Resolution", "1280x720");
        cat.add_info("Frame rate", "30");

        // Replacing "Resolution" removes the old entry and appends the new one at the tail.
        info_category_replace_info(&mut cat, Info::with_value("Resolution", "1920x1080"));
        info_category_replace_info(&mut cat, Info::with_value("Color space", "BT.709"));

        let names: Vec<&str> = (&cat).into_iter().map(Info::name).collect();
        assert_eq!(names, vec!["Frame rate", "Resolution", "Color space"]);
        assert_eq!(
            info_category_find_info(&cat, "Resolution").and_then(Info::value),
            Some("1920x1080")
        );
    }

    #[test]
    fn find_and_delete_info_behavior() {
        let mut cat = InfoCategory::new("General");
        cat.add_info("Title", "Demo");
        cat.add_info("Duration", "00:01:30");

        assert!(info_category_find_info(&cat, "Title").is_some());
        if let Some(entry) = info_category_find_info_mut(&mut cat, "Title") {
            entry.set_value("Updated Demo");
        }
        assert_eq!(
            cat.find_info("Title").and_then(Info::value),
            Some("Updated Demo")
        );

        assert_eq!(info_category_delete_info(&mut cat, "Title"), Ok(()));
        assert!(cat.find_info("Title").is_none());
        assert_eq!(cat.len(), 1);

        let missing = info_category_delete_info(&mut cat, "Missing");
        assert!(matches!(missing, Err(VlcError::Generic(_))));

        cat.clear();
        assert!(cat.is_empty());
    }
}
