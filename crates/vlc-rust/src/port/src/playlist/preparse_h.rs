//! Pure-Rust port of `videolan/vlc` `src/playlist/preparse.h`.
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).
//!
//! Declares playlist auto-preparsing and item-subtree expansion operations
//! (`vlc_playlist_AutoPreparse`, `vlc_playlist_ExpandItem`,
//! `vlc_playlist_ExpandItemFromNode`).

use crate::prelude::*;

/// Preparser flag: parse input metadata and duration (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Preparser flag: fetch artwork/metadata from local sources (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Preparser flag: recursively expand subitems (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x10;

/// Recursive preparsing policy (`enum vlc_playlist_preparsing` in `vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPreparsingPolicy {
    /// Preparse items without expanding subitems (`VLC_PLAYLIST_PREPARSING_ENABLED`).
    #[default]
    Enabled,
    /// Expand subitems only when requested by the caller (`VLC_PLAYLIST_PREPARSING_COLLAPSE`).
    Collapse,
    /// Always expand subitems recursively (`VLC_PLAYLIST_PREPARSING_RECURSIVE`).
    Recursive,
}

/// Media item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

impl InputItemType {
    /// Returns `true` when items of this type are eligible for playlist auto-preparse.
    pub const fn is_auto_preparsable(self) -> bool {
        matches!(
            self,
            Self::Node | Self::File | Self::Directory | Self::Playlist
        )
    }
}

/// Lifecycle state of an active or completed preparser request.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PreparseStatus {
    #[default]
    Pending,
    Completed,
    Cancelled,
    Failed,
}

/// Minimal pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub is_network: bool,
    pub preparsed: bool,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with default empty metadata.
    pub fn new(id: u64, uri: impl Into<String>, item_type: InputItemType) -> Self {
        let uri_str = uri.into();
        let name = uri_str.clone();
        Self {
            id,
            uri: uri_str,
            name,
            item_type,
            is_network: false,
            preparsed: false,
            meta: VlcMeta::new(),
        }
    }
}

/// Tree node of input items (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a leaf node for `item`.
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child node.
    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    /// Collects all descendant `InputItem`s in depth-first pre-order, matching
    /// `vlc_playlist_CollectChildren`.
    pub fn collect_children(&self) -> Vec<InputItem> {
        let mut out = Vec::new();
        self.collect_children_into(&mut out);
        out
    }

    fn collect_children_into(&self, dest: &mut Vec<InputItem>) {
        for child in &self.children {
            dest.push(child.item.clone());
            child.collect_children_into(dest);
        }
    }
}

/// Owned preparser request handle (`vlc_preparser_req`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparserReq {
    pub req_id: u64,
    pub item_id: u64,
    pub options: u32,
    pub status: PreparseStatus,
}

/// Playlist item owning a media item and an optional active preparse request
/// (`struct vlc_playlist_item` / `vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub media: InputItem,
    pub id: u64,
    pub preparser_req: Option<PreparserReq>,
}

impl PlaylistItem {
    /// Constructs a new playlist item (`vlc_playlist_item_New`).
    pub fn new(media: InputItem, id: u64) -> Self {
        Self {
            media,
            id,
            preparser_req: None,
        }
    }
}

/// Playlist state relevant to preparsing and node expansion (`vlc_playlist_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcPlaylist {
    pub items: Vec<PlaylistItem>,
    pub recursive: PlaylistPreparsingPolicy,
    pub preparser_enabled: bool,
    pub fail_next_submit: bool,
    pub submitted_requests: Vec<PreparserReq>,
    next_item_id: u64,
    next_req_id: u64,
}

impl VlcPlaylist {
    /// Creates an empty playlist with preparsing enabled under `policy`.
    pub fn new(policy: PlaylistPreparsingPolicy) -> Self {
        Self {
            items: Vec::new(),
            recursive: policy,
            preparser_enabled: true,
            fail_next_submit: false,
            submitted_requests: Vec::new(),
            next_item_id: 1,
            next_req_id: 1,
        }
    }

    /// Allocates and appends a new playlist item for `media`, returning its index.
    pub fn push_media(&mut self, media: InputItem) -> usize {
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.saturating_add(1);
        self.items.push(PlaylistItem::new(media, id));
        self.items.len() - 1
    }

    /// Returns the index of the first item whose `media.id` matches `media_id`
    /// (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media_id: u64) -> Option<usize> {
        self.items.iter().position(|it| it.media.id == media_id)
    }

    /// Replaces the item at `index` with the flattened `media` slice
    /// (`vlc_playlist_Expand`).
    pub fn expand(&mut self, index: usize, media: Vec<InputItem>) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist expand index {index} out of bounds (len={})",
                self.items.len()
            )));
        }

        let mut replacement = Vec::with_capacity(media.len());
        for m in media {
            let id = self.next_item_id;
            self.next_item_id = self.next_item_id.saturating_add(1);
            replacement.push(PlaylistItem::new(m, id));
        }

        self.items.splice(index..=index, replacement);
        Ok(())
    }

    fn submit_preparse(&mut self, media: &InputItem, options: u32) -> VlcResult<PreparserReq> {
        if self.fail_next_submit {
            self.fail_next_submit = false;
            return Err(VlcError::Generic("preparser submission rejected".into()));
        }

        let req_id = self.next_req_id;
        self.next_req_id = self.next_req_id.saturating_add(1);
        let req = PreparserReq {
            req_id,
            item_id: media.id,
            options,
            status: PreparseStatus::Pending,
        };
        self.submitted_requests.push(req.clone());
        Ok(req)
    }
}

/// Starts an auto-preparse request for the media of a playlist item
/// (`vlc_playlist_AutoPreparse`).
///
/// On success, the request is stored in `item.preparser_req`, which owns it.
/// Does nothing if the preparser is disabled, the media is already preparsed,
/// the media is a network item or non-preparsable type, or if submission fails.
pub fn vlc_playlist_auto_preparse(
    playlist: &mut VlcPlaylist,
    item: &mut PlaylistItem,
    mut parse_subitems: bool,
) {
    if item.preparser_req.is_some() {
        return;
    }
    if !playlist.preparser_enabled || item.media.preparsed {
        return;
    }

    match playlist.recursive {
        PlaylistPreparsingPolicy::Enabled => parse_subitems = false,
        PlaylistPreparsingPolicy::Collapse => {}
        PlaylistPreparsingPolicy::Recursive => parse_subitems = true,
    }

    if item.media.is_network || !item.media.item_type.is_auto_preparsable() {
        return;
    }

    let mut options = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL;
    if parse_subitems {
        options |= VLC_PREPARSER_OPTION_SUBITEMS;
    }

    if let Ok(req) = playlist.submit_preparse(&item.media, options) {
        item.preparser_req = Some(req);
    } else {
        item.preparser_req = None;
    }
}

/// Flattens `node`'s subtree and replaces the playlist item at `index`
/// (`vlc_playlist_ExpandItem`).
pub fn vlc_playlist_expand_item(
    playlist: &mut VlcPlaylist,
    index: usize,
    node: &InputItemNode,
) -> VlcResult<()> {
    let flattened = node.collect_children();
    playlist.expand(index, flattened)
}

/// Locates `subitems.item` in `playlist` and expands it in-place with its
/// flattened subtree (`vlc_playlist_ExpandItemFromNode`).
///
/// Returns `Err(VlcError::NotFound(_))` (`VLC_ENOENT`) if the item is not in
/// the playlist.
pub fn vlc_playlist_expand_item_from_node(
    playlist: &mut VlcPlaylist,
    subitems: &InputItemNode,
) -> VlcResult<()> {
    let index = playlist.index_of_media(subitems.item.id).ok_or_else(|| {
        VlcError::NotFound(format!(
            "media id {} not found in playlist",
            subitems.item.id
        ))
    })?;
    vlc_playlist_expand_item(playlist, index, subitems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_preparse_applies_recursive_policy_options() {
        let mut playlist = VlcPlaylist::new(PlaylistPreparsingPolicy::Enabled);
        let mut item = PlaylistItem::new(
            InputItem::new(10, "file:///music/track.flac", InputItemType::File),
            1,
        );

        // Enabled policy forces subitems off even when parse_subitems is true.
        vlc_playlist_auto_preparse(&mut playlist, &mut item, true);
        let req = item.preparser_req.as_ref().expect("request must be stored");
        assert_eq!(
            req.options,
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
        );
        assert_eq!(req.status, PreparseStatus::Pending);

        // Recursive policy forces subitems on even when parse_subitems is false.
        playlist.recursive = PlaylistPreparsingPolicy::Recursive;
        let mut dir_item = PlaylistItem::new(
            InputItem::new(11, "file:///music/album", InputItemType::Directory),
            2,
        );
        vlc_playlist_auto_preparse(&mut playlist, &mut dir_item, false);
        let req2 = dir_item
            .preparser_req
            .as_ref()
            .expect("recursive request must be stored");
        assert_eq!(
            req2.options,
            VLC_PREPARSER_TYPE_PARSE
                | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
                | VLC_PREPARSER_OPTION_SUBITEMS
        );

        // Collapse policy preserves caller-supplied parse_subitems flag.
        playlist.recursive = PlaylistPreparsingPolicy::Collapse;
        let mut m3u_item = PlaylistItem::new(
            InputItem::new(12, "file:///music/list.m3u", InputItemType::Playlist),
            3,
        );
        vlc_playlist_auto_preparse(&mut playlist, &mut m3u_item, true);
        assert_ne!(
            m3u_item.preparser_req.as_ref().unwrap().options & VLC_PREPARSER_OPTION_SUBITEMS,
            0
        );
    }

    #[test]
    fn auto_preparse_skips_ineligible_items_and_handles_submit_failure() {
        let mut playlist = VlcPlaylist::new(PlaylistPreparsingPolicy::Collapse);

        let mut net_media = InputItem::new(1, "http://example.com/a.mp3", InputItemType::File);
        net_media.is_network = true;
        let mut net_item = PlaylistItem::new(net_media, 1);
        vlc_playlist_auto_preparse(&mut playlist, &mut net_item, true);
        assert!(net_item.preparser_req.is_none());

        let mut stream_item = PlaylistItem::new(
            InputItem::new(2, "rtsp://cam/stream", InputItemType::Stream),
            2,
        );
        vlc_playlist_auto_preparse(&mut playlist, &mut stream_item, false);
        assert!(stream_item.preparser_req.is_none());

        let mut preparsed_media = InputItem::new(3, "file:///done.mkv", InputItemType::File);
        preparsed_media.preparsed = true;
        let mut preparsed_item = PlaylistItem::new(preparsed_media, 3);
        vlc_playlist_auto_preparse(&mut playlist, &mut preparsed_item, false);
        assert!(preparsed_item.preparser_req.is_none());

        playlist.fail_next_submit = true;
        let mut failing_item = PlaylistItem::new(
            InputItem::new(4, "file:///fail.mkv", InputItemType::File),
            4,
        );
        vlc_playlist_auto_preparse(&mut playlist, &mut failing_item, false);
        assert!(failing_item.preparser_req.is_none());
    }

    #[test]
    fn expand_item_flattens_nested_subtree_in_preorder() {
        let mut playlist = VlcPlaylist::new(PlaylistPreparsingPolicy::Recursive);
        playlist.push_media(InputItem::new(100, "file:///before.mp4", InputItemType::File));
        let target_idx = playlist.push_media(InputItem::new(
            200,
            "file:///root.m3u",
            InputItemType::Playlist,
        ));
        playlist.push_media(InputItem::new(300, "file:///after.mp4", InputItemType::File));

        let mut root = InputItemNode::new(InputItem::new(
            200,
            "file:///root.m3u",
            InputItemType::Playlist,
        ));
        let mut folder = InputItemNode::new(InputItem::new(
            201,
            "file:///folder",
            InputItemType::Directory,
        ));
        folder.add_child(InputItemNode::new(InputItem::new(
            202,
            "file:///folder/a.mp3",
            InputItemType::File,
        )));
        folder.add_child(InputItemNode::new(InputItem::new(
            203,
            "file:///folder/b.mp3",
            InputItemType::File,
        )));
        root.add_child(folder);
        root.add_child(InputItemNode::new(InputItem::new(
            204,
            "file:///c.mp3",
            InputItemType::File,
        )));

        vlc_playlist_expand_item(&mut playlist, target_idx, &root).expect("expand succeeds");

        let ids: Vec<u64> = playlist.items.iter().map(|it| it.media.id).collect();
        assert_eq!(ids, vec![100, 201, 202, 203, 204, 300]);
    }

    #[test]
    fn expand_item_from_node_resolves_media_and_reports_missing() {
        let mut playlist = VlcPlaylist::new(PlaylistPreparsingPolicy::Collapse);
        playlist.push_media(InputItem::new(1, "file:///one.mp3", InputItemType::File));
        playlist.push_media(InputItem::new(2, "file:///list.m3u", InputItemType::Playlist));

        let mut subitems = InputItemNode::new(InputItem::new(
            2,
            "file:///list.m3u",
            InputItemType::Playlist,
        ));
        subitems.add_child(InputItemNode::new(InputItem::new(
            20,
            "file:///two.mp3",
            InputItemType::File,
        )));
        subitems.add_child(InputItemNode::new(InputItem::new(
            21,
            "file:///three.mp3",
            InputItemType::File,
        )));

        vlc_playlist_expand_item_from_node(&mut playlist, &subitems)
            .expect("media id 2 must expand");
        let ids: Vec<u64> = playlist.items.iter().map(|it| it.media.id).collect();
        assert_eq!(ids, vec![1, 20, 21]);

        let missing = InputItemNode::new(InputItem::new(
            999,
            "file:///missing.m3u",
            InputItemType::Playlist,
        ));
        let err = vlc_playlist_expand_item_from_node(&mut playlist, &missing)
            .expect_err("missing media must return NotFound");
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
