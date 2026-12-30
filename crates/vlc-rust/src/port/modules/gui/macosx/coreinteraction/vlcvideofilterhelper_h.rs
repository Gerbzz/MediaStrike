//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/coreinteraction/VLCVideoFilterHelper.h`.
//!
//! Copyright (C) 2006-2019 VLC authors and VideoLAN
//! Upstream author: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), and compatible with MediaStrike's LGPL-2.1-or-later /
//! GPL-2.0-or-later VLC port provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// VLC video output variable categories associated with video filters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoFilterCategory {
    /// Module providing `"video splitter"` (`"video-splitter"`).
    VideoSplitter,
    /// Module providing `"video filter"` (`"video-filter"`).
    VideoFilter,
    /// Module providing `"sub source"` (`"sub-source"`).
    SubSource,
    /// Module providing `"sub filter"` (`"sub-filter"`).
    SubFilter,
}

impl VideoFilterCategory {
    /// Returns the VLC vout variable name corresponding to this filter category.
    pub const fn var_name(self) -> &'static str {
        match self {
            Self::VideoSplitter => "video-splitter",
            Self::VideoFilter => "video-filter",
            Self::SubSource => "sub-source",
            Self::SubFilter => "sub-filter",
        }
    }

    /// Maps an upstream VLC module capability string to a [`VideoFilterCategory`].
    pub fn from_capability(capability: &str) -> Option<Self> {
        match capability {
            "video splitter" => Some(Self::VideoSplitter),
            "video filter" => Some(Self::VideoFilter),
            "sub source" => Some(Self::SubSource),
            "sub filter" => Some(Self::SubFilter),
            _ => None,
        }
    }
}

/// Registered filter metadata, active state, and property values.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFilterDescriptor {
    pub name: String,
    pub category: VideoFilterCategory,
    pub enabled: bool,
    pub properties: HashMap<String, VlcValue>,
}

impl VideoFilterDescriptor {
    /// Creates a new disabled descriptor for the given filter name and category.
    pub fn new(name: impl Into<String>, category: VideoFilterCategory) -> Self {
        Self {
            name: name.into(),
            category,
            enabled: false,
            properties: HashMap::new(),
        }
    }
}

/// Interface contract mirroring Objective-C `@interface VLCVideoFilterHelper : NSObject`.
pub trait VideoFilterHelper {
    /// Enables or disables the named video filter (`+setVideoFilter:on:`).
    fn set_video_filter(&mut self, name: &str, on: bool) -> VlcResult<()>;

    /// Sets a typed property on a video filter (`+setVideoFilterProperty:forFilter:withValue:`).
    fn set_video_filter_property(
        &mut self,
        property: &str,
        filter: &str,
        value: VlcValue,
    ) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCVideoFilterHelper` managing filter chains and properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcVideoFilterHelper {
    filters: HashMap<String, VideoFilterDescriptor>,
    chains: HashMap<VideoFilterCategory, Vec<String>>,
}

/// Exact-case upstream type alias for `VLCVideoFilterHelper`.
#[allow(non_camel_case_types)]
pub type VLCVideoFilterHelper = VlcVideoFilterHelper;

impl VlcVideoFilterHelper {
    /// Creates an empty [`VlcVideoFilterHelper`] with no registered filters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a filter module name and its [`VideoFilterCategory`].
    pub fn register_filter(
        &mut self,
        name: impl Into<String>,
        category: VideoFilterCategory,
    ) -> VlcResult<()> {
        let name = name.into();
        validate_filter_name(&name)?;
        self.filters
            .entry(name.clone())
            .and_modify(|desc| desc.category = category)
            .or_insert_with(|| VideoFilterDescriptor::new(name, category));
        Ok(())
    }

    /// Enables or disables the named video filter and updates its category's filter chain.
    pub fn set_video_filter(&mut self, name: &str, on: bool) -> VlcResult<()> {
        validate_filter_name(name)?;
        let desc = self
            .filters
            .get_mut(name)
            .ok_or_else(|| VlcError::NotFound(format!("Unable to find filter module \"{name}\"")))?;

        desc.enabled = on;
        let chain = self.chains.entry(desc.category).or_default();
        if on {
            if !chain.iter().any(|existing| existing == name) {
                chain.push(name.to_owned());
            }
        } else {
            chain.retain(|existing| existing != name);
        }
        Ok(())
    }

    /// Updates a named property for a registered filter with a [`VlcValue`].
    pub fn set_video_filter_property(
        &mut self,
        property: &str,
        filter: &str,
        value: VlcValue,
    ) -> VlcResult<()> {
        if property.is_empty() {
            return Err(VlcError::InvalidArg("filter property name must not be empty".to_owned()));
        }
        validate_filter_name(filter)?;
        if matches!(value, VlcValue::Void) {
            return Err(VlcError::BadVar);
        }

        let desc = self
            .filters
            .get_mut(filter)
            .ok_or_else(|| VlcError::NotFound(format!("Unable to find filter module \"{filter}\"")))?;
        desc.properties.insert(property.to_owned(), value);
        Ok(())
    }

    /// Returns `true` if `name` is registered and currently enabled.
    pub fn is_filter_enabled(&self, name: &str) -> bool {
        self.filters.get(name).is_some_and(|desc| desc.enabled)
    }

    /// Returns the registered [`VideoFilterCategory`] for `name`, if known.
    pub fn filter_category(&self, name: &str) -> Option<VideoFilterCategory> {
        self.filters.get(name).map(|desc| desc.category)
    }

    /// Returns the colon-delimited active filter chain string for `category`.
    pub fn filter_chain_string(&self, category: VideoFilterCategory) -> String {
        self.chains
            .get(&category)
            .map(|items| Self::format_filter_chain(items))
            .unwrap_or_default()
    }

    /// Looks up a previously set property value on `filter`.
    pub fn filter_property(&self, filter: &str, property: &str) -> Option<&VlcValue> {
        self.filters
            .get(filter)
            .and_then(|desc| desc.properties.get(property))
    }

    /// Parses a VLC colon-delimited filter chain string (`"a:b:c"`), ignoring empty segments.
    pub fn parse_filter_chain(chain: &str) -> Vec<String> {
        let mut parsed = Vec::new();
        for segment in chain.split(':') {
            let trimmed = segment.trim();
            if !trimmed.is_empty() && !parsed.iter().any(|existing| existing == trimmed) {
                parsed.push(trimmed.to_owned());
            }
        }
        parsed
    }

    /// Formats filter names into VLC's colon-delimited chain string (`"a:b:c"`).
    pub fn format_filter_chain(names: &[String]) -> String {
        names
            .iter()
            .filter(|name| !name.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(":")
    }
}

impl VideoFilterHelper for VlcVideoFilterHelper {
    fn set_video_filter(&mut self, name: &str, on: bool) -> VlcResult<()> {
        Self::set_video_filter(self, name, on)
    }

    fn set_video_filter_property(
        &mut self,
        property: &str,
        filter: &str,
        value: VlcValue,
    ) -> VlcResult<()> {
        Self::set_video_filter_property(self, property, filter, value)
    }
}

fn validate_filter_name(name: &str) -> VlcResult<()> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("filter name must not be empty".to_owned()));
    }
    if name.contains(':') {
        return Err(VlcError::InvalidArg(format!(
            "filter name \"{name}\" must not contain ':'"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_category_mapping() {
        assert_eq!(VideoFilterCategory::VideoSplitter.var_name(), "video-splitter");
        assert_eq!(VideoFilterCategory::VideoFilter.var_name(), "video-filter");
        assert_eq!(VideoFilterCategory::SubSource.var_name(), "sub-source");
        assert_eq!(VideoFilterCategory::SubFilter.var_name(), "sub-filter");

        assert_eq!(
            VideoFilterCategory::from_capability("video filter"),
            Some(VideoFilterCategory::VideoFilter)
        );
        assert_eq!(VideoFilterCategory::from_capability("audio filter"), None);
    }

    #[test]
    fn test_enable_disable_filter_chain_exact_and_idempotent() {
        let mut helper = VLCVideoFilterHelper::new();
        helper
            .register_filter("adjust", VideoFilterCategory::VideoFilter)
            .expect("register adjust");
        helper
            .register_filter("adjust_extra", VideoFilterCategory::VideoFilter)
            .expect("register adjust_extra");
        helper
            .register_filter("logo", VideoFilterCategory::SubSource)
            .expect("register logo");

        helper.set_video_filter("adjust", true).expect("enable adjust");
        helper.set_video_filter("adjust", true).expect("idempotent enable");
        helper
            .set_video_filter("adjust_extra", true)
            .expect("enable adjust_extra");
        helper.set_video_filter("logo", true).expect("enable logo");

        assert_eq!(
            helper.filter_category("adjust"),
            Some(VideoFilterCategory::VideoFilter)
        );
        assert_eq!(helper.filter_category("unknown"), None);

        assert_eq!(
            helper.filter_chain_string(VideoFilterCategory::VideoFilter),
            "adjust:adjust_extra"
        );
        assert_eq!(
            helper.filter_chain_string(VideoFilterCategory::SubSource),
            "logo"
        );

        helper.set_video_filter("adjust", false).expect("disable adjust");
        assert!(!helper.is_filter_enabled("adjust"));
        assert!(helper.is_filter_enabled("adjust_extra"));
        assert_eq!(
            helper.filter_chain_string(VideoFilterCategory::VideoFilter),
            "adjust_extra"
        );

        helper
            .set_video_filter("adjust", false)
            .expect("idempotent disable");
        assert_eq!(
            helper.filter_chain_string(VideoFilterCategory::VideoFilter),
            "adjust_extra"
        );
    }

    #[test]
    fn test_set_video_filter_property_and_validation() {
        let mut helper = VlcVideoFilterHelper::new();
        helper
            .register_filter("adjust", VideoFilterCategory::VideoFilter)
            .expect("register adjust");

        helper
            .set_video_filter_property("contrast", "adjust", VlcValue::Float(1.25))
            .expect("set contrast");
        helper
            .set_video_filter_property("gamma-enable", "adjust", VlcValue::Bool(true))
            .expect("set bool");

        assert_eq!(
            helper.filter_property("adjust", "contrast"),
            Some(&VlcValue::Float(1.25))
        );
        assert_eq!(
            helper.filter_property("adjust", "gamma-enable"),
            Some(&VlcValue::Bool(true))
        );

        assert_eq!(
            helper.set_video_filter_property("contrast", "missing", VlcValue::Float(1.0)),
            Err(VlcError::NotFound(
                "Unable to find filter module \"missing\"".to_owned()
            ))
        );
        assert_eq!(
            helper.set_video_filter_property("", "adjust", VlcValue::Int(1)),
            Err(VlcError::InvalidArg(
                "filter property name must not be empty".to_owned()
            ))
        );
        assert_eq!(
            helper.set_video_filter_property("contrast", "adjust", VlcValue::Void),
            Err(VlcError::BadVar)
        );
    }

    #[test]
    fn test_parse_and_format_filter_chain() {
        let parsed = VlcVideoFilterHelper::parse_filter_chain(":adjust:sharpen::adjust: ");
        assert_eq!(parsed, vec!["adjust".to_owned(), "sharpen".to_owned()]);
        assert_eq!(
            VlcVideoFilterHelper::format_filter_chain(&parsed),
            "adjust:sharpen"
        );
        assert_eq!(VlcVideoFilterHelper::parse_filter_chain(""), Vec::<String>::new());
    }

    #[test]
    fn test_trait_interface_contract() {
        fn configure_via_trait(helper: &mut dyn VideoFilterHelper) -> VlcResult<()> {
            helper.set_video_filter("sharpen", true)?;
            helper.set_video_filter_property("sharpen-sigma", "sharpen", VlcValue::Float(0.5))
        }

        let mut helper = VlcVideoFilterHelper::new();
        helper
            .register_filter("sharpen", VideoFilterCategory::VideoFilter)
            .expect("register sharpen");
        configure_via_trait(&mut helper).expect("configure via trait");

        assert!(helper.is_filter_enabled("sharpen"));
        assert_eq!(
            helper.filter_property("sharpen", "sharpen-sigma"),
            Some(&VlcValue::Float(0.5))
        );
    }
}
