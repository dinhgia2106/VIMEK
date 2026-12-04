use vimek_core::{convert::{convert, Case, ConvertOptions}, Charset};
use vimek_core::convert::{convert_bytes, decode_file_bytes, encode_file_bytes, FileError};

fn keep() -> ConvertOptions {
    ConvertOptions { case: Case::Keep, strip_marks: false }
}

#[test]
fn legacy_file_bytes_match_fixed_codepage_fixtures() {
    for (charset, bytes, encoded, unicode) in [
        (Charset::Tcvn3, vec![0xb8, 0x20, 0xb5, 0x20, 0xae], "¸ µ ®", "á à đ"),
        (Charset::VniWindows, vec![0x61, 0xf9, 0x20, 0x61, 0xf8], "aù aø", "á à"),
        (Charset::Cp1258, vec![0xc3, 0xd0, 0xd5, 0xdd, 0xfe], "ĂĐƠƯ₫", "ĂĐƠƯ₫"),
        (Charset::Cp1258, vec![b'a', 0xcc, b' ', b'a', 0xd2, b' ', b'a', 0xde, b' ', b'a', 0xec, b' ', b'a', 0xf2],
            "a\u{300} a\u{309} a\u{303} a\u{301} a\u{323}", "à ả ã á ạ"),
    ] {
        assert_eq!(decode_file_bytes(&bytes, charset).unwrap(), encoded, "charset {charset:?}");
        assert_eq!(encode_file_bytes(encoded, charset), bytes, "charset {charset:?}");
        assert_eq!(convert_bytes(&bytes, charset, Charset::Unicode, &keep()).unwrap(), unicode.as_bytes());
        assert_eq!(convert_bytes(unicode.as_bytes(), Charset::Unicode, charset, &keep()).unwrap(), bytes);
    }
}

#[test]
fn unicode_file_encodings_decode_to_the_same_text() {
    let text = "Tiếng Việt: Ă Đ Ơ Ư 😀\r\n";
    let mut utf8_bom = vec![0xef, 0xbb, 0xbf]; utf8_bom.extend(text.as_bytes());
    let mut variants = vec![text.as_bytes().to_vec(), utf8_bom];
    for (bom, little_endian) in [(vec![0xff, 0xfe], true), (vec![0xfe, 0xff], false), (vec![], true)] {
        let mut bytes = bom;
        for unit in text.encode_utf16() {
            bytes.extend(if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() });
        }
        variants.push(bytes);
    }
    for bytes in variants {
        assert_eq!(decode_file_bytes(&bytes, Charset::Unicode).unwrap(), text);
        assert_eq!(convert_bytes(&bytes, Charset::Unicode, Charset::Unicode, &keep()).unwrap(), text.as_bytes());
    }
    assert_eq!(encode_file_bytes(text, Charset::Unicode), text.as_bytes());
}

#[test]
fn unicode_fallback_and_raw_legacy_bytes_remain_distinct() {
    for charset in [Charset::Tcvn3, Charset::VniWindows] {
        // UTF-8 for Đ contains 0x90, which has no Windows-1252 mapping.
        assert_eq!(decode_file_bytes("Đ Việt 😀".as_bytes(), charset).unwrap(), "Đ Việt 😀");
    }
    assert_eq!(decode_file_bytes(&[0xb8], Charset::Tcvn3).unwrap(), "¸");
    assert_eq!(decode_file_bytes(&[0x61, 0xf9], Charset::VniWindows).unwrap(), "aù");
}

#[test]
fn file_conversion_rejects_binary_nuls_and_malformed_unicode() {
    for bytes in [b"abc\0def".to_vec(), vec![0, 1, 2, 0, 3], vec![0xff, 0xfe, 0x00],
        vec![0xff, 0xfe, 0x00, 0xd8], vec![0xfe, 0xff, 0xdc, 0x00]] {
        for charset in [Charset::Unicode, Charset::Tcvn3, Charset::VniWindows, Charset::Cp1258] {
            assert!(matches!(decode_file_bytes(&bytes, charset), Err(FileError::InvalidEncoding)), "bytes {bytes:?}, charset {charset:?}");
            assert!(matches!(convert_bytes(&bytes, charset, Charset::Unicode, &keep()), Err(FileError::InvalidEncoding)));
        }
    }
    assert!(matches!(decode_file_bytes(&[0xc3, 0x28], Charset::Unicode), Err(FileError::InvalidEncoding)));
}

#[test]
fn rtf_hex_conversion_preserves_formatting_and_skipped_destinations() {
    let prefix = r"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\*\generator VIMEK \'b8;}{\colortbl;\red184\green0\blue0;}\f0\b ";
    let input = format!("{prefix}\\'b8\\b0\\par }}");
    let output = convert_bytes(input.as_bytes(), Charset::Tcvn3, Charset::Unicode, &keep()).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with(prefix), "RTF {text:?}");
    assert!(text.ends_with(r"\b0\par }"), "RTF {text:?}");
    assert!(text.contains(r"\u225?"), "RTF {text:?}");
    let restored = convert_bytes(text.as_bytes(), Charset::Unicode, Charset::Tcvn3, &keep()).unwrap();
    assert_eq!(String::from_utf8(restored).unwrap(), input);
}

#[test]
fn rtf_unicode_escapes_and_surrogates_convert_visible_text() {
    for input in [r"{\rtf1\ansi\uc1 \u225?}", r"{\rtf1\ansi\uc0\u225 }"] {
        let output = convert_bytes(input.as_bytes(), Charset::Unicode, Charset::Tcvn3, &keep()).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains(r"\'b8"), "RTF {text:?}");
        assert!(!text.contains(r"\u225"), "RTF {text:?}");
    }
    let input = r"{\rtf1\ansi\uc1 \u-10179?\u-8704?}";
    let converted = convert_bytes(input.as_bytes(), Charset::Unicode, Charset::Unicode, &keep()).unwrap();
    let text = String::from_utf8(converted).unwrap();
    assert!(text.contains(r"\u-10179?\u-8704?"), "surrogate pair must survive: {text:?}");
}

#[test]
fn rtf_round_trips_all_legacy_charsets_and_applies_text_options() {
    let input = r"{\rtf1\ansi\b \u225?\b0}";
    let mut bytes = input.as_bytes().to_vec();
    let mut from = Charset::Unicode;
    for to in [Charset::Tcvn3, Charset::VniWindows, Charset::Cp1258, Charset::Unicode] {
        bytes = convert_bytes(&bytes, from, to, &keep()).unwrap();
        from = to;
    }
    assert_eq!(String::from_utf8(bytes).unwrap(), input);
    for (case, strip_marks, expected) in [(Case::Upper, false, r"\u193?"),
        (Case::Lower, false, r"\u225?"), (Case::Upper, true, "A"), (Case::Keep, true, "a")] {
        let output = convert_bytes(input.as_bytes(), Charset::Unicode, Charset::Unicode,
            &ConvertOptions { case, strip_marks }).unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), format!("{{\\rtf1\\ansi\\b {expected}\\b0}}"));
    }
}

#[test]
fn rtf_vietnamese_shapes_and_tones_survive_all_legacy_encodings() {
    // Visible text: đường tiếng Việt. No TCVN3-unrepresentable uppercase tones.
    let input = r"{\rtf1\ansi\b \u273?\u432?\u7901?ng ti\u7871?ng Vi\u7879?t\b0}";
    let mut bytes = input.as_bytes().to_vec();
    let mut from = Charset::Unicode;
    for to in [Charset::Tcvn3, Charset::VniWindows, Charset::Cp1258, Charset::Unicode] {
        bytes = convert_bytes(&bytes, from, to, &keep()).unwrap();
        from = to;
    }
    assert_eq!(String::from_utf8(bytes).unwrap(), input);
}

#[test]
fn rtf_case_modes_apply_across_visible_words() {
    let input = br"{\rtf1\ansi hello world. next word}";
    for (case, expected) in [(Case::Keep, "hello world. next word"),
        (Case::Upper, "HELLO WORLD. NEXT WORD"), (Case::Lower, "hello world. next word"),
        (Case::Sentence, "Hello world. Next word"), (Case::Words, "Hello World. Next Word")] {
        let bytes = convert_bytes(input, Charset::Unicode, Charset::Unicode,
            &ConvertOptions { case, strip_marks: false }).unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), format!("{{\\rtf1\\ansi {expected}}}"));
    }

    let formatted = b"{\\rtf1\\ansi hello {\\b world}. next \r\n{\\i line}}";
    let sent = convert_bytes(formatted, Charset::Unicode, Charset::Unicode,
        &ConvertOptions { case: Case::Sentence, strip_marks: false }).unwrap();
    assert_eq!(String::from_utf8(sent).unwrap(), r"{\rtf1\ansi Hello {\b world}. Next {\i line}}");

    let split_word = br"{\rtf1\ansi Vi{\b \u7879?t} nam}";
    let words = convert_bytes(split_word, Charset::Unicode, Charset::Unicode,
        &ConvertOptions { case: Case::Words, strip_marks: false }).unwrap();
    assert_eq!(String::from_utf8(words).unwrap(), r"{\rtf1\ansi Vi{\b \u7879?t} Nam}");
}

#[test]
fn legacy_encode_lossy_replaces_only_unrepresentable_chars() {
    assert_eq!(encode_file_bytes("\u{b8} 😀", Charset::Tcvn3), vec![0xb8, b' ', b'?']);
    assert_eq!(encode_file_bytes("a\u{301} 😀", Charset::Cp1258), vec![b'a', 0xec, b' ', b'?']);
}

#[test]
fn convert_all_case_modes_with_concrete_unicode_expectations() {
    for (mode, expected) in [
        (Case::Keep, "tôi yêu tiếng việt. bạn khỏe!"),
        (Case::Upper, "TÔI YÊU TIẾNG VIỆT. BẠN KHỎE!"),
        (Case::Lower, "tôi yêu tiếng việt. bạn khỏe!"),
        (Case::Sentence, "Tôi yêu tiếng việt. Bạn khỏe!"),
        (Case::Words, "Tôi Yêu Tiếng Việt. Bạn Khỏe!"),
    ] {
        let input = "tôi yêu tiếng việt. bạn khỏe!";
        let options = ConvertOptions { case: mode, strip_marks: false };
        assert_eq!(convert(input, Charset::Unicode, Charset::Unicode, &options), expected, "keys/source {input:?}, expected case {expected:?}");
    }
    let input = "ĐƯỜNG TIẾNG VIỆT";
    assert_eq!(convert(input, Charset::Unicode, Charset::Unicode,
        &ConvertOptions { case: Case::Lower, strip_marks: false }), "đường tiếng việt", "keys/source {input:?}: lower uppercase text");
}

#[test]
fn convert_strip_marks_removes_tones_shapes_and_stroke() {
    for (case, expected) in [(Case::Keep, "Duong tieng Viet"), (Case::Upper, "DUONG TIENG VIET")] {
        let input = "Đường tiếng Việt";
        assert_eq!(convert(input, Charset::Unicode, Charset::Unicode,
            &ConvertOptions { case, strip_marks: true }), expected, "keys/source {input:?}: strip marks");
    }
}

#[test]
fn convert_decodes_then_changes_case_then_encodes() {
    let keep = ConvertOptions { case: Case::Keep, strip_marks: false };
    assert_eq!(convert("tie^'ng Vie^.t", Charset::Viqr, Charset::Unicode, &keep), "tiếng Việt", "keys/source tie^'ng Vie^.t");
    assert_eq!(convert("tiếng Việt", Charset::Unicode, Charset::Viqr, &keep), "tie^'ng Vie^.t", "keys/source tiếng Việt");
    assert_eq!(convert("a\u{f9}", Charset::VniWindows, Charset::Tcvn3, &keep), "\u{b8}", "keys/source a<U+00F9>: VNI to TCVN3");
    assert_eq!(convert("\u{ae}", Charset::Tcvn3, Charset::Unicode,
        &ConvertOptions { case: Case::Upper, strip_marks: true }), "D", "keys/source <U+00AE>: decode đ, uppercase, strip stroke");
    assert_eq!(convert("tie^'ng Vie^.t", Charset::Viqr, Charset::Unicode,
        &ConvertOptions { case: Case::Upper, strip_marks: true }), "TIENG VIET", "keys/source tie^'ng Vie^.t: decode before changing case and stripping");
}
