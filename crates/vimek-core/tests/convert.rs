use vimek_core::{convert::{convert, Case, ConvertOptions}, Charset};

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
