//! Pure-Rust port of `videolan/vlc` `include/vlc_preparser_ipc.h`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Upstream copyright: © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Provides the VLC preparser IPC message types (`VlcPreparserMsg`,
//! `VlcPreparserMsgReq`, `VlcPreparserMsgRes`), lifecycle helpers
//! (`vlc_preparser_msg_Init`, `vlc_preparser_msg_Clean`), and the framed
//! serializer/deserializer (`VlcPreparserMsgSerdes`, `VlcPreparserMsgSerdesCbs`,
//! `VlcPreparserMsgSerdesOperations`, `BinaryPreparserMsgSerdes`).

use std::io::{Read, Write};

use crate::prelude::*;

/// Wire frame tag: structured message data payload.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_DATA: u8 = 0x1;
/// Wire frame tag: binary attachment or picture-plane payload.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT: u8 = 0x2;
/// Wire frame tag: end of structured data frames.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA: u8 = 0x4;
/// Wire frame tag: end of binary attachment frames.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT: u8 = 0x8;

/// Maximum single IPC frame payload accepted during deserialization (64 MiB).
const MAX_SERDES_FRAME_BYTES: usize = 64 * 1024 * 1024;
/// Maximum recursion depth for `VlcInputItemNode` subtrees.
const MAX_SUBTREE_DEPTH: usize = 128;

/// Request types (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcPreparserMsgReqType {
    /// Request emitted by `vlc_preparser_req_NewParse`.
    #[default]
    Parse = 0,
    /// Request emitted by `vlc_preparser_req_NewThumbnail`.
    Thumbnail = 1,
    /// Request emitted by `vlc_preparser_req_NewThumbnailToFiles`.
    ThumbnailToFiles = 2,
}

pub const VLC_PREPARSER_MSG_REQ_TYPE_PARSE: VlcPreparserMsgReqType = VlcPreparserMsgReqType::Parse;
pub const VLC_PREPARSER_MSG_REQ_TYPE_THUMBNAIL: VlcPreparserMsgReqType =
    VlcPreparserMsgReqType::Thumbnail;
pub const VLC_PREPARSER_MSG_REQ_TYPE_THUMBNAIL_TO_FILES: VlcPreparserMsgReqType =
    VlcPreparserMsgReqType::ThumbnailToFiles;

impl TryFrom<u8> for VlcPreparserMsgReqType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Parse),
            1 => Ok(Self::Thumbnail),
            2 => Ok(Self::ThumbnailToFiles),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_preparser_msg_req_type: {value}"
            ))),
        }
    }
}

/// Top-level message kind (request vs response) inside `struct vlc_preparser_msg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcPreparserMsgType {
    #[default]
    Req = 0,
    Res = 1,
}

pub const VLC_PREPARSER_MSG_TYPE_REQ: VlcPreparserMsgType = VlcPreparserMsgType::Req;
pub const VLC_PREPARSER_MSG_TYPE_RES: VlcPreparserMsgType = VlcPreparserMsgType::Res;

impl TryFrom<u8> for VlcPreparserMsgType {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Req),
            1 => Ok(Self::Res),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_preparser_msg_type: {value}"
            ))),
        }
    }
}

/// Thumbnailer seek target (`struct vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum VlcThumbnailerSeekTarget {
    /// Do not seek (default).
    #[default]
    None,
    /// Seek by timestamp.
    Time(VlcTick),
    /// Seek by normalized position `[0.0, 1.0]`.
    Pos(f64),
}

/// Thumbnailer seek speed (`struct vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcThumbnailerSeekSpeed {
    /// Precise, but potentially slow.
    #[default]
    Precise = 0,
    /// Fast, but potentially imprecise.
    Fast = 1,
}

impl TryFrom<u8> for VlcThumbnailerSeekSpeed {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Precise),
            1 => Ok(Self::Fast),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_thumbnailer_seek_speed: {value}"
            ))),
        }
    }
}

/// Thumbnailer seek argument.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerSeek {
    pub target: VlcThumbnailerSeekTarget,
    pub speed: VlcThumbnailerSeekSpeed,
}

/// Thumbnailer argument (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    /// Enable hardware decoding (`false` by default).
    pub hw_dec: bool,
}

/// Thumbnailer output format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcThumbnailerFormat {
    #[default]
    Png = 0,
    Webp = 1,
    Jpeg = 2,
    Rgba = 3,
    Argb = 4,
}

impl TryFrom<u8> for VlcThumbnailerFormat {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Png),
            1 => Ok(Self::Webp),
            2 => Ok(Self::Jpeg),
            3 => Ok(Self::Rgba),
            4 => Ok(Self::Argb),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_thumbnailer_format: {value}"
            ))),
        }
    }
}

/// Thumbnailer output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: Option<String>,
    pub creat_mode: u32,
}

/// Input attachment representation (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Input item representation (`input_item_t`) sufficient for preparser IPC.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub es_categories: Vec<EsCategory>,
}

/// Input item tree node (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputItemNode {
    pub item: Option<VlcInputItem>,
    pub children: Vec<VlcInputItemNode>,
}

/// Picture plane buffer (`plane_t`) for thumbnail IPC transfer.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPicturePlane {
    pub data: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Picture representation (`picture_t`) for thumbnail IPC transfer.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub date: VlcTick,
    pub planes: Vec<VlcPicturePlane>,
}

/// Preparser request (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsgReq {
    /// Type of the request.
    pub req_type: VlcPreparserMsgReqType,
    /// Used only by `VlcPreparserMsgReqType::Parse`.
    pub options: i32,
    /// Used by `Thumbnail` and `ThumbnailToFiles`.
    pub arg: VlcThumbnailerArg,
    /// Used only by `ThumbnailToFiles` (output paths owned by request).
    pub outputs_path: Vec<String>,
    /// Used only by `ThumbnailToFiles`.
    pub outputs: Vec<VlcThumbnailerOutput>,
    /// Target input URI.
    pub uri: Option<String>,
}

impl VlcPreparserMsgReq {
    /// Construct an empty request for the given `req_type`.
    pub fn new(req_type: VlcPreparserMsgReqType) -> Self {
        Self {
            req_type,
            ..Self::default()
        }
    }

    /// Construct a `Parse` request.
    pub fn new_parse(uri: impl Into<String>, options: i32) -> Self {
        Self {
            req_type: VlcPreparserMsgReqType::Parse,
            options,
            uri: Some(uri.into()),
            ..Self::default()
        }
    }

    /// Construct a `Thumbnail` request.
    pub fn new_thumbnail(uri: impl Into<String>, arg: VlcThumbnailerArg) -> Self {
        Self {
            req_type: VlcPreparserMsgReqType::Thumbnail,
            arg,
            uri: Some(uri.into()),
            ..Self::default()
        }
    }

    /// Construct a `ThumbnailToFiles` request.
    pub fn new_thumbnail_to_files(
        uri: impl Into<String>,
        arg: VlcThumbnailerArg,
        outputs: Vec<VlcThumbnailerOutput>,
    ) -> Self {
        let outputs_path = outputs
            .iter()
            .filter_map(|o| o.file_path.clone())
            .collect();
        Self {
            req_type: VlcPreparserMsgReqType::ThumbnailToFiles,
            arg,
            outputs_path,
            outputs,
            uri: Some(uri.into()),
            ..Self::default()
        }
    }

    /// Release heap buffers associated with this request (mirrors `vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        self.options = 0;
        self.arg = VlcThumbnailerArg::default();
        self.outputs_path.clear();
        self.outputs.clear();
        self.uri = None;
    }
}

/// Preparser response (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsgRes {
    /// Type of the response (matches the originating request type).
    pub res_type: VlcPreparserMsgReqType,
    /// Used only by `Parse`.
    pub attachments: Vec<VlcInputAttachment>,
    /// Used only by `Parse`.
    pub subtree: Option<Box<VlcInputItemNode>>,
    /// Used only by `Thumbnail`.
    pub pic: Option<VlcPicture>,
    /// Used only by `ThumbnailToFiles`.
    pub result: Vec<bool>,
    /// Completion status (`0` = `VLC_SUCCESS`, negative error code otherwise).
    pub status: i32,
    /// Parsed or thumbnailed input item.
    pub item: Option<VlcInputItem>,
}

impl VlcPreparserMsgRes {
    /// Construct an empty response for the given `res_type`.
    pub fn new(res_type: VlcPreparserMsgReqType) -> Self {
        Self {
            res_type,
            ..Self::default()
        }
    }

    /// Convert the numeric VLC status into a `VlcResult<()>`.
    pub fn status_result(&self) -> VlcResult<()> {
        if self.status == 0 {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "preparser response failed with status {}",
                self.status
            )))
        }
    }

    /// Release heap buffers associated with this response (mirrors `vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        self.attachments.clear();
        self.subtree = None;
        self.pic = None;
        self.result.clear();
        self.status = 0;
        self.item = None;
    }
}

/// Tagged payload corresponding to the anonymous union in `struct vlc_preparser_msg`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPreparserMsgBody {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

/// Preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsg {
    msg_type: VlcPreparserMsgType,
    req_type: VlcPreparserMsgReqType,
    body: VlcPreparserMsgBody,
}

impl VlcPreparserMsg {
    /// Initialize a preparser message (equivalent to `vlc_preparser_msg_Init`).
    pub fn init(msg_type: VlcPreparserMsgType, req_type: VlcPreparserMsgReqType) -> Self {
        let body = match msg_type {
            VlcPreparserMsgType::Req => VlcPreparserMsgBody::Req(VlcPreparserMsgReq::new(req_type)),
            VlcPreparserMsgType::Res => VlcPreparserMsgBody::Res(VlcPreparserMsgRes::new(req_type)),
        };
        Self {
            msg_type,
            req_type,
            body,
        }
    }

    /// Construct a message directly from a request.
    pub fn from_req(req: VlcPreparserMsgReq) -> Self {
        Self {
            msg_type: VlcPreparserMsgType::Req,
            req_type: req.req_type,
            body: VlcPreparserMsgBody::Req(req),
        }
    }

    /// Construct a message directly from a response.
    pub fn from_res(res: VlcPreparserMsgRes) -> Self {
        Self {
            msg_type: VlcPreparserMsgType::Res,
            req_type: res.res_type,
            body: VlcPreparserMsgBody::Res(res),
        }
    }

    pub fn msg_type(&self) -> VlcPreparserMsgType {
        self.msg_type
    }

    pub fn req_type(&self) -> VlcPreparserMsgReqType {
        self.req_type
    }

    pub fn body(&self) -> &VlcPreparserMsgBody {
        &self.body
    }

    pub fn body_mut(&mut self) -> &mut VlcPreparserMsgBody {
        &mut self.body
    }

    pub fn as_req(&self) -> Option<&VlcPreparserMsgReq> {
        match &self.body {
            VlcPreparserMsgBody::Req(r) => Some(r),
            VlcPreparserMsgBody::Res(_) => None,
        }
    }

    pub fn as_req_mut(&mut self) -> Option<&mut VlcPreparserMsgReq> {
        match &mut self.body {
            VlcPreparserMsgBody::Req(r) => Some(r),
            VlcPreparserMsgBody::Res(_) => None,
        }
    }

    pub fn as_res(&self) -> Option<&VlcPreparserMsgRes> {
        match &self.body {
            VlcPreparserMsgBody::Res(r) => Some(r),
            VlcPreparserMsgBody::Req(_) => None,
        }
    }

    pub fn as_res_mut(&mut self) -> Option<&mut VlcPreparserMsgRes> {
        match &mut self.body {
            VlcPreparserMsgBody::Res(r) => Some(r),
            VlcPreparserMsgBody::Req(_) => None,
        }
    }

    /// Clean all memory owned by this message without freeing the container itself.
    pub fn clean(&mut self) {
        match &mut self.body {
            VlcPreparserMsgBody::Req(req) => req.clean(),
            VlcPreparserMsgBody::Res(res) => res.clean(),
        }
    }
}

/// Initialize an existing preparser message (`vlc_preparser_msg_Init`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_Init(
    msg: &mut VlcPreparserMsg,
    msg_type: VlcPreparserMsgType,
    req_type: VlcPreparserMsgReqType,
) {
    *msg = VlcPreparserMsg::init(msg_type, req_type);
}

/// Release all buffers held by `msg` (`vlc_preparser_msg_Clean`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_Clean(msg: &mut VlcPreparserMsg) {
    msg.clean();
}

/// Transport read/write callbacks (`struct vlc_preparser_msg_serdes_cbs`).
pub trait VlcPreparserMsgSerdesCbs {
    /// Write bytes from `data`, returning the number of bytes written.
    fn write(&mut self, data: &[u8]) -> VlcResult<usize>;

    /// Read bytes into `buf`, returning the number of bytes read (`0` on EOF).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Write the entire slice `data`, looping over short writes.
    fn write_all_exact(&mut self, mut data: &[u8]) -> VlcResult<()> {
        while !data.is_empty() {
            let n = self.write(data)?;
            if n == 0 {
                return Err(VlcError::Io("serdes write returned 0 bytes".into()));
            }
            data = &data[n..];
        }
        Ok(())
    }

    /// Fill `buf` completely, returning `VlcError::Eof` on premature EOF.
    fn read_exact_buf(&mut self, mut buf: &mut [u8]) -> VlcResult<()> {
        while !buf.is_empty() {
            let n = self.read(buf)?;
            if n == 0 {
                return Err(VlcError::Eof);
            }
            buf = &mut buf[n..];
        }
        Ok(())
    }
}

/// Adapter implementing `VlcPreparserMsgSerdesCbs` over standard `Read` + `Write` streams.
pub struct StdIoSerdesCbs<R, W> {
    pub reader: R,
    pub writer: W,
}

impl<R, W> StdIoSerdesCbs<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self { reader, writer }
    }
}

impl<R: Read, W: Write> VlcPreparserMsgSerdesCbs for StdIoSerdesCbs<R, W> {
    fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
        self.writer
            .write(data)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.reader
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// In-memory FIFO buffer implementing `VlcPreparserMsgSerdesCbs` for IPC pipes/tests.
#[derive(Debug, Default, Clone)]
pub struct VecSerdesCbs {
    buf: Vec<u8>,
    read_pos: usize,
}

impl VecSerdesCbs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            buf: bytes,
            read_pos: 0,
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[self.read_pos..]
    }

    pub fn len(&self) -> usize {
        self.buf.len().saturating_sub(self.read_pos)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl VlcPreparserMsgSerdesCbs for VecSerdesCbs {
    fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.buf.len().saturating_sub(self.read_pos);
        let n = avail.min(buf.len());
        if n > 0 {
            buf[..n].copy_from_slice(&self.buf[self.read_pos..self.read_pos + n]);
            self.read_pos += n;
            if self.read_pos == self.buf.len() {
                self.buf.clear();
                self.read_pos = 0;
            }
        }
        Ok(n)
    }
}

/// Operations table implemented by a preparser message serializer module
/// (`struct vlc_preparser_msg_serdes_operations`).
pub trait VlcPreparserMsgSerdesOperations {
    /// Serialize `msg` via `cbs`.
    fn serialize(
        &mut self,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        bin_data: bool,
        msg: &VlcPreparserMsg,
    ) -> VlcResult<()>;

    /// Deserialize a `VlcPreparserMsg` via `cbs`.
    fn deserialize(
        &mut self,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        bin_data: bool,
    ) -> VlcResult<VlcPreparserMsg>;

    /// Close the serializer/deserializer and release internal resources.
    fn close(&mut self);
}

/// Owner context stored inside `struct vlc_preparser_msg_serdes::owner`.
pub struct VlcPreparserMsgSerdesOwner {
    pub cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
    pub bin_data: bool,
}

/// Preparser message serializer/deserializer handle (`struct vlc_preparser_msg_serdes`).
pub struct VlcPreparserMsgSerdes {
    pub ops: Option<Box<dyn VlcPreparserMsgSerdesOperations>>,
    pub owner: VlcPreparserMsgSerdesOwner,
}

impl VlcPreparserMsgSerdes {
    /// Construct a `VlcPreparserMsgSerdes` with explicit operations and callbacks.
    pub fn with_ops(
        ops: Box<dyn VlcPreparserMsgSerdesOperations>,
        cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
        bin_data: bool,
    ) -> Self {
        Self {
            ops: Some(ops),
            owner: VlcPreparserMsgSerdesOwner { cbs, bin_data },
        }
    }

    /// Serialize `msg` using the active operations implementation.
    pub fn serialize(&mut self, msg: &VlcPreparserMsg) -> VlcResult<()> {
        let Some(ops) = self.ops.as_deref_mut() else {
            return Err(VlcError::Generic(
                "preparser msg serdes has no serialize operation".into(),
            ));
        };
        ops.serialize(self.owner.cbs.as_mut(), self.owner.bin_data, msg)
    }

    /// Deserialize the next `VlcPreparserMsg` using the active operations implementation.
    pub fn deserialize(&mut self) -> VlcResult<VlcPreparserMsg> {
        let Some(ops) = self.ops.as_deref_mut() else {
            return Err(VlcError::Generic(
                "preparser msg serdes has no deserialize operation".into(),
            ));
        };
        ops.deserialize(self.owner.cbs.as_mut(), self.owner.bin_data)
    }

    /// Close the serializer/deserializer (`ops->close`).
    pub fn close(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
    }
}

impl Drop for VlcPreparserMsgSerdes {
    fn drop(&mut self) {
        self.close();
    }
}

/// Serialize `msg` through `serdes` (`vlc_preparser_msg_serdes_Serialize`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_serdes_Serialize(
    serdes: &mut VlcPreparserMsgSerdes,
    msg: &VlcPreparserMsg,
) -> VlcResult<()> {
    serdes.serialize(msg)
}

/// Deserialize into `msg` through `serdes` (`vlc_preparser_msg_serdes_Deserialize`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_serdes_Deserialize(
    serdes: &mut VlcPreparserMsgSerdes,
    msg: &mut VlcPreparserMsg,
) -> VlcResult<()> {
    *msg = serdes.deserialize()?;
    Ok(())
}

/// Close and drop `serdes` (`vlc_preparser_msg_serdes_Delete`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_serdes_Delete(mut serdes: VlcPreparserMsgSerdes) {
    serdes.close();
}

/// Create a `VlcPreparserMsgSerdes` backed by the default framed binary codec
/// (`vlc_preparser_msg_serdes_Create`).
#[allow(non_snake_case)]
pub fn vlc_preparser_msg_serdes_Create(
    cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
    bin_data: bool,
) -> VlcPreparserMsgSerdes {
    VlcPreparserMsgSerdes::with_ops(Box::new(BinaryPreparserMsgSerdes::default()), cbs, bin_data)
}

/// Default framed binary serializer/deserializer implementing
/// `VlcPreparserMsgSerdesOperations` over the `VLC_PREPARSER_MSG_SERDES_TYPE_*`
/// wire frame tags.
#[derive(Debug, Default)]
pub struct BinaryPreparserMsgSerdes {
    closed: bool,
}

impl BinaryPreparserMsgSerdes {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcPreparserMsgSerdesOperations for BinaryPreparserMsgSerdes {
    fn serialize(
        &mut self,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        bin_data: bool,
        msg: &VlcPreparserMsg,
    ) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("serdes is closed".into()));
        }

        let mut data_buf = Vec::new();
        encode_u8(&mut data_buf, msg.msg_type() as u8);
        encode_u8(&mut data_buf, msg.req_type() as u8);

        match msg.body() {
            VlcPreparserMsgBody::Req(req) => encode_req(&mut data_buf, req)?,
            VlcPreparserMsgBody::Res(res) => encode_res(&mut data_buf, res)?,
        }

        write_frame(cbs, VLC_PREPARSER_MSG_SERDES_TYPE_DATA, &data_buf)?;
        write_frame(cbs, VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA, &[])?;

        if bin_data {
            if let VlcPreparserMsgBody::Res(res) = msg.body() {
                for att in &res.attachments {
                    let mut att_buf = Vec::new();
                    encode_attachment(&mut att_buf, att)?;
                    write_frame(cbs, VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT, &att_buf)?;
                }
                if let Some(pic) = &res.pic {
                    let mut pic_buf = Vec::new();
                    encode_picture(&mut pic_buf, pic)?;
                    write_frame(cbs, VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT, &pic_buf)?;
                }
            }
            write_frame(cbs, VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT, &[])?;
        }

        Ok(())
    }

    fn deserialize(
        &mut self,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        bin_data: bool,
    ) -> VlcResult<VlcPreparserMsg> {
        if self.closed {
            return Err(VlcError::Generic("serdes is closed".into()));
        }

        let (tag, payload) = read_frame(cbs)?;
        if tag != VLC_PREPARSER_MSG_SERDES_TYPE_DATA {
            return Err(VlcError::InvalidArg(format!(
                "expected DATA frame (0x1), got 0x{tag:x}"
            )));
        }

        let mut reader = SliceReader::new(&payload);
        let msg_type = VlcPreparserMsgType::try_from(reader.read_u8()?)?;
        let req_type = VlcPreparserMsgReqType::try_from(reader.read_u8()?)?;

        let mut msg = match msg_type {
            VlcPreparserMsgType::Req => {
                let req = decode_req(&mut reader, req_type)?;
                VlcPreparserMsg::from_req(req)
            }
            VlcPreparserMsgType::Res => {
                let res = decode_res(&mut reader, req_type)?;
                VlcPreparserMsg::from_res(res)
            }
        };

        if !reader.is_empty() {
            return Err(VlcError::InvalidArg(
                "trailing bytes in preparser DATA frame".into(),
            ));
        }

        // Consume until END_DATA.
        loop {
            let (end_tag, _) = read_frame(cbs)?;
            if end_tag == VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA {
                break;
            }
            if end_tag != VLC_PREPARSER_MSG_SERDES_TYPE_DATA {
                return Err(VlcError::InvalidArg(format!(
                    "unexpected frame tag 0x{end_tag:x} before END_DATA"
                )));
            }
        }

        if bin_data {
            loop {
                let (att_tag, att_payload) = read_frame(cbs)?;
                if att_tag == VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT {
                    break;
                }
                if att_tag != VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ATTACHMENT or END_ATTACHMENT frame, got 0x{att_tag:x}"
                    )));
                }
                if let Some(res) = msg.as_res_mut() {
                    let mut att_reader = SliceReader::new(&att_payload);
                    match res.res_type {
                        VlcPreparserMsgReqType::Parse => {
                            let att = decode_attachment(&mut att_reader)?;
                            res.attachments.push(att);
                        }
                        VlcPreparserMsgReqType::Thumbnail => {
                            let pic = decode_picture(&mut att_reader)?;
                            res.pic = Some(pic);
                        }
                        VlcPreparserMsgReqType::ThumbnailToFiles => {}
                    }
                }
            }
        }

        Ok(msg)
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

fn write_frame(cbs: &mut dyn VlcPreparserMsgSerdesCbs, tag: u8, payload: &[u8]) -> VlcResult<()> {
    let len = u32::try_from(payload.len()).map_err(|_| {
        VlcError::InvalidArg("serdes frame payload exceeds u32::MAX".into())
    })?;
    let mut header = [0u8; 5];
    header[0] = tag;
    header[1..5].copy_from_slice(&len.to_le_bytes());
    cbs.write_all_exact(&header)?;
    if !payload.is_empty() {
        cbs.write_all_exact(payload)?;
    }
    Ok(())
}

fn read_frame(cbs: &mut dyn VlcPreparserMsgSerdesCbs) -> VlcResult<(u8, Vec<u8>)> {
    let mut header = [0u8; 5];
    cbs.read_exact_buf(&mut header)?;
    let tag = header[0];
    let valid_mask = VLC_PREPARSER_MSG_SERDES_TYPE_DATA
        | VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT
        | VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA
        | VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT;
    if tag == 0 || (tag & !valid_mask) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid serdes frame tag: 0x{tag:x}"
        )));
    }
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > MAX_SERDES_FRAME_BYTES {
        return Err(VlcError::InvalidArg(format!(
            "serdes frame length {len} exceeds maximum {MAX_SERDES_FRAME_BYTES}"
        )));
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        cbs.read_exact_buf(&mut payload)?;
    }
    Ok((tag, payload))
}

struct SliceReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn is_empty(&self) -> bool {
        self.pos >= self.data.len()
    }

    fn read_bytes(&mut self, len: usize) -> VlcResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| VlcError::InvalidArg("integer overflow in frame reader".into()))?;
        if end > self.data.len() {
            return Err(VlcError::Eof);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> VlcResult<u8> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_bool(&mut self) -> VlcResult<bool> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(VlcError::InvalidArg(format!("invalid bool byte: {v}"))),
        }
    }

    fn read_i32(&mut self) -> VlcResult<i32> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u32(&mut self) -> VlcResult<u32> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i64(&mut self) -> VlcResult<i64> {
        let b = self.read_bytes(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_f64(&mut self) -> VlcResult<f64> {
        let b = self.read_bytes(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_string(&mut self) -> VlcResult<String> {
        let len = self.read_u32()? as usize;
        let bytes = self.read_bytes(len)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 string: {e}")))
    }

    fn read_opt_string(&mut self) -> VlcResult<Option<String>> {
        if self.read_bool()? {
            Ok(Some(self.read_string()?))
        } else {
            Ok(None)
        }
    }

    fn read_blob(&mut self) -> VlcResult<Vec<u8>> {
        let len = self.read_u32()? as usize;
        Ok(self.read_bytes(len)?.to_vec())
    }
}

fn encode_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}

fn encode_bool(out: &mut Vec<u8>, v: bool) {
    out.push(u8::from(v));
}

fn encode_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_i64(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_len(out: &mut Vec<u8>, len: usize) -> VlcResult<()> {
    let n = u32::try_from(len)
        .map_err(|_| VlcError::InvalidArg("encoded length exceeds u32::MAX".into()))?;
    encode_u32(out, n);
    Ok(())
}

fn encode_string(out: &mut Vec<u8>, s: &str) -> VlcResult<()> {
    encode_len(out, s.len())?;
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn encode_opt_string(out: &mut Vec<u8>, s: Option<&str>) -> VlcResult<()> {
    match s {
        Some(val) => {
            encode_bool(out, true);
            encode_string(out, val)?;
        }
        None => encode_bool(out, false),
    }
    Ok(())
}

fn encode_blob(out: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    encode_len(out, data.len())?;
    out.extend_from_slice(data);
    Ok(())
}

fn encode_thumbnailer_arg(out: &mut Vec<u8>, arg: &VlcThumbnailerArg) {
    match arg.seek.target {
        VlcThumbnailerSeekTarget::None => encode_u8(out, 0),
        VlcThumbnailerSeekTarget::Time(t) => {
            encode_u8(out, 1);
            encode_i64(out, t);
        }
        VlcThumbnailerSeekTarget::Pos(p) => {
            encode_u8(out, 2);
            encode_f64(out, p);
        }
    }
    encode_u8(out, arg.seek.speed as u8);
    encode_bool(out, arg.hw_dec);
}

fn decode_thumbnailer_arg(r: &mut SliceReader<'_>) -> VlcResult<VlcThumbnailerArg> {
    let target = match r.read_u8()? {
        0 => VlcThumbnailerSeekTarget::None,
        1 => VlcThumbnailerSeekTarget::Time(r.read_i64()?),
        2 => VlcThumbnailerSeekTarget::Pos(r.read_f64()?),
        v => {
            return Err(VlcError::InvalidArg(format!(
                "unknown thumbnailer seek target: {v}"
            )));
        }
    };
    let speed = VlcThumbnailerSeekSpeed::try_from(r.read_u8()?)?;
    let hw_dec = r.read_bool()?;
    Ok(VlcThumbnailerArg {
        seek: VlcThumbnailerSeek { target, speed },
        hw_dec,
    })
}

fn encode_req(out: &mut Vec<u8>, req: &VlcPreparserMsgReq) -> VlcResult<()> {
    encode_opt_string(out, req.uri.as_deref())?;
    match req.req_type {
        VlcPreparserMsgReqType::Parse => {
            encode_i32(out, req.options);
        }
        VlcPreparserMsgReqType::Thumbnail => {
            encode_thumbnailer_arg(out, &req.arg);
        }
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            encode_thumbnailer_arg(out, &req.arg);
            encode_len(out, req.outputs_path.len())?;
            for path in &req.outputs_path {
                encode_string(out, path)?;
            }
            encode_len(out, req.outputs.len())?;
            for o in &req.outputs {
                encode_u8(out, o.format as u8);
                encode_i32(out, o.width);
                encode_i32(out, o.height);
                encode_bool(out, o.crop);
                encode_opt_string(out, o.file_path.as_deref())?;
                encode_u32(out, o.creat_mode);
            }
        }
    }
    Ok(())
}

fn decode_req(
    r: &mut SliceReader<'_>,
    req_type: VlcPreparserMsgReqType,
) -> VlcResult<VlcPreparserMsgReq> {
    let mut req = VlcPreparserMsgReq::new(req_type);
    req.uri = r.read_opt_string()?;
    match req_type {
        VlcPreparserMsgReqType::Parse => {
            req.options = r.read_i32()?;
        }
        VlcPreparserMsgReqType::Thumbnail => {
            req.arg = decode_thumbnailer_arg(r)?;
        }
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            req.arg = decode_thumbnailer_arg(r)?;
            let path_count = r.read_u32()? as usize;
            req.outputs_path.reserve(path_count.min(1024));
            for _ in 0..path_count {
                req.outputs_path.push(r.read_string()?);
            }
            let out_count = r.read_u32()? as usize;
            req.outputs.reserve(out_count.min(1024));
            for _ in 0..out_count {
                let format = VlcThumbnailerFormat::try_from(r.read_u8()?)?;
                let width = r.read_i32()?;
                let height = r.read_i32()?;
                let crop = r.read_bool()?;
                let file_path = r.read_opt_string()?;
                let creat_mode = r.read_u32()?;
                req.outputs.push(VlcThumbnailerOutput {
                    format,
                    width,
                    height,
                    crop,
                    file_path,
                    creat_mode,
                });
            }
        }
    }
    Ok(req)
}

fn encode_es_category(cat: EsCategory) -> u8 {
    match cat {
        EsCategory::Unknown => 0,
        EsCategory::Video => 1,
        EsCategory::Audio => 2,
        EsCategory::Spu => 3,
        EsCategory::Data => 4,
    }
}

fn decode_es_category(v: u8) -> VlcResult<EsCategory> {
    match v {
        0 => Ok(EsCategory::Unknown),
        1 => Ok(EsCategory::Video),
        2 => Ok(EsCategory::Audio),
        3 => Ok(EsCategory::Spu),
        4 => Ok(EsCategory::Data),
        _ => Err(VlcError::InvalidArg(format!("unknown EsCategory: {v}"))),
    }
}

fn encode_input_item(out: &mut Vec<u8>, item: &VlcInputItem) -> VlcResult<()> {
    encode_string(out, &item.uri)?;
    encode_string(out, &item.name)?;
    encode_i64(out, item.duration);
    let mut entries: Vec<(&String, &String)> = item.meta.fields.iter().collect();
    entries.sort_by(|(a, _), (b, _)| a.cmp(b));
    encode_len(out, entries.len())?;
    for (k, v) in entries {
        encode_string(out, k)?;
        encode_string(out, v)?;
    }
    encode_len(out, item.es_categories.len())?;
    for &cat in &item.es_categories {
        encode_u8(out, encode_es_category(cat));
    }
    Ok(())
}

fn decode_input_item(r: &mut SliceReader<'_>) -> VlcResult<VlcInputItem> {
    let uri = r.read_string()?;
    let name = r.read_string()?;
    let duration = r.read_i64()?;
    let meta_count = r.read_u32()? as usize;
    let mut meta = VlcMeta::new();
    for _ in 0..meta_count {
        let k = r.read_string()?;
        let v = r.read_string()?;
        meta.set(k, v);
    }
    let es_count = r.read_u32()? as usize;
    let mut es_categories = Vec::with_capacity(es_count.min(256));
    for _ in 0..es_count {
        es_categories.push(decode_es_category(r.read_u8()?)?);
    }
    Ok(VlcInputItem {
        uri,
        name,
        duration,
        meta,
        es_categories,
    })
}

fn encode_subtree(out: &mut Vec<u8>, node: &VlcInputItemNode, depth: usize) -> VlcResult<()> {
    if depth >= MAX_SUBTREE_DEPTH {
        return Err(VlcError::InvalidArg(
            "input item subtree exceeds maximum depth".into(),
        ));
    }
    match &node.item {
        Some(item) => {
            encode_bool(out, true);
            encode_input_item(out, item)?;
        }
        None => encode_bool(out, false),
    }
    encode_len(out, node.children.len())?;
    for child in &node.children {
        encode_subtree(out, child, depth + 1)?;
    }
    Ok(())
}

fn decode_subtree(r: &mut SliceReader<'_>, depth: usize) -> VlcResult<VlcInputItemNode> {
    if depth >= MAX_SUBTREE_DEPTH {
        return Err(VlcError::InvalidArg(
            "input item subtree exceeds maximum depth".into(),
        ));
    }
    let item = if r.read_bool()? {
        Some(decode_input_item(r)?)
    } else {
        None
    };
    let child_count = r.read_u32()? as usize;
    let mut children = Vec::with_capacity(child_count.min(256));
    for _ in 0..child_count {
        children.push(decode_subtree(r, depth + 1)?);
    }
    Ok(VlcInputItemNode { item, children })
}

fn encode_res(out: &mut Vec<u8>, res: &VlcPreparserMsgRes) -> VlcResult<()> {
    encode_i32(out, res.status);
    match &res.item {
        Some(item) => {
            encode_bool(out, true);
            encode_input_item(out, item)?;
        }
        None => encode_bool(out, false),
    }
    match res.res_type {
        VlcPreparserMsgReqType::Parse => match &res.subtree {
            Some(tree) => {
                encode_bool(out, true);
                encode_subtree(out, tree, 0)?;
            }
            None => encode_bool(out, false),
        },
        VlcPreparserMsgReqType::Thumbnail => {}
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            encode_len(out, res.result.len())?;
            for &ok in &res.result {
                encode_bool(out, ok);
            }
        }
    }
    Ok(())
}

fn decode_res(
    r: &mut SliceReader<'_>,
    res_type: VlcPreparserMsgReqType,
) -> VlcResult<VlcPreparserMsgRes> {
    let mut res = VlcPreparserMsgRes::new(res_type);
    res.status = r.read_i32()?;
    if r.read_bool()? {
        res.item = Some(decode_input_item(r)?);
    }
    match res_type {
        VlcPreparserMsgReqType::Parse => {
            if r.read_bool()? {
                res.subtree = Some(Box::new(decode_subtree(r, 0)?));
            }
        }
        VlcPreparserMsgReqType::Thumbnail => {}
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            let count = r.read_u32()? as usize;
            res.result.reserve(count.min(1024));
            for _ in 0..count {
                res.result.push(r.read_bool()?);
            }
        }
    }
    Ok(res)
}

fn encode_attachment(out: &mut Vec<u8>, att: &VlcInputAttachment) -> VlcResult<()> {
    encode_string(out, &att.name)?;
    encode_string(out, &att.mime)?;
    encode_string(out, &att.description)?;
    encode_blob(out, &att.data)
}

fn decode_attachment(r: &mut SliceReader<'_>) -> VlcResult<VlcInputAttachment> {
    Ok(VlcInputAttachment {
        name: r.read_string()?,
        mime: r.read_string()?,
        description: r.read_string()?,
        data: r.read_blob()?,
    })
}

fn encode_picture(out: &mut Vec<u8>, pic: &VlcPicture) -> VlcResult<()> {
    encode_u32(out, pic.chroma.0);
    encode_u32(out, pic.width);
    encode_u32(out, pic.height);
    encode_i64(out, pic.date);
    encode_len(out, pic.planes.len())?;
    for plane in &pic.planes {
        encode_blob(out, &plane.data)?;
        encode_len(out, plane.lines)?;
        encode_len(out, plane.pitch)?;
        encode_len(out, plane.pixel_pitch)?;
        encode_len(out, plane.visible_lines)?;
        encode_len(out, plane.visible_pitch)?;
    }
    Ok(())
}

fn decode_picture(r: &mut SliceReader<'_>) -> VlcResult<VlcPicture> {
    let chroma = VlcFourcc(r.read_u32()?);
    let width = r.read_u32()?;
    let height = r.read_u32()?;
    let date = r.read_i64()?;
    let plane_count = r.read_u32()? as usize;
    let mut planes = Vec::with_capacity(plane_count.min(16));
    for _ in 0..plane_count {
        planes.push(VlcPicturePlane {
            data: r.read_blob()?,
            lines: r.read_u32()? as usize,
            pitch: r.read_u32()? as usize,
            pixel_pitch: r.read_u32()? as usize,
            visible_lines: r.read_u32()? as usize,
            visible_pitch: r.read_u32()? as usize,
        });
    }
    Ok(VlcPicture {
        chroma,
        width,
        height,
        date,
        planes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_enum_conversions() {
        assert_eq!(VLC_PREPARSER_MSG_SERDES_TYPE_DATA, 0x1);
        assert_eq!(VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT, 0x2);
        assert_eq!(VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA, 0x4);
        assert_eq!(VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT, 0x8);

        assert_eq!(
            VlcPreparserMsgReqType::try_from(0),
            Ok(VLC_PREPARSER_MSG_REQ_TYPE_PARSE)
        );
        assert_eq!(
            VlcPreparserMsgReqType::try_from(1),
            Ok(VLC_PREPARSER_MSG_REQ_TYPE_THUMBNAIL)
        );
        assert_eq!(
            VlcPreparserMsgReqType::try_from(2),
            Ok(VLC_PREPARSER_MSG_REQ_TYPE_THUMBNAIL_TO_FILES)
        );
        assert!(VlcPreparserMsgReqType::try_from(9).is_err());

        assert_eq!(
            VlcPreparserMsgType::try_from(0),
            Ok(VLC_PREPARSER_MSG_TYPE_REQ)
        );
        assert_eq!(
            VlcPreparserMsgType::try_from(1),
            Ok(VLC_PREPARSER_MSG_TYPE_RES)
        );
        assert!(VlcPreparserMsgType::try_from(3).is_err());
        assert_eq!(
            VlcThumbnailerFormat::try_from(4),
            Ok(VlcThumbnailerFormat::Argb)
        );
    }

    #[test]
    fn test_msg_init_and_clean() {
        let mut msg = VlcPreparserMsg::init(
            VLC_PREPARSER_MSG_TYPE_REQ,
            VLC_PREPARSER_MSG_REQ_TYPE_PARSE,
        );
        assert_eq!(msg.msg_type(), VlcPreparserMsgType::Req);
        assert_eq!(msg.req_type(), VlcPreparserMsgReqType::Parse);
        if let Some(req) = msg.as_req_mut() {
            req.uri = Some("file:///media/sample.mkv".to_string());
            req.options = 0x3001;
        }
        vlc_preparser_msg_Clean(&mut msg);
        let req = msg.as_req().expect("still a request after clean");
        assert!(req.uri.is_none());
        assert_eq!(req.options, 0);

        vlc_preparser_msg_Init(
            &mut msg,
            VLC_PREPARSER_MSG_TYPE_RES,
            VLC_PREPARSER_MSG_REQ_TYPE_THUMBNAIL,
        );
        assert_eq!(msg.msg_type(), VlcPreparserMsgType::Res);
        assert_eq!(msg.req_type(), VlcPreparserMsgReqType::Thumbnail);
        assert!(msg.as_res().is_some());
    }

    #[test]
    fn test_serdes_roundtrip_parse_request_and_response() {
        let pipe = VecSerdesCbs::new();
        let mut serdes = vlc_preparser_msg_serdes_Create(Box::new(pipe), true);

        let req_msg = VlcPreparserMsg::from_req(VlcPreparserMsgReq::new_parse(
            "file:///tmp/movie.mp4",
            0x2001,
        ));
        vlc_preparser_msg_serdes_Serialize(&mut serdes, &req_msg).expect("serialize req");

        let mut decoded_req = VlcPreparserMsg::init(
            VLC_PREPARSER_MSG_TYPE_REQ,
            VLC_PREPARSER_MSG_REQ_TYPE_PARSE,
        );
        vlc_preparser_msg_serdes_Deserialize(&mut serdes, &mut decoded_req)
            .expect("deserialize req");
        assert_eq!(decoded_req, req_msg);

        let mut meta = VlcMeta::new();
        meta.set("title", "MediaStrike Demo");
        meta.set("artist", "VideoLAN");

        let res = VlcPreparserMsgRes {
            res_type: VlcPreparserMsgReqType::Parse,
            attachments: vec![VlcInputAttachment {
                name: "cover.png".into(),
                mime: "image/png".into(),
                description: "Front cover".into(),
                data: vec![0x89, 0x50, 0x4E, 0x47],
            }],
            subtree: Some(Box::new(VlcInputItemNode {
                item: None,
                children: vec![VlcInputItemNode {
                    item: Some(VlcInputItem {
                        uri: "file:///tmp/movie.mp4#track1".into(),
                        name: "Track 1".into(),
                        duration: vlc_tick_from_sec(120),
                        meta: meta.clone(),
                        es_categories: vec![EsCategory::Video, EsCategory::Audio],
                    }),
                    children: Vec::new(),
                }],
            })),
            pic: None,
            result: Vec::new(),
            status: 0,
            item: Some(VlcInputItem {
                uri: "file:///tmp/movie.mp4".into(),
                name: "movie.mp4".into(),
                duration: vlc_tick_from_ms(120_500),
                meta,
                es_categories: vec![EsCategory::Video],
            }),
        };
        let res_msg = VlcPreparserMsg::from_res(res);
        vlc_preparser_msg_serdes_Serialize(&mut serdes, &res_msg).expect("serialize res");

        let mut decoded_res = VlcPreparserMsg::init(
            VLC_PREPARSER_MSG_TYPE_RES,
            VLC_PREPARSER_MSG_REQ_TYPE_PARSE,
        );
        vlc_preparser_msg_serdes_Deserialize(&mut serdes, &mut decoded_res)
            .expect("deserialize res");
        assert_eq!(decoded_res, res_msg);
        assert!(decoded_res.as_res().unwrap().status_result().is_ok());

        vlc_preparser_msg_serdes_Delete(serdes);
    }

    #[test]
    fn test_serdes_roundtrip_thumbnail_and_to_files() {
        let mut serdes = vlc_preparser_msg_serdes_Create(Box::new(VecSerdesCbs::new()), true);

        let thumb_res = VlcPreparserMsg::from_res(VlcPreparserMsgRes {
            res_type: VlcPreparserMsgReqType::Thumbnail,
            pic: Some(VlcPicture {
                chroma: VlcFourcc::from_bytes(*b"RGBA"),
                width: 2,
                height: 2,
                date: vlc_tick_from_sec(5),
                planes: vec![VlcPicturePlane {
                    data: vec![255; 16],
                    lines: 2,
                    pitch: 8,
                    pixel_pitch: 4,
                    visible_lines: 2,
                    visible_pitch: 8,
                }],
            }),
            status: 0,
            ..VlcPreparserMsgRes::default()
        });
        serdes.serialize(&thumb_res).expect("serialize thumb");
        let out_thumb = serdes.deserialize().expect("deserialize thumb");
        assert_eq!(out_thumb, thumb_res);

        let to_files_req = VlcPreparserMsg::from_req(VlcPreparserMsgReq::new_thumbnail_to_files(
            "file:///tmp/clip.webm",
            VlcThumbnailerArg {
                seek: VlcThumbnailerSeek {
                    target: VlcThumbnailerSeekTarget::Pos(0.25),
                    speed: VlcThumbnailerSeekSpeed::Fast,
                },
                hw_dec: true,
            },
            vec![VlcThumbnailerOutput {
                format: VlcThumbnailerFormat::Webp,
                width: 320,
                height: 180,
                crop: true,
                file_path: Some("/tmp/thumb.webp".into()),
                creat_mode: 0o644,
            }],
        ));
        serdes.serialize(&to_files_req).expect("serialize to_files req");
        let out_req = serdes.deserialize().expect("deserialize to_files req");
        assert_eq!(out_req, to_files_req);

        let to_files_res = VlcPreparserMsg::from_res(VlcPreparserMsgRes {
            res_type: VlcPreparserMsgReqType::ThumbnailToFiles,
            result: vec![true, false],
            status: 0,
            ..VlcPreparserMsgRes::default()
        });
        serdes.serialize(&to_files_res).expect("serialize to_files res");
        let out_res = serdes.deserialize().expect("deserialize to_files res");
        assert_eq!(out_res, to_files_res);
    }

    #[test]
    fn test_serdes_error_paths() {
        let mut empty_serdes =
            vlc_preparser_msg_serdes_Create(Box::new(VecSerdesCbs::new()), false);
        assert_eq!(empty_serdes.deserialize(), Err(VlcError::Eof));

        let mut no_ops = VlcPreparserMsgSerdes {
            ops: None,
            owner: VlcPreparserMsgSerdesOwner {
                cbs: Box::new(VecSerdesCbs::new()),
                bin_data: false,
            },
        };
        let msg = VlcPreparserMsg::init(
            VLC_PREPARSER_MSG_TYPE_REQ,
            VLC_PREPARSER_MSG_REQ_TYPE_PARSE,
        );
        assert!(matches!(no_ops.serialize(&msg), Err(VlcError::Generic(_))));
        assert!(matches!(no_ops.deserialize(), Err(VlcError::Generic(_))));

        let bad_bytes = vec![0xFF, 0, 0, 0, 0];
        let mut bad_serdes = vlc_preparser_msg_serdes_Create(
            Box::new(VecSerdesCbs::from_bytes(bad_bytes)),
            false,
        );
        assert!(matches!(
            bad_serdes.deserialize(),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
