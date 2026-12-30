//! Pure-Rust port of `videolan/vlc` `modules/access/smb_common.h`.
//!
//! Common option labels, help strings, and authentication dialog strings shared
//! by SMB and DSM access modules.
//!
//! Upstream provenance: `modules/access/smb_common.h`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Short option text for the SMB username setting (`SMB_USER_TEXT`).
pub const SMB_USER_TEXT: &str = "Username";

/// Long help text for the SMB username setting (`SMB_USER_LONGTEXT`).
pub const SMB_USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";

/// Short option text for the SMB password setting (`SMB_PASS_TEXT`).
pub const SMB_PASS_TEXT: &str = "Password";

/// Long help text for the SMB password setting (`SMB_PASS_LONGTEXT`).
pub const SMB_PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";

/// Short option text for the SMB domain/workgroup setting (`SMB_DOMAIN_TEXT`).
pub const SMB_DOMAIN_TEXT: &str = "SMB domain";

/// Long help text for the SMB domain/workgroup setting (`SMB_DOMAIN_LONGTEXT`).
pub const SMB_DOMAIN_LONGTEXT: &str =
    "Domain/Workgroup that will be used for the connection.";

/// Dialog title shown when SMBv1 authentication is required (`SMB1_LOGIN_DIALOG_TITLE`).
pub const SMB1_LOGIN_DIALOG_TITLE: &str = "SMBv1 authentication required";

/// Dialog title shown when SMB authentication is required (`SMB_LOGIN_DIALOG_TITLE`).
pub const SMB_LOGIN_DIALOG_TITLE: &str = "SMB authentication required";

/// Printf-style dialog prompt template requiring a computer/host `%s` argument (`SMB_LOGIN_DIALOG_TEXT`).
pub const SMB_LOGIN_DIALOG_TEXT: &str =
    "The computer (%s) you are trying to connect to requires authentication.\n\
     Please provide a username (ideally a domain name using the format DOMAIN;username) and a password.";

/// Formats [`SMB_LOGIN_DIALOG_TEXT`] by substituting the `%s` placeholder with `computer`.
pub fn format_smb_login_dialog_text(computer: &str) -> String {
    SMB_LOGIN_DIALOG_TEXT.replacen("%s", computer, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_strings_match_upstream() {
        assert_eq!(SMB_USER_TEXT, "Username");
        assert_eq!(
            SMB_USER_LONGTEXT,
            "Username that will be used for the connection, if no username is set in the URL."
        );
        assert_eq!(SMB_PASS_TEXT, "Password");
        assert_eq!(
            SMB_PASS_LONGTEXT,
            "Password that will be used for the connection, if no username or password are set in URL."
        );
        assert_eq!(SMB_DOMAIN_TEXT, "SMB domain");
        assert_eq!(
            SMB_DOMAIN_LONGTEXT,
            "Domain/Workgroup that will be used for the connection."
        );
    }

    #[test]
    fn dialog_strings_and_formatting() {
        assert_eq!(SMB1_LOGIN_DIALOG_TITLE, "SMBv1 authentication required");
        assert_eq!(SMB_LOGIN_DIALOG_TITLE, "SMB authentication required");
        assert!(SMB_LOGIN_DIALOG_TEXT.contains("(%s)"));
        assert!(SMB_LOGIN_DIALOG_TEXT.contains("DOMAIN;username"));

        let rendered = format_smb_login_dialog_text("fileserver.local");
        assert_eq!(
            rendered,
            "The computer (fileserver.local) you are trying to connect to requires authentication.\nPlease provide a username (ideally a domain name using the format DOMAIN;username) and a password."
        );
        assert!(!rendered.contains("%s"));
    }

    #[test]
    fn format_preserves_percent_in_computer_name() {
        let rendered = format_smb_login_dialog_text("nas%20box");
        assert!(rendered.contains("The computer (nas%20box)"));
    }
}
