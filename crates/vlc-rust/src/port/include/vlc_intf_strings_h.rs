//! Pure-Rust port of upstream `videolan/vlc` `include/vlc_intf_strings.h`.
//!
//! Original C header:
//! - File: `include/vlc_intf_strings.h` ("Strings for main interfaces")
//! - Copyright (C) 2003 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines user-interface strings, menu labels, open-dialog prompts, playlist
//! labels, and the main HTML help text.

/// Selects between a Unix-style `"directory"` string and a Windows/macOS-style
/// `"folder"` string at compile time, matching upstream `I_DIR_OR_FOLDER(dir, folder)`.
#[inline]
pub const fn i_dir_or_folder<'a>(dir: &'a str, folder: &'a str) -> &'a str {
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        folder
    } else {
        dir
    }
}

/// Strips `&` UI mnemonic accelerator markers from a label string, preserving
/// escaped `&&` pairs as a single `&`.
pub fn strip_mnemonic(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if chars.peek() == Some(&'&') {
                chars.next();
                out.push('&');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Open dialogs
// ---------------------------------------------------------------------------

/// Open file menu/dialog label (`I_OP_OPF`).
pub const I_OP_OPF: &str = "&Open File...";

/// Advanced open menu/dialog label (`I_OP_ADVOP`).
pub const I_OP_ADVOP: &str = "&Advanced Open...";

/// Open directory/folder menu/dialog label (`I_OP_OPDIR`).
pub const I_OP_OPDIR: &str = i_dir_or_folder("Open D&irectory...", "Open &Folder...");

/// Multi-file open dialog prompt (`I_OP_SEL_FILES`).
pub const I_OP_SEL_FILES: &str = "Select one or more files to open";

/// Directory/folder selection dialog prompt (`I_OP_SEL_DIR`).
pub const I_OP_SEL_DIR: &str = i_dir_or_folder("Select Directory", "Select Folder");

// ---------------------------------------------------------------------------
// Menus
// ---------------------------------------------------------------------------

/// Media Information menu label (`I_MENU_INFO`).
pub const I_MENU_INFO: &str = "Media &Information";

/// Codec Information menu label (`I_MENU_CODECINFO`).
pub const I_MENU_CODECINFO: &str = "&Codec Information";

/// Messages menu label (`I_MENU_MSG`).
pub const I_MENU_MSG: &str = "&Messages";

/// Jump to Specific Time menu label (`I_MENU_GOTOTIME`).
pub const I_MENU_GOTOTIME: &str = "Jump to Specific &Time";

/// Bookmarks menu label (`I_MENU_BOOKMARK`).
pub const I_MENU_BOOKMARK: &str = "&Bookmarks";

/// VLM Configuration menu label (`I_MENU_VLM`).
pub const I_MENU_VLM: &str = "&VLM Configuration";

/// About menu label (`I_MENU_ABOUT`).
pub const I_MENU_ABOUT: &str = "&About";

// ---------------------------------------------------------------------------
// Playlist
// ---------------------------------------------------------------------------

/// Save Play Queue to File label (`I_PL_SAVE`).
pub const I_PL_SAVE: &str = "Save Play Queue to &File...";

/// Playlist search label (`I_PL_SEARCH`).
pub const I_PL_SEARCH: &str = "Search";

// ---------------------------------------------------------------------------
// Long HTML help text
// ---------------------------------------------------------------------------

/// Welcome and documentation HTML document shown in the help dialog (`I_LONGHELP`).
pub const I_LONGHELP: &str = concat!(
    "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" /></head><body>",
    "<h2>Welcome to VLC media player Help</h2>",
    "<h3>Documentation</h3>",
    "<p>You can find VLC documentation on VideoLAN's <a href=\"http://wiki.videolan.org\">wiki</a> website.</p>",
    "<p>If you are a newcomer to VLC media player, please read the<br><a href=\"http://wiki.videolan.org/Documentation:VLC_for_dummies\"><em>Introduction to VLC media player</em></a>.</p>",
    "<p>You will find some information on how to use the player in the <br>\"<a href=\"http://wiki.videolan.org/Documentation:Play_HowTo\"><em>How to play files with VLC media player</em></a>\" document.</p>",
    "<p>For all the saving, converting, transcoding, encoding, muxing and streaming tasks, you should find useful information in the <a href=\"http://wiki.videolan.org/Documentation:Streaming_HowTo\">Streaming Documentation</a>.</p>",
    "<p>If you are unsure about terminology, please consult the <a href=\"http://wiki.videolan.org/Knowledge_Base\">knowledge base</a>.</p>",
    "<p>To understand the main keyboard shortcuts, read the <a href=\"http://wiki.videolan.org/Hotkeys\">shortcuts</a> page.</p>",
    "<h3>Help</h3>",
    "<p>Before asking any question, please refer yourself to the <a href=\"http://www.videolan.org/support/faq.html\">FAQ</a>.</p>",
    "<p>You might then get (and give) help on the <a href=\"http://forum.videolan.org\">Forums</a>, the <a href=\"http://www.videolan.org/vlc/lists.html\">mailing-lists</a> or our IRC channel (<em>#videolan</em> on irc.libera.chat).</p>",
    "<h3>Contribute to the project</h3>",
    "<p>You can help the VideoLAN project giving some of your time to help the community, to design skins, to translate the documentation, to test and to code. You can also give funds and material to help us. And of course, you can <b>promote</b> VLC media player.</p>",
    "</body></html>",
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_or_folder_selects_platform_variant() {
        let selected = i_dir_or_folder("Select Directory", "Select Folder");
        if cfg!(any(target_os = "windows", target_os = "macos")) {
            assert_eq!(selected, "Select Folder");
            assert_eq!(I_OP_OPDIR, "Open &Folder...");
            assert_eq!(I_OP_SEL_DIR, "Select Folder");
        } else {
            assert_eq!(selected, "Select Directory");
            assert_eq!(I_OP_OPDIR, "Open D&irectory...");
            assert_eq!(I_OP_SEL_DIR, "Select Directory");
        }
    }

    #[test]
    fn menu_and_playlist_constants_match_upstream() {
        assert_eq!(I_OP_OPF, "&Open File...");
        assert_eq!(I_OP_ADVOP, "&Advanced Open...");
        assert_eq!(I_OP_SEL_FILES, "Select one or more files to open");
        assert_eq!(I_MENU_INFO, "Media &Information");
        assert_eq!(I_MENU_CODECINFO, "&Codec Information");
        assert_eq!(I_MENU_MSG, "&Messages");
        assert_eq!(I_MENU_GOTOTIME, "Jump to Specific &Time");
        assert_eq!(I_MENU_BOOKMARK, "&Bookmarks");
        assert_eq!(I_MENU_VLM, "&VLM Configuration");
        assert_eq!(I_MENU_ABOUT, "&About");
        assert_eq!(I_PL_SAVE, "Save Play Queue to &File...");
        assert_eq!(I_PL_SEARCH, "Search");
    }

    #[test]
    fn long_help_contains_expected_html_structure() {
        assert!(I_LONGHELP.starts_with("<html><head>"));
        assert!(I_LONGHELP.ends_with("</body></html>"));
        assert!(I_LONGHELP.contains("<h2>Welcome to VLC media player Help</h2>"));
        assert!(I_LONGHELP.contains("http://wiki.videolan.org/Hotkeys"));
        assert!(I_LONGHELP.contains("irc.libera.chat"));
    }

    #[test]
    fn strip_mnemonic_removes_accelerators_and_unescapes_double_ampersand() {
        assert_eq!(strip_mnemonic(I_MENU_INFO), "Media Information");
        assert_eq!(strip_mnemonic(I_OP_OPF), "Open File...");
        assert_eq!(strip_mnemonic("Audio && &Video"), "Audio & Video");
    }
}
