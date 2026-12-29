//! Pure-Rust port of `videolan/vlc` `src/preparser/ipc.c`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Upstream copyright: © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream authors: Gabriel Lafond Thenaille <gabriel@videolabs.io>

use std::fmt;

use crate::prelude::*;

/// Serdes frame type bitmask: serialized message data payload.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_DATA: u32 = 0x1;
/// Serdes frame type bitmask: binary attachment payload.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_ATTACHMENT: u32 = 0x2;
/// Serdes frame type bitmask: end of data stream.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_DATA: u32 = 0x4;
/// Serdes frame type bitmask: end of attachments stream.
pub const VLC_PREPARSER_MSG_SERDES_TYPE_END_ATTACHMENT: u32 = 0x8;

/// C-compatible message kind constant for request messages.
pub const VLC_PREPARSER_MSG_TYPE_REQ: i32 = 0;
/// C-compatible message kind constant for response messages.
pub const VLC_PREPARSER_MSG_TYPE_RES: i32 = 1;

/// Preparser IPC request types (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPreparserMsgReqType {
    /// Request emitted by `vlc_preparser_req_NewParse`.
    #[default]
    Parse = 0,
    /// Request emitted by `vlc_preparser_req_NewThumbnail`.
    Thumbnail = 1,
    /// Request emitted by `vlc_preparser_req_NewThumbnailToFiles`.
    ThumbnailToFiles = 2,
}

/// Top-level message kind (`VLC_PREPARSER_MSG_TYPE_REQ` / `RES`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPreparserMsgType {
    #[default]
    Req = 0,
    Res = 1,
}

impl TryFrom<i32> for VlcPreparserMsgType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VLC_PREPARSER_MSG_TYPE_REQ => Ok(Self::Req),
            VLC_PREPARSER_MSG_TYPE_RES => Ok(Self::Res),
            other => Err(VlcError::InvalidArg(format!(
                "invalid preparser msg_type: {other}"
            ))),
        }
    }
}

/// Seek mode for thumbnailer requests (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum VlcThumbnailerSeekTarget {
    /// Don't seek (default).
    #[default]
    None,
    /// Seek by timestamp.
    Time(VlcTick),
    /// Seek by normalized position.
    Pos(f64),
}

/// Seek speed preference (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcThumbnailerSeekSpeed {
    /// Precise, but potentially slow.
    #[default]
    Precise,
    /// Fast, but potentially imprecise.
    Fast,
}

/// Seek configuration inside `VlcThumbnailerArg`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerSeek {
    pub target: VlcThumbnailerSeekTarget,
    pub speed: VlcThumbnailerSeekSpeed,
}

/// Thumbnailer arguments (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    pub hw_dec: bool,
}

/// Thumbnailer output format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcThumbnailerFormat {
    #[default]
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

/// Thumbnailer file output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: Option<String>,
    pub creat_mode: u32,
}

/// Self-contained representation of `input_attachment_t` carried in IPC responses.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPreparserAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Self-contained representation of `input_item_t` carried in IPC responses.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

/// Self-contained representation of `input_item_node_t` subtree carried in IPC responses.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserInputItemNode {
    pub item: Option<VlcPreparserInputItem>,
    pub children: Vec<VlcPreparserInputItemNode>,
}

/// Self-contained representation of `picture_t` carried in thumbnail IPC responses.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPreparserPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Preparser IPC request (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsgReq {
    pub req_type: VlcPreparserMsgReqType,
    pub options: i32,
    pub arg: VlcThumbnailerArg,
    pub outputs_path: Vec<String>,
    pub outputs: Vec<VlcThumbnailerOutput>,
    pub uri: Option<String>,
}

impl VlcPreparserMsgReq {
    /// Initializes a request struct matching `vlc_preparser_msg_Init` for `VLC_PREPARSER_MSG_TYPE_REQ`.
    pub fn new(req_type: VlcPreparserMsgReqType) -> Self {
        Self {
            req_type,
            options: 0,
            arg: VlcThumbnailerArg {
                seek: VlcThumbnailerSeek {
                    target: VlcThumbnailerSeekTarget::None,
                    speed: VlcThumbnailerSeekSpeed::Precise,
                },
                hw_dec: false,
            },
            outputs_path: Vec::new(),
            outputs: Vec::new(),
            uri: None,
        }
    }

    /// Cleans all dynamically allocated fields matching `vlc_preparser_msg_Clean`.
    pub fn clean(&mut self) {
        self.outputs.clear();
        self.outputs_path.clear();
        self.uri = None;
    }
}

/// Preparser IPC response (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsgRes {
    pub req_type: VlcPreparserMsgReqType,
    pub attachments: Vec<VlcPreparserAttachment>,
    pub subtree: Option<Box<VlcPreparserInputItemNode>>,
    pub pic: Option<VlcPreparserPicture>,
    pub result: Vec<bool>,
    pub status: i32,
    pub item: Option<VlcPreparserInputItem>,
}

impl Default for VlcPreparserMsgRes {
    fn default() -> Self {
        Self::new(VlcPreparserMsgReqType::Parse)
    }
}

impl VlcPreparserMsgRes {
    /// Initializes a response struct matching `vlc_preparser_msg_Init` for `VLC_PREPARSER_MSG_TYPE_RES`.
    pub fn new(req_type: VlcPreparserMsgReqType) -> Self {
        Self {
            req_type,
            attachments: Vec::new(),
            subtree: None,
            pic: None,
            result: Vec::new(),
            status: -1,
            item: None,
        }
    }

    /// Cleans all dynamically allocated fields matching `vlc_preparser_msg_Clean`.
    pub fn clean(&mut self) {
        self.attachments.clear();
        self.subtree = None;
        self.pic = None;
        self.result.clear();
        self.item = None;
    }
}

/// Message body union (`req` vs `res` in `struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPreparserMsgPayload {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

/// Preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsg {
    pub msg_type: VlcPreparserMsgType,
    pub req_type: VlcPreparserMsgReqType,
    pub payload: VlcPreparserMsgPayload,
}

impl VlcPreparserMsg {
    /// Creates and initializes a `VlcPreparserMsg` (`vlc_preparser_msg_Init`).
    pub fn init(msg_type: VlcPreparserMsgType, req_type: VlcPreparserMsgReqType) -> Self {
        let payload = match msg_type {
            VlcPreparserMsgType::Req => VlcPreparserMsgPayload::Req(VlcPreparserMsgReq::new(req_type)),
            VlcPreparserMsgType::Res => VlcPreparserMsgPayload::Res(VlcPreparserMsgRes::new(req_type)),
        };
        Self {
            msg_type,
            req_type,
            payload,
        }
    }

    /// Releases/clears all owned fields inside the message (`vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        match &mut self.payload {
            VlcPreparserMsgPayload::Req(req) => req.clean(),
            VlcPreparserMsgPayload::Res(res) => res.clean(),
        }
    }

    /// Returns a reference to the request payload if this is a request message.
    pub fn as_req(&self) -> Option<&VlcPreparserMsgReq> {
        match &self.payload {
            VlcPreparserMsgPayload::Req(req) => Some(req),
            VlcPreparserMsgPayload::Res(_) => None,
        }
    }

    /// Returns a mutable reference to the request payload if this is a request message.
    pub fn as_req_mut(&mut self) -> Option<&mut VlcPreparserMsgReq> {
        match &mut self.payload {
            VlcPreparserMsgPayload::Req(req) => Some(req),
            VlcPreparserMsgPayload::Res(_) => None,
        }
    }

    /// Returns a reference to the response payload if this is a response message.
    pub fn as_res(&self) -> Option<&VlcPreparserMsgRes> {
        match &self.payload {
            VlcPreparserMsgPayload::Res(res) => Some(res),
            VlcPreparserMsgPayload::Req(_) => None,
        }
    }

    /// Returns a mutable reference to the response payload if this is a response message.
    pub fn as_res_mut(&mut self) -> Option<&mut VlcPreparserMsgRes> {
        match &mut self.payload {
            VlcPreparserMsgPayload::Res(res) => Some(res),
            VlcPreparserMsgPayload::Req(_) => None,
        }
    }
}

/// Initializes an existing `VlcPreparserMsg` in place, matching `vlc_preparser_msg_Init`.
pub fn vlc_preparser_msg_Init(
    msg: &mut VlcPreparserMsg,
    msg_type: i32,
    req_type: VlcPreparserMsgReqType,
) -> VlcResult<()> {
    let parsed_type = VlcPreparserMsgType::try_from(msg_type)?;
    *msg = VlcPreparserMsg::init(parsed_type, req_type);
    Ok(())
}

/// Cleans all memory/fields held by `msg`, matching `vlc_preparser_msg_Clean`.
pub fn vlc_preparser_msg_Clean(msg: &mut VlcPreparserMsg) {
    msg.clean();
}

/// Transport I/O callbacks (`struct vlc_preparser_msg_serdes_cbs`).
pub trait VlcPreparserMsgSerdesCbs {
    /// Write `data` to the transport, returning the number of bytes written.
    fn write(&mut self, data: &[u8]) -> VlcResult<usize>;
    /// Read bytes from the transport into `data`, returning the number of bytes read.
    fn read(&mut self, data: &mut [u8]) -> VlcResult<usize>;
}

/// Serializer/deserializer module operations (`struct vlc_preparser_msg_serdes_operations`).
pub trait VlcPreparserMsgSerdesOperations {
    /// Serialize `msg` and push bytes through `cbs.write`.
    fn serialize(
        &mut self,
        msg: &VlcPreparserMsg,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
    ) -> VlcResult<()>;

    /// Deserialize a `VlcPreparserMsg` by pulling bytes through `cbs.read`.
    fn deserialize(
        &mut self,
        cbs: &mut dyn VlcPreparserMsgSerdesCbs,
    ) -> VlcResult<VlcPreparserMsg>;

    /// Close the serializer/deserializer and release internal resources.
    fn close(&mut self) {}
}

/// Descriptor for a `"preparser msg serdes"` module candidate.
///
/// Mirrors `vlc_module_match("preparser msg serdes", "any", true, ...)` and
/// `vlc_preparser_msg_serdes_module`.
pub type VlcPreparserMsgSerdesActivate =
    fn(bin_data: bool) -> VlcResult<Box<dyn VlcPreparserMsgSerdesOperations>>;

pub struct VlcPreparserMsgSerdesModule {
    pub name: &'static str,
    pub activate: Option<VlcPreparserMsgSerdesActivate>,
}

impl fmt::Debug for VlcPreparserMsgSerdesModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPreparserMsgSerdesModule")
            .field("name", &self.name)
            .field("has_activate", &self.activate.is_some())
            .finish()
    }
}

/// Active preparser message serializer/deserializer (`struct vlc_preparser_msg_serdes`).
pub struct VlcPreparserMsgSerdes {
    ops: Option<Box<dyn VlcPreparserMsgSerdesOperations>>,
    cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
    pub bin_data: bool,
    pub module_name: &'static str,
}

impl VlcPreparserMsgSerdes {
    /// Probes `modules` in order and creates a `VlcPreparserMsgSerdes` from the
    /// first `"preparser msg serdes"` module that activates with `Ok`.
    ///
    /// Mirrors `vlc_preparser_msg_serdes_Create` in `src/preparser/ipc.c`.
    pub fn create(
        modules: &[VlcPreparserMsgSerdesModule],
        cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
        bin_data: bool,
    ) -> VlcResult<Self> {
        let mut last_err: Option<VlcError> = None;

        for module in modules {
            let Some(cb) = module.activate else {
                continue;
            };
            match cb(bin_data) {
                Ok(ops) => {
                    return Ok(Self {
                        ops: Some(ops),
                        cbs,
                        bin_data,
                        module_name: module.name,
                    });
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            VlcError::NotFound("no matching preparser msg serdes module".to_string())
        }))
    }

    /// Serializes `msg` using the active serdes module (`vlc_preparser_msg_serdes_Serialize`).
    pub fn serialize(&mut self, msg: &VlcPreparserMsg) -> VlcResult<()> {
        let Some(ops) = self.ops.as_mut() else {
            return Err(VlcError::Generic("serdes already closed".to_string()));
        };
        ops.serialize(msg, self.cbs.as_mut())
    }

    /// Deserializes a `VlcPreparserMsg` using the active serdes module (`vlc_preparser_msg_serdes_Deserialize`).
    pub fn deserialize(&mut self) -> VlcResult<VlcPreparserMsg> {
        let Some(ops) = self.ops.as_mut() else {
            return Err(VlcError::Generic("serdes already closed".to_string()));
        };
        ops.deserialize(self.cbs.as_mut())
    }

    /// Closes the serdes instance (`vlc_preparser_msg_serdes_Delete`).
    pub fn close(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
    }

    /// Returns a reference to the underlying callbacks.
    pub fn cbs(&self) -> &dyn VlcPreparserMsgSerdesCbs {
        self.cbs.as_ref()
    }

    /// Returns a mutable reference to the underlying callbacks.
    pub fn cbs_mut(&mut self) -> &mut dyn VlcPreparserMsgSerdesCbs {
        self.cbs.as_mut()
    }
}

impl Drop for VlcPreparserMsgSerdes {
    fn drop(&mut self) {
        self.close();
    }
}

/// Creates a `VlcPreparserMsgSerdes`, matching `vlc_preparser_msg_serdes_Create`.
pub fn vlc_preparser_msg_serdes_Create(
    modules: &[VlcPreparserMsgSerdesModule],
    cbs: Box<dyn VlcPreparserMsgSerdesCbs>,
    bin_data: bool,
) -> VlcResult<VlcPreparserMsgSerdes> {
    VlcPreparserMsgSerdes::create(modules, cbs, bin_data)
}

/// Serializes `msg`, matching `vlc_preparser_msg_serdes_Serialize`.
pub fn vlc_preparser_msg_serdes_Serialize(
    serdes: &mut VlcPreparserMsgSerdes,
    msg: &VlcPreparserMsg,
) -> VlcResult<()> {
    serdes.serialize(msg)
}

/// Deserializes into `msg`, matching `vlc_preparser_msg_serdes_Deserialize`.
pub fn vlc_preparser_msg_serdes_Deserialize(
    serdes: &mut VlcPreparserMsgSerdes,
    msg: &mut VlcPreparserMsg,
) -> VlcResult<()> {
    *msg = serdes.deserialize()?;
    Ok(())
}

/// Closes and drops `serdes`, matching `vlc_preparser_msg_serdes_Delete`.
pub fn vlc_preparser_msg_serdes_Delete(mut serdes: VlcPreparserMsgSerdes) {
    serdes.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct MemCbs {
        buf: VecDeque<u8>,
    }

    impl MemCbs {
        fn new() -> Self {
            Self {
                buf: VecDeque::new(),
            }
        }
    }

    impl VlcPreparserMsgSerdesCbs for MemCbs {
        fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
            self.buf.extend(data);
            Ok(data.len())
        }

        fn read(&mut self, data: &mut [u8]) -> VlcResult<usize> {
            let mut n = 0;
            for slot in data.iter_mut() {
                if let Some(b) = self.buf.pop_front() {
                    *slot = b;
                    n += 1;
                } else {
                    break;
                }
            }
            if n == 0 && !data.is_empty() {
                return Err(VlcError::Eof);
            }
            Ok(n)
        }
    }

    struct StubSerdesOps {
        closed: Rc<Cell<bool>>,
    }

    impl VlcPreparserMsgSerdesOperations for StubSerdesOps {
        fn serialize(
            &mut self,
            msg: &VlcPreparserMsg,
            cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        ) -> VlcResult<()> {
            let header = [msg.msg_type as u8, msg.req_type as u8];
            let written = cbs.write(&header)?;
            if written != header.len() {
                return Err(VlcError::Io("short write".to_string()));
            }
            Ok(())
        }

        fn deserialize(
            &mut self,
            cbs: &mut dyn VlcPreparserMsgSerdesCbs,
        ) -> VlcResult<VlcPreparserMsg> {
            let mut header = [0u8; 2];
            let read = cbs.read(&mut header)?;
            if read != 2 {
                return Err(VlcError::Io("short read".to_string()));
            }
            let msg_type = VlcPreparserMsgType::try_from(header[0] as i32)?;
            let req_type = match header[1] {
                0 => VlcPreparserMsgReqType::Parse,
                1 => VlcPreparserMsgReqType::Thumbnail,
                2 => VlcPreparserMsgReqType::ThumbnailToFiles,
                other => {
                    return Err(VlcError::InvalidArg(format!("unknown req_type {other}")));
                }
            };
            Ok(VlcPreparserMsg::init(msg_type, req_type))
        }

        fn close(&mut self) {
            self.closed.set(true);
        }
    }

    fn failing_activate(_bin_data: bool) -> VlcResult<Box<dyn VlcPreparserMsgSerdesOperations>> {
        Err(VlcError::Unsupported("not compatible".to_string()))
    }

    fn ok_activate(_bin_data: bool) -> VlcResult<Box<dyn VlcPreparserMsgSerdesOperations>> {
        Ok(Box::new(StubSerdesOps {
            closed: Rc::new(Cell::new(false)),
        }))
    }

    #[test]
    fn msg_init_and_clean_req_res_defaults() {
        let mut req_msg = VlcPreparserMsg::init(
            VlcPreparserMsgType::Req,
            VlcPreparserMsgReqType::ThumbnailToFiles,
        );
        {
            let req = req_msg.as_req_mut().expect("expected request payload");
            assert_eq!(req.options, 0);
            assert_eq!(req.arg.seek.target, VlcThumbnailerSeekTarget::None);
            assert_eq!(req.arg.seek.speed, VlcThumbnailerSeekSpeed::Precise);
            assert!(!req.arg.hw_dec);
            req.uri = Some("file:///movie.mkv".to_string());
            req.outputs_path.push("/tmp/thumb.png".to_string());
            req.outputs.push(VlcThumbnailerOutput::default());
        }
        vlc_preparser_msg_Clean(&mut req_msg);
        let req = req_msg.as_req().expect("expected request payload");
        assert!(req.uri.is_none());
        assert!(req.outputs_path.is_empty());
        assert!(req.outputs.is_empty());

        let mut res_msg = VlcPreparserMsg::init(
            VlcPreparserMsgType::Res,
            VlcPreparserMsgReqType::Parse,
        );
        assert_eq!(res_msg.as_res().unwrap().status, -1);
        vlc_preparser_msg_Init(&mut res_msg, VLC_PREPARSER_MSG_TYPE_RES, VlcPreparserMsgReqType::Thumbnail)
            .unwrap();
        {
            let res = res_msg.as_res_mut().unwrap();
            assert_eq!(res.req_type, VlcPreparserMsgReqType::Thumbnail);
            assert_eq!(res.status, -1);
            res.attachments.push(VlcPreparserAttachment::default());
            res.result.push(true);
            res.pic = Some(VlcPreparserPicture::default());
            res.subtree = Some(Box::new(VlcPreparserInputItemNode::default()));
            res.item = Some(VlcPreparserInputItem::default());
        }
        res_msg.clean();
        let res = res_msg.as_res().unwrap();
        assert!(res.attachments.is_empty());
        assert!(res.result.is_empty());
        assert!(res.pic.is_none());
        assert!(res.subtree.is_none());
        assert!(res.item.is_none());
    }

    #[test]
    fn msg_init_rejects_invalid_msg_type() {
        let mut msg = VlcPreparserMsg::init(
            VlcPreparserMsgType::Req,
            VlcPreparserMsgReqType::Parse,
        );
        let err = vlc_preparser_msg_Init(&mut msg, 42, VlcPreparserMsgReqType::Parse).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn serdes_create_skips_none_and_failing_modules_then_roundtrips() {
        let modules = [
            VlcPreparserMsgSerdesModule {
                name: "null_mod",
                activate: None,
            },
            VlcPreparserMsgSerdesModule {
                name: "fail_mod",
                activate: Some(failing_activate),
            },
            VlcPreparserMsgSerdesModule {
                name: "good_mod",
                activate: Some(ok_activate),
            },
        ];

        let mut serdes =
            vlc_preparser_msg_serdes_Create(&modules, Box::new(MemCbs::new()), true).unwrap();
        assert_eq!(serdes.module_name, "good_mod");
        assert!(serdes.bin_data);

        let outgoing = VlcPreparserMsg::init(
            VlcPreparserMsgType::Res,
            VlcPreparserMsgReqType::ThumbnailToFiles,
        );
        vlc_preparser_msg_serdes_Serialize(&mut serdes, &outgoing).unwrap();

        let mut incoming = VlcPreparserMsg::init(
            VlcPreparserMsgType::Req,
            VlcPreparserMsgReqType::Parse,
        );
        vlc_preparser_msg_serdes_Deserialize(&mut serdes, &mut incoming).unwrap();
        assert_eq!(incoming.msg_type, VlcPreparserMsgType::Res);
        assert_eq!(incoming.req_type, VlcPreparserMsgReqType::ThumbnailToFiles);

        vlc_preparser_msg_serdes_Delete(serdes);
    }

    #[test]
    fn serdes_create_fails_when_no_module_matches() {
        let modules = [
            VlcPreparserMsgSerdesModule {
                name: "null_mod",
                activate: None,
            },
            VlcPreparserMsgSerdesModule {
                name: "fail_mod",
                activate: Some(failing_activate),
            },
        ];
        let res = vlc_preparser_msg_serdes_Create(&modules, Box::new(MemCbs::new()), false);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));

        let empty_res = vlc_preparser_msg_serdes_Create(&[], Box::new(MemCbs::new()), false);
        assert!(matches!(empty_res, Err(VlcError::NotFound(_))));
    }
}
