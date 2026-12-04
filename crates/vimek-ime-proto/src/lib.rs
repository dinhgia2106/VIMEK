//! Wire protocol, fixed GUIDs, and constants shared between `vimek-ime` (the in-process
//! Windows Text Services Framework DLL) and `vimek-windows` (the resident VIMEK process).

use std::io::{self, Read, Write};

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_LEN: usize = 64 * 1024;
pub const LANGID_VIETNAMESE: u16 = 0x042A;
pub const IME_PROFILE_DESC: &str = "VIMEK";
pub const DLL_NAME_X64: &str = "VIMEK-IME64.dll";
pub const DLL_NAME_X86: &str = "VIMEK-IME32.dll";

pub const CLSID_VIMEK_TIP_U128: u128 = 0xa6f7e2d1_8b4c_4e95_9a3f_7c1d5e8b2041;
pub const CLSID_VIMEK_TIP_STR: &str = "{A6F7E2D1-8B4C-4E95-9A3F-7C1D5E8B2041}";

pub const GUID_VIMEK_PROFILE_U128: u128 = 0xb8c3f1a2_5d7e_4a16_8c2b_9e4f1a7d3052;
pub const GUID_VIMEK_PROFILE_STR: &str = "{B8C3F1A2-5D7E-4A16-8C2B-9E4F1A7D3052}";

pub const GUID_VIMEK_DISPLAY_ATTR_INPUT_U128: u128 = 0xc9d4a2b3_6e8f_4b27_9d3c_0f5a2b8e4163;
pub const GUID_VIMEK_DISPLAY_ATTR_INPUT_STR: &str = "{C9D4A2B3-6E8F-4B27-9D3C-0F5A2B8E4163}";

pub const INSTALL_LAYOUT_SPEC: &str =
    "042a:{A6F7E2D1-8B4C-4E95-9A3F-7C1D5E8B2041}{B8C3F1A2-5D7E-4A16-8C2B-9E4F1A7D3052}";

pub const FLAG_SHIFT: u8 = 1 << 0;
pub const FLAG_CAPS: u8 = 1 << 1;
pub const FLAG_CTRL: u8 = 1 << 2;
pub const FLAG_ALT: u8 = 1 << 3;
pub const FLAG_WIN: u8 = 1 << 4;
pub const FLAG_EXTENDED: u8 = 1 << 5;

pub fn pipe_name_for_session(session_id: u32) -> String {
    format!(r"\\.\pipe\VIMEK.IME.{session_id}")
}

/// macOS bundle identifiers and InputMethodKit registration constants.
pub const MACOS_APP_BUNDLE_ID: &str = "vn.grazt.vimek";
pub const MACOS_IME_BUNDLE_ID: &str = "vn.grazt.vimek.inputmethod";
pub const MACOS_IME_INPUT_SOURCE_ID: &str = "vn.grazt.vimek.inputmethod.vietnamese";
pub const MACOS_IME_CONNECTION_NAME: &str = "VIMEK_1_Connection";

/// Per-user Unix domain socket filename shared by VIMEK.app and VIMEK-IME.app on macOS.
pub fn macos_ime_socket_filename(uid: u32) -> String {
    format!("vimek-ime-{uid}.sock")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    /// Rejects zero, inverted/degenerate, or implausibly large rectangles.
    pub fn is_valid(&self) -> bool {
        if *self == (ScreenRect { left: 0, top: 0, right: 0, bottom: 0 }) {
            return false;
        }
        if self.right <= self.left && self.bottom <= self.top {
            return false;
        }
        if self.right < self.left || self.bottom < self.top {
            return false;
        }
        for v in [self.left, self.top, self.right, self.bottom] {
            if v.abs() > 65_535 {
                return false;
            }
        }
        let width = self.right as i64 - self.left as i64;
        let height = self.bottom as i64 - self.top as i64;
        width <= 32_768 && height <= 32_768
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeRequest {
    Hello {
        pid: u32,
        tid: u32,
        exe_name: String,
        arch_bits: u8,
    },
    Focus {
        session_id: u64,
        pid: u32,
        tid: u32,
        hwnd: i64,
        focused: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    },
    Caret {
        session_id: u64,
        pid: u32,
        tid: u32,
        caret: Option<ScreenRect>,
    },
    TestKey {
        session_id: u64,
        pid: u32,
        tid: u32,
        hwnd: i64,
        vk: u16,
        scan: u16,
        flags: u8,
        repeat: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    },
    KeyDown {
        session_id: u64,
        pid: u32,
        tid: u32,
        hwnd: i64,
        vk: u16,
        scan: u16,
        flags: u8,
        repeat: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    },
    CompositionTerminated {
        session_id: u64,
    },
    Reset {
        session_id: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestAction {
    Pass,
    Eat,
    CommitAndPass { text: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Pass,
    Swallow,
    UpdateComposition {
        text: String,
        cursor_utf16: u32,
        underline: bool,
    },
    Commit {
        text: String,
    },
    ReplaceAndCommit {
        delete_before_comp_utf16: u32,
        text: String,
    },
    CancelComposition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeResponse {
    HelloAck {
        session_id: u64,
        ime_enabled: bool,
        underline_preedit: bool,
    },
    Ack,
    TestResult(TestAction),
    KeyResult(KeyAction),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtoError {
    Empty,
    UnsupportedVersion(u16),
    FrameTooLarge(usize),
    Truncated,
    TrailingBytes,
    InvalidTag(u8),
    InvalidUtf8,
    InvalidBool(u8),
}

impl std::fmt::Display for ProtoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProtoError::Empty => write!(f, "empty message"),
            ProtoError::UnsupportedVersion(v) => write!(f, "unsupported protocol version {v}"),
            ProtoError::FrameTooLarge(n) => write!(f, "frame length {n} exceeds limit {MAX_FRAME_LEN}"),
            ProtoError::Truncated => write!(f, "truncated message"),
            ProtoError::TrailingBytes => write!(f, "unexpected trailing bytes"),
            ProtoError::InvalidTag(t) => write!(f, "invalid tag {t}"),
            ProtoError::InvalidUtf8 => write!(f, "invalid UTF-8 string"),
            ProtoError::InvalidBool(b) => write!(f, "invalid bool byte {b}"),
        }
    }
}

impl std::error::Error for ProtoError {}

// ---------------------------------------------------------------- encoding

struct Encoder {
    buf: Vec<u8>,
}

impl Encoder {
    fn new(kind: u8) -> Self {
        let mut buf = Vec::with_capacity(64);
        buf.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        buf.push(kind);
        Encoder { buf }
    }

    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn str(&mut self, s: &str) -> Result<(), ProtoError> {
        let bytes = s.as_bytes();
        let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::FrameTooLarge(bytes.len()))?;
        self.u32(len);
        self.buf.extend_from_slice(bytes);
        if self.buf.len() > MAX_FRAME_LEN {
            return Err(ProtoError::FrameTooLarge(self.buf.len()));
        }
        Ok(())
    }

    fn opt_rect(&mut self, rect: Option<ScreenRect>) {
        match rect {
            Some(r) => {
                self.bool(true);
                self.i32(r.left);
                self.i32(r.top);
                self.i32(r.right);
                self.i32(r.bottom);
            }
            None => self.bool(false),
        }
    }

    fn finish(self) -> Result<Vec<u8>, ProtoError> {
        if self.buf.len() > MAX_FRAME_LEN {
            return Err(ProtoError::FrameTooLarge(self.buf.len()));
        }
        Ok(self.buf)
    }
}

struct Decoder<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    fn new(bytes: &'a [u8]) -> Result<(Self, u8), ProtoError> {
        if bytes.is_empty() {
            return Err(ProtoError::Empty);
        }
        if bytes.len() > MAX_FRAME_LEN {
            return Err(ProtoError::FrameTooLarge(bytes.len()));
        }
        let mut d = Decoder { bytes, pos: 0 };
        let version = d.u16()?;
        if version != PROTOCOL_VERSION {
            return Err(ProtoError::UnsupportedVersion(version));
        }
        let kind = d.u8()?;
        Ok((d, kind))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        if self.bytes.len() - self.pos < n {
            return Err(ProtoError::Truncated);
        }
        let slice = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, ProtoError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(ProtoError::InvalidBool(b)),
        }
    }

    fn u16(&mut self) -> Result<u16, ProtoError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, ProtoError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32, ProtoError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, ProtoError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn i64(&mut self) -> Result<i64, ProtoError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn str(&mut self) -> Result<String, ProtoError> {
        let len = self.u32()? as usize;
        if len > self.bytes.len() - self.pos {
            return Err(ProtoError::Truncated);
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw).map(ToString::to_string).map_err(|_| ProtoError::InvalidUtf8)
    }

    fn opt_rect(&mut self) -> Result<Option<ScreenRect>, ProtoError> {
        if self.bool()? {
            Ok(Some(ScreenRect {
                left: self.i32()?,
                top: self.i32()?,
                right: self.i32()?,
                bottom: self.i32()?,
            }))
        } else {
            Ok(None)
        }
    }

    fn finish(self) -> Result<(), ProtoError> {
        if self.pos != self.bytes.len() {
            return Err(ProtoError::TrailingBytes);
        }
        Ok(())
    }
}

const REQ_HELLO: u8 = 1;
const REQ_FOCUS: u8 = 2;
const REQ_CARET: u8 = 3;
const REQ_TEST_KEY: u8 = 4;
const REQ_KEY_DOWN: u8 = 5;
const REQ_COMP_TERMINATED: u8 = 6;
const REQ_RESET: u8 = 7;

const RESP_HELLO_ACK: u8 = 1;
const RESP_ACK: u8 = 2;
const RESP_TEST_RESULT: u8 = 3;
const RESP_KEY_RESULT: u8 = 4;

const TEST_PASS: u8 = 0;
const TEST_EAT: u8 = 1;
const TEST_COMMIT_AND_PASS: u8 = 2;

const KEY_PASS: u8 = 0;
const KEY_SWALLOW: u8 = 1;
const KEY_UPDATE_COMP: u8 = 2;
const KEY_COMMIT: u8 = 3;
const KEY_REPLACE_AND_COMMIT: u8 = 4;
const KEY_CANCEL_COMP: u8 = 5;

pub fn encode_request(req: &ImeRequest) -> Result<Vec<u8>, ProtoError> {
    match req {
        ImeRequest::Hello {
            pid,
            tid,
            exe_name,
            arch_bits,
        } => {
            let mut e = Encoder::new(REQ_HELLO);
            e.u32(*pid);
            e.u32(*tid);
            e.u8(*arch_bits);
            e.str(exe_name)?;
            e.finish()
        }
        ImeRequest::Focus {
            session_id,
            pid,
            tid,
            hwnd,
            focused,
            editable,
            password,
            caret,
        } => {
            let mut e = Encoder::new(REQ_FOCUS);
            e.u64(*session_id);
            e.u32(*pid);
            e.u32(*tid);
            e.i64(*hwnd);
            e.bool(*focused);
            e.bool(*editable);
            e.bool(*password);
            e.opt_rect(*caret);
            e.finish()
        }
        ImeRequest::Caret {
            session_id,
            pid,
            tid,
            caret,
        } => {
            let mut e = Encoder::new(REQ_CARET);
            e.u64(*session_id);
            e.u32(*pid);
            e.u32(*tid);
            e.opt_rect(*caret);
            e.finish()
        }
        ImeRequest::TestKey {
            session_id,
            pid,
            tid,
            hwnd,
            vk,
            scan,
            flags,
            repeat,
            editable,
            password,
            caret,
        } => {
            let mut e = Encoder::new(REQ_TEST_KEY);
            e.u64(*session_id);
            e.u32(*pid);
            e.u32(*tid);
            e.i64(*hwnd);
            e.u16(*vk);
            e.u16(*scan);
            e.u8(*flags);
            e.bool(*repeat);
            e.bool(*editable);
            e.bool(*password);
            e.opt_rect(*caret);
            e.finish()
        }
        ImeRequest::KeyDown {
            session_id,
            pid,
            tid,
            hwnd,
            vk,
            scan,
            flags,
            repeat,
            editable,
            password,
            caret,
        } => {
            let mut e = Encoder::new(REQ_KEY_DOWN);
            e.u64(*session_id);
            e.u32(*pid);
            e.u32(*tid);
            e.i64(*hwnd);
            e.u16(*vk);
            e.u16(*scan);
            e.u8(*flags);
            e.bool(*repeat);
            e.bool(*editable);
            e.bool(*password);
            e.opt_rect(*caret);
            e.finish()
        }
        ImeRequest::CompositionTerminated { session_id } => {
            let mut e = Encoder::new(REQ_COMP_TERMINATED);
            e.u64(*session_id);
            e.finish()
        }
        ImeRequest::Reset { session_id } => {
            let mut e = Encoder::new(REQ_RESET);
            e.u64(*session_id);
            e.finish()
        }
    }
}

pub fn decode_request(bytes: &[u8]) -> Result<ImeRequest, ProtoError> {
    let (mut d, kind) = Decoder::new(bytes)?;
    let req = match kind {
        REQ_HELLO => ImeRequest::Hello {
            pid: d.u32()?,
            tid: d.u32()?,
            arch_bits: d.u8()?,
            exe_name: d.str()?,
        },
        REQ_FOCUS => ImeRequest::Focus {
            session_id: d.u64()?,
            pid: d.u32()?,
            tid: d.u32()?,
            hwnd: d.i64()?,
            focused: d.bool()?,
            editable: d.bool()?,
            password: d.bool()?,
            caret: d.opt_rect()?,
        },
        REQ_CARET => ImeRequest::Caret {
            session_id: d.u64()?,
            pid: d.u32()?,
            tid: d.u32()?,
            caret: d.opt_rect()?,
        },
        REQ_TEST_KEY => ImeRequest::TestKey {
            session_id: d.u64()?,
            pid: d.u32()?,
            tid: d.u32()?,
            hwnd: d.i64()?,
            vk: d.u16()?,
            scan: d.u16()?,
            flags: d.u8()?,
            repeat: d.bool()?,
            editable: d.bool()?,
            password: d.bool()?,
            caret: d.opt_rect()?,
        },
        REQ_KEY_DOWN => ImeRequest::KeyDown {
            session_id: d.u64()?,
            pid: d.u32()?,
            tid: d.u32()?,
            hwnd: d.i64()?,
            vk: d.u16()?,
            scan: d.u16()?,
            flags: d.u8()?,
            repeat: d.bool()?,
            editable: d.bool()?,
            password: d.bool()?,
            caret: d.opt_rect()?,
        },
        REQ_COMP_TERMINATED => ImeRequest::CompositionTerminated { session_id: d.u64()? },
        REQ_RESET => ImeRequest::Reset { session_id: d.u64()? },
        other => return Err(ProtoError::InvalidTag(other)),
    };
    d.finish()?;
    Ok(req)
}

pub fn encode_response(resp: &ImeResponse) -> Result<Vec<u8>, ProtoError> {
    match resp {
        ImeResponse::HelloAck {
            session_id,
            ime_enabled,
            underline_preedit,
        } => {
            let mut e = Encoder::new(RESP_HELLO_ACK);
            e.u64(*session_id);
            e.bool(*ime_enabled);
            e.bool(*underline_preedit);
            e.finish()
        }
        ImeResponse::Ack => Encoder::new(RESP_ACK).finish(),
        ImeResponse::TestResult(action) => {
            let mut e = Encoder::new(RESP_TEST_RESULT);
            match action {
                TestAction::Pass => e.u8(TEST_PASS),
                TestAction::Eat => e.u8(TEST_EAT),
                TestAction::CommitAndPass { text } => {
                    e.u8(TEST_COMMIT_AND_PASS);
                    e.str(text)?;
                }
            }
            e.finish()
        }
        ImeResponse::KeyResult(action) => {
            let mut e = Encoder::new(RESP_KEY_RESULT);
            match action {
                KeyAction::Pass => e.u8(KEY_PASS),
                KeyAction::Swallow => e.u8(KEY_SWALLOW),
                KeyAction::UpdateComposition {
                    text,
                    cursor_utf16,
                    underline,
                } => {
                    e.u8(KEY_UPDATE_COMP);
                    e.str(text)?;
                    e.u32(*cursor_utf16);
                    e.bool(*underline);
                }
                KeyAction::Commit { text } => {
                    e.u8(KEY_COMMIT);
                    e.str(text)?;
                }
                KeyAction::ReplaceAndCommit {
                    delete_before_comp_utf16,
                    text,
                } => {
                    e.u8(KEY_REPLACE_AND_COMMIT);
                    e.u32(*delete_before_comp_utf16);
                    e.str(text)?;
                }
                KeyAction::CancelComposition => e.u8(KEY_CANCEL_COMP),
            }
            e.finish()
        }
    }
}

pub fn decode_response(bytes: &[u8]) -> Result<ImeResponse, ProtoError> {
    let (mut d, kind) = Decoder::new(bytes)?;
    let resp = match kind {
        RESP_HELLO_ACK => ImeResponse::HelloAck {
            session_id: d.u64()?,
            ime_enabled: d.bool()?,
            underline_preedit: d.bool()?,
        },
        RESP_ACK => ImeResponse::Ack,
        RESP_TEST_RESULT => {
            let action = match d.u8()? {
                TEST_PASS => TestAction::Pass,
                TEST_EAT => TestAction::Eat,
                TEST_COMMIT_AND_PASS => TestAction::CommitAndPass { text: d.str()? },
                other => return Err(ProtoError::InvalidTag(other)),
            };
            ImeResponse::TestResult(action)
        }
        RESP_KEY_RESULT => {
            let action = match d.u8()? {
                KEY_PASS => KeyAction::Pass,
                KEY_SWALLOW => KeyAction::Swallow,
                KEY_UPDATE_COMP => KeyAction::UpdateComposition {
                    text: d.str()?,
                    cursor_utf16: d.u32()?,
                    underline: d.bool()?,
                },
                KEY_COMMIT => KeyAction::Commit { text: d.str()? },
                KEY_REPLACE_AND_COMMIT => KeyAction::ReplaceAndCommit {
                    delete_before_comp_utf16: d.u32()?,
                    text: d.str()?,
                },
                KEY_CANCEL_COMP => KeyAction::CancelComposition,
                other => return Err(ProtoError::InvalidTag(other)),
            };
            ImeResponse::KeyResult(action)
        }
        other => return Err(ProtoError::InvalidTag(other)),
    };
    d.finish()?;
    Ok(resp)
}

pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    if payload.is_empty() || payload.len() > MAX_FRAME_LEN {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid frame size"));
    }
    let len = payload.len() as u32;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(payload)?;
    writer.flush()
}

pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_LEN {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame size out of bounds"));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trips() {
        let cases = [
            ImeRequest::Hello {
                pid: 1234,
                tid: 5678,
                exe_name: "notepad.exe".into(),
                arch_bits: 64,
            },
            ImeRequest::Focus {
                session_id: 99,
                pid: 1,
                tid: 2,
                hwnd: 0x123456,
                focused: true,
                editable: true,
                password: false,
                caret: Some(ScreenRect {
                    left: 100,
                    top: 200,
                    right: 102,
                    bottom: 224,
                }),
            },
            ImeRequest::Caret {
                session_id: 99,
                pid: 1,
                tid: 2,
                caret: None,
            },
            ImeRequest::TestKey {
                session_id: 99,
                pid: 1,
                tid: 2,
                hwnd: 42,
                vk: 0x0D,
                scan: 0x1C,
                flags: FLAG_SHIFT,
                repeat: false,
                editable: true,
                password: false,
                caret: None,
            },
            ImeRequest::KeyDown {
                session_id: 99,
                pid: 1,
                tid: 2,
                hwnd: 42,
                vk: 0x41,
                scan: 0x1E,
                flags: 0,
                repeat: true,
                editable: true,
                password: false,
                caret: Some(ScreenRect {
                    left: -10,
                    top: 50,
                    right: -8,
                    bottom: 70,
                }),
            },
            ImeRequest::CompositionTerminated { session_id: 99 },
            ImeRequest::Reset { session_id: 99 },
        ];
        for req in cases {
            let enc = encode_request(&req).unwrap();
            let dec = decode_request(&enc).unwrap();
            assert_eq!(dec, req);
        }
    }

    #[test]
    fn response_round_trips() {
        let cases = [
            ImeResponse::HelloAck {
                session_id: 7,
                ime_enabled: true,
                underline_preedit: false,
            },
            ImeResponse::Ack,
            ImeResponse::TestResult(TestAction::Pass),
            ImeResponse::TestResult(TestAction::Eat),
            ImeResponse::TestResult(TestAction::CommitAndPass {
                text: "tiếng Việt".into(),
            }),
            ImeResponse::KeyResult(KeyAction::Pass),
            ImeResponse::KeyResult(KeyAction::Swallow),
            ImeResponse::KeyResult(KeyAction::UpdateComposition {
                text: "tiến".into(),
                cursor_utf16: 4,
                underline: true,
            }),
            ImeResponse::KeyResult(KeyAction::Commit {
                text: "tiếng ".into(),
            }),
            ImeResponse::KeyResult(KeyAction::ReplaceAndCommit {
                delete_before_comp_utf16: 1,
                text: ".".into(),
            }),
            ImeResponse::KeyResult(KeyAction::CancelComposition),
        ];
        for resp in cases {
            let enc = encode_response(&resp).unwrap();
            let dec = decode_response(&enc).unwrap();
            assert_eq!(dec, resp);
        }
    }

    #[test]
    fn screen_rect_validation() {
        assert!(!ScreenRect { left: 0, top: 0, right: 0, bottom: 0 }.is_valid());
        assert!(!ScreenRect { left: 10, top: 10, right: 10, bottom: 10 }.is_valid());
        assert!(!ScreenRect { left: 20, top: 10, right: 10, bottom: 30 }.is_valid());
        assert!(!ScreenRect { left: 100_000, top: 0, right: 100_010, bottom: 20 }.is_valid());
        assert!(ScreenRect { left: -1920, top: 100, right: -1918, bottom: 120 }.is_valid());
        assert!(ScreenRect { left: 10, top: 20, right: 10, bottom: 40 }.is_valid());
    }
}

