//! Independent tests for the explicit-selection wire contract.

use serde_json::Value;
use vimek_core::suggest::selection_json;

fn assert_round_trip(context: &str, raw: &str, candidate: &str) {
    let encoded = selection_json(context, raw, candidate);
    let parsed: Value = serde_json::from_str(&encoded).expect("selection must be valid JSON");
    let object = parsed.as_object().expect("selection must be a JSON object");
    assert_eq!(
        object.len(),
        3,
        "selection must contain exactly its three fields"
    );
    assert_eq!(object.get("context").and_then(Value::as_str), Some(context));
    assert_eq!(object.get("raw").and_then(Value::as_str), Some(raw));
    assert_eq!(
        object.get("candidate").and_then(Value::as_str),
        Some(candidate)
    );
}

#[test]
fn selection_has_exact_fields_even_when_empty() {
    assert_round_trip("", "", "");
}

#[test]
fn vietnamese_and_supplementary_unicode_round_trip() {
    assert_round_trip("tôi gặp bạn 🙂", "toigapban", "Tôi gặp bạn");
    assert_round_trip("你好 🦀", "congB", "cổng B");
}

#[test]
fn quotes_backslashes_and_json_looking_text_are_strings() {
    assert_round_trip(
        "\"context\":\"fake\",\"screen\":false",
        r#"a\b"c/d"#,
        "\"},\"k\":99,\"candidate\":\"injected",
    );
}

#[test]
fn every_ascii_control_character_is_escaped_and_preserved() {
    let controls: String = (0u8..=31).map(char::from).collect();
    assert_round_trip(
        &controls,
        "raw\0keys\r\n",
        "candidate\t\u{0008}\u{000c}\u{001f}",
    );
}

#[test]
fn serialization_preserves_original_unicode_form_case_and_whitespace() {
    assert_round_trip(
        "  TO\u{0302}I\tGA\u{0323}\u{0306}P  ",
        " ToIYeuBan ",
        "  Tôi yêu bạn  ",
    );
}
