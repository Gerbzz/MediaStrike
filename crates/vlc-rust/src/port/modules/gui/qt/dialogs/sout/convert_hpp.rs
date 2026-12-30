//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/convert.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/sout/convert.hpp`
//! - Copyright (C) 2007 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf <jb (at) videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with MediaStrike `vlc-rust` (LGPL-2.1-or-later).
//!
//! Provides the `ConvertDialog` state model, widget state descriptors, URL/MRL
//! helpers, validation logic, and `sout` / `demuxdump` MRL chain generation.

use crate::prelude::*;

/// Upstream header guard equivalent (`QVLC_CONVERT_DIALOG_H_`).
pub const QVLC_CONVERT_DIALOG_H: u8 = 1;

/// Default dialog window title (`qtr("Convert")`).
pub const CONVERT_DIALOG_TITLE: &str = "Convert";

/// Default dialog window role (`"vlc-convert"`).
pub const CONVERT_DIALOG_ROLE: &str = "vlc-convert";

/// Default minimum width of the destination line edit (`300`).
pub const FILE_LINE_MIN_WIDTH: u32 = 300;

/// Suffix appended to batch-converted filenames when `appendBox` is checked.
pub const BATCH_APPEND_SUFFIX: &str = "-converted";

/// Base `QVLCDialog` visibility and acceptance state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QvlcDialogState {
    pub window_title: String,
    pub window_role: String,
    pub visible: bool,
    pub accepted: bool,
}

impl Default for QvlcDialogState {
    fn default() -> Self {
        Self {
            window_title: CONVERT_DIALOG_TITLE.to_owned(),
            window_role: CONVERT_DIALOG_ROLE.to_owned(),
            visible: true,
            accepted: false,
        }
    }
}

impl QvlcDialogState {
    /// Hides the dialog (`QDialog::hide()`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Marks the dialog accepted and hides it (`QVLCDialog::accept()`).
    pub fn accept(&mut self) {
        self.accepted = true;
        self.visible = false;
    }

    /// Marks the dialog rejected and hides it (`QVLCDialog::reject()`).
    pub fn reject(&mut self) {
        self.accepted = false;
        self.visible = false;
    }
}

/// Pure-Rust model of a `QLineEdit` widget.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LineEditState {
    pub text: String,
    pub read_only: bool,
    pub minimum_width: u32,
    pub tool_tip: String,
}

impl LineEditState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Pure-Rust model of a `QCheckBox` widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckBoxState {
    pub label: String,
    pub checked: bool,
    pub enabled: bool,
    pub tool_tip: String,
}

impl CheckBoxState {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            checked: false,
            enabled: true,
            tool_tip: String::new(),
        }
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }
}

/// Pure-Rust model of a `QRadioButton` widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioButtonState {
    pub label: String,
    pub checked: bool,
    pub enabled: bool,
}

impl RadioButtonState {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }
}

/// Pure-Rust model of a `QPushButton` widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushButtonState {
    pub label: String,
    pub enabled: bool,
    pub is_default: bool,
}

impl PushButtonState {
    pub fn new(label: impl Into<String>, is_default: bool) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            is_default,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Pure-Rust model of `VLCProfileSelector`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSelectorState {
    pub enabled: bool,
    pub mux: String,
    pub transcode_options: Vec<String>,
}

impl Default for ProfileSelectorState {
    fn default() -> Self {
        Self {
            enabled: true,
            mux: "mp4".to_owned(),
            transcode_options: vec![
                "vcodec=h264".to_owned(),
                "acodec=mpga".to_owned(),
                "ab=128".to_owned(),
                "channels=2".to_owned(),
                "samplerate=44100".to_owned(),
                "scodec=none".to_owned(),
            ],
        }
    }
}

impl ProfileSelectorState {
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn get_mux(&self) -> &str {
        &self.mux
    }

    pub fn set_mux(&mut self, mux: impl Into<String>) {
        self.mux = mux.into();
    }

    /// Formats the `transcode{...}` header segment matching `VLCProfileSelector::getTranscode()`.
    pub fn get_transcode_header(&self) -> String {
        if self.transcode_options.is_empty() {
            "transcode{}".to_owned()
        } else {
            format!("transcode{{{}}}", self.transcode_options.join(","))
        }
    }
}

/// Lightweight URL/MRL wrapper mirroring the subset of `QUrl` used by `ConvertDialog`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MrlUrl {
    raw: String,
}

impl MrlUrl {
    pub fn new(raw: impl Into<String>) -> Self {
        Self { raw: raw.into() }
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Returns the path string (`QUrl::path()`).
    pub fn path(&self) -> &str {
        if let Some(rest) = self.raw.strip_prefix("file:///") {
            // Preserve leading slash for POSIX paths (e.g. `file:///tmp/a.mp4` -> `/tmp/a.mp4`),
            // while keeping Windows drive paths (`file:///C:/a.mp4` -> `C:/a.mp4`).
            let bytes = rest.as_bytes();
            if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                rest
            } else {
                &self.raw["file://".len()..]
            }
        } else if let Some(rest) = self.raw.strip_prefix("file://") {
            rest
        } else {
            &self.raw
        }
    }

    /// Replaces the path portion (`QUrl::setPath()`), preserving a `file://` scheme if present.
    pub fn set_path(&mut self, new_path: impl Into<String>) {
        let new_path = new_path.into();
        if self.raw.starts_with("file:///") {
            let bytes = new_path.as_bytes();
            if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                self.raw = format!("file:///{new_path}");
            } else if new_path.starts_with('/') {
                self.raw = format!("file://{new_path}");
            } else {
                self.raw = format!("file:///{new_path}");
            }
        } else if self.raw.starts_with("file://") {
            self.raw = format!("file://{new_path}");
        } else {
            self.raw = new_path;
        }
    }

    /// Returns the terminal filename component (`QUrl::fileName()`).
    pub fn file_name(&self) -> &str {
        let p = self.path();
        match p.rfind(['/', '\\']) {
            Some(idx) => &p[idx + 1..],
            None => p,
        }
    }

    /// Converts a `file://` MRL into a local path (`QUrl::toLocalFile()`).
    pub fn to_local_file(&self) -> String {
        self.path().to_owned()
    }

    /// Returns a display-friendly path (`urlToDisplayString`).
    pub fn to_display_string(&self) -> String {
        if self.raw.is_empty() {
            return String::new();
        }
        let path = self.path();
        #[cfg(windows)]
        {
            path.replace('/', "\\")
        }
        #[cfg(not(windows))]
        {
            path.to_owned()
        }
    }
}

/// Pure-Rust port of `ConvertDialog` (`modules/gui/qt/dialogs/sout/convert.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertDialog {
    pub base: QvlcDialogState,
    file_line: LineEditState,
    display_box: CheckBoxState,
    deinter_box: CheckBoxState,
    append_box: CheckBoxState,
    dump_radio: RadioButtonState,
    ok_button: PushButtonState,
    profile: ProfileSelectorState,
    incoming_mrls: Vec<String>,
    single_file_selected: bool,
    outgoing_mrl: MrlUrl,
    mrls: Vec<String>,
}

impl ConvertDialog {
    /// Constructs a new `ConvertDialog` for the given incoming MRL list.
    ///
    /// Mirrors `ConvertDialog::ConvertDialog(QWindow *, qt_intf_t *, const QStringList&)`.
    pub fn new(incoming_mrls: Vec<String>) -> Self {
        let single_file_selected = incoming_mrls.len() == 1;

        let mut file_line = LineEditState::new();
        file_line.minimum_width = FILE_LINE_MIN_WIDTH;
        file_line.read_only = true;
        if !single_file_selected {
            file_line.set_text("Multiple Files Selected.");
            file_line.tool_tip =
                "Files will be placed in the same directory with the same name.".to_owned();
        }

        let mut display_box = CheckBoxState::new("Display the output");
        display_box.tool_tip =
            "This displays the resulting media, but can slow things down.".to_owned();

        let deinter_box = CheckBoxState::new("Deinterlace");
        let mut append_box = CheckBoxState::new("Append '-converted' to filename");
        append_box.enabled = !single_file_selected;

        let dump_radio = RadioButtonState::new("Dump raw input", false);
        let ok_button = PushButtonState::new("&Start", true);
        let profile = ProfileSelectorState::default();

        let mut dlg = Self {
            base: QvlcDialogState::default(),
            file_line,
            display_box,
            deinter_box,
            append_box,
            dump_radio,
            ok_button,
            profile,
            incoming_mrls,
            single_file_selected,
            outgoing_mrl: MrlUrl::default(),
            mrls: Vec::new(),
        };
        dlg.validate();
        dlg
    }

    /// Returns the generated output MRLs / sout option chains (`ConvertDialog::getMrls()`).
    pub fn get_mrls(&self) -> &[String] {
        &self.mrls
    }

    /// Returns the incoming source MRL list.
    pub fn incoming_mrls(&self) -> &[String] {
        &self.incoming_mrls
    }

    /// Returns whether a single source file was selected (`singleFileSelected`).
    pub fn single_file_selected(&self) -> bool {
        self.single_file_selected
    }

    /// Returns the currently selected outgoing destination MRL (`outgoingMRL`).
    pub fn outgoing_mrl(&self) -> &MrlUrl {
        &self.outgoing_mrl
    }

    /// Returns the current destination line edit state.
    pub fn file_line(&self) -> &LineEditState {
        &self.file_line
    }

    /// Returns the `okButton` state.
    pub fn ok_button(&self) -> &PushButtonState {
        &self.ok_button
    }

    /// Returns a mutable reference to the profile selector state.
    pub fn profile_mut(&mut self) -> &mut ProfileSelectorState {
        &mut self.profile
    }

    /// Sets whether `"Display the output"` (`displayBox`) is checked.
    pub fn set_display_output(&mut self, checked: bool) {
        self.display_box.set_checked(checked);
    }

    /// Sets whether `"Deinterlace"` (`deinterBox`) is checked.
    pub fn set_deinterlace(&mut self, checked: bool) {
        self.deinter_box.set_checked(checked);
    }

    /// Sets whether `"Append '-converted' to filename"` (`appendBox`) is checked.
    pub fn set_append_converted(&mut self, checked: bool) {
        self.append_box.set_checked(checked);
    }

    /// Sets whether `"Dump raw input"` (`dumpRadio`) is checked (toggling profile enabled state).
    pub fn set_dump_raw(&mut self, checked: bool) {
        self.dump_radio.set_checked(checked);
        self.profile.set_enabled(!checked);
    }

    /// Mirrors `ConvertDialog::fileBrowse()` given the destination URL chosen by the user.
    pub fn file_browse(&mut self, chosen_url: impl Into<String>) {
        self.outgoing_mrl = MrlUrl::new(chosen_url);
        let display = self.outgoing_mrl.to_display_string();
        self.file_line.set_text(display);
        self.set_destination_file_extension();
        self.validate();
    }

    /// Mirrors `ConvertDialog::setDestinationFileExtension()`.
    ///
    /// Appends `.mux` to `outgoingMRL` when `outgoingMRL` is non-empty, `profile` is enabled,
    /// and the filename does not yet contain a `'.'`.
    pub fn set_destination_file_extension(&mut self) {
        if !self.outgoing_mrl.is_empty()
            && self.profile.is_enabled()
            && !self.outgoing_mrl.file_name().contains('.')
        {
            let ext = format!(".{}", self.profile.get_mux());
            let updated_path = format!("{}{}", self.outgoing_mrl.path(), ext);
            self.outgoing_mrl.set_path(updated_path);
            let display = self.outgoing_mrl.to_display_string();
            self.file_line.set_text(display);
            self.validate();
        }
    }

    /// Mirrors `ConvertDialog::validate()`.
    ///
    /// Enables `okButton` iff `fileLine` text is non-empty.
    pub fn validate(&mut self) {
        self.ok_button.set_enabled(!self.file_line.text().is_empty());
    }

    /// Builds MRL chains for all `incomingMRLs`, returning an error if prerequisites are invalid.
    pub fn try_accept(&mut self) -> VlcResult<&[String]> {
        if self.incoming_mrls.is_empty() {
            return Err(VlcError::InvalidArg("no incoming MRLs provided".to_owned()));
        }
        if !self.ok_button.is_enabled() {
            return Err(VlcError::InvalidArg(
                "destination file line cannot be empty".to_owned(),
            ));
        }
        self.accept();
        Ok(&self.mrls)
    }

    /// Mirrors `ConvertDialog::accept() override`.
    ///
    /// Hides the dialog, constructs either `:demux=dump` or `:sout=#...` MRL strings
    /// for each incoming MRL, stores them in `mrls`, and marks the dialog accepted.
    pub fn accept(&mut self) {
        self.base.hide();
        self.mrls.clear();

        for incoming in &self.incoming_mrls {
            let chain = if self.dump_radio.is_checked() {
                format!(" :demux=dump :demuxdump-file={}", self.file_line.text())
            } else {
                let mut transcode_opts = self.profile.transcode_options.clone();
                if self.deinter_box.is_checked() {
                    transcode_opts.push("deinterlace".to_owned());
                }
                let transcode_header = if transcode_opts.is_empty() {
                    "transcode{}".to_owned()
                } else {
                    format!("transcode{{{}}}", transcode_opts.join(","))
                };

                let new_file_name = if self.single_file_selected {
                    self.outgoing_mrl.to_local_file()
                } else {
                    build_batch_destination_name(
                        incoming,
                        self.profile.is_enabled(),
                        self.profile.get_mux(),
                        self.append_box.is_checked(),
                    )
                };

                let dst_module = format!(
                    "std{{access=file{{no-overwrite}},mux={},dst={}}}",
                    self.profile.get_mux(),
                    new_file_name
                );

                let tail = if self.display_box.is_checked() {
                    format!("duplicate{{dst=display,dst={dst_module}}}")
                } else {
                    dst_module
                };

                format!(" :sout=#{transcode_header}:{tail}")
            };

            self.mrls.push(chain);
        }

        self.base.accept();
    }
}

/// Computes the destination file path for batch (multi-file) conversion.
fn build_batch_destination_name(
    incoming_mrl: &str,
    profile_enabled: bool,
    mux: &str,
    append_converted: bool,
) -> String {
    let file_extension = if !profile_enabled {
        ".*".to_owned()
    } else {
        format!(".{mux}")
    };

    let mut path = MrlUrl::new(incoming_mrl).to_local_file();
    let sep_pos = path.rfind(['/', '\\']);
    if let Some(dot_pos) = path.rfind('.') {
        if sep_pos.is_none_or(|sep| dot_pos > sep) {
            path.truncate(dot_pos);
        }
    }

    if append_converted {
        path.push_str(BATCH_APPEND_SUFFIX);
    }
    path.push_str(&file_extension);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_file_validate_and_extension_completion() {
        let mut dlg = ConvertDialog::new(vec!["file:///media/clip.mkv".to_owned()]);
        assert!(dlg.single_file_selected());
        assert!(!dlg.ok_button().is_enabled());

        dlg.profile_mut().set_mux("mp4");
        dlg.file_browse("file:///media/output");

        assert!(dlg.ok_button().is_enabled());
        assert_eq!(dlg.outgoing_mrl().file_name(), "output.mp4");
        assert!(dlg.file_line().text().ends_with("output.mp4"));
    }

    #[test]
    fn single_file_accept_builds_transcode_and_duplicate_display() {
        let mut dlg = ConvertDialog::new(vec!["file:///media/clip.mkv".to_owned()]);
        dlg.set_deinterlace(true);
        dlg.set_display_output(true);
        dlg.file_browse("file:///media/out.mp4");

        let mrls = dlg.try_accept().expect("accept should succeed");
        assert_eq!(mrls.len(), 1);
        assert!(mrls[0].starts_with(" :sout=#transcode{"));
        assert!(mrls[0].contains("deinterlace"));
        assert!(mrls[0].contains("duplicate{dst=display,dst=std{access=file{no-overwrite},mux=mp4,dst=/media/out.mp4}}"));
        assert!(dlg.base.accepted);
        assert!(!dlg.base.visible);
    }

    #[test]
    fn batch_conversion_strips_extension_and_appends_converted_suffix() {
        let mut dlg = ConvertDialog::new(vec![
            "file:///tmp/dir.v1/movie_a.avi".to_owned(),
            "file:///tmp/dir.v1/movie_b".to_owned(),
        ]);
        assert!(!dlg.single_file_selected());
        assert!(dlg.ok_button().is_enabled());
        dlg.profile_mut().set_mux("webm");
        dlg.set_append_converted(true);

        dlg.accept();
        let mrls = dlg.get_mrls();
        assert_eq!(mrls.len(), 2);
        assert!(mrls[0].contains("dst=/tmp/dir.v1/movie_a-converted.webm"));
        assert!(mrls[1].contains("dst=/tmp/dir.v1/movie_b-converted.webm"));
    }

    #[test]
    fn dump_raw_mode_emits_demuxdump_chain() {
        let mut dlg = ConvertDialog::new(vec!["file:///media/stream.ts".to_owned()]);
        dlg.set_dump_raw(true);
        dlg.file_browse("file:///media/raw_dump.ts");

        dlg.accept();
        let expected_path = if cfg!(windows) {
            "\\media\\raw_dump.ts"
        } else {
            "/media/raw_dump.ts"
        };
        assert_eq!(
            dlg.get_mrls(),
            &[format!(" :demux=dump :demuxdump-file={expected_path}")]
        );
    }

    #[test]
    fn try_accept_rejects_empty_destination_or_inputs() {
        let mut empty_dlg = ConvertDialog::new(Vec::new());
        assert!(matches!(empty_dlg.try_accept(), Err(VlcError::InvalidArg(_))));

        let mut no_dest_dlg = ConvertDialog::new(vec!["file:///media/in.mp4".to_owned()]);
        assert!(matches!(no_dest_dlg.try_accept(), Err(VlcError::InvalidArg(_))));
    }
}
