//! Pure-Rust port of `videolan/vlc` `modules/stream_out/dlna/dlna_common.hpp`.
//!
//! Upstream header: `modules/stream_out/dlna/dlna_common.hpp` (DLNA common header)
//! Copyright (C) 2018 VLC authors and VideoLAN (Shaleen Jain <shaleen@jain.sh>)
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration variable prefix for the DLNA stream output module
/// (`SOUT_CFG_PREFIX` in `modules/stream_out/dlna/dlna_common.hpp`).
pub const SOUT_CFG_PREFIX: &str = "sout-dlna-";

/// Formats a full VLC configuration variable name by prepending [`SOUT_CFG_PREFIX`].
pub fn cfg_var_name(option: &str) -> String {
    let mut name = String::with_capacity(SOUT_CFG_PREFIX.len() + option.len());
    name.push_str(SOUT_CFG_PREFIX);
    name.push_str(option);
    name
}

/// Strips [`SOUT_CFG_PREFIX`] from a VLC configuration variable name if present.
pub fn strip_cfg_prefix(var_name: &str) -> Option<&str> {
    var_name.strip_prefix(SOUT_CFG_PREFIX)
}

/// Pure-Rust mirror of `namespace DLNA` from `modules/stream_out/dlna/dlna_common.hpp`.
pub mod dlna {
    use super::*;

    /// Safe pure-Rust representation of the `vlc_object_t` state passed to
    /// `DLNA::OpenSout(vlc_object_t *)`.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct DlnaObject {
        pub vars: HashMap<String, VlcValue>,
        pub meta: VlcMeta,
        pub preferred_codecs: Vec<VlcFourcc>,
    }

    impl DlnaObject {
        /// Creates an empty DLNA object context.
        pub fn new() -> Self {
            Self::default()
        }

        /// Inserts or updates a VLC variable on this object.
        pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
            self.vars.insert(name.into(), value);
        }

        /// Inserts or updates a `sout-dlna-*` prefixed configuration variable.
        pub fn set_dlna_var(&mut self, option: &str, value: VlcValue) {
            self.vars.insert(cfg_var_name(option), value);
        }

        /// Looks up a raw VLC variable by exact name.
        pub fn get_var(&self, name: &str) -> VlcResult<&VlcValue> {
            self.vars.get(name).ok_or(VlcError::NoVar)
        }

        /// Looks up a `sout-dlna-*` configuration variable by unprefixed option name.
        pub fn get_dlna_var(&self, option: &str) -> VlcResult<&VlcValue> {
            let key = cfg_var_name(option);
            self.vars.get(&key).ok_or(VlcError::NoVar)
        }

        /// Reads a `sout-dlna-*` boolean option (`var_InheritBool`).
        pub fn inherit_dlna_bool(&self, option: &str) -> VlcResult<bool> {
            match self.get_dlna_var(option)? {
                VlcValue::Bool(v) => Ok(*v),
                _ => Err(VlcError::BadVar),
            }
        }

        /// Reads a `sout-dlna-*` integer option (`var_InheritInteger`).
        pub fn inherit_dlna_int(&self, option: &str) -> VlcResult<i64> {
            match self.get_dlna_var(option)? {
                VlcValue::Int(v) => Ok(*v),
                _ => Err(VlcError::BadVar),
            }
        }

        /// Reads a `sout-dlna-*` string option (`var_InheritString`).
        pub fn inherit_dlna_string(&self, option: &str) -> VlcResult<&str> {
            match self.get_dlna_var(option)? {
                VlcValue::String(s) => Ok(s.as_str()),
                _ => Err(VlcError::BadVar),
            }
        }
    }

    /// Function pointer signature mirroring `int DLNA::OpenSout(vlc_object_t *)`.
    pub type OpenSoutFn = fn(&mut DlnaObject) -> VlcResult<()>;

    /// Module callback contract mirroring `DLNA::OpenSout(vlc_object_t *)`.
    pub trait SoutModule {
        /// Opens and initializes a DLNA stream-output instance for `obj`.
        fn open_sout(obj: &mut DlnaObject) -> VlcResult<()>;
    }

    /// Invokes a [`SoutModule`] implementation's `open_sout` callback.
    pub fn invoke_open_sout<M: SoutModule>(obj: &mut DlnaObject) -> VlcResult<()> {
        M::open_sout(obj)
    }

    /// Dispatches a function-pointer [`OpenSoutFn`] callback against `obj`.
    pub fn dispatch_open_sout(callback: OpenSoutFn, obj: &mut DlnaObject) -> VlcResult<()> {
        callback(obj)
    }
}

pub use dlna::{DlnaObject, OpenSoutFn, SoutModule, dispatch_open_sout, invoke_open_sout};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sout_cfg_prefix_and_key_helpers() {
        assert_eq!(SOUT_CFG_PREFIX, "sout-dlna-");
        assert_eq!(cfg_var_name("ip"), "sout-dlna-ip");
        assert_eq!(cfg_var_name("http-port"), "sout-dlna-http-port");
        assert_eq!(strip_cfg_prefix("sout-dlna-base_url"), Some("base_url"));
        assert_eq!(strip_cfg_prefix("sout-renderer-ip"), None);
    }

    #[test]
    fn dlna_object_var_lookup_and_type_checks() {
        let mut obj = DlnaObject::new();
        assert_eq!(obj.get_dlna_var("port"), Err(VlcError::NoVar));

        obj.set_dlna_var("ip", VlcValue::String("192.168.1.50".to_owned()));
        obj.set_dlna_var("port", VlcValue::Int(8200));
        obj.set_dlna_var("video", VlcValue::Bool(true));

        assert_eq!(obj.inherit_dlna_string("ip"), Ok("192.168.1.50"));
        assert_eq!(obj.inherit_dlna_int("port"), Ok(8200));
        assert_eq!(obj.inherit_dlna_bool("video"), Ok(true));
        assert_eq!(obj.inherit_dlna_int("ip"), Err(VlcError::BadVar));
        assert_eq!(obj.inherit_dlna_bool("missing"), Err(VlcError::NoVar));
    }

    #[test]
    fn open_sout_callback_contract_dispatch() {
        struct TestDlnaSout;

        impl SoutModule for TestDlnaSout {
            fn open_sout(obj: &mut DlnaObject) -> VlcResult<()> {
                let ip = obj.inherit_dlna_string("ip")?;
                if ip.is_empty() {
                    return Err(VlcError::InvalidArg("empty dlna target ip".to_owned()));
                }
                obj.set_var("dlna-opened", VlcValue::Bool(true));
                Ok(())
            }
        }

        let mut obj = DlnaObject::new();
        assert_eq!(invoke_open_sout::<TestDlnaSout>(&mut obj), Err(VlcError::NoVar));

        obj.set_dlna_var("ip", VlcValue::String(String::new()));
        assert_eq!(
            dispatch_open_sout(TestDlnaSout::open_sout, &mut obj),
            Err(VlcError::InvalidArg("empty dlna target ip".to_owned()))
        );

        obj.set_dlna_var("ip", VlcValue::String("10.0.0.12".to_owned()));
        assert_eq!(invoke_open_sout::<TestDlnaSout>(&mut obj), Ok(()));
        assert_eq!(obj.get_var("dlna-opened"), Ok(&VlcValue::Bool(true)));
    }

    #[test]
    fn fourcc_and_meta_on_dlna_object() {
        let mut obj = DlnaObject::new();
        obj.preferred_codecs.push(VlcFourcc::from_bytes(*b"h264"));
        obj.preferred_codecs.push(VlcFourcc::from_bytes(*b"mp4a"));
        obj.meta.set("renderer", "Living Room TV");

        assert_eq!(obj.preferred_codecs.len(), 2);
        assert_eq!(obj.preferred_codecs[0].to_string(), "h264");
        assert_eq!(obj.meta.get("renderer"), Some("Living Room TV"));
    }
}
