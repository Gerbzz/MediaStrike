//! Pure-Rust port of `videolan/vlc` `modules/video_filter/filter_event_info.h`.
//!
//! Copyright (C) 2004-2005 VLC authors and VideoLAN
//! Authors: Dugal Harris
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `modules/video_filter/filter_event_info.h`.

use crate::prelude::*;

/// Name of the VLC object variable carrying video filter region event payloads.
///
/// Mirrors `#define VIDEO_FILTER_EVENT_VARIABLE "video-filter-event"`.
pub const VIDEO_FILTER_EVENT_VARIABLE: &str = "video-filter-event";

/// Region descriptor emitted by a video filter event (`video_filter_region_info_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFilterRegionInfo {
    /// X-coordinate of the left-most rectangle corner(s) (`i_x`).
    pub x: i32,
    /// Y-coordinate of the top-most or bottom-most rectangle corner(s) (`i_y`).
    pub y: i32,
    /// Width of the rectangle (`i_width`).
    pub width: i32,
    /// Height of the rectangle (`i_height`).
    pub height: i32,
    /// Filter-specific region identifier (`i_id`).
    pub id: i32,
    /// Filter-specific region type tag (`i_type`).
    pub region_type: i32,
    /// Optional human-readable region description (`p_description`).
    pub description: Option<String>,
    /// Optional floating-point parameters associated with the region (`pf_param` / `i_param_size`).
    pub params: Vec<f32>,
}

impl VideoFilterRegionInfo {
    /// Creates a new region descriptor without description or extra parameters.
    pub fn new(x: i32, y: i32, width: i32, height: i32, id: i32, region_type: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            id,
            region_type,
            description: None,
            params: Vec::new(),
        }
    }

    /// Attaches a description string to this region.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Attaches parameter values to this region.
    pub fn with_params(mut self, params: impl Into<Vec<f32>>) -> Self {
        self.params = params.into();
        self
    }

    /// Returns the number of float parameters (`i_param_size`).
    pub fn param_size(&self) -> usize {
        self.params.len()
    }

    /// Validates that the region dimensions are non-negative and `params.len()` fits in `i32`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.width < 0 || self.height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative region dimensions: {}x{}",
                self.width, self.height
            )));
        }
        if i32::try_from(self.params.len()).is_err() {
            return Err(VlcError::InvalidArg(
                "region parameter count exceeds i32::MAX".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns `true` if `(px, py)` lies inside `[x, x + width) x [y, y + height)`.
    pub fn contains_point(&self, px: i32, py: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let x0 = i64::from(self.x);
        let y0 = i64::from(self.y);
        let x1 = x0 + i64::from(self.width);
        let y1 = y0 + i64::from(self.height);
        let px = i64::from(px);
        let py = i64::from(py);
        px >= x0 && px < x1 && py >= y0 && py < y1
    }
}

/// Top-level event payload holding detected/tracked regions (`video_filter_event_info_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFilterEventInfo {
    /// Array of region descriptors (`p_region` / `i_region_size`).
    pub regions: Vec<VideoFilterRegionInfo>,
}

impl VideoFilterEventInfo {
    /// Creates an empty filter event info payload.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a filter event info payload from an existing region list.
    pub fn with_regions(regions: Vec<VideoFilterRegionInfo>) -> Self {
        Self { regions }
    }

    /// Returns the number of regions in this event (`i_region_size`).
    pub fn region_size(&self) -> usize {
        self.regions.len()
    }

    /// Returns `true` if there are no regions in this event.
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// Appends a region descriptor to this event.
    pub fn push_region(&mut self, region: VideoFilterRegionInfo) {
        self.regions.push(region);
    }

    /// Validates that the region count fits in `i32` and all regions are valid.
    pub fn validate(&self) -> VlcResult<()> {
        if i32::try_from(self.regions.len()).is_err() {
            return Err(VlcError::InvalidArg(
                "event region count exceeds i32::MAX".to_string(),
            ));
        }
        for region in &self.regions {
            region.validate()?;
        }
        Ok(())
    }
}

/// Upstream C typedef alias for [`VideoFilterRegionInfo`].
#[allow(non_camel_case_types)]
pub type video_filter_region_info_t = VideoFilterRegionInfo;

/// Upstream C typedef alias for [`VideoFilterEventInfo`].
#[allow(non_camel_case_types)]
pub type video_filter_event_info_t = VideoFilterEventInfo;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_and_defaults() {
        assert_eq!(VIDEO_FILTER_EVENT_VARIABLE, "video-filter-event");

        let region = VideoFilterRegionInfo::default();
        assert_eq!(region.x, 0);
        assert_eq!(region.y, 0);
        assert_eq!(region.width, 0);
        assert_eq!(region.height, 0);
        assert_eq!(region.id, 0);
        assert_eq!(region.region_type, 0);
        assert_eq!(region.description, None);
        assert_eq!(region.param_size(), 0);

        let event = VideoFilterEventInfo::new();
        assert!(event.is_empty());
        assert_eq!(event.region_size(), 0);
    }

    #[test]
    fn test_region_builder_and_contains_point() {
        let region = VideoFilterRegionInfo::new(10, 20, 100, 50, 7, 2)
            .with_description("motion")
            .with_params(vec![0.5, 1.25]);

        assert_eq!(region.description.as_deref(), Some("motion"));
        assert_eq!(region.param_size(), 2);
        assert_eq!(region.params, vec![0.5, 1.25]);
        assert!(region.contains_point(10, 20));
        assert!(region.contains_point(109, 69));
        assert!(!region.contains_point(110, 20));
        assert!(!region.contains_point(10, 70));
        assert!(!region.contains_point(9, 20));

        let edge = VideoFilterRegionInfo::new(i32::MAX - 5, 0, 10, 10, 1, 0);
        assert!(edge.contains_point(i32::MAX, 5));
    }

    #[test]
    fn test_validation_rejects_negative_dimensions() {
        let bad_w = VideoFilterRegionInfo::new(0, 0, -1, 10, 0, 0);
        assert!(matches!(bad_w.validate(), Err(VlcError::InvalidArg(_))));

        let bad_h = VideoFilterRegionInfo::new(0, 0, 10, -4, 0, 0);
        assert!(matches!(bad_h.validate(), Err(VlcError::InvalidArg(_))));

        let zero_dim = VideoFilterRegionInfo::new(5, 5, 0, 0, 1, 1);
        assert_eq!(zero_dim.validate(), Ok(()));
        assert!(!zero_dim.contains_point(5, 5));
    }

    #[test]
    fn test_event_info_and_c_aliases() {
        let mut event: video_filter_event_info_t = VideoFilterEventInfo::new();
        let r1: video_filter_region_info_t = VideoFilterRegionInfo::new(0, 0, 32, 32, 1, 1);
        let r2 = VideoFilterRegionInfo::new(32, 0, 64, 48, 2, 3).with_description("face");

        event.push_region(r1);
        event.push_region(r2);

        assert!(!event.is_empty());
        assert_eq!(event.region_size(), 2);
        assert_eq!(event.validate(), Ok(()));

        let constructed = VideoFilterEventInfo::with_regions(event.regions.clone());
        assert_eq!(constructed, event);
    }
}
