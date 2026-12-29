//! Pure-Rust port of `videolan/vlc` `src/config/help.c` (command-line help,
//! module usage formatting, module listing, and version output).
//!
//! Upstream source: `src/config/help.c` (and `src/config/ansi_term.h` constants)
//! Copyright (C) 1998-2011 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use crate::prelude::*;

/// ANSI terminal reset sequence (`TS_RESET`).
pub const TS_RESET: &str = "\x1b[0m";
/// ANSI terminal reset + bold sequence (`TS_RESET_BOLD`).
pub const TS_RESET_BOLD: &str = "\x1b[0;1m";
/// ANSI terminal bold sequence (`TS_BOLD`).
pub const TS_BOLD: &str = "\x1b[1m";
/// ANSI terminal red bold sequence (`TS_RED_BOLD`).
pub const TS_RED_BOLD: &str = "\x1b[31;1m";
/// ANSI terminal green bold sequence (`TS_GREEN_BOLD`).
pub const TS_GREEN_BOLD: &str = "\x1b[32;1m";
/// ANSI terminal yellow bold sequence (`TS_YELLOW_BOLD`).
pub const TS_YELLOW_BOLD: &str = "\x1b[33;1m";
/// ANSI terminal blue bold sequence (`TS_BLUE_BOLD`).
pub const TS_BLUE_BOLD: &str = "\x1b[34;1m";
/// ANSI terminal magenta bold sequence (`TS_MAGENTA_BOLD`).
pub const TS_MAGENTA_BOLD: &str = "\x1b[35;1m";
/// ANSI terminal cyan bold sequence (`TS_CYAN_BOLD`).
pub const TS_CYAN_BOLD: &str = "\x1b[36;1m";

/// Default fallback console column width when terminal size cannot be queried.
pub const DEFAULT_CONSOLE_WIDTH: usize = 80;
/// Indentation start column (`LINE_START`).
pub const LINE_START: usize = 8;
/// Option column padding width (`PADDING_SPACES`).
pub const PADDING_SPACES: usize = 25;

/// Platform-specific separator between option name and value placeholder.
#[cfg(windows)]
pub const OPTION_VALUE_SEP: &str = "=";
/// Platform-specific separator between option name and value placeholder.
#[cfg(not(windows))]
pub const OPTION_VALUE_SEP: &str = " ";

/// Configuration hint: start of new category (`CONFIG_HINT_CATEGORY`).
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
/// Configuration hint: set subcategory (`CONFIG_SUBCATEGORY`).
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
/// Configuration hint: start of new section (`CONFIG_SECTION`).
pub const CONFIG_SECTION: u8 = 0x08;

/// Configuration item type: float (`CONFIG_ITEM_FLOAT`).
pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
/// Configuration item type: integer (`CONFIG_ITEM_INTEGER`).
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
/// Configuration item type: boolean (`CONFIG_ITEM_BOOL`).
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
/// Configuration item type: string (`CONFIG_ITEM_STRING`).
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;

/// Reduces a specific configuration item type to its base type class (`CONFIG_CLASS`).
#[inline]
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Returns `true` if `item_type` is an actual option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn config_is_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Static CLI usage banner (`vlc_usage` from `src/config/help.c`).
pub const VLC_USAGE: &str = "\
Usage: {prog} [options] [stream] ...
You can specify multiple streams on the commandline.
They will be enqueued in the playlist.
The first item specified will be played first.

Options-styles:
  --option  A global option that is set for the duration of the program.
   -option  A single letter version of a global --option.
   :option  An option that only applies to the stream directly before it
            and that overrides previous settings.

Stream MRL syntax:
  [[access][/demux]://]URL[#[title][:chapter][-[title][:chapter]]]
  [:option=value ...]

  Many of the global --options can also be used as MRL specific :options.
  Multiple :option=value pairs can be specified.

URL syntax:
  file:///path/file              Plain media file
  http://host[:port]/file        HTTP URL
  ftp://host[:port]/file         FTP URL
  mms://host[:port]/file         MMS URL
  screen://                      Screen capture
  dvd://[device]                 DVD device
  vcd://[device]                 VCD device
  cdda://[device]                Audio CD device
  udp://[[<source address>]@[<bind address>][:<bind port>]]
                                 UDP stream sent by a streaming server
  vlc://pause:<seconds>          Pause the playlist for a certain time
  vlc://quit                     Special item to quit VLC

";

/// Scalar value stored inside a `HelpConfigItem` (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct HelpScalar {
    pub i: i64,
    pub f: f32,
    pub psz: Option<String>,
}

impl Default for HelpScalar {
    fn default() -> Self {
        Self {
            i: 0,
            f: 0.0,
            psz: None,
        }
    }
}

/// Configuration item metadata (`module_config_t` subset used by `help.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct HelpConfigItem {
    pub i_type: u8,
    pub psz_name: String,
    pub psz_text: String,
    pub psz_longtext: Option<String>,
    pub orig: HelpScalar,
    pub min: HelpScalar,
    pub max: HelpScalar,
}

impl HelpConfigItem {
    /// Creates a hint/section/category item.
    pub fn hint(i_type: u8, text: impl Into<String>, longtext: Option<String>) -> Self {
        Self {
            i_type,
            psz_name: String::new(),
            psz_text: text.into(),
            psz_longtext: longtext,
            orig: HelpScalar::default(),
            min: HelpScalar::default(),
            max: HelpScalar::default(),
        }
    }

    /// Creates a boolean configuration item.
    pub fn bool_item(
        name: impl Into<String>,
        text: impl Into<String>,
        longtext: Option<String>,
        default_enabled: bool,
    ) -> Self {
        Self {
            i_type: CONFIG_ITEM_BOOL,
            psz_name: name.into(),
            psz_text: text.into(),
            psz_longtext: longtext,
            orig: HelpScalar {
                i: i64::from(default_enabled),
                ..Default::default()
            },
            min: HelpScalar::default(),
            max: HelpScalar::default(),
        }
    }

    /// Creates an integer configuration item with optional min/max bounds.
    pub fn int_item(
        name: impl Into<String>,
        text: impl Into<String>,
        longtext: Option<String>,
        default_val: i64,
        min_val: i64,
        max_val: i64,
    ) -> Self {
        Self {
            i_type: CONFIG_ITEM_INTEGER,
            psz_name: name.into(),
            psz_text: text.into(),
            psz_longtext: longtext,
            orig: HelpScalar {
                i: default_val,
                ..Default::default()
            },
            min: HelpScalar {
                i: min_val,
                ..Default::default()
            },
            max: HelpScalar {
                i: max_val,
                ..Default::default()
            },
        }
    }

    /// Creates a floating-point configuration item with optional min/max bounds.
    pub fn float_item(
        name: impl Into<String>,
        text: impl Into<String>,
        longtext: Option<String>,
        default_val: f32,
        min_val: f32,
        max_val: f32,
    ) -> Self {
        Self {
            i_type: CONFIG_ITEM_FLOAT,
            psz_name: name.into(),
            psz_text: text.into(),
            psz_longtext: longtext,
            orig: HelpScalar {
                f: default_val,
                ..Default::default()
            },
            min: HelpScalar {
                f: min_val,
                ..Default::default()
            },
            max: HelpScalar {
                f: max_val,
                ..Default::default()
            },
        }
    }

    /// Creates a string configuration item.
    pub fn string_item(
        name: impl Into<String>,
        text: impl Into<String>,
        longtext: Option<String>,
        default_val: Option<String>,
    ) -> Self {
        Self {
            i_type: CONFIG_ITEM_STRING,
            psz_name: name.into(),
            psz_text: text.into(),
            psz_longtext: longtext,
            orig: HelpScalar {
                psz: default_val,
                ..Default::default()
            },
            min: HelpScalar::default(),
            max: HelpScalar::default(),
        }
    }
}

/// Configuration parameter entry (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq)]
pub struct HelpParam {
    pub shortname: Option<char>,
    pub obsolete: bool,
    pub item: HelpConfigItem,
}

impl HelpParam {
    pub fn new(item: HelpConfigItem) -> Self {
        Self {
            shortname: None,
            obsolete: false,
            item,
        }
    }

    pub fn with_shortname(mut self, c: char) -> Self {
        self.shortname = Some(c);
        self
    }

    pub fn with_obsolete(mut self, obsolete: bool) -> Self {
        self.obsolete = obsolete;
        self
    }
}

/// Module descriptor subset needed for help and module listing (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpModule {
    pub object_name: String,
    pub longname: String,
    pub help: Option<String>,
    pub shortcuts: Vec<String>,
    pub capability: Option<String>,
    pub score: i32,
}

impl HelpModule {
    pub fn new(object_name: impl Into<String>, longname: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            longname: longname.into(),
            help: None,
            shortcuts: Vec::new(),
            capability: None,
            score: 0,
        }
    }
}

/// Plugin descriptor holding a primary module and its configuration items (`vlc_plugin_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct HelpPlugin {
    pub module: HelpModule,
    pub params: Vec<HelpParam>,
    /// Number of non-hint configuration options (`p->conf.count`).
    /// When `None`, computed from `params` by counting `config_is_item(param.item.i_type)`.
    pub option_count_override: Option<usize>,
}

impl HelpPlugin {
    pub fn new(module: HelpModule, params: Vec<HelpParam>) -> Self {
        Self {
            module,
            params,
            option_count_override: None,
        }
    }

    /// Returns the number of configuration options (`conf.count` in `vlc_plugin_t`).
    pub fn option_count(&self) -> usize {
        if let Some(count) = self.option_count_override {
            return count;
        }
        self.params
            .iter()
            .filter(|p| config_is_item(p.item.i_type))
            .count()
    }
}

/// Choice entry for string options (`config_GetPszChoices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringChoice {
    pub value: String,
    pub text: String,
}

/// Choice entry for integer options (`config_GetIntChoices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntChoice {
    pub value: i64,
    pub text: String,
}

/// Build and license metadata printed by `--version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInfo {
    pub version_message: String,
    pub changeset: String,
    pub compile_by: String,
    pub compile_host: String,
    pub compile_date_time: String,
    pub compiler: String,
    pub license_msg: String,
}

impl Default for VersionInfo {
    fn default() -> Self {
        Self {
            version_message: "4.0.0-dev".to_string(),
            changeset: "git".to_string(),
            compile_by: "unknown".to_string(),
            compile_host: "localhost".to_string(),
            compile_date_time: "Jan  1 1970 00:00:00".to_string(),
            compiler: "rustc".to_string(),
            license_msg: "This program comes with NO WARRANTY, to the extent permitted by law.\nYou may redistribute it under the terms of the GNU General Public License;\nsee the file named COPYING for details.\nWritten by the VideoLAN team; see the AUTHORS file.\n".to_string(),
        }
    }
}

/// Pure-Rust execution context replacing `libvlc_int_t *` and global VLC registries
/// for `help.c` operations.
#[derive(Debug, Clone, Default)]
pub struct HelpContext {
    pub vars: HashMap<String, VlcValue>,
    pub plugins: Vec<HelpPlugin>,
    pub modules: Vec<HelpModule>,
    pub psz_choices: HashMap<String, Vec<StringChoice>>,
    pub int_choices: HashMap<String, Vec<IntChoice>>,
    pub version: VersionInfo,
    pub is_tty: bool,
    pub console_width: Option<usize>,
}

impl HelpContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn effective_console_width(&self) -> usize {
        self.console_width
            .filter(|&w| w > 0)
            .unwrap_or_else(console_width)
    }

    fn effective_color(&self) -> bool {
        self.is_tty && self.inherit_bool("color")
    }
}

fn map_fmt_err(err: fmt::Error) -> VlcError {
    VlcError::Io(err.to_string())
}

/// Returns the console width or a best guess (`ConsoleWidth` in `help.c`).
pub fn console_width() -> usize {
    if let Ok(cols) = std::env::var("COLUMNS") {
        if let Ok(parsed) = cols.trim().parse::<usize>() {
            if parsed > 0 {
                return parsed;
            }
        }
    }
    DEFAULT_CONSOLE_WIDTH
}

/// No-op pure-Rust counterpart to Win32 `ShowConsole()`.
pub fn show_console() {}

/// No-op pure-Rust counterpart to Win32 `PauseConsole()`.
pub fn pause_console() {}

/// Checks for help command-line options such as `--help` or `--version`
/// (`config_PrintHelp` in `src/config/help.c`).
///
/// Returns `Ok(true)` if a command-line option caused help/version/module text
/// to be written to `out`, or `Ok(false)` otherwise.
pub fn config_print_help(ctx: &mut HelpContext, out: &mut dyn fmt::Write) -> VlcResult<bool> {
    if ctx.inherit_bool("version") {
        version(&ctx.version, out)?;
        return Ok(true);
    }

    if let Some(module_pattern) = ctx.inherit_string("module").map(str::to_owned) {
        help(ctx, Some(&module_pattern), out)?;
        return Ok(true);
    }

    if ctx.inherit_bool("full-help") {
        ctx.set_var("help-verbose", VlcValue::Bool(true));
        help(ctx, Some("full-help"), out)?;
        return Ok(true);
    }

    if ctx.inherit_bool("longhelp") {
        help(ctx, Some("longhelp"), out)?;
        return Ok(true);
    }

    if ctx.inherit_bool("help") {
        help(ctx, Some("help"), out)?;
        return Ok(true);
    }

    if ctx.inherit_bool("list-verbose") {
        list_modules(ctx, true, out)?;
        return Ok(true);
    }

    if ctx.inherit_bool("list") {
        list_modules(ctx, false, out)?;
        return Ok(true);
    }

    Ok(false)
}

/// Prints hint pointing users to `-H` (`print_help_on_full_help`).
pub fn print_help_on_full_help(out: &mut dyn fmt::Write) -> VlcResult<()> {
    writeln!(out).map_err(map_fmt_err)?;
    writeln!(out, "To get exhaustive help, use '-H'.").map_err(map_fmt_err)?;
    Ok(())
}

/// Prints program help (`Help` in `src/config/help.c`).
pub fn help(ctx: &HelpContext, help_name: Option<&str>, out: &mut dyn fmt::Write) -> VlcResult<()> {
    show_console();

    match help_name {
        Some("help") => {
            out.write_str(&VLC_USAGE.replace("{prog}", "vlc"))
                .map_err(map_fmt_err)?;
            usage(ctx, Some("=core"), out)?;
            print_help_on_full_help(out)?;
        }
        Some("longhelp") => {
            out.write_str(&VLC_USAGE.replace("{prog}", "vlc"))
                .map_err(map_fmt_err)?;
            usage(ctx, None, out)?;
            print_help_on_full_help(out)?;
        }
        Some("full-help") => {
            out.write_str(&VLC_USAGE.replace("{prog}", "vlc"))
                .map_err(map_fmt_err)?;
            usage(ctx, None, out)?;
        }
        Some(other) => {
            usage(ctx, Some(other), out)?;
        }
        None => {}
    }

    pause_console();
    Ok(())
}

/// Prints a pending section header and resets `*sect` (`print_section`).
pub fn print_section(
    sect: &mut Option<&HelpConfigItem>,
    color: bool,
    desc: bool,
    out: &mut dyn fmt::Write,
) -> VlcResult<()> {
    let Some(item) = sect.take() else {
        return Ok(());
    };

    if color {
        writeln!(out, "{TS_RED_BOLD}   {}:{TS_RESET}", item.psz_text).map_err(map_fmt_err)?;
    } else {
        writeln!(out, "   {}:", item.psz_text).map_err(map_fmt_err)?;
    }

    if desc {
        if let Some(longtext) = item.psz_longtext.as_deref() {
            if color {
                writeln!(out, "{TS_MAGENTA_BOLD}   {longtext}{TS_RESET}").map_err(map_fmt_err)?;
            } else {
                writeln!(out, "   {longtext}").map_err(map_fmt_err)?;
            }
        }
    }

    Ok(())
}

/// Computes display width of a single Unicode scalar (`wcwidth` approximation).
#[inline]
fn char_display_width(ch: char) -> isize {
    if ch == '\0' {
        0
    } else if ch.is_control() {
        -1
    } else {
        1
    }
}

/// Computes the terminal display width of a UTF-8 string (`vlc_swidth`).
/// Returns `-1` if the string contains control characters whose width is undefined.
pub fn vlc_swidth(s: &str) -> isize {
    let mut total: isize = 0;
    for ch in s.chars() {
        let w = char_display_width(ch);
        if w < 0 {
            return -1;
        }
        total += w;
    }
    total
}

/// Word-wraps and writes an option description at `margin` indentation (`print_desc`).
pub fn print_desc(
    text: &str,
    margin: usize,
    color: bool,
    console_width_override: Option<usize>,
    out: &mut dyn fmt::Write,
) -> VlcResult<()> {
    let raw_width = console_width_override
        .filter(|&w| w > 0)
        .unwrap_or_else(console_width);
    let width = raw_width.saturating_sub(margin).max(1);

    if color {
        out.write_str(TS_BLUE_BOLD).map_err(map_fmt_err)?;
    }

    let mut word = String::new();
    let mut wordwidth: usize = 0;
    let mut offset: usize = 0;
    let mut newline = true;

    for ch in text.chars() {
        let mut charwidth = match char_display_width(ch) {
            w if w >= 0 => w as usize,
            _ => 0,
        };

        if ch.is_whitespace() {
            if !newline {
                out.write_char(' ').map_err(map_fmt_err)?;
                charwidth = 1;
            }
            out.write_str(&word).map_err(map_fmt_err)?;
            word.clear();
            wordwidth = 0;
            newline = false;
        } else {
            word.push(ch);
            wordwidth += charwidth;
        }

        offset += charwidth;
        if offset >= width {
            if newline {
                if let Some(last_ch) = word.pop() {
                    out.write_str(&word).map_err(map_fmt_err)?;
                    word.clear();
                    word.push(last_ch);
                    wordwidth = charwidth;
                }
            }
            write!(out, "\n{:margin$}", "", margin = margin).map_err(map_fmt_err)?;
            offset = wordwidth;
            newline = true;
        }
    }

    if !newline {
        out.write_char(' ').map_err(map_fmt_err)?;
    }
    if color {
        writeln!(out, "{word}{TS_RESET}").map_err(map_fmt_err)?;
    } else {
        writeln!(out, "{word}").map_err(map_fmt_err)?;
    }

    Ok(())
}

/// Prints a single configuration parameter or updates the pending section (`print_item`).
pub fn print_item<'a>(
    ctx: &HelpContext,
    param: &'a HelpParam,
    section: &mut Option<&'a HelpConfigItem>,
    color: bool,
    desc: bool,
    out: &mut dyn fmt::Write,
) -> VlcResult<()> {
    let item = &param.item;
    let class = config_class(item.i_type);

    let mut bra = format!("{OPTION_VALUE_SEP}<");
    let mut type_str = String::new();
    let mut ket = ">".to_string();
    let mut prefix: Option<&str> = None;
    let mut suffix: Option<&str> = None;

    match class {
        0 => {
            match item.i_type {
                CONFIG_HINT_CATEGORY => {
                    if color {
                        writeln!(out, "{TS_GREEN_BOLD}\n {}{TS_RESET}", item.psz_text)
                            .map_err(map_fmt_err)?;
                    } else {
                        writeln!(out, "\n {}", item.psz_text).map_err(map_fmt_err)?;
                    }
                    if desc {
                        if let Some(longtext) = item.psz_longtext.as_deref() {
                            if color {
                                writeln!(out, "{TS_CYAN_BOLD} {longtext}{TS_RESET}")
                                    .map_err(map_fmt_err)?;
                            } else {
                                writeln!(out, " {longtext}").map_err(map_fmt_err)?;
                            }
                        }
                    }
                }
                CONFIG_SUBCATEGORY => {}
                CONFIG_SECTION => {
                    *section = Some(item);
                }
                _ => {}
            }
            return Ok(());
        }
        CONFIG_ITEM_STRING => {
            type_str.push_str("string");
            if let Some(choices) = ctx.psz_choices.get(&item.psz_name) {
                if !choices.is_empty() {
                    bra = format!("{OPTION_VALUE_SEP}{{");
                    ket = "}".to_string();
                    type_str.clear();
                    for (i, choice) in choices.iter().enumerate() {
                        if i > 0 {
                            type_str.push(',');
                        }
                        type_str.push_str(&choice.value);
                    }
                }
            }
        }
        CONFIG_ITEM_INTEGER => {
            type_str.push_str("integer");
            if let Some(choices) = ctx.int_choices.get(&item.psz_name) {
                if !choices.is_empty() {
                    bra = format!("{OPTION_VALUE_SEP}{{");
                    ket = "}".to_string();
                    type_str.clear();
                    for (i, choice) in choices.iter().enumerate() {
                        if i != 0 {
                            type_str.push_str(", ");
                        }
                        let _ = write!(type_str, "{} ({})", choice.value, choice.text);
                    }
                } else if item.min.i != i64::MIN || item.max.i != i64::MAX {
                    type_str = format!("integer [{} .. {}]", item.min.i, item.max.i);
                }
            } else if item.min.i != i64::MIN || item.max.i != i64::MAX {
                type_str = format!("integer [{} .. {}]", item.min.i, item.max.i);
            }
        }
        CONFIG_ITEM_FLOAT => {
            type_str.push_str("float");
            if item.min.f != -f32::MAX || item.max.f != f32::MAX {
                type_str = format!("float [{:.6} .. {:.6}]", item.min.f, item.max.f);
            }
        }
        CONFIG_ITEM_BOOL => {
            bra.clear();
            type_str.clear();
            ket.clear();
            prefix = Some(", --no-");
            suffix = Some(if item.orig.i != 0 {
                "(default enabled)"
            } else {
                "(default disabled)"
            });
        }
        _ => return Ok(()),
    }

    print_section(section, color, desc, out)?;

    let shortopt = match param.shortname {
        Some(c) if c != '\0' => format!("-{c},"),
        _ => "   ".to_string(),
    };

    if class == CONFIG_ITEM_BOOL {
        let pfx = prefix.unwrap_or("");
        if color {
            write!(
                out,
                "{TS_BOLD}  {shortopt} --{}{pfx}{}{bra}{type_str}{ket} {TS_RESET}",
                item.psz_name, item.psz_name
            )
            .map_err(map_fmt_err)?;
        } else {
            write!(
                out,
                "  {shortopt} --{}{pfx}{}{bra}{type_str}{ket} ",
                item.psz_name, item.psz_name
            )
            .map_err(map_fmt_err)?;
        }
    } else if color {
        write!(
            out,
            "{TS_BOLD}  {shortopt} --{}{TS_YELLOW_BOLD}{bra}{type_str}{ket} {TS_RESET}",
            item.psz_name
        )
        .map_err(map_fmt_err)?;
    } else {
        write!(
            out,
            "  {shortopt} --{}{bra}{type_str}{ket} ",
            item.psz_name
        )
        .map_err(map_fmt_err)?;
    }

    let mut offset = PADDING_SPACES as isize
        - item.psz_name.len() as isize
        - bra.len() as isize
        - vlc_swidth(&type_str)
        - ket.len() as isize
        - 1;
    if class == CONFIG_ITEM_BOOL {
        offset -= item.psz_name.len() as isize + vlc_swidth(prefix.unwrap_or(""));
    }
    if offset < 0 {
        out.write_char('\n').map_err(map_fmt_err)?;
        offset = (PADDING_SPACES + LINE_START) as isize;
    }

    let pad = offset.max(0) as usize;
    write!(out, "{:pad$}", "", pad = pad).map_err(map_fmt_err)?;
    print_desc(
        &item.psz_text,
        PADDING_SPACES + LINE_START,
        color,
        ctx.console_width,
        out,
    )?;

    if let Some(sfx) = suffix {
        let indent = PADDING_SPACES + LINE_START;
        write!(out, "{:indent$}", "", indent = indent).map_err(map_fmt_err)?;
        print_desc(sfx, indent, color, ctx.console_width, out)?;
    }

    if desc {
        if let Some(longtext) = item.psz_longtext.as_deref() {
            if !longtext.is_empty() {
                let indent = LINE_START + 2;
                write!(out, "{:indent$}", "", indent = indent).map_err(map_fmt_err)?;
                print_desc(longtext, indent, false, ctx.console_width, out)?;
            }
        }
    }

    Ok(())
}

/// Checks whether `module` matches `pattern` either by object name or shortcut (`module_match`).
pub fn module_match(module: &HelpModule, pattern: Option<&str>, strict: bool) -> bool {
    let Some(pat) = pattern else {
        return true;
    };

    let matches = |candidate: &str| -> bool {
        if strict {
            candidate == pat
        } else {
            candidate.contains(pat)
        }
    };

    if matches(&module.object_name) {
        return true;
    }

    module.shortcuts.iter().any(|s| matches(s))
}

/// Returns `true` if `plugin` has at least one non-obsolete configuration item (`plugin_show`).
pub fn plugin_show(plugin: &HelpPlugin) -> bool {
    plugin
        .params
        .iter()
        .any(|p| config_is_item(p.item.i_type) && !p.obsolete)
}

/// Prints usage help for matching modules (`Usage` in `src/config/help.c`).
pub fn usage(ctx: &HelpContext, search: Option<&str>, out: &mut dyn fmt::Write) -> VlcResult<()> {
    let mut found = false;
    let mut strict = false;
    let search = match search {
        Some(s) if s.starts_with('=') => {
            strict = true;
            Some(&s[1..])
        }
        other => other,
    };

    let color = ctx.effective_color();
    let desc = ctx.inherit_bool("help-verbose");

    for plugin in &ctx.plugins {
        let m = &plugin.module;
        let mut section: Option<&HelpConfigItem> = None;

        if search.is_none() && plugin.option_count() == 0 {
            continue;
        }
        if !module_match(m, search, strict) {
            continue;
        }
        found = true;

        if search.is_none() && !plugin_show(plugin) {
            continue;
        }

        if color {
            writeln!(
                out,
                "\n {TS_GREEN_BOLD}{}{TS_RESET} ({})",
                m.longname, m.object_name
            )
            .map_err(map_fmt_err)?;
        } else {
            writeln!(out, "\n {} ({})", m.longname, m.object_name).map_err(map_fmt_err)?;
        }

        if let Some(help_text) = m.help.as_deref() {
            if color {
                writeln!(out, "{TS_CYAN_BOLD} {help_text}{TS_RESET}").map_err(map_fmt_err)?;
            } else {
                writeln!(out, " {help_text}").map_err(map_fmt_err)?;
            }
        }

        if search.is_some() && plugin.option_count() == 0 {
            writeln!(out, "  This module has no options.").map_err(map_fmt_err)?;
        }

        for param in &plugin.params {
            if param.obsolete {
                continue;
            }
            print_item(ctx, param, &mut section, color, desc, out)?;
        }
    }

    if !found {
        let msg = "No matching module found. Use --list or --list-verbose to list available modules.";
        if color {
            writeln!(out, "\n{TS_BOLD}{msg}{TS_RESET}").map_err(map_fmt_err)?;
        } else {
            writeln!(out, "\n{msg}").map_err(map_fmt_err)?;
        }
    }

    Ok(())
}

/// Lists all available modules with optional verbose shortcut/capability details
/// (`ListModules` in `src/config/help.c`).
pub fn list_modules(
    ctx: &HelpContext,
    verbose: bool,
    out: &mut dyn fmt::Write,
) -> VlcResult<()> {
    show_console();
    let color = ctx.effective_color();

    let modules: Vec<&HelpModule> = if !ctx.modules.is_empty() {
        ctx.modules.iter().collect()
    } else {
        ctx.plugins.iter().map(|p| &p.module).collect()
    };

    for module in modules {
        let objname = &module.object_name;
        if color {
            writeln!(
                out,
                "{TS_GREEN_BOLD}  {objname:<22} {TS_RESET_BOLD}{}{TS_RESET}",
                module.longname
            )
            .map_err(map_fmt_err)?;
        } else {
            writeln!(out, "  {objname:<22} {}", module.longname).map_err(map_fmt_err)?;
        }

        if verbose {
            for shortcut in &module.shortcuts {
                if shortcut != objname {
                    if color {
                        writeln!(out, "{TS_CYAN_BOLD}   s {shortcut}{TS_RESET}")
                            .map_err(map_fmt_err)?;
                    } else {
                        writeln!(out, "   s {shortcut}").map_err(map_fmt_err)?;
                    }
                }
            }
            if let Some(cap) = module.capability.as_deref() {
                if color {
                    writeln!(
                        out,
                        "{TS_MAGENTA_BOLD}   c {cap} ({}){TS_RESET}",
                        module.score
                    )
                    .map_err(map_fmt_err)?;
                } else {
                    writeln!(out, "   c {cap} ({})", module.score).map_err(map_fmt_err)?;
                }
            }
        }
    }

    pause_console();
    Ok(())
}

/// Prints complete program version and license banner (`Version` in `src/config/help.c`).
pub fn version(info: &VersionInfo, out: &mut dyn fmt::Write) -> VlcResult<()> {
    show_console();
    writeln!(
        out,
        "VLC version {} ({})",
        info.version_message, info.changeset
    )
    .map_err(map_fmt_err)?;
    writeln!(
        out,
        "Compiled by {} on {} ({})",
        info.compile_by, info.compile_host, info.compile_date_time
    )
    .map_err(map_fmt_err)?;
    writeln!(out, "Compiler: {}", info.compiler).map_err(map_fmt_err)?;
    out.write_str(&info.license_msg).map_err(map_fmt_err)?;
    pause_console();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_context() -> HelpContext {
        let mut ctx = HelpContext::new();
        ctx.console_width = Some(80);

        let mut core_mod = HelpModule::new("core", "core program");
        core_mod.shortcuts = vec!["main".to_string(), "core".to_string()];
        core_mod.capability = Some("core".to_string());
        core_mod.score = 100;

        let core_params = vec![
            HelpParam::new(HelpConfigItem::hint(
                CONFIG_HINT_CATEGORY,
                "Audio",
                Some("Audio settings".to_string()),
            )),
            HelpParam::new(HelpConfigItem::hint(
                CONFIG_SECTION,
                "General audio",
                None,
            )),
            HelpParam::new(HelpConfigItem::bool_item(
                "audio",
                "Enable audio",
                Some("Enable or disable audio output.".to_string()),
                true,
            )),
            HelpParam::new(HelpConfigItem::int_item(
                "volume-step",
                "Volume step",
                None,
                5,
                1,
                25,
            ))
            .with_shortname('V'),
            HelpParam::new(HelpConfigItem::string_item(
                "aout",
                "Audio output module",
                None,
                None,
            )),
            HelpParam::new(HelpConfigItem::bool_item(
                "old-flag",
                "Obsolete flag",
                None,
                false,
            ))
            .with_obsolete(true),
        ];

        ctx.psz_choices.insert(
            "aout".to_string(),
            vec![
                StringChoice {
                    value: "any".to_string(),
                    text: "Automatic".to_string(),
                },
                StringChoice {
                    value: "alsa".to_string(),
                    text: "ALSA".to_string(),
                },
            ],
        );

        let mut dummy_mod = HelpModule::new("dummy", "Dummy interface");
        dummy_mod.shortcuts = vec!["dummy".to_string(), "noop".to_string()];
        dummy_mod.capability = Some("interface".to_string());
        dummy_mod.score = 0;

        ctx.plugins = vec![
            HelpPlugin::new(core_mod, core_params),
            HelpPlugin::new(dummy_mod, Vec::new()),
        ];

        ctx
    }

    #[test]
    fn print_help_dispatch_priority_and_full_help_sets_verbose() {
        let mut ctx = sample_context();
        let mut out = String::new();
        assert!(!config_print_help(&mut ctx, &mut out).unwrap());
        assert!(out.is_empty());

        ctx.set_var("full-help", VlcValue::Bool(true));
        assert!(config_print_help(&mut ctx, &mut out).unwrap());
        assert!(ctx.inherit_bool("help-verbose"));
        assert!(out.contains("Usage: vlc [options] [stream] ..."));
        assert!(out.contains("Audio settings"));
        assert!(out.contains("Enable or disable audio output."));
        assert!(!out.contains("--old-flag"));
        assert!(!out.contains("To get exhaustive help, use '-H'."));
    }

    #[test]
    fn usage_strict_core_match_and_no_options_message() {
        let ctx = sample_context();
        let mut out = String::new();
        help(&ctx, Some("help"), &mut out).unwrap();
        assert!(out.contains("core program (core)"));
        assert!(out.contains("--audio, --no-audio"));
        assert!(out.contains("(default enabled)"));
        assert!(out.contains("integer [1 .. 25]"));
        assert!(out.contains("{any,alsa}"));
        assert!(!out.contains("Dummy interface (dummy)"));
        assert!(out.contains("To get exhaustive help, use '-H'."));

        out.clear();
        usage(&ctx, Some("dummy"), &mut out).unwrap();
        assert!(out.contains("Dummy interface (dummy)"));
        assert!(out.contains("This module has no options."));

        out.clear();
        usage(&ctx, Some("=nonexistent"), &mut out).unwrap();
        assert!(out.contains("No matching module found."));
    }

    #[test]
    fn list_modules_verbose_and_version_output() {
        let mut ctx = sample_context();
        ctx.version = VersionInfo {
            version_message: "4.0.0-test".to_string(),
            changeset: "abc123".to_string(),
            compile_by: "builder".to_string(),
            compile_host: "host".to_string(),
            compile_date_time: "Dec 29 2026 12:00:00".to_string(),
            compiler: "rustc 1.85".to_string(),
            license_msg: "LGPL/GPL\n".to_string(),
        };

        let mut out = String::new();
        list_modules(&ctx, true, &mut out).unwrap();
        assert!(out.contains("  core                   core program"));
        assert!(out.contains("   s main"));
        assert!(!out.contains("   s core"));
        assert!(out.contains("   c core (100)"));

        out.clear();
        ctx.set_var("version", VlcValue::Bool(true));
        assert!(config_print_help(&mut ctx, &mut out).unwrap());
        assert!(out.contains("VLC version 4.0.0-test (abc123)"));
        assert!(out.contains("Compiled by builder on host (Dec 29 2026 12:00:00)"));
        assert!(out.contains("Compiler: rustc 1.85"));
        assert!(out.contains("LGPL/GPL"));
    }

    #[test]
    fn print_desc_wrapping_and_swidth() {
        assert_eq!(vlc_swidth("hello"), 5);
        assert_eq!(vlc_swidth("bad\x07"), -1);

        let mut out = String::new();
        print_desc("alpha beta gamma delta", 10, false, Some(22), &mut out).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.len() >= 2);
        assert!(lines[1].starts_with("          "));
    }
}
