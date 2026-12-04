//! Compatibility tests using the public protocol API.

use std::io::{Cursor, ErrorKind};
use vimek_ime_proto::*;

#[test]
fn fixed_protocol_identity_and_session_pipe_names() {
    assert_eq!(PROTOCOL_VERSION, 1);
    assert_eq!(MAX_FRAME_LEN, 65_536);
    assert_eq!(LANGID_VIETNAMESE, 0x042A);
    assert_eq!(CLSID_VIMEK_TIP_STR, "{A6F7E2D1-8B4C-4E95-9A3F-7C1D5E8B2041}");
    assert_eq!(CLSID_VIMEK_TIP_U128.to_be_bytes(), [0xa6, 0xf7, 0xe2, 0xd1, 0x8b, 0x4c, 0x4e, 0x95, 0x9a, 0x3f, 0x7c, 0x1d, 0x5e, 0x8b, 0x20, 0x41]);
    assert_eq!(GUID_VIMEK_PROFILE_STR, "{B8C3F1A2-5D7E-4A16-8C2B-9E4F1A7D3052}");
    assert_eq!(GUID_VIMEK_PROFILE_U128.to_be_bytes(), [0xb8, 0xc3, 0xf1, 0xa2, 0x5d, 0x7e, 0x4a, 0x16, 0x8c, 0x2b, 0x9e, 0x4f, 0x1a, 0x7d, 0x30, 0x52]);
    assert_eq!(GUID_VIMEK_DISPLAY_ATTR_INPUT_STR, "{C9D4A2B3-6E8F-4B27-9D3C-0F5A2B8E4163}");
    assert_eq!(GUID_VIMEK_DISPLAY_ATTR_INPUT_U128.to_be_bytes(), [0xc9, 0xd4, 0xa2, 0xb3, 0x6e, 0x8f, 0x4b, 0x27, 0x9d, 0x3c, 0x0f, 0x5a, 0x2b, 0x8e, 0x41, 0x63]);
    assert_eq!(INSTALL_LAYOUT_SPEC, "042a:{A6F7E2D1-8B4C-4E95-9A3F-7C1D5E8B2041}{B8C3F1A2-5D7E-4A16-8C2B-9E4F1A7D3052}");
    assert_eq!(IME_PROFILE_DESC, "VIMEK");
    assert_eq!(DLL_NAME_X64, "VIMEK-IME64.dll");
    assert_eq!(DLL_NAME_X86, "VIMEK-IME32.dll");
    assert_eq!(pipe_name_for_session(0), r"\\.\pipe\VIMEK.IME.0");
    assert_eq!(pipe_name_for_session(42), r"\\.\pipe\VIMEK.IME.42");
    assert_eq!(pipe_name_for_session(u32::MAX), r"\\.\pipe\VIMEK.IME.4294967295");
    assert_eq!([FLAG_SHIFT, FLAG_CAPS, FLAG_CTRL, FLAG_ALT, FLAG_WIN, FLAG_EXTENDED], [1, 2, 4, 8, 16, 32]);
}

#[test]
fn screen_rect_accepts_caret_lines_and_rejects_invalid_bounds() {
    for (bounds, valid) in [
        ((10, 20, 11, 40), true),
        ((-1920, -20, -1919, 0), true),
        ((10, 20, 10, 40), true), // A vertical caret can have zero width.
        ((10, 20, 30, 20), true), // A horizontal caret can have zero height.
        ((0, 0, 0, 0), false),
        ((10, 20, 10, 20), false),
        ((10, 20, 9, 40), false),
        ((10, 20, 30, 19), false),
        ((10, 20, 9, 19), false),
        ((-65_535, 0, -65_534, 1), true),
        ((65_534, 0, 65_535, 1), true),
        ((65_535, 0, 65_536, 1), false),
        ((-65_536, 0, -65_535, 1), false),
        ((0, 0, 32_768, 32_768), true),
        ((0, 0, 32_769, 1), false),
        ((0, 0, 1, 32_769), false),
    ] {
        let (left, top, right, bottom) = bounds;
        assert_eq!(ScreenRect { left, top, right, bottom }.is_valid(), valid, "{bounds:?}");
    }
}

fn framed(payload: &[u8]) -> Vec<u8> {
    let mut wire = Vec::new();
    write_frame(&mut wire, payload).unwrap();
    assert_eq!(&wire[..4], &(payload.len() as u32).to_le_bytes());
    let mut stream = Cursor::new(wire);
    let decoded = read_frame(&mut stream).unwrap();
    assert_eq!(stream.position() as usize, stream.get_ref().len());
    assert_eq!(decoded, payload);
    decoded
}

#[test]
fn every_request_variant_round_trips_through_codec_and_framing() {
    for caret in [None, Some(ScreenRect { left: -10, top: 20, right: -10, bottom: 40 })] {
        let requests = [
            ImeRequest::Hello { pid: u32::MAX, tid: 0, exe_name: "trình-soạn-😀.exe".into(), arch_bits: 64 },
            ImeRequest::Focus { session_id: u64::MAX, pid: 12, tid: 34, hwnd: -1, focused: true, editable: false, password: true, caret },
            ImeRequest::Caret { session_id: 1, pid: 12, tid: 34, caret },
            ImeRequest::TestKey { session_id: 1, pid: 12, tid: 34, hwnd: i64::MIN, vk: u16::MAX, scan: 0x1e, flags: FLAG_SHIFT | FLAG_CAPS | FLAG_EXTENDED, repeat: true, editable: false, password: true, caret },
            ImeRequest::KeyDown { session_id: 1, pid: 12, tid: 34, hwnd: i64::MAX, vk: 0x41, scan: u16::MAX, flags: FLAG_CTRL | FLAG_ALT | FLAG_WIN, repeat: false, editable: true, password: false, caret },
            ImeRequest::CompositionTerminated { session_id: u64::MAX },
            ImeRequest::Reset { session_id: 0 },
        ];
        for request in requests {
            let payload = encode_request(&request).unwrap();
            assert_eq!(decode_request(&payload), Ok(request.clone()));
            assert_eq!(decode_request(&framed(&payload)), Ok(request));
        }
    }
}

#[test]
fn every_response_and_action_variant_round_trips_through_codec_and_framing() {
    for text in ["", "tiếng Việt 😀\0\n"] {
        let responses = [
            ImeResponse::HelloAck { session_id: u64::MAX, ime_enabled: true, underline_preedit: false },
            ImeResponse::HelloAck { session_id: 0, ime_enabled: false, underline_preedit: true },
            ImeResponse::Ack,
            ImeResponse::TestResult(TestAction::Pass),
            ImeResponse::TestResult(TestAction::Eat),
            ImeResponse::TestResult(TestAction::CommitAndPass { text: text.into() }),
            ImeResponse::KeyResult(KeyAction::Pass),
            ImeResponse::KeyResult(KeyAction::Swallow),
            ImeResponse::KeyResult(KeyAction::UpdateComposition { text: text.into(), cursor_utf16: text.encode_utf16().count() as u32, underline: true }),
            ImeResponse::KeyResult(KeyAction::UpdateComposition { text: text.into(), cursor_utf16: 0, underline: false }),
            ImeResponse::KeyResult(KeyAction::Commit { text: text.into() }),
            ImeResponse::KeyResult(KeyAction::ReplaceAndCommit { delete_before_comp_utf16: u32::MAX, text: text.into() }),
            ImeResponse::KeyResult(KeyAction::CancelComposition),
        ];
        for response in responses {
            let payload = encode_response(&response).unwrap();
            assert_eq!(decode_response(&payload), Ok(response.clone()));
            assert_eq!(decode_response(&framed(&payload)), Ok(response));
        }
    }
}

#[test]
fn decoders_reject_empty_truncated_unsupported_oversized_and_trailing_payloads() {
    let request = encode_request(&ImeRequest::Reset { session_id: 42 }).unwrap();
    let response = encode_response(&ImeResponse::HelloAck { session_id: 42, ime_enabled: true, underline_preedit: false }).unwrap();
    for (payload, decode) in [
        (request, (|bytes: &[u8]| decode_request(bytes).map(|_| ())) as fn(&[u8]) -> Result<(), ProtoError>),
        (response, (|bytes: &[u8]| decode_response(bytes).map(|_| ())) as fn(&[u8]) -> Result<(), ProtoError>),
    ] {
        assert_eq!(decode(&[]), Err(ProtoError::Empty));
        for end in 1..payload.len() {
            assert_eq!(decode(&payload[..end]), Err(ProtoError::Truncated), "prefix length {end}");
        }
        for version in [0_u16, 2, u16::MAX] {
            let mut bad = payload.clone();
            bad[..2].copy_from_slice(&version.to_le_bytes());
            assert_eq!(decode(&bad), Err(ProtoError::UnsupportedVersion(version)));
        }
        let mut trailing = payload;
        trailing.push(0);
        assert_eq!(decode(&trailing), Err(ProtoError::TrailingBytes));
        assert_eq!(decode(&vec![0; MAX_FRAME_LEN + 1]), Err(ProtoError::FrameTooLarge(MAX_FRAME_LEN + 1)));
        assert_eq!(decode(&[1, 0, 255]), Err(ProtoError::InvalidTag(255)));
    }
}

#[test]
fn malformed_payloads_report_invalid_nested_tags_utf8_and_bool() {
    for response in [ImeResponse::TestResult(TestAction::Pass), ImeResponse::KeyResult(KeyAction::Pass)] {
        let mut payload = encode_response(&response).unwrap();
        *payload.last_mut().unwrap() = 255;
        assert_eq!(decode_response(&payload), Err(ProtoError::InvalidTag(255)));
    }
    let mut request = encode_request(&ImeRequest::Hello { pid: 1, tid: 2, arch_bits: 32, exe_name: "x".into() }).unwrap();
    *request.last_mut().unwrap() = 255;
    assert_eq!(decode_request(&request), Err(ProtoError::InvalidUtf8));
    let mut response = encode_response(&ImeResponse::KeyResult(KeyAction::Commit { text: "x".into() })).unwrap();
    *response.last_mut().unwrap() = 255;
    assert_eq!(decode_response(&response), Err(ProtoError::InvalidUtf8));
    let mut request = encode_request(&ImeRequest::Caret { session_id: 1, pid: 2, tid: 3, caret: None }).unwrap();
    *request.last_mut().unwrap() = 2;
    assert_eq!(decode_request(&request), Err(ProtoError::InvalidBool(2)));
    let mut response = encode_response(&ImeResponse::HelloAck { session_id: 1, ime_enabled: true, underline_preedit: false }).unwrap();
    *response.last_mut().unwrap() = 2;
    assert_eq!(decode_response(&response), Err(ProtoError::InvalidBool(2)));
}

#[test]
fn framing_rejects_truncated_length_payload_and_invalid_sizes() {
    for length in 0..4 {
        assert_eq!(read_frame(&mut Cursor::new(vec![1; length])).unwrap_err().kind(), ErrorKind::UnexpectedEof);
    }
    let mut truncated = 3_u32.to_le_bytes().to_vec();
    truncated.extend_from_slice(&[1, 0]);
    assert_eq!(read_frame(&mut Cursor::new(truncated)).unwrap_err().kind(), ErrorKind::UnexpectedEof);
    for size in [0, MAX_FRAME_LEN + 1, u32::MAX as usize] {
        assert_eq!(read_frame(&mut Cursor::new((size as u32).to_le_bytes())).unwrap_err().kind(), ErrorKind::InvalidData);
    }
    for payload in [Vec::new(), vec![0; MAX_FRAME_LEN + 1]] {
        let mut output = Vec::new();
        assert_eq!(write_frame(&mut output, &payload).unwrap_err().kind(), ErrorKind::InvalidInput);
        assert!(output.is_empty());
    }
}

#[test]
fn maximum_sized_payload_is_accepted_and_larger_encodings_are_rejected() {
    let empty = ImeResponse::KeyResult(KeyAction::Commit { text: String::new() });
    let overhead = encode_response(&empty).unwrap().len();
    let response = ImeResponse::KeyResult(KeyAction::Commit { text: "a".repeat(MAX_FRAME_LEN - overhead) });
    let payload = encode_response(&response).unwrap();
    assert_eq!(payload.len(), MAX_FRAME_LEN);
    assert_eq!(decode_response(&framed(&payload)), Ok(response));
    let too_large = ImeResponse::KeyResult(KeyAction::Commit { text: "a".repeat(MAX_FRAME_LEN - overhead + 1) });
    assert_eq!(encode_response(&too_large), Err(ProtoError::FrameTooLarge(MAX_FRAME_LEN + 1)));
    assert!(matches!(encode_request(&ImeRequest::Hello { pid: 1, tid: 2, arch_bits: 64, exe_name: "a".repeat(MAX_FRAME_LEN) }), Err(ProtoError::FrameTooLarge(_))));
}

#[test]
fn framing_reads_consecutive_messages_without_consuming_the_next_one() {
    let first = encode_request(&ImeRequest::Reset { session_id: 1 }).unwrap();
    let second = encode_response(&ImeResponse::Ack).unwrap();
    let mut stream = Cursor::new(Vec::new());
    write_frame(&mut stream, &first).unwrap();
    write_frame(&mut stream, &second).unwrap();
    stream.set_position(0);
    assert_eq!(read_frame(&mut stream).unwrap(), first);
    assert_eq!(read_frame(&mut stream).unwrap(), second);
    assert_eq!(stream.position() as usize, stream.get_ref().len());
}
