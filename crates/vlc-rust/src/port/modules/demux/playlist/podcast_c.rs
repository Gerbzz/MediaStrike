//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/podcast.c`.
//!
//! Provenance: Ported from `modules/demux/playlist/podcast.c` in `videolan/vlc`
//! (Copyright (C) 2005-2026 VLC authors and VideoLAN; Author: Antoine Cellerier).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::collections::HashMap;

use crate::prelude::*;

/// Number of bytes peeked by [`import_podcast`] when probing generic XML streams.
pub const PODCAST_PROBE_PEEK_SIZE: usize = 2048;

/// Unset duration sentinel matching VLC's `INPUT_DURATION_UNSET`.
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Info category name used for podcast metadata entries.
pub const PODCAST_INFO_CATEGORY: &str = "Podcast Info";

pub const MIME_TEXT_XML: &str = "text/xml";
pub const MIME_APPLICATION_XML: &str = "application/xml";
pub const MIME_APPLICATION_RSS_XML: &str = "application/rss+xml";

pub const META_URL: &str = "URL";
pub const META_COPYRIGHT: &str = "Copyright";
pub const META_LANGUAGE: &str = "Language";
pub const META_ARTIST: &str = "Artist";
pub const META_DATE: &str = "Date";
pub const META_DESCRIPTION: &str = "Description";
pub const META_SEASON: &str = "Season";
pub const META_EPISODE: &str = "Episode";

/// Parsed media/channel item mirroring VLC's `input_item_t` fields populated by `podcast.c`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PodcastInputItem {
    pub mrl: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub art_url: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
    pub info: HashMap<String, HashMap<String, String>>,
}

impl PodcastInputItem {
    pub fn new(mrl: impl Into<String>, name: Option<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name,
            description: None,
            art_url: None,
            duration: INPUT_DURATION_UNSET,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            info: HashMap::new(),
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = Some(name.into());
    }

    pub fn set_description(&mut self, desc: impl Into<String>) {
        self.description = Some(desc.into());
    }

    pub fn set_art_url(&mut self, url: impl Into<String>) {
        self.art_url = Some(url.into());
    }

    pub fn set_meta(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.meta.set(key, val);
    }

    pub fn set_meta_extra(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.extra_meta.insert(key.into(), val.into());
    }

    pub fn add_info(
        &mut self,
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.info
            .entry(category.into())
            .or_default()
            .insert(name.into(), value.into());
    }

    pub fn get_info(&self, category: &str, name: &str) -> Option<&str> {
        self.info
            .get(category)
            .and_then(|cat| cat.get(name))
            .map(String::as_str)
    }
}

/// Result of parsing a podcast RSS feed (`ReadDir` output).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PodcastFeed {
    /// Channel-level metadata item (`p_current_input` in VLC).
    pub channel: PodcastInputItem,
    /// Parsed podcast episodes/items (`p_subitems` in VLC).
    pub items: Vec<PodcastInputItem>,
    /// Non-fatal warnings emitted while parsing.
    pub warnings: Vec<String>,
}

/// Probes whether the stream is a podcast RSS feed (port of `Import_podcast`).
///
/// Matches `"text/xml"`, `"application/xml"`, or `force == true` by peeking up to
/// [`PODCAST_PROBE_PEEK_SIZE`] bytes and verifying that the root XML element is
/// `<rss>`. Directly accepts `"application/rss+xml"` without probing XML.
pub fn import_podcast(mime_type: Option<&str>, force: bool, peek_data: &[u8]) -> VlcResult<()> {
    let needs_xml_probe = matches!(
        mime_type,
        Some(MIME_TEXT_XML) | Some(MIME_APPLICATION_XML)
    ) || force;

    if needs_xml_probe {
        let peek_len = peek_data.len().min(PODCAST_PROBE_PEEK_SIZE);
        if peek_len == 0 {
            return Err(VlcError::Generic("empty stream during podcast probe".into()));
        }
        let text = String::from_utf8_lossy(&peek_data[..peek_len]);
        let mut reader = XmlReader::new(&text);
        match next_non_whitespace_node(&mut reader) {
            Ok(Some(XmlNode::StartElem { name, .. })) if name == "rss" => {}
            _ => {
                return Err(VlcError::Generic(
                    "XML root node is not <rss>".into(),
                ));
            }
        }
    } else if mime_type != Some(MIME_APPLICATION_RSS_XML) {
        return Err(VlcError::Generic(
            "unsupported MIME type for podcast demuxer".into(),
        ));
    }

    Ok(())
}

/// Parses an RSS podcast document from raw bytes (port of `ReadDir`).
pub fn read_dir(data: &[u8]) -> VlcResult<PodcastFeed> {
    let text = String::from_utf8_lossy(data);
    read_dir_str(&text)
}

/// Parses an RSS podcast document from UTF-8 XML text (port of `ReadDir`).
pub fn read_dir_str(xml: &str) -> VlcResult<PodcastFeed> {
    let mut reader = XmlReader::new(xml);

    // Check root node
    match next_non_whitespace_node(&mut reader) {
        Ok(Some(XmlNode::StartElem { name, .. })) => {
            if name != "rss" {
                return Err(VlcError::Generic(format!("invalid root node <{name}>")));
            }
        }
        Ok(_) => {
            return Err(VlcError::Generic("invalid file (no root node)".into()));
        }
        Err(err) => {
            return Err(VlcError::Generic(format!("invalid file (no root node): {err}")));
        }
    }

    let mut feed = PodcastFeed::default();
    let mut b_item = false;
    let mut b_image = false;
    let mut b_enclosure = false;

    let mut elname: Option<String> = None;
    let mut item_mrl: Option<String> = None;
    let mut item_link: Option<String> = None;
    let mut item_size: Option<String> = None;
    let mut item_type: Option<String> = None;
    let mut item_name: Option<String> = None;
    let mut item_date: Option<String> = None;
    let mut item_author: Option<String> = None;
    let mut item_category: Option<String> = None;
    let mut item_duration: Option<String> = None;
    let mut item_keywords: Option<String> = None;
    let mut item_subtitle: Option<String> = None;
    let mut item_summary: Option<String> = None;
    let mut item_content: Option<String> = None;
    let mut item_season: Option<String> = None;
    let mut item_episode: Option<String> = None;
    let mut item_art_url: Option<String> = None;
    let mut art_url: Option<String> = None;

    loop {
        let node = match reader.next_node() {
            Ok(Some(node)) => node,
            Ok(None) => break,
            Err(err) => {
                feed.warnings
                    .push(format!("error while parsing data: {err}"));
                break;
            }
        };

        match node {
            XmlNode::StartElem { name, attrs } => {
                elname = Some(name.clone());

                if name == "item" {
                    b_item = true;
                } else if name == "image" {
                    b_image = true;
                }

                for (attr, value) in attrs {
                    if name == "enclosure" {
                        match attr.as_str() {
                            "url" => item_mrl = Some(value),
                            "length" => item_size = Some(value),
                            "type" => item_type = Some(value),
                            _ => {}
                        }
                    } else if name == "itunes:image" && attr == "href" && !value.is_empty() {
                        let decoded = vlc_xml_decode(&value);
                        if b_item {
                            item_art_url = Some(decoded);
                        } else {
                            art_url = Some(decoded);
                        }
                    }
                }
            }

            XmlNode::Text(text) => {
                let Some(ref active_el) = elname else {
                    continue;
                };

                if b_item {
                    match active_el.as_str() {
                        "title" => item_name = Some(text),
                        "link" => item_link = Some(text),
                        "itunes:author" | "author" => item_author = Some(text),
                        "itunes:summary" | "description" => item_summary = Some(text),
                        "content:encoded" => item_content = Some(text),
                        "pubDate" => item_date = Some(text),
                        "itunes:category" => item_category = Some(text),
                        "itunes:duration" => item_duration = Some(text),
                        "itunes:keywords" => item_keywords = Some(text),
                        "itunes:subtitle" => item_subtitle = Some(text),
                        "itunes:season" => item_season = Some(text),
                        "itunes:episode" => item_episode = Some(text),
                        _ => {}
                    }
                } else if !b_image {
                    match active_el.as_str() {
                        "title" => feed.channel.set_name(text),
                        "link" => {
                            feed.channel.add_info(PODCAST_INFO_CATEGORY, "Podcast Link", &text);
                            feed.channel.set_meta(META_URL, text);
                        }
                        "copyright" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Copyright", &text);
                            feed.channel.set_meta(META_COPYRIGHT, text);
                        }
                        "language" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Language", &text);
                            feed.channel.set_meta(META_LANGUAGE, text);
                        }
                        "itunes:author" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Author", &text);
                            feed.channel.set_meta(META_ARTIST, text);
                        }
                        "itunes:category" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Category", text);
                        }
                        "itunes:keywords" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Keywords", text);
                        }
                        "itunes:subtitle" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Subtitle", text);
                        }
                        "itunes:summary" | "description" => {
                            feed.channel
                                .add_info(PODCAST_INFO_CATEGORY, "Podcast Summary", &text);
                            feed.channel.set_description(text);
                        }
                        _ => {}
                    }
                } else if active_el == "url" && !text.is_empty() && art_url.is_none() {
                    art_url = Some(vlc_xml_decode(&text));
                }
            }

            XmlNode::EndElem(name) => {
                elname = None;

                if name == "item" {
                    if let Some(mrl) = item_mrl.take() {
                        let decoded_mrl = vlc_xml_decode(&mrl);
                        if !b_enclosure {
                            // The links added so far are only web pages
                            feed.items.clear();
                            b_enclosure = true;
                        }
                        item_mrl = Some(decoded_mrl);
                    } else if !b_enclosure {
                        if let Some(link) = item_link.as_deref() {
                            // Without any enclosure, the links are the media
                            item_mrl = trim_link(link);
                        }
                    }
                    item_link = None;

                    let Some(mrl) = item_mrl.take() else {
                        if let Some(skipped_name) = item_name.take() {
                            feed.warnings
                                .push(format!("invalid XML item, skipping {skipped_name}"));
                        } else {
                            feed.warnings.push("invalid XML item, skipped".into());
                        }
                        item_size = None;
                        item_type = None;
                        item_date = None;
                        item_author = None;
                        item_category = None;
                        item_duration = None;
                        item_keywords = None;
                        item_subtitle = None;
                        item_summary = None;
                        item_content = None;
                        item_season = None;
                        item_episode = None;
                        item_art_url = None;
                        b_item = false;
                        continue;
                    };

                    let decoded_name = item_name.take().map(|n| vlc_xml_decode(&n));
                    let mut p_input = PodcastInputItem::new(mrl, decoded_name);

                    if let Some(ref dur) = item_duration {
                        p_input.duration = str_time_to_mtime(dur);
                    }

                    if let Some(v) = item_date.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Publication Date", &v);
                        p_input.set_meta(META_DATE, v);
                    }
                    if let Some(v) = item_author.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Author", &v);
                        p_input.set_meta(META_ARTIST, v);
                    }
                    if let Some(v) = item_category.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Subcategory", v);
                    }
                    if let Some(v) = item_duration.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Duration", v);
                    }
                    if let Some(v) = item_keywords.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Keywords", v);
                    }
                    if let Some(v) = item_subtitle.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Subtitle", v);
                    }
                    if let Some(v) = item_summary.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Summary", &v);
                        p_input.set_meta(META_DESCRIPTION, v);
                    }
                    if let Some(v) = item_season.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Season", &v);
                        p_input.set_meta(META_SEASON, v);
                    }
                    if let Some(v) = item_episode.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Episode", &v);
                        p_input.set_meta(META_EPISODE, v);
                    }
                    if let Some(v) = item_type.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Podcast Type", v);
                    }

                    if let Some(v) = item_content.take() {
                        p_input.add_info(PODCAST_INFO_CATEGORY, "Show Notes", &v);
                        p_input.set_meta_extra("content:encoded", v);
                    }

                    if let Some(art) = item_art_url.take() {
                        p_input.set_art_url(art);
                    } else if let Some(ref channel_art) = art_url {
                        p_input.set_art_url(channel_art.clone());
                    }

                    if let Some(size) = item_size.take() {
                        p_input.add_info(
                            PODCAST_INFO_CATEGORY,
                            "Podcast Size",
                            format!("{size} bytes"),
                        );
                    }

                    feed.items.push(p_input);
                    b_item = false;
                } else if name == "image" {
                    b_image = false;
                }
            }
        }
    }

    if let Some(channel_art) = art_url {
        feed.channel.set_art_url(channel_art);
    }

    Ok(feed)
}

/// Converts `"HH:MM:SS"`, `"MM:SS"`, or `"SS"` duration strings into [`VlcTick`]
/// (port of `strTimeToMTime`).
pub fn str_time_to_mtime(s: &str) -> VlcTick {
    let mut rest = s.trim_start();
    let Some((h, after_h)) = parse_leading_uint(rest) else {
        return INPUT_DURATION_UNSET;
    };
    rest = after_h;

    let Some(after_colon1) = rest.strip_prefix(':') else {
        return vlc_tick_from_sec(h);
    };
    let Some((m, after_m)) = parse_leading_uint(after_colon1) else {
        return vlc_tick_from_sec(h);
    };
    rest = after_m;

    let Some(after_colon2) = rest.strip_prefix(':') else {
        let total = h.saturating_mul(60).saturating_add(m);
        return vlc_tick_from_sec(total);
    };
    let Some((sec, _)) = parse_leading_uint(after_colon2) else {
        let total = h.saturating_mul(60).saturating_add(m);
        return vlc_tick_from_sec(total);
    };

    let total = h
        .saturating_mul(60)
        .saturating_add(m)
        .saturating_mul(60)
        .saturating_add(sec);
    vlc_tick_from_sec(total)
}

fn parse_leading_uint(s: &str) -> Option<(i64, &str)> {
    let bytes = s.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == 0 {
        return None;
    }
    let val = s[..idx].parse::<u64>().ok()?;
    let clamped = i64::try_from(val).unwrap_or(i64::MAX);
    Some((clamped, &s[idx..]))
}

/// Trims surrounding `" \t\r\n"` whitespace from a link, returning `None` if empty
/// (port of `TrimLink`).
pub fn trim_link(s: &str) -> Option<String> {
    const BLANKS: [char; 4] = [' ', '\t', '\r', '\n'];
    let trimmed = s.trim_matches(BLANKS.as_slice());
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Decodes standard XML character entities and numeric references
/// (port of `vlc_xml_decode`).
pub fn vlc_xml_decode(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];

        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            if let Some(decoded) = decode_xml_entity(entity) {
                out.push(decoded);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }

        out.push('&');
        rest = after_amp;
    }

    out.push_str(rest);
    out
}

fn decode_xml_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

fn next_non_whitespace_node(reader: &mut XmlReader<'_>) -> Result<Option<XmlNode>, &'static str> {
    loop {
        match reader.next_node()? {
            Some(XmlNode::Text(t)) if t.trim().is_empty() => continue,
            other => return Ok(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XmlNode {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    EndElem(String),
    Text(String),
}

struct XmlReader<'a> {
    input: &'a str,
    pos: usize,
    pending_end_elem: Option<String>,
}

impl<'a> XmlReader<'a> {
    fn new(input: &'a str) -> Self {
        let pos = if input.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            input,
            pos,
            pending_end_elem: None,
        }
    }

    fn next_node(&mut self) -> Result<Option<XmlNode>, &'static str> {
        if let Some(end_name) = self.pending_end_elem.take() {
            return Ok(Some(XmlNode::EndElem(end_name)));
        }

        while self.pos < self.input.len() {
            let rest = &self.input[self.pos..];

            if rest.starts_with("<!--") {
                let Some(end) = rest[4..].find("-->") else {
                    self.pos = self.input.len();
                    return Err("unterminated XML comment");
                };
                self.pos += 4 + end + 3;
                continue;
            }

            if rest.starts_with("<?") {
                let Some(end) = rest[2..].find("?>") else {
                    self.pos = self.input.len();
                    return Err("unterminated XML processing instruction");
                };
                self.pos += 2 + end + 2;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                let text = self.read_text_and_cdata()?;
                return Ok(Some(XmlNode::Text(text)));
            }

            if rest.starts_with("<!") {
                self.skip_declaration()?;
                continue;
            }

            if rest.starts_with("</") {
                let name = self.read_end_elem()?;
                return Ok(Some(XmlNode::EndElem(name)));
            }

            if rest.starts_with('<') {
                let (name, attrs, self_closing) = self.read_start_elem()?;
                if self_closing {
                    self.pending_end_elem = Some(name.clone());
                }
                return Ok(Some(XmlNode::StartElem { name, attrs }));
            }

            let text = self.read_text_and_cdata()?;
            return Ok(Some(XmlNode::Text(text)));
        }

        Ok(None)
    }

    fn skip_declaration(&mut self) -> Result<(), &'static str> {
        let rest = &self.input[self.pos..];
        let bytes = rest.as_bytes();
        let mut i = 2;
        let mut quote: Option<u8> = None;
        let mut bracket_depth = 0usize;

        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
            } else {
                match b {
                    b'"' | b'\'' => quote = Some(b),
                    b'[' => bracket_depth += 1,
                    b']' => bracket_depth = bracket_depth.saturating_sub(1),
                    b'>' if bracket_depth == 0 => {
                        self.pos += i + 1;
                        return Ok(());
                    }
                    _ => {}
                }
            }
            i += 1;
        }

        self.pos = self.input.len();
        Err("unterminated XML declaration")
    }

    fn read_text_and_cdata(&mut self) -> Result<String, &'static str> {
        let mut text = String::new();
        while self.pos < self.input.len() {
            let rest = &self.input[self.pos..];
            if rest.starts_with("<![CDATA[") {
                let Some(end) = rest[9..].find("]]>") else {
                    self.pos = self.input.len();
                    return Err("unterminated CDATA section");
                };
                text.push_str(&rest[9..9 + end]);
                self.pos += 9 + end + 3;
            } else if rest.starts_with("<!--") {
                let Some(end) = rest[4..].find("-->") else {
                    self.pos = self.input.len();
                    return Err("unterminated XML comment");
                };
                self.pos += 4 + end + 3;
            } else if rest.starts_with('<') {
                break;
            } else if let Some(lt_idx) = rest.find('<') {
                text.push_str(&rest[..lt_idx]);
                self.pos += lt_idx;
            } else {
                text.push_str(rest);
                self.pos = self.input.len();
            }
        }
        Ok(text)
    }

    fn read_end_elem(&mut self) -> Result<String, &'static str> {
        let rest = &self.input[self.pos + 2..];
        let Some(gt_idx) = rest.find('>') else {
            self.pos = self.input.len();
            return Err("unterminated XML end tag");
        };
        let name = rest[..gt_idx].trim();
        if name.is_empty() {
            self.pos = self.input.len();
            return Err("empty XML end tag name");
        }
        self.pos += 2 + gt_idx + 1;
        Ok(name.to_owned())
    }

    fn read_start_elem(&mut self) -> Result<(String, Vec<(String, String)>, bool), &'static str> {
        // Advance past '<'
        self.pos += 1;
        let name = self.read_name();
        if name.is_empty() {
            return Err("empty XML element name");
        }
        let name = name.to_owned();
        let mut attrs = Vec::new();
        let mut self_closing = false;

        loop {
            self.skip_ascii_whitespace();
            let rest = &self.input[self.pos..];
            if rest.is_empty() {
                return Err("unterminated XML start tag");
            }
            if rest.starts_with("/>") {
                self.pos += 2;
                self_closing = true;
                break;
            }
            if rest.starts_with('>') {
                self.pos += 1;
                break;
            }

            let attr_name = self.read_name();
            if attr_name.is_empty() {
                return Err("invalid XML attribute name");
            }
            let attr_name = attr_name.to_owned();
            self.skip_ascii_whitespace();

            let attr_val = if self.input[self.pos..].starts_with('=') {
                self.pos += 1;
                self.skip_ascii_whitespace();
                self.read_attr_value()?
            } else {
                String::new()
            };

            attrs.push((attr_name, attr_val));
        }

        Ok((name, attrs, self_closing))
    }

    fn skip_ascii_whitespace(&mut self) {
        let rest = &self.input[self.pos..];
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        self.pos += rest.len() - trimmed.len();
    }

    fn read_name(&mut self) -> &str {
        let start = self.pos;
        let rest = &self.input[start..];
        let end_rel = rest
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '/' | '>' | '<'))
            .unwrap_or(rest.len());
        self.pos = start + end_rel;
        &self.input[start..self.pos]
    }

    fn read_attr_value(&mut self) -> Result<String, &'static str> {
        let rest = &self.input[self.pos..];
        let Some(first) = rest.chars().next() else {
            return Err("missing XML attribute value");
        };

        if first == '"' || first == '\'' {
            let after_open = &rest[1..];
            let Some(close_idx) = after_open.find(first) else {
                self.pos = self.input.len();
                return Err("unterminated XML attribute value");
            };
            let val = &after_open[..close_idx];
            self.pos += 1 + close_idx + 1;
            Ok(val.to_owned())
        } else {
            let end_rel = rest
                .find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
                .unwrap_or(rest.len());
            let val = &rest[..end_rel];
            self.pos += end_rel;
            Ok(val.to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_mime_matching() {
        let rss = br#"
<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>P</title></channel></rss>"#;
        assert!(import_podcast(Some(MIME_TEXT_XML), false, rss).is_ok());
        assert!(import_podcast(Some(MIME_APPLICATION_XML), false, rss).is_ok());
        assert!(import_podcast(Some(MIME_APPLICATION_RSS_XML), false, b"").is_ok());
        assert!(import_podcast(None, true, rss).is_ok());

        let html = b"<html><body>not rss</body></html>";
        assert!(import_podcast(Some(MIME_TEXT_XML), false, html).is_err());
        assert!(import_podcast(Some("text/plain"), false, rss).is_err());
        assert!(import_podcast(Some(MIME_TEXT_XML), false, b"").is_err());
    }

    #[test]
    fn duration_and_link_helpers() {
        assert_eq!(str_time_to_mtime("1:02:03"), vlc_tick_from_sec(3723));
        assert_eq!(str_time_to_mtime("05:30"), vlc_tick_from_sec(330));
        assert_eq!(str_time_to_mtime("45"), vlc_tick_from_sec(45));
        assert_eq!(str_time_to_mtime("  12:00 "), vlc_tick_from_sec(720));
        assert_eq!(str_time_to_mtime("unknown"), INPUT_DURATION_UNSET);

        assert_eq!(
            trim_link(" \n\t https://example.org/ep1.mp3 \r\n "),
            Some("https://example.org/ep1.mp3".to_string())
        );
        assert_eq!(trim_link(" \t\r\n "), None);

        assert_eq!(
            vlc_xml_decode("Rock &amp; Roll &lt;1&#x21;&gt; &#34;hi&#34; &apos;ok&apos;"),
            "Rock & Roll <1!> \"hi\" 'ok'"
        );
    }

    #[test]
    fn parse_full_podcast_feed_with_enclosures_and_metadata() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:content="http://purl.org/rss/1.0/modules/content/">
  <channel>
    <title>Tech Podcast</title>
    <link>https://example.org</link>
    <copyright>CC-BY</copyright>
    <language>en-us</language>
    <itunes:author>Jane Doe</itunes:author>
    <itunes:summary>Weekly engineering show</itunes:summary>
    <image><url>https://example.org/fallback.png</url></image>
    <itunes:image href="https://example.org/cover.png?a=1&amp;b=2"/>
    <item>
      <title>Web Page Only</title>
      <link> https://example.org/post1 </link>
    </item>
    <item>
      <title>Ep 1: Rust &amp; VLC</title>
      <link>https://example.org/ep1-page</link>
      <enclosure url="https://example.org/ep1.mp3?t=1&amp;u=2" length="123456" type="audio/mpeg"/>
      <pubDate>Mon, 01 Jan 2026 00:00:00 GMT</pubDate>
      <itunes:author>Alice</itunes:author>
      <itunes:duration>1:02:03</itunes:duration>
      <itunes:season>2</itunes:season>
      <itunes:episode>7</itunes:episode>
      <content:encoded><![CDATA[<p>Show notes here</p>]]></content:encoded>
    </item>
    <item>
      <title>Missing MRL Item</title>
    </item>
  </channel>
</rss>"#;

        let feed = read_dir_str(xml).expect("valid rss feed");

        assert_eq!(feed.channel.name.as_deref(), Some("Tech Podcast"));
        assert_eq!(
            feed.channel.description.as_deref(),
            Some("Weekly engineering show")
        );
        assert_eq!(
            feed.channel.art_url.as_deref(),
            Some("https://example.org/cover.png?a=1&b=2")
        );
        assert_eq!(feed.channel.meta.get(META_URL), Some("https://example.org"));
        assert_eq!(feed.channel.meta.get(META_COPYRIGHT), Some("CC-BY"));
        assert_eq!(feed.channel.meta.get(META_LANGUAGE), Some("en-us"));
        assert_eq!(feed.channel.meta.get(META_ARTIST), Some("Jane Doe"));

        // First enclosure clears earlier link-only items, and missing-MRL item is skipped.
        assert_eq!(feed.items.len(), 1);
        assert_eq!(feed.warnings.len(), 1);

        let ep = &feed.items[0];
        assert_eq!(ep.mrl, "https://example.org/ep1.mp3?t=1&u=2");
        assert_eq!(ep.name.as_deref(), Some("Ep 1: Rust & VLC"));
        assert_eq!(ep.duration, vlc_tick_from_sec(3723));
        assert_eq!(
            ep.art_url.as_deref(),
            Some("https://example.org/cover.png?a=1&b=2")
        );
        assert_eq!(ep.meta.get(META_ARTIST), Some("Alice"));
        assert_eq!(ep.meta.get(META_SEASON), Some("2"));
        assert_eq!(ep.meta.get(META_EPISODE), Some("7"));
        assert_eq!(
            ep.extra_meta.get("content:encoded").map(String::as_str),
            Some("<p>Show notes here</p>")
        );
        assert_eq!(
            ep.get_info(PODCAST_INFO_CATEGORY, "Podcast Size"),
            Some("123456 bytes")
        );
        assert_eq!(
            ep.get_info(PODCAST_INFO_CATEGORY, "Podcast Type"),
            Some("audio/mpeg")
        );
    }

    #[test]
    fn fallback_links_and_image_url_when_no_enclosure() {
        let xml = r#"<rss version="2.0">
  <channel>
    <image><url>https://example.org/img.jpg?x=1&amp;y=2</url></image>
    <item>
      <title>Link Item</title>
      <link>
        https://example.org/audio.ogg
      </link>
      <itunes:image href="https://example.org/ep_img.jpg?k=1&amp;m=2"/>
    </item>
  </channel>
</rss>"#;

        let feed = read_dir_str(xml).expect("valid rss feed");
        assert_eq!(
            feed.channel.art_url.as_deref(),
            Some("https://example.org/img.jpg?x=1&y=2")
        );
        assert_eq!(feed.items.len(), 1);
        assert_eq!(feed.items[0].mrl, "https://example.org/audio.ogg");
        assert_eq!(
            feed.items[0].art_url.as_deref(),
            Some("https://example.org/ep_img.jpg?k=1&m=2")
        );
    }
}
