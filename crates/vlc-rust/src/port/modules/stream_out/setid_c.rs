//! Pure-Rust port of `videolan/vlc` `modules/stream_out/setid.c` (`setid` / `setlang`).
//!
//! Upstream provenance:
//! - File: `modules/stream_out/setid.c` ("setid.c: set ID/lang on a stream")
//! - Copyright © 2009-2011 VLC authors and VideoLAN
//! - Author: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! This module implements two VLC stream-output (`sout filter`) modules:
//! - `setid`: rewrites the integer elementary-stream ID (`i_id` -> `i_new_id`) when adding an ES.
//! - `setlang`: rewrites the ISO-639 language tag (`psz_language`) for a matching elementary stream ID.
//! Both forward `del`, `send`, and `set_pcr` transparently to the downstream `sout` stage.

use std::collections::HashMap;

use crate::prelude::*;

/// Module descriptor text for the elementary stream ID option.
pub const ID_TEXT: &str = "Elementary Stream ID";
/// Module descriptor long help text for the elementary stream ID option.
pub const ID_LONGTEXT: &str = "Specify an identifier integer for this elementary stream";

/// Module descriptor text for the replacement ES ID option.
pub const NEWID_TEXT: &str = "New ES ID";
/// Module descriptor long help text for the replacement ES ID option.
pub const NEWID_LONGTEXT: &str = "Specify an new identifier integer for this elementary stream";

/// Module descriptor text for the language option.
pub const LANG_TEXT: &str = "Language";
/// Module descriptor long help text for the language option.
pub const LANG_LONGTEXT: &str =
    "Specify an ISO-639 code (three characters) for this elementary stream";

/// Configuration variable prefix for the `setid` module (`SOUT_CFG_PREFIX_ID`).
pub const SOUT_CFG_PREFIX_ID: &str = "sout-setid-";
/// Configuration variable prefix for the `setlang` module (`SOUT_CFG_PREFIX_LANG`).
pub const SOUT_CFG_PREFIX_LANG: &str = "sout-setlang-";

/// Accepted `sout` chain options for `setid` (`ppsz_sout_options_id`).
pub const SOUT_OPTIONS_ID: &[&str] = &["id", "new-id"];
/// Accepted `sout` chain options for `setlang` (`ppsz_sout_options_lang`).
pub const SOUT_OPTIONS_LANG: &[&str] = &["id", "lang"];

/// Default ES ID option value (`0`).
pub const DEFAULT_ES_ID: i32 = 0;
/// Default replacement ES ID option value (`0`).
pub const DEFAULT_NEW_ES_ID: i32 = 0;
/// Sentinel `i_new_id` used by `OpenLang` (`-1`).
pub const LANG_MODE_NEW_ID_SENTINEL: i32 = -1;
/// Default ISO-639 language string for `setlang` (`"eng"`).
pub const DEFAULT_LANGUAGE: &str = "eng";
/// Module capability string (`"sout filter"`).
pub const MODULE_CAPABILITY: &str = "sout filter";
/// Module capability priority (`50`).
pub const MODULE_PRIORITY: i32 = 50;

/// Metadata describing a VLC `sout` module / submodule entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub section: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
    pub cfg_prefix: &'static str,
    pub options: &'static [&'static str],
}

/// Module descriptor for the primary `setid` module.
pub const SETID_MODULE: ModuleDescriptor = ModuleDescriptor {
    shortname: "Set ID",
    section: "Set ES id",
    description: "Change the id of an elementary stream",
    capability: MODULE_CAPABILITY,
    priority: MODULE_PRIORITY,
    shortcut: "setid",
    cfg_prefix: SOUT_CFG_PREFIX_ID,
    options: SOUT_OPTIONS_ID,
};

/// Module descriptor for the `setlang` submodule.
pub const SETLANG_MODULE: ModuleDescriptor = ModuleDescriptor {
    shortname: "Set Lang",
    section: "Set ES Lang",
    description: "Change the language of an elementary stream",
    capability: MODULE_CAPABILITY,
    priority: MODULE_PRIORITY,
    shortcut: "setlang",
    cfg_prefix: SOUT_CFG_PREFIX_LANG,
    options: SOUT_OPTIONS_LANG,
};

/// Operating mode corresponding to `OpenId` (`id_ops`) vs `OpenLang` (`lang_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SetIdMode {
    SetId,
    SetLang,
}

/// Elementary stream format descriptor (`es_format_t` subset used by `sout` filters).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
    pub meta: VlcMeta,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            id: -1,
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            language: None,
            description: None,
            bitrate: 0,
            meta: VlcMeta::new(),
        }
    }
}

impl EsFormat {
    /// Creates an elementary stream format with the given numeric `id` (`i_id`).
    pub fn new(id: i32) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Creates an elementary stream format with an `id` and optional language code.
    pub fn with_language(id: i32, language: Option<&str>) -> Self {
        Self {
            id,
            language: language.map(str::to_owned),
            ..Self::default()
        }
    }
}

/// Opaque downstream elementary stream handle returned by `sout_StreamIdAdd`.
pub type SoutStreamId = u64;

/// Downstream stream-output target (`p_stream->p_next` in `sout_stream_t`).
pub trait SoutStreamNext {
    /// Corresponds to `sout_StreamIdAdd(p_stream->p_next, p_fmt, es_id)`.
    fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId>;
    /// Corresponds to `sout_StreamIdDel(p_stream->p_next, id)`.
    fn del(&mut self, id: SoutStreamId);
    /// Corresponds to `sout_StreamIdSend(p_stream->p_next, id, p_buffer)`.
    fn send(&mut self, id: SoutStreamId, buffer: VlcFrame) -> VlcResult<()>;
    /// Corresponds to `sout_StreamSetPCR(stream->p_next, pcr)`.
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Configuration chain and variable store mirroring `config_ChainParse` + `var_Get*`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SoutConfig {
    vars: HashMap<String, VlcValue>,
}

impl SoutConfig {
    /// Creates an empty configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a raw variable in the configuration store.
    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vars.insert(key.into(), value);
    }

    /// Parses a VLC `sout` option chain string (e.g. `"id=1,new-id=42"` or `"id=2,lang=\"fra\""`).
    ///
    /// Mirrors `config_ChainParse` key=value extraction for the module option list.
    pub fn from_chain(chain: &str) -> VlcResult<Self> {
        let mut cfg = Self::new();
        for raw_entry in split_chain_entries(chain) {
            let entry = raw_entry.trim();
            if entry.is_empty() {
                continue;
            }
            let Some((raw_key, raw_val)) = entry.split_once('=') else {
                return Err(VlcError::InvalidArg(format!(
                    "expected key=value in sout config chain, got {entry:?}"
                )));
            };
            let key = raw_key.trim();
            if key.is_empty() {
                return Err(VlcError::InvalidArg(
                    "empty option name in sout config chain".to_owned(),
                ));
            }
            let val = unquote_chain_value(raw_val.trim());
            cfg.set(key, VlcValue::String(val));
        }
        Ok(cfg)
    }

    /// Applies VLC's `config_ChainParse` semantics, binding allowed `options` under `prefix`.
    pub fn parse_chain(&self, prefix: &str, options: &[&str]) -> Self {
        let mut resolved = self.clone();
        for &opt in options {
            let prefixed = format!("{prefix}{opt}");
            if !resolved.vars.contains_key(&prefixed)
                && let Some(val) = self.vars.get(opt)
            {
                resolved.vars.insert(prefixed, val.clone());
            }
        }
        resolved
    }

    /// Resolves an integer variable (`var_GetInteger`) with `prefix`, falling back to `default`.
    pub fn get_integer(&self, prefix: &str, name: &str, default: i32) -> i32 {
        let prefixed = format!("{prefix}{name}");
        let val = self.vars.get(&prefixed).or_else(|| self.vars.get(name));
        match val {
            Some(VlcValue::Int(v)) => (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            Some(VlcValue::String(s)) => s.trim().parse::<i32>().unwrap_or(default),
            Some(VlcValue::Bool(b)) => i32::from(*b),
            _ => default,
        }
    }

    /// Resolves a string variable (`var_GetString`) with `prefix`, falling back to `default`.
    pub fn get_string(&self, prefix: &str, name: &str, default: &str) -> String {
        let prefixed = format!("{prefix}{name}");
        let val = self.vars.get(&prefixed).or_else(|| self.vars.get(name));
        match val {
            Some(VlcValue::String(s)) => s.clone(),
            Some(VlcValue::Int(v)) => v.to_string(),
            Some(VlcValue::Bool(b)) => b.to_string(),
            _ => default.to_owned(),
        }
    }
}

fn split_chain_entries(chain: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for (idx, ch) in chain.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            ',' => {
                parts.push(&chain[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&chain[start..]);
    parts
}

fn unquote_chain_value(val: &str) -> String {
    if val.len() >= 2
        && ((val.starts_with('"') && val.ends_with('"'))
            || (val.starts_with('\'') && val.ends_with('\'')))
    {
        val[1..val.len() - 1].to_owned()
    } else {
        val.to_owned()
    }
}

/// Private state for `setid` / `setlang` (`sout_stream_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutStreamSys {
    pub id: i32,
    pub new_id: i32,
    pub language: Option<String>,
}

/// Safe Rust stream-output filter implementing `modules/stream_out/setid.c`.
#[derive(Debug)]
pub struct SetIdStream<N: SoutStreamNext> {
    mode: SetIdMode,
    sys: SoutStreamSys,
    next: N,
    last_debug_message: Option<String>,
}

impl<N: SoutStreamNext> SetIdStream<N> {
    /// Opens the `setid` stream filter (`OpenId` + `OpenCommon`).
    pub fn open_id(next: N, cfg: &SoutConfig) -> VlcResult<Self> {
        let parsed = cfg.parse_chain(SOUT_CFG_PREFIX_ID, SOUT_OPTIONS_ID);
        let sys = SoutStreamSys {
            id: parsed.get_integer(SOUT_CFG_PREFIX_ID, "id", DEFAULT_ES_ID),
            new_id: parsed.get_integer(SOUT_CFG_PREFIX_ID, "new-id", DEFAULT_NEW_ES_ID),
            language: None,
        };
        Ok(Self {
            mode: SetIdMode::SetId,
            sys,
            next,
            last_debug_message: None,
        })
    }

    /// Opens the `setlang` stream filter (`OpenLang` + `OpenCommon`).
    pub fn open_lang(next: N, cfg: &SoutConfig) -> VlcResult<Self> {
        let parsed = cfg.parse_chain(SOUT_CFG_PREFIX_LANG, SOUT_OPTIONS_LANG);
        let sys = SoutStreamSys {
            id: parsed.get_integer(SOUT_CFG_PREFIX_LANG, "id", DEFAULT_ES_ID),
            new_id: LANG_MODE_NEW_ID_SENTINEL,
            language: Some(parsed.get_string(SOUT_CFG_PREFIX_LANG, "lang", DEFAULT_LANGUAGE)),
        };
        Ok(Self {
            mode: SetIdMode::SetLang,
            sys,
            next,
            last_debug_message: None,
        })
    }

    /// Returns the active filter mode (`SetId` or `SetLang`).
    pub fn mode(&self) -> SetIdMode {
        self.mode
    }

    /// Returns the parsed module state (`sout_stream_sys_t`).
    pub fn sys(&self) -> &SoutStreamSys {
        &self.sys
    }

    /// Returns the most recent `msg_Dbg` diagnostic message emitted by `add`, if any.
    pub fn last_debug_message(&self) -> Option<&str> {
        self.last_debug_message.as_deref()
    }

    /// Immutable reference to the downstream `sout_stream_t` (`p_next`).
    pub fn next(&self) -> &N {
        &self.next
    }

    /// Mutable reference to the downstream `sout_stream_t` (`p_next`).
    pub fn next_mut(&mut self) -> &mut N {
        &mut self.next
    }

    /// Adds an elementary stream (`id_ops.add` / `lang_ops.add`).
    pub fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId> {
        match self.mode {
            SetIdMode::SetId => self.add_id(fmt, es_id),
            SetIdMode::SetLang => self.add_lang(fmt, es_id),
        }
    }

    /// `AddId`: rewrites `fmt.id` from `sys.id` to `sys.new_id` when matched.
    fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId> {
        if fmt.id == self.sys.id {
            self.last_debug_message = Some(format!(
                "turning ID {} to {}",
                self.sys.id, self.sys.new_id
            ));
            let mut modified = fmt.clone();
            modified.id = self.sys.new_id;
            self.next.add(&modified, es_id)
        } else {
            self.next.add(fmt, es_id)
        }
    }

    /// `AddLang`: rewrites `fmt.language` to `sys.language` when `fmt.id == sys.id`.
    fn add_lang(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId> {
        if fmt.id == self.sys.id {
            let old_lang = fmt.language.as_deref().unwrap_or("unk");
            let new_lang = self.sys.language.as_deref().unwrap_or("");
            self.last_debug_message = Some(format!(
                "turning language {old_lang} of ID {} to {new_lang}",
                self.sys.id
            ));
            let mut modified = fmt.clone();
            modified.language = self.sys.language.clone();
            self.next.add(&modified, es_id)
        } else {
            self.next.add(fmt, es_id)
        }
    }

    /// Removes an elementary stream (`Del`).
    pub fn del(&mut self, id: SoutStreamId) {
        self.next.del(id);
    }

    /// Sends a media block/frame to a downstream elementary stream (`Send`).
    pub fn send(&mut self, id: SoutStreamId, buffer: VlcFrame) -> VlcResult<()> {
        self.next.send(id, buffer)
    }

    /// Forwards a Program Clock Reference tick (`SetPCR`).
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        self.next.set_pcr(pcr);
    }

    /// Closes the filter (`Close`), releasing `sys` and returning the downstream target.
    pub fn close(self) -> N {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockSoutNext {
        added: Vec<(EsFormat, Option<String>)>,
        deleted: Vec<SoutStreamId>,
        sent: Vec<(SoutStreamId, VlcFrame)>,
        pcrs: Vec<VlcTick>,
        next_handle: SoutStreamId,
    }

    impl SoutStreamNext for MockSoutNext {
        fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<SoutStreamId> {
            self.next_handle += 1;
            self.added.push((fmt.clone(), es_id.map(str::to_owned)));
            Ok(self.next_handle)
        }

        fn del(&mut self, id: SoutStreamId) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: SoutStreamId, buffer: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, buffer));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
    }

    #[test]
    fn test_open_id_defaults_and_chain_parsing() {
        let default_stream = SetIdStream::open_id(MockSoutNext::default(), &SoutConfig::new())
            .expect("open_id should succeed with defaults");
        assert_eq!(default_stream.mode(), SetIdMode::SetId);
        assert_eq!(default_stream.sys().id, 0);
        assert_eq!(default_stream.sys().new_id, 0);
        assert_eq!(default_stream.sys().language, None);

        let cfg = SoutConfig::from_chain("id=101, new-id=202").expect("valid chain");
        let stream = SetIdStream::open_id(MockSoutNext::default(), &cfg).expect("open_id");
        assert_eq!(stream.sys().id, 101);
        assert_eq!(stream.sys().new_id, 202);
        assert_eq!(stream.sys().language, None);
    }

    #[test]
    fn test_add_id_rewrites_matching_es_and_leaves_others_untouched() {
        let cfg = SoutConfig::from_chain("id=10,new-id=42").expect("valid chain");
        let mut stream = SetIdStream::open_id(MockSoutNext::default(), &cfg).expect("open_id");

        let matching = EsFormat::with_language(10, Some("eng"));
        let non_matching = EsFormat::with_language(11, Some("fra"));

        let h1 = stream.add(&matching, Some("es-10")).expect("add matching");
        assert_eq!(stream.last_debug_message(), Some("turning ID 10 to 42"));
        assert_eq!(h1, 1);

        let h2 = stream
            .add(&non_matching, Some("es-11"))
            .expect("add non-matching");
        assert_eq!(h2, 2);

        let next = stream.close();
        assert_eq!(next.added.len(), 2);
        assert_eq!(next.added[0].0.id, 42);
        assert_eq!(next.added[0].0.language.as_deref(), Some("eng"));
        assert_eq!(next.added[0].1.as_deref(), Some("es-10"));
        assert_eq!(next.added[1].0.id, 11);
        assert_eq!(next.added[1].0.language.as_deref(), Some("fra"));
    }

    #[test]
    fn test_open_lang_defaults_and_add_lang_rewrites_language() {
        let default_lang = SetIdStream::open_lang(MockSoutNext::default(), &SoutConfig::new())
            .expect("open_lang defaults");
        assert_eq!(default_lang.mode(), SetIdMode::SetLang);
        assert_eq!(default_lang.sys().id, 0);
        assert_eq!(default_lang.sys().new_id, -1);
        assert_eq!(default_lang.sys().language.as_deref(), Some("eng"));

        let cfg = SoutConfig::from_chain("id=5,lang=\"jpn\"").expect("valid chain");
        let mut stream = SetIdStream::open_lang(MockSoutNext::default(), &cfg).expect("open_lang");

        let unk_fmt = EsFormat::new(5);
        let other_fmt = EsFormat::with_language(6, Some("deu"));

        stream.add(&unk_fmt, None).expect("add unk");
        assert_eq!(
            stream.last_debug_message(),
            Some("turning language unk of ID 5 to jpn")
        );

        stream.add(&other_fmt, None).expect("add other");
        let next = stream.close();
        assert_eq!(next.added[0].0.id, 5);
        assert_eq!(next.added[0].0.language.as_deref(), Some("jpn"));
        assert_eq!(next.added[1].0.id, 6);
        assert_eq!(next.added[1].0.language.as_deref(), Some("deu"));
    }

    #[test]
    fn test_del_send_and_set_pcr_forward_to_downstream() {
        let mut cfg = SoutConfig::new();
        cfg.set("sout-setid-id", VlcValue::Int(1));
        cfg.set("sout-setid-new-id", VlcValue::Int(2));
        let mut stream = SetIdStream::open_id(MockSoutNext::default(), &cfg).expect("open_id");

        let handle = stream.add(&EsFormat::new(1), None).expect("add");
        let mut frame = VlcFrame::new(vec![0x47, 0x00, 0x01]);
        frame.pts = vlc_tick_from_ms(250);
        stream.send(handle, frame.clone()).expect("send");
        stream.set_pcr(VLC_TICK_0 + vlc_tick_from_sec(1));
        stream.del(handle);

        let next = stream.close();
        assert_eq!(next.sent, vec![(handle, frame)]);
        assert_eq!(next.pcrs, vec![VLC_TICK_0 + CLOCK_FREQ]);
        assert_eq!(next.deleted, vec![handle]);
    }
}
