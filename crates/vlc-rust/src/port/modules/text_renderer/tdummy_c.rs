//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/tdummy.c`.
//!
//! Dummy text rendering functions (`Dummy font renderer`).
//!
//! Upstream provenance:
//! - File: `modules/text_renderer/tdummy.c`
//! - Copyright (C) 2000, 2001 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg `<dnumgis@videolan.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module short name (`set_shortname( N_("Dummy") )`).
pub const MODULE_SHORTNAME: &str = "Dummy";

/// Module description (`set_description( N_("Dummy font renderer") )`).
pub const MODULE_DESCRIPTION: &str = "Dummy font renderer";

/// Module capability (`set_callback_text_renderer`).
pub const MODULE_CAPABILITY: &str = "text renderer";

/// Module capability priority score (`set_callback_text_renderer( OpenRenderer, 1 )`).
pub const MODULE_SCORE: i32 = 1;

/// Descriptor mirroring `vlc_module_begin () ... vlc_module_end ()` metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Static module descriptor for the dummy text renderer plugin.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Minimal pure-Rust representation of `subpicture_region_t` for text rendering.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegion {
    pub text: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pixels: Vec<u8>,
}

impl SubpictureRegion {
    /// Creates an empty text subpicture region for the given text string.
    pub fn from_text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::default()
        }
    }
}

/// Function pointer signature mirroring `vlc_filter_operations::render`.
pub type RenderTextFn = fn(
    filter: &TextRendererFilter,
    region_in: Option<&SubpictureRegion>,
    chroma_list: &[VlcFourcc],
) -> Option<SubpictureRegion>;

/// Operations table mirroring `struct vlc_filter_operations`.
#[derive(Debug, Copy, Clone)]
pub struct FilterOperations {
    pub render: RenderTextFn,
}

/// Trait interface for text renderer operations.
pub trait TextRendererOps {
    /// Renders a text subpicture region into a bitmap region, or returns `None`.
    fn render_text(
        &self,
        filter: &TextRendererFilter,
        region_in: Option<&SubpictureRegion>,
        chroma_list: &[VlcFourcc],
    ) -> Option<SubpictureRegion>;
}

/// Pure-Rust representation of `filter_t` bound to a text renderer operations table.
#[derive(Debug, Clone, Default)]
pub struct TextRendererFilter {
    pub ops: Option<&'static FilterOperations>,
    pub allow_fallback: bool,
}

impl TextRendererFilter {
    /// Creates a new uninitialized text renderer filter instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Invokes the attached `render` operation if `open_renderer` has been called.
    pub fn render(
        &self,
        region_in: Option<&SubpictureRegion>,
        chroma_list: &[VlcFourcc],
    ) -> Option<SubpictureRegion> {
        self.ops
            .and_then(|ops| (ops.render)(self, region_in, chroma_list))
    }
}

/// Stateless dummy text renderer mirroring `tdummy.c`.
#[derive(Debug, Copy, Clone, Default)]
pub struct DummyTextRenderer;

impl TextRendererOps for DummyTextRenderer {
    fn render_text(
        &self,
        filter: &TextRendererFilter,
        region_in: Option<&SubpictureRegion>,
        chroma_list: &[VlcFourcc],
    ) -> Option<SubpictureRegion> {
        render_text(filter, region_in, chroma_list)
    }
}

/// Dummy `RenderText` callback: ignores all inputs and returns `None` (`NULL`).
pub fn render_text(
    _filter: &TextRendererFilter,
    _region_in: Option<&SubpictureRegion>,
    _chroma_list: &[VlcFourcc],
) -> Option<SubpictureRegion> {
    None
}

/// Static filter operations table mirroring `static const struct vlc_filter_operations filter_ops`.
pub static FILTER_OPS: FilterOperations = FilterOperations {
    render: render_text,
};

/// Module probe/open callback mirroring `OpenRenderer( filter_t *p_filter )`.
///
/// Attaches `FILTER_OPS` to `filter.ops` and returns `Ok(())` (`VLC_SUCCESS`).
pub fn open_renderer(filter: &mut TextRendererFilter) -> VlcResult<()> {
    filter.ops = Some(&FILTER_OPS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_matches_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Dummy");
        assert_eq!(MODULE_DESCRIPTOR.description, "Dummy font renderer");
        assert_eq!(MODULE_DESCRIPTOR.capability, "text renderer");
        assert_eq!(MODULE_DESCRIPTOR.score, 1);
    }

    #[test]
    fn open_renderer_attaches_ops_and_succeeds() {
        let mut filter = TextRendererFilter::new();
        assert!(filter.ops.is_none());

        let result = open_renderer(&mut filter);
        assert!(result.is_ok());
        assert!(filter.ops.is_some());
    }

    #[test]
    fn render_text_always_returns_none() {
        let mut filter = TextRendererFilter::new();
        open_renderer(&mut filter).expect("open_renderer must succeed");

        let region = SubpictureRegion::from_text("Subtitle test");
        let chromas = [
            VlcFourcc::from_bytes(*b"YUVA"),
            VlcFourcc::from_bytes(*b"RGBA"),
        ];

        assert_eq!(filter.render(Some(&region), &chromas), None);
        assert_eq!(filter.render(None, &[]), None);
        assert_eq!(DummyTextRenderer.render_text(&filter, Some(&region), &chromas), None);
    }
}
