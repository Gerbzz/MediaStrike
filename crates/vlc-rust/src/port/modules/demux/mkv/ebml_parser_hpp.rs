//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/Ebml_parser.hpp`
//! (and its matching state-machine contract from `Ebml_parser.cpp`).
//!
//! Copyright (C) 2003-2004 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar <fenrir@via.ecp.fr>,
//!                   Steve Lhomme <steve.lhomme@free.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// Maximum EBML element nesting depth tracked by [`EbmlParser`],
/// matching `EbmlParser::M_EL_MAXSIZE` in `Ebml_parser.hpp`.
pub const M_EL_MAXSIZE: usize = 10;

/// Sentinel context ID matching `EbmlNoGlobal_Context`.
pub const EBML_CONTEXT_NO_GLOBAL: u32 = 0;

/// Segment-level context ID matching `Context_KaxSegmentVLC`.
pub const EBML_CONTEXT_SEGMENT: u32 = 1;

/// Lightweight demuxer context mirroring the fields/logging facilities
/// accessed through `demux_t *p_demux` in `EbmlParser`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxContext {
    /// Mirrors `var_InheritBool( p_demux, "mkv-use-dummy" )`.
    pub mkv_use_dummy: bool,
    /// Diagnostic warnings emitted via `msg_Warn`.
    pub warnings: Vec<String>,
    /// Diagnostic errors emitted via `msg_Err`.
    pub errors: Vec<String>,
    /// Diagnostic debug messages emitted via `msg_Dbg`.
    pub debug_logs: Vec<String>,
}

impl DemuxContext {
    /// Creates a new [`DemuxContext`] with the given `"mkv-use-dummy"` setting.
    pub fn new(mkv_use_dummy: bool) -> Self {
        Self {
            mkv_use_dummy,
            warnings: Vec::new(),
            errors: Vec::new(),
            debug_logs: Vec::new(),
        }
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }
}

/// Safe pure-Rust representation of an `EbmlElement` node tracked on the
/// parser stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EbmlElement {
    /// EBML element ID (e.g. `0x18538067` for Segment).
    pub id: u32,
    /// Human-readable element name (used in diagnostics via `EBML_NAME`).
    pub name: String,
    /// Byte offset where the element header begins (`GetElementPosition()`).
    pub element_position: u64,
    /// Byte offset where the element payload begins (`GetDataStart()`).
    pub data_start: u64,
    /// Payload size in bytes (`GetSize()`).
    pub size: u64,
    /// Whether the element has a finite/known size (`IsFiniteSize()`).
    pub finite_size: bool,
    /// Whether the element is an unknown/dummy EBML element (`IsDummy()`).
    pub dummy: bool,
    /// Semantic context identifier associated with this element.
    pub context_id: u32,
}

impl EbmlElement {
    /// Creates a finite-sized EBML element.
    pub fn new(
        id: u32,
        name: impl Into<String>,
        element_position: u64,
        data_start: u64,
        size: u64,
        context_id: u32,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            element_position,
            data_start,
            size,
            finite_size: true,
            dummy: false,
            context_id,
        }
    }

    /// Creates an unknown/infinite-sized EBML element (`!IsFiniteSize()`).
    pub fn infinite(
        id: u32,
        name: impl Into<String>,
        element_position: u64,
        data_start: u64,
        context_id: u32,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            element_position,
            data_start,
            size: u64::MAX,
            finite_size: false,
            dummy: false,
            context_id,
        }
    }

    /// Creates a dummy/unknown EBML element (`IsDummy() == true`).
    pub fn dummy(
        id: u32,
        element_position: u64,
        data_start: u64,
        size: u64,
        finite_size: bool,
    ) -> Self {
        Self {
            id,
            name: String::from("EbmlDummy"),
            element_position,
            data_start,
            size,
            finite_size,
            dummy: true,
            context_id: EBML_CONTEXT_NO_GLOBAL,
        }
    }

    /// Byte offset where the element header begins (`GetElementPosition()`).
    pub fn element_position(&self) -> u64 {
        self.element_position
    }

    /// Byte offset where the element payload begins (`GetDataStart()`).
    pub fn data_start(&self) -> u64 {
        self.data_start
    }

    /// Payload size in bytes (`GetSize()`).
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Exclusive byte offset of the end of this element (`GetEndPosition()`).
    pub fn end_position(&self) -> u64 {
        if self.finite_size {
            self.data_start.saturating_add(self.size)
        } else {
            u64::MAX
        }
    }

    /// Returns `true` if the element has a finite known size (`IsFiniteSize()`).
    pub fn is_finite_size(&self) -> bool {
        self.finite_size
    }

    /// Returns `true` if the element is a dummy/unknown element (`IsDummy()`).
    pub fn is_dummy(&self) -> bool {
        self.dummy
    }

    /// Returns the semantic context identifier for this element.
    pub fn context_id(&self) -> u32 {
        self.context_id
    }

    /// Returns the human-readable element name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Abstract stream I/O interface mirroring `matroska_iostream_c` / `EbmlStream`
/// operations required by [`EbmlParser`].
pub trait EbmlStreamIo {
    /// Seeks the underlying I/O stream to `pos` (`m_es->I_O().setFilePointer(pos)`).
    fn set_file_pointer(&mut self, pos: u64) -> VlcResult<()>;

    /// Advances the stream past the remaining payload of `element` (`SkipData`).
    fn skip_data(&mut self, element: &EbmlElement) -> VlcResult<()>;

    /// Scans for the next EBML element within `context_id`, bounded by `max_read`.
    ///
    /// Returns `Some((element, upper_level_count))` where `upper_level_count` (`i_ulev`)
    /// indicates how many parent levels were exited while locating the element,
    /// or `None` if no element could be read within bounds.
    fn find_next_element(
        &mut self,
        context_id: u32,
        max_read: u64,
        allow_dummy: bool,
        low_level: usize,
    ) -> Option<(EbmlElement, usize)>;
}

/// EBML stream parser maintaining an explicit nesting stack of up to
/// [`M_EL_MAXSIZE`] elements (`mkv::EbmlParser` in `modules/demux/mkv/Ebml_parser.hpp`).
#[derive(Debug)]
pub struct EbmlParser<S: EbmlStreamIo> {
    p_demux: DemuxContext,
    m_es: S,
    mi_level: usize,
    m_el: [Option<EbmlElement>; M_EL_MAXSIZE],
    return_previous_parent: bool,
    mi_user_level: usize,
    mb_keep: bool,
    /// Allow dummy/unknown EBML elements (`mb_dummy`).
    mb_dummy: bool,
    /// Safe storage for elements preserved via [`Self::keep`].
    retained: Vec<EbmlElement>,
}

impl<S: EbmlStreamIo> EbmlParser<S> {
    /// Maximum element stack depth (`EbmlParser::M_EL_MAXSIZE`).
    pub const M_EL_MAXSIZE: usize = M_EL_MAXSIZE;

    /// Constructs a new [`EbmlParser`] rooted at `el_start` (at stack index 0),
    /// starting active parsing at level 1.
    pub fn new(es: S, el_start: Option<EbmlElement>, p_demux: DemuxContext) -> Self {
        let mb_dummy = p_demux.mkv_use_dummy;
        let mut m_el: [Option<EbmlElement>; M_EL_MAXSIZE] = [const { None }; M_EL_MAXSIZE];
        m_el[0] = el_start;
        Self {
            p_demux,
            m_es: es,
            mi_level: 1,
            m_el,
            return_previous_parent: false,
            mi_user_level: 1,
            mb_keep: false,
            mb_dummy,
            retained: Vec::new(),
        }
    }

    /// Reconstructs the parser in place with a new stream, root element, and demux context,
    /// matching `EbmlParser::reconstruct`.
    pub fn reconstruct(&mut self, es: S, el_start: Option<EbmlElement>, p_demux: DemuxContext) {
        self.clear_active_stack();
        self.p_demux = p_demux;
        self.mb_dummy = self.p_demux.mkv_use_dummy;
        self.m_es = es;
        self.mi_level = 1;
        self.mi_user_level = 1;
        self.return_previous_parent = false;
        self.mb_keep = false;
        self.m_el = [const { None }; M_EL_MAXSIZE];
        self.m_el[0] = el_start;
    }

    /// Moves the user-visible parsing level up by one (`EbmlParser::Up`).
    pub fn up(&mut self) -> VlcResult<()> {
        if self.mi_user_level == self.mi_level && self.m_el[self.mi_level].is_some() {
            self.p_demux
                .msg_warn("MKV/Ebml Parser: Up cannot escape itself");
        }
        if self.mi_user_level == 0 {
            return Err(VlcError::InvalidArg(
                "EbmlParser::up called at user level 0".into(),
            ));
        }
        self.mi_user_level -= 1;
        Ok(())
    }

    /// Descends one level into the current EBML element (`EbmlParser::Down`).
    pub fn down(&mut self) -> VlcResult<()> {
        if self.m_el[self.mi_level].is_none() {
            return Err(VlcError::InvalidArg(
                "EbmlParser::down called with no current element".into(),
            ));
        }
        if self.mi_level + 1 >= M_EL_MAXSIZE || self.mi_user_level + 1 >= M_EL_MAXSIZE {
            return Err(VlcError::InvalidArg(
                "EbmlParser::down exceeded M_EL_MAXSIZE".into(),
            ));
        }
        self.mi_user_level += 1;
        self.mi_level += 1;
        Ok(())
    }

    /// Resets the parser back to the start of the Segment (`m_el[0]`),
    /// matching `EbmlParser::Reset`.
    pub fn reset(&mut self, p_demux: DemuxContext) -> VlcResult<()> {
        while self.mi_level > 0 {
            self.m_el[self.mi_level] = None;
            self.mi_level -= 1;
        }
        self.p_demux = p_demux;
        self.mb_dummy = self.p_demux.mkv_use_dummy;
        self.mi_user_level = 1;
        self.mi_level = 1;
        self.return_previous_parent = false;
        self.mb_keep = false;
        if let Some(root) = self.m_el[0].as_ref() {
            self.m_es.set_file_pointer(root.data_start())?;
        }
        Ok(())
    }

    /// Advances to and returns the next EBML element at the current level
    /// (`EbmlParser::Get( bool allow_overshoot )`).
    pub fn get(&mut self, allow_overshoot: bool) -> Option<&EbmlElement> {
        if self.mi_user_level != self.mi_level {
            return None;
        }

        if self.return_previous_parent {
            self.return_previous_parent = false;
            if self.mi_level > 0 {
                if let (Some(parent), Some(ret)) = (
                    self.m_el[self.mi_level - 1].as_ref(),
                    self.m_el[self.mi_level].as_ref(),
                ) {
                    if parent.is_finite_size() {
                        if ret.is_finite_size() && ret.end_position() > parent.end_position() {
                            self.p_demux.msg_err(format!(
                                "EBML element at {} extends beyond parent boundary ({} beyond {})",
                                ret.element_position(),
                                ret.end_position(),
                                parent.end_position()
                            ));
                            self.m_el[self.mi_level] = None;
                            return None;
                        }
                        if !ret.is_finite_size() {
                            self.p_demux.msg_dbg(format!(
                                "Infinite EBML element {} at {} inside finite parent",
                                ret.name(),
                                ret.element_position()
                            ));
                        }
                    }
                }
            }
            return self.m_el[self.mi_level].as_ref();
        }

        let mut n_call: usize = 0;

        loop {
            let mut i_ulev: usize = 0;
            let mut do_read = true;

            if let Some(prev_ref) = self.m_el[self.mi_level].as_ref() {
                if prev_ref.is_finite_size() {
                    let _ = self.m_es.skip_data(prev_ref);
                }
            }

            let i_max_read: u64 = if self.mi_level == 0 {
                u64::MAX
            } else {
                match self.m_el[self.mi_level - 1].as_ref() {
                    None => u64::MAX,
                    Some(parent) if !parent.is_finite_size() => u64::MAX,
                    Some(parent) if self.m_el[self.mi_level].is_none() => {
                        let mut max_read = parent.size();
                        if max_read == 0 && self.mi_level > 1 {
                            if let Some(grandparent) = self.m_el[self.mi_level - 2].as_ref() {
                                if grandparent.is_finite_size()
                                    && parent.end_position() < grandparent.end_position()
                                {
                                    max_read = grandparent.end_position() - parent.end_position();
                                }
                            }
                        }
                        max_read
                    }
                    Some(_) => {
                        let mut size_lvl = self.mi_level;
                        while size_lvl > 0 {
                            let same_end = match (
                                self.m_el[size_lvl - 1].as_ref(),
                                self.m_el[size_lvl].as_ref(),
                            ) {
                                (Some(upper), Some(curr)) => {
                                    upper.is_finite_size()
                                        && curr.is_finite_size()
                                        && upper.end_position() == curr.end_position()
                                }
                                _ => false,
                            };
                            if same_end {
                                size_lvl -= 1;
                            } else {
                                break;
                            }
                        }

                        if size_lvl == 0 && !allow_overshoot {
                            i_ulev = self.mi_level;
                            do_read = false;
                            0
                        } else if size_lvl == 0 {
                            u64::MAX
                        } else {
                            match (
                                self.m_el[size_lvl - 1].as_ref(),
                                self.m_el[size_lvl].as_ref(),
                                self.m_el[self.mi_level].as_ref(),
                            ) {
                                (Some(upper), Some(lvl_el), Some(curr))
                                    if upper.is_finite_size() && lvl_el.is_finite_size() =>
                                {
                                    let top = upper.end_position();
                                    let bom = curr.end_position();
                                    top.saturating_sub(bom)
                                }
                                _ => u64::MAX,
                            }
                        }
                    }
                }
            };

            let prev = self.m_el[self.mi_level].take();

            if do_read {
                let e_context = if self.mi_level == 0 {
                    EBML_CONTEXT_SEGMENT
                } else {
                    match self.m_el[self.mi_level - 1].as_ref() {
                        Some(parent) if parent.context_id() != EBML_CONTEXT_SEGMENT => {
                            parent.context_id()
                        }
                        _ => EBML_CONTEXT_SEGMENT,
                    }
                };

                if i_max_read == 0 {
                    self.m_el[self.mi_level] = None;
                } else if let Some((el, ulev)) = self.m_es.find_next_element(
                    e_context,
                    i_max_read,
                    self.mb_dummy || (self.mi_level > 1),
                    1,
                ) {
                    self.m_el[self.mi_level] = Some(el);
                    i_ulev = ulev;
                } else {
                    self.m_el[self.mi_level] = None;
                }

                if self.m_el[self.mi_level].is_none() && i_max_read != u64::MAX {
                    self.p_demux.msg_dbg("found nothing, go up");
                    i_ulev = 1;
                }
            }

            if i_ulev > 0 {
                self.release_prev(prev);
                while i_ulev > 0 {
                    if self.mi_level == 1 {
                        self.mi_level = 0;
                        return None;
                    }
                    self.m_el[self.mi_level - 1] = self.m_el[self.mi_level].take();
                    self.return_previous_parent = self.m_el[self.mi_level - 1].is_some();
                    self.mi_level -= 1;
                    i_ulev -= 1;
                }
                return None;
            }

            if self.m_el[self.mi_level].is_none() {
                self.p_demux
                    .msg_dbg("MKV/Ebml Parser: m_el[mi_level] == NULL");
                if let Some(ref p) = prev {
                    if p.is_finite_size() {
                        let _ = self.m_es.skip_data(p);
                    }
                }
                self.release_prev(prev);
                return None;
            }

            let is_unwanted_dummy = match self.m_el[self.mi_level].as_ref() {
                Some(cur) => cur.is_dummy() && !self.mb_dummy,
                None => false,
            };

            if is_unwanted_dummy {
                if self.mi_level == 0 {
                    self.p_demux
                        .msg_err("Got invalid lvl 0 element... Aborting");
                    self.release_prev(prev);
                    return None;
                }

                let cur_pos = self.m_el[self.mi_level]
                    .as_ref()
                    .map(|e| e.element_position())
                    .unwrap_or(0);
                let cur_end = self.m_el[self.mi_level]
                    .as_ref()
                    .map(|e| e.end_position())
                    .unwrap_or(0);
                let cur_finite = self.m_el[self.mi_level]
                    .as_ref()
                    .map(|e| e.is_finite_size())
                    .unwrap_or(false);

                let mut b_bad_position = false;
                if self.mi_level > 1 {
                    if let Some(ref p) = prev {
                        if p.is_finite_size() && p.end_position() != cur_pos {
                            self.p_demux.msg_err(format!(
                                "Dummy Element at unexpected position ({} instead of {})... corrupted file?",
                                cur_pos,
                                p.end_position()
                            ));
                            b_bad_position = true;
                        }
                    }
                }

                self.release_prev(prev);

                let parent_bounds = self.m_el[self.mi_level - 1]
                    .as_ref()
                    .map(|p| (p.is_finite_size(), p.end_position()));

                let fits_parent = match parent_bounds {
                    None => true,
                    Some((false, _)) => true,
                    Some((true, parent_end)) => cur_end <= parent_end,
                };

                if n_call < M_EL_MAXSIZE && !b_bad_position && cur_finite && fits_parent {
                    self.p_demux
                        .msg_warn(format!("Dummy element found {cur_pos}... skipping it"));
                    n_call += 1;
                } else {
                    self.p_demux.msg_err(format!(
                        "Dummy element too large or misplaced at {cur_pos}... skipping to next upper element"
                    ));
                    if cur_finite {
                        if let Some((true, parent_end)) = parent_bounds {
                            if cur_pos >= parent_end {
                                self.p_demux.msg_err(
                                    "This element is outside its known parent... upping level",
                                );
                                self.m_el[self.mi_level - 1] = self.m_el[self.mi_level].take();
                                self.return_previous_parent =
                                    self.m_el[self.mi_level - 1].is_some();
                                self.mi_level -= 1;
                                return None;
                            }
                        }
                    }
                }

                continue;
            }

            self.release_prev(prev);
            return self.m_el[self.mi_level].as_ref();
        }
    }

    /// Convenience wrapper for `get(true)` matching the C++ default parameter
    /// `EbmlElement *Get( bool allow_overshoot = true )`.
    pub fn get_default(&mut self) -> Option<&EbmlElement> {
        self.get(true)
    }

    /// Marks the current element to be retained when advancing (`EbmlParser::Keep`).
    pub fn keep(&mut self) {
        self.mb_keep = true;
    }

    /// Clears the keep flag so the current element will be dropped on advance
    /// (`EbmlParser::Unkeep`).
    pub fn unkeep(&mut self) {
        self.mb_keep = false;
    }

    /// Returns the current user nesting level (`EbmlParser::GetLevel`).
    pub fn get_level(&self) -> usize {
        self.mi_user_level
    }

    /// Returns `true` if `el` is present among the active upper elements (`0..mi_level`),
    /// matching `EbmlParser::IsTopPresent`.
    pub fn is_top_present(&self, el: &EbmlElement) -> bool {
        for i in 0..self.mi_level {
            if let Some(upper) = self.m_el[i].as_ref() {
                if upper == el {
                    return true;
                }
            }
        }
        false
    }

    /// Returns a reference to the current element at `mi_level`, if any.
    pub fn current_element(&self) -> Option<&EbmlElement> {
        self.m_el[self.mi_level].as_ref()
    }

    /// Returns the internal parser depth (`mi_level`).
    pub fn internal_level(&self) -> usize {
        self.mi_level
    }

    /// Returns whether the keep flag (`mb_keep`) is currently armed.
    pub fn is_kept(&self) -> bool {
        self.mb_keep
    }

    /// Returns whether dummy/unknown elements are permitted (`mb_dummy`).
    pub fn allows_dummy(&self) -> bool {
        self.mb_dummy
    }

    /// Returns a shared reference to the demux context.
    pub fn demux(&self) -> &DemuxContext {
        &self.p_demux
    }

    /// Returns a mutable reference to the demux context.
    pub fn demux_mut(&mut self) -> &mut DemuxContext {
        &mut self.p_demux
    }

    /// Returns a shared reference to the underlying stream.
    pub fn stream(&self) -> &S {
        &self.m_es
    }

    /// Returns a mutable reference to the underlying stream.
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.m_es
    }

    /// Returns elements retained via [`Self::keep`] across `get` calls.
    pub fn retained_elements(&self) -> &[EbmlElement] {
        &self.retained
    }

    /// Drains and returns all elements retained via [`Self::keep`].
    pub fn take_retained(&mut self) -> Vec<EbmlElement> {
        std::mem::take(&mut self.retained)
    }

    fn release_prev(&mut self, prev: Option<EbmlElement>) {
        if let Some(el) = prev {
            if self.mb_keep {
                self.retained.push(el);
            }
        }
        self.mb_keep = false;
    }

    fn clear_active_stack(&mut self) {
        if self.mi_level == 0 {
            if !self.mb_keep {
                self.m_el[1] = None;
            }
            return;
        }
        for i in 1..=self.mi_level {
            if self.mb_keep {
                if let Some(el) = self.m_el[i].take() {
                    self.retained.push(el);
                }
            } else {
                self.m_el[i] = None;
            }
            self.mb_keep = false;
        }
    }
}

impl<S: EbmlStreamIo> Drop for EbmlParser<S> {
    fn drop(&mut self) {
        self.clear_active_stack();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug, Default)]
    struct MockStream {
        cursor: u64,
        skipped: Vec<u32>,
        queue: VecDeque<Option<(EbmlElement, usize)>>,
        recorded_max_reads: Vec<u64>,
        recorded_allow_dummy: Vec<bool>,
    }

    impl EbmlStreamIo for MockStream {
        fn set_file_pointer(&mut self, pos: u64) -> VlcResult<()> {
            self.cursor = pos;
            Ok(())
        }

        fn skip_data(&mut self, element: &EbmlElement) -> VlcResult<()> {
            self.skipped.push(element.id);
            self.cursor = element.end_position();
            Ok(())
        }

        fn find_next_element(
            &mut self,
            _context_id: u32,
            max_read: u64,
            allow_dummy: bool,
            _low_level: usize,
        ) -> Option<(EbmlElement, usize)> {
            self.recorded_max_reads.push(max_read);
            self.recorded_allow_dummy.push(allow_dummy);
            self.queue.pop_front().flatten()
        }
    }

    #[test]
    fn levels_up_down_and_is_top_present() {
        let segment = EbmlElement::new(0x1853_8067, "Segment", 0, 12, 1000, EBML_CONTEXT_SEGMENT);
        let tracks = EbmlElement::new(0x1654_AE6B, "Tracks", 12, 18, 200, 2);
        let track_entry = EbmlElement::new(0xAE, "TrackEntry", 18, 21, 50, 3);

        let mut stream = MockStream::default();
        stream.queue.push_back(Some((tracks.clone(), 0)));
        stream.queue.push_back(Some((track_entry.clone(), 0)));

        let mut parser = EbmlParser::new(stream, Some(segment.clone()), DemuxContext::new(false));
        assert_eq!(parser.get_level(), 1);
        assert!(parser.is_top_present(&segment));
        assert!(!parser.is_top_present(&tracks));

        assert_eq!(parser.get_default(), Some(&tracks));
        parser.down().expect("down into Tracks");
        assert_eq!(parser.get_level(), 2);
        assert!(parser.is_top_present(&segment));
        assert!(parser.is_top_present(&tracks));

        assert_eq!(parser.get_default(), Some(&track_entry));
        parser.up().expect("up from TrackEntry");
        assert_eq!(parser.get_level(), 1);
        // Up while user_level != internal mi_level causes Get() to return None.
        assert_eq!(parser.get_default(), None);
    }

    #[test]
    fn keep_retains_replaced_element_and_reset_rewinds_stream() {
        let segment = EbmlElement::new(0x1853_8067, "Segment", 0, 12, 500, EBML_CONTEXT_SEGMENT);
        let info = EbmlElement::new(0x1549_A966, "Info", 12, 18, 40, 2);
        let cues = EbmlElement::new(0x1C53_BB6B, "Cues", 58, 64, 80, 2);

        let mut stream = MockStream::default();
        stream.queue.push_back(Some((info.clone(), 0)));
        stream.queue.push_back(Some((cues.clone(), 0)));

        let mut parser = EbmlParser::new(stream, Some(segment.clone()), DemuxContext::new(false));
        assert_eq!(parser.get(true), Some(&info));
        parser.keep();
        assert!(parser.is_kept());

        assert_eq!(parser.get(true), Some(&cues));
        assert!(!parser.is_kept());
        assert_eq!(parser.retained_elements(), &[info]);

        parser.reset(DemuxContext::new(false)).expect("reset parser");
        assert_eq!(parser.get_level(), 1);
        assert_eq!(parser.internal_level(), 1);
        assert_eq!(parser.current_element(), None);
        assert_eq!(parser.stream().cursor, 12);
    }

    #[test]
    fn skips_dummy_element_inside_parent_when_disabled() {
        let segment = EbmlElement::new(0x1853_8067, "Segment", 0, 12, 500, EBML_CONTEXT_SEGMENT);
        let dummy = EbmlElement::dummy(0xEC, 12, 14, 10, true);
        let info = EbmlElement::new(0x1549_A966, "Info", 24, 30, 40, 2);

        let mut stream = MockStream::default();
        stream.queue.push_back(Some((dummy, 0)));
        stream.queue.push_back(Some((info.clone(), 0)));

        let mut parser = EbmlParser::new(stream, Some(segment), DemuxContext::new(false));
        assert_eq!(parser.get(true), Some(&info));
        assert_eq!(parser.demux().warnings.len(), 1);
        assert_eq!(parser.stream().skipped, vec![0xEC]);
        assert_eq!(parser.stream().recorded_max_reads, vec![500, 488]);
        assert_eq!(parser.stream().recorded_allow_dummy, vec![false, false]);
    }

    #[test]
    fn overshoot_disabled_unwinds_at_parent_boundary() {
        let segment = EbmlElement::new(0x1853_8067, "Segment", 0, 12, 100, EBML_CONTEXT_SEGMENT);
        let tracks = EbmlElement::new(0x1654_AE6B, "Tracks", 12, 18, 94, 2); // end = 112 == segment end
        let entry = EbmlElement::new(0xAE, "TrackEntry", 18, 22, 90, 3); // end = 112 == tracks end

        let mut stream = MockStream::default();
        stream.queue.push_back(Some((tracks, 0)));
        stream.queue.push_back(Some((entry.clone(), 0)));

        let mut parser = EbmlParser::new(stream, Some(segment), DemuxContext::new(false));
        assert!(parser.get(true).is_some());
        parser.down().expect("down into Tracks");
        assert_eq!(parser.get(true), Some(&entry));

        // Both Tracks and Segment end at 112; allow_overshoot=false unwinds all the way up.
        assert_eq!(parser.get(false), None);
        assert_eq!(parser.internal_level(), 0);
    }

    #[test]
    fn down_beyond_max_size_returns_error() {
        let segment = EbmlElement::new(0x1853_8067, "Segment", 0, 12, 1000, EBML_CONTEXT_SEGMENT);
        let mut stream = MockStream::default();
        for i in 0..M_EL_MAXSIZE {
            let el = EbmlElement::new(
                0x100 + i as u32,
                format!("Level{i}"),
                12 + i as u64,
                14 + i as u64,
                500,
                2,
            );
            stream.queue.push_back(Some((el, 0)));
        }

        let mut parser = EbmlParser::new(stream, Some(segment), DemuxContext::new(false));
        for _ in 1..(M_EL_MAXSIZE - 1) {
            assert!(parser.get(true).is_some());
            parser.down().expect("within M_EL_MAXSIZE");
        }
        assert!(parser.get(true).is_some());
        assert!(matches!(parser.down(), Err(VlcError::InvalidArg(_))));
    }
}
