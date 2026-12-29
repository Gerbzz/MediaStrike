//! Pure-Rust port of `videolan/vlc` `src/version.c` (LibVLC version infos).
//!
//! Upstream provenance:
//! - Source file: `src/version.c`
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar, Gildas Bazin,
//!   Derk-Jan Hartman, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Username of the builder (`VLC_COMPILE_BY` in upstream `config.h`).
pub const VLC_COMPILE_BY: &str = match option_env!("VLC_COMPILE_BY") {
    Some(val) => val,
    None => "unknown",
};

/// Hostname of the build machine (`VLC_COMPILE_HOST` in upstream `config.h`).
pub const VLC_COMPILE_HOST: &str = match option_env!("VLC_COMPILE_HOST") {
    Some(val) => val,
    None => "localhost",
};

/// Compiler identification string (`VLC_COMPILER` in upstream `config.h`).
pub const VLC_COMPILER: &str = match option_env!("VLC_COMPILER") {
    Some(val) => val,
    None => "rustc",
};

/// Rust equivalent of upstream `DECLARE_VLC_VERSION( func, var )`.
macro_rules! declare_vlc_version {
    ($c_name:ident, $rust_name:ident, $var:ident, $doc:expr) => {
        #[doc = $doc]
        #[allow(non_snake_case)]
        pub const fn $c_name() -> &'static str {
            $var
        }

        #[doc = $doc]
        pub const fn $rust_name() -> &'static str {
            $var
        }
    };
}

declare_vlc_version!(
    VLC_CompileBy,
    vlc_compile_by,
    VLC_COMPILE_BY,
    "Returns the username of the user who compiled LibVLC (`VLC_CompileBy`)."
);

declare_vlc_version!(
    VLC_CompileHost,
    vlc_compile_host,
    VLC_COMPILE_HOST,
    "Returns the hostname where LibVLC was compiled (`VLC_CompileHost`)."
);

declare_vlc_version!(
    VLC_Compiler,
    vlc_compiler,
    VLC_COMPILER,
    "Returns the compiler identification string used to build LibVLC (`VLC_Compiler`)."
);

/// Structured snapshot of LibVLC compile-time provenance from `src/version.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcBuildInfo {
    pub compile_by: &'static str,
    pub compile_host: &'static str,
    pub compiler: &'static str,
}

impl VlcBuildInfo {
    /// Creates a `VlcBuildInfo` from explicit static strings.
    pub const fn new(
        compile_by: &'static str,
        compile_host: &'static str,
        compiler: &'static str,
    ) -> Self {
        Self {
            compile_by,
            compile_host,
            compiler,
        }
    }

    /// Returns the build provenance compiled into this binary.
    pub const fn current() -> Self {
        Self {
            compile_by: VLC_CompileBy(),
            compile_host: VLC_CompileHost(),
            compiler: VLC_Compiler(),
        }
    }

    /// Converts the build provenance into a [`VlcMeta`] map.
    pub fn to_meta(self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("compile_by", self.compile_by);
        meta.set("compile_host", self.compile_host);
        meta.set("compiler", self.compiler);
        meta
    }
}

impl Default for VlcBuildInfo {
    fn default() -> Self {
        Self::current()
    }
}

impl fmt::Display for VlcBuildInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "compiled by {} on {} using {}",
            self.compile_by, self.compile_host, self.compiler
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_accessors_match_constants_and_are_non_empty() {
        assert_eq!(VLC_CompileBy(), VLC_COMPILE_BY);
        assert_eq!(vlc_compile_by(), VLC_COMPILE_BY);
        assert_eq!(VLC_CompileHost(), VLC_COMPILE_HOST);
        assert_eq!(vlc_compile_host(), VLC_COMPILE_HOST);
        assert_eq!(VLC_Compiler(), VLC_COMPILER);
        assert_eq!(vlc_compiler(), VLC_COMPILER);

        assert!(!VLC_CompileBy().is_empty());
        assert!(!VLC_CompileHost().is_empty());
        assert!(!VLC_Compiler().is_empty());
    }

    #[test]
    fn build_info_current_and_display() {
        let info = VlcBuildInfo::current();
        assert_eq!(info, VlcBuildInfo::default());
        assert_eq!(info.compile_by, VLC_CompileBy());
        assert_eq!(info.compile_host, VLC_CompileHost());
        assert_eq!(info.compiler, VLC_Compiler());

        let formatted = info.to_string();
        assert!(formatted.contains(info.compile_by));
        assert!(formatted.contains(info.compile_host));
        assert!(formatted.contains(info.compiler));
    }

    #[test]
    fn build_info_to_meta_populates_all_fields() {
        let info = VlcBuildInfo::new("builder", "ci-node-01", "rustc 1.85.0");
        let meta = info.to_meta();
        assert_eq!(meta.get("compile_by"), Some("builder"));
        assert_eq!(meta.get("compile_host"), Some("ci-node-01"));
        assert_eq!(meta.get("compiler"), Some("rustc 1.85.0"));
    }
}
