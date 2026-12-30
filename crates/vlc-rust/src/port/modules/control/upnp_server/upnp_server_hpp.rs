//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/upnp_server.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/upnp_server.hpp` ("UPnP server module header")
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Hamza Parnica <hparnica@gmail.com>, Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Module option prefix (`SERVER_PREFIX`).
pub const SERVER_PREFIX: &str = "upnp-server-";

/// Default UPnP media server name (`SERVER_DEFAULT_NAME`).
pub const SERVER_DEFAULT_NAME: &str = "VLC Media Server";

/// Short description for the UPnP server name option (`SERVER_NAME_DESC`).
pub const SERVER_NAME_DESC: &str = "Upnp server name";

/// Long help text for the UPnP server name option (`SERVER_NAME_LONGTEXT`).
pub const SERVER_NAME_LONGTEXT: &str = "The client exposed upnp server name";

/// Label for the private media sharing option (`SERVER_SHARE_PRIVATE_MEDIA_TEXT`).
pub const SERVER_SHARE_PRIVATE_MEDIA_TEXT: &str = "Share private media";

/// Long help text for the private media sharing option (`SERVER_SHARE_PRIVATE_MEDIA_LONGTEXT`).
pub const SERVER_SHARE_PRIVATE_MEDIA_LONGTEXT: &str = concat!(
    "Every media indexed by the media library will be exposed by the UPNP server regardless ",
    "of their public/private status. This option needs to be explicitely set at each startup ",
    "of VLC to avoid unnoticed private media leaks on the network."
);

/// Variable key for the UPnP server friendly name (`SERVER_PREFIX` + `"name"`).
pub const OPT_SERVER_NAME: &str = "upnp-server-name";

/// Variable key for sharing private media (`SERVER_PREFIX` + `"share-private-media"`).
pub const OPT_SHARE_PRIVATE_MEDIA: &str = "upnp-server-share-private-media";

/// Builds a prefixed UPnP server option name from a suffix.
pub fn server_option_key(suffix: &str) -> String {
    format!("{SERVER_PREFIX}{suffix}")
}

/// Active configuration resolved when opening the UPnP server module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpnpServerConfig {
    pub server_name: String,
    pub share_private_media: bool,
}

impl Default for UpnpServerConfig {
    fn default() -> Self {
        Self {
            server_name: SERVER_DEFAULT_NAME.to_owned(),
            share_private_media: false,
        }
    }
}

/// Runtime state attached to a `VlcObject` while the UPnP server is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpnpServerState {
    pub config: UpnpServerConfig,
    pub active: bool,
}

/// Pure-Rust representation of forward-declared `struct vlc_object_t` for the
/// UPnP server control module header contract.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcObject {
    vars: HashMap<String, VlcValue>,
    server_state: Option<UpnpServerState>,
}

impl VlcObject {
    /// Creates an empty VLC object context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a typed configuration variable on the object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a typed variable from the object if present.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Retrieves a string variable, validating its variant if present.
    pub fn get_string(&self, name: &str) -> VlcResult<Option<&str>> {
        match self.vars.get(name) {
            None => Ok(None),
            Some(VlcValue::String(s)) => Ok(Some(s.as_str())),
            Some(_) => Err(VlcError::BadVar),
        }
    }

    /// Retrieves a boolean variable, validating its variant if present.
    pub fn get_bool(&self, name: &str) -> VlcResult<Option<bool>> {
        match self.vars.get(name) {
            None => Ok(None),
            Some(VlcValue::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(VlcError::BadVar),
        }
    }

    /// Returns the attached UPnP server state when open.
    pub fn server_state(&self) -> Option<&UpnpServerState> {
        self.server_state.as_ref()
    }

    /// Returns `true` if the UPnP server module is currently active on this object.
    pub fn is_server_open(&self) -> bool {
        self.server_state.as_ref().is_some_and(|state| state.active)
    }
}

/// Port of C++ `namespace Server` from `upnp_server.hpp`.
pub mod server {
    use super::*;

    /// Opens the UPnP server module on `p_this` (`Server::open(vlc_object_t *p_this)`).
    pub fn open(p_this: &mut VlcObject) -> VlcResult<()> {
        if p_this.is_server_open() {
            return Err(VlcError::Generic(
                "UPnP server is already open on this object".to_owned(),
            ));
        }

        let configured_name = p_this
            .get_string(OPT_SERVER_NAME)?
            .unwrap_or(SERVER_DEFAULT_NAME);
        let trimmed_name = configured_name.trim();
        if trimmed_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "UPnP server name must not be empty".to_owned(),
            ));
        }

        let share_private_media = p_this
            .get_bool(OPT_SHARE_PRIVATE_MEDIA)?
            .unwrap_or(false);

        let config = UpnpServerConfig {
            server_name: trimmed_name.to_owned(),
            share_private_media,
        };

        p_this.server_state = Some(UpnpServerState {
            config,
            active: true,
        });

        Ok(())
    }

    /// Closes the UPnP server module on `p_this` (`Server::close(vlc_object_t *p_this)`).
    pub fn close(p_this: &mut VlcObject) {
        p_this.server_state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(SERVER_PREFIX, "upnp-server-");
        assert_eq!(SERVER_DEFAULT_NAME, "VLC Media Server");
        assert_eq!(SERVER_NAME_DESC, "Upnp server name");
        assert_eq!(SERVER_NAME_LONGTEXT, "The client exposed upnp server name");
        assert_eq!(SERVER_SHARE_PRIVATE_MEDIA_TEXT, "Share private media");
        assert!(SERVER_SHARE_PRIVATE_MEDIA_LONGTEXT.contains("explicitely"));
        assert_eq!(server_option_key("name"), OPT_SERVER_NAME);
        assert_eq!(
            server_option_key("share-private-media"),
            OPT_SHARE_PRIVATE_MEDIA
        );
    }

    #[test]
    fn server_open_and_close_defaults() {
        let mut obj = VlcObject::new();
        assert!(!obj.is_server_open());

        server::open(&mut obj).expect("default open should succeed");
        assert!(obj.is_server_open());
        let state = obj.server_state().expect("state should be populated");
        assert_eq!(state.config.server_name, SERVER_DEFAULT_NAME);
        assert!(!state.config.share_private_media);

        server::close(&mut obj);
        assert!(!obj.is_server_open());
        assert!(obj.server_state().is_none());
    }

    #[test]
    fn server_open_reads_custom_vars_and_rejects_invalid_states() {
        let mut obj = VlcObject::new();
        obj.set_var(OPT_SERVER_NAME, VlcValue::String("  Living Room VLC  ".into()));
        obj.set_var(OPT_SHARE_PRIVATE_MEDIA, VlcValue::Bool(true));

        server::open(&mut obj).expect("custom config open should succeed");
        let state = obj.server_state().expect("state must exist");
        assert_eq!(state.config.server_name, "Living Room VLC");
        assert!(state.config.share_private_media);

        // Opening twice on the same object fails cleanly.
        assert!(matches!(server::open(&mut obj), Err(VlcError::Generic(_))));

        // Closing allows reopening; invalid variable type or blank name returns typed errors.
        server::close(&mut obj);
        obj.set_var(OPT_SERVER_NAME, VlcValue::String("   ".into()));
        assert!(matches!(server::open(&mut obj), Err(VlcError::InvalidArg(_))));

        obj.set_var(OPT_SERVER_NAME, VlcValue::Int(42));
        assert_eq!(server::open(&mut obj), Err(VlcError::BadVar));
    }
}
