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

// ---------------------------------------------------------------------------
// Elastic chunk, explicit choice with rejection, and commit wire contracts.
// ---------------------------------------------------------------------------

use vimek_core::suggest::{commit_json, elastic_chunk_json, selection_choice_json};

fn parse_object(encoded: &str) -> serde_json::Map<String, Value> {
    let parsed: Value = serde_json::from_str(encoded).expect("body must be valid JSON");
    parsed.as_object().expect("body must be a JSON object").clone()
}

#[test]
fn elastic_chunk_has_elastic_flag_and_k() {
    for k in [0usize, 1, 5, 32, 40, 1000] {
        let object = parse_object(&elastic_chunk_json("hôm nay", "toidihoc", "toidihoc", k));
        assert_eq!(object.len(), 5);
        assert_eq!(object.get("elastic"), Some(&Value::Bool(true)));
        assert_eq!(object.get("k").and_then(Value::as_u64), Some(k as u64));
        assert_eq!(object.get("context").and_then(Value::as_str), Some("hôm nay"));
        assert_eq!(object.get("screen").and_then(Value::as_str), Some("toidihoc"));
        assert_eq!(object.get("raw").and_then(Value::as_str), Some("toidihoc"));
    }
}

#[test]
fn elastic_chunk_escapes_hostile_strings() {
    let context = "\"},\"elastic\":false,\"k\":1,\"x\":\"";
    let screen = "a\\b\n\t\u{0000}\u{001f}";
    let raw = "🙂 Tôi";
    let object = parse_object(&elastic_chunk_json(context, screen, raw, 7));
    assert_eq!(object.get("context").and_then(Value::as_str), Some(context));
    assert_eq!(object.get("screen").and_then(Value::as_str), Some(screen));
    assert_eq!(object.get("raw").and_then(Value::as_str), Some(raw));
    assert_eq!(object.get("elastic"), Some(&Value::Bool(true)));
    assert_eq!(object.get("k").and_then(Value::as_u64), Some(7));
}

#[test]
fn choice_omits_rejected_when_absent_empty_or_same() {
    for rejected in [None, Some(""), Some("học")] {
        let encoded = selection_choice_json("tôi đi", "hoc", "học", rejected);
        let object = parse_object(&encoded);
        assert_eq!(object.len(), 3, "{encoded}");
        assert!(!object.contains_key("rejected"), "{encoded}");
        assert_eq!(object.get("candidate").and_then(Value::as_str), Some("học"));
        assert_eq!(encoded, selection_json("tôi đi", "hoc", "học"));
    }
}

#[test]
fn choice_includes_distinct_rejected() {
    let object = parse_object(&selection_choice_json("tôi đi", "hoc", "học", Some("hóc")));
    assert_eq!(object.len(), 4);
    assert_eq!(object.get("context").and_then(Value::as_str), Some("tôi đi"));
    assert_eq!(object.get("raw").and_then(Value::as_str), Some("hoc"));
    assert_eq!(object.get("candidate").and_then(Value::as_str), Some("học"));
    assert_eq!(object.get("rejected").and_then(Value::as_str), Some("hóc"));
}

#[test]
fn choice_rejected_is_escaped_and_case_sensitive() {
    let hostile = "\"},\"candidate\":\"x\\\n\u{0001}🙂";
    let object = parse_object(&selection_choice_json("", "hoc", "học", Some(hostile)));
    assert_eq!(object.get("rejected").and_then(Value::as_str), Some(hostile));
    assert_eq!(object.get("candidate").and_then(Value::as_str), Some("học"));
    // Only an exact match is dropped: a different case is still a distinct rejection.
    let object = parse_object(&selection_choice_json("", "hoc", "học", Some("Học")));
    assert_eq!(object.get("rejected").and_then(Value::as_str), Some("Học"));
    // Whitespace-only rejection is not empty, so it is kept verbatim.
    let object = parse_object(&selection_choice_json("", "hoc", "học", Some(" ")));
    assert_eq!(object.get("rejected").and_then(Value::as_str), Some(" "));
}

#[test]
fn commit_json_round_trips_unicode_quotes_and_controls() {
    let controls: String = (0u8..=31).map(char::from).collect();
    for text in [
        "",
        "Hôm nay trời đẹp quá",
        "TO\u{0302}I combining marks",
        "\"quoted\" \\ back/slash",
        "\"},\"text\":\"injected",
        "你好 🦀 🙂",
        controls.as_str(),
        "line1\r\nline2\ttab\u{007f}\u{2028}\u{2029}",
    ] {
        let encoded = commit_json(text);
        let object = parse_object(&encoded);
        assert_eq!(object.len(), 1, "{encoded}");
        assert_eq!(object.get("text").and_then(Value::as_str), Some(text));
        assert!(!encoded.bytes().any(|b| b < 0x20), "raw control byte in {encoded:?}");
    }
}

#[test]
fn commit_json_keeps_unicode_unescaped() {
    let encoded = commit_json("Việt Nam 🙂");
    assert!(encoded.contains("Việt Nam 🙂"), "{encoded}");
}

#[test]
fn feedback_retract_and_override_json_contracts() {
    use vimek_core::suggest::{feedback_override_json, feedback_retract_json};

    let ret = parse_object(&feedback_retract_json("đi vào ", "conga", "con gà"));
    assert_eq!(ret.len(), 4);
    assert_eq!(ret.get("action").and_then(Value::as_str), Some("retract"));
    assert_eq!(ret.get("context").and_then(Value::as_str), Some("đi vào "));
    assert_eq!(ret.get("raw").and_then(Value::as_str), Some("conga"));
    assert_eq!(ret.get("candidate").and_then(Value::as_str), Some("con gà"));

    let ov = parse_object(&feedback_override_json(
        "đi vào ",
        "conga",
        "cổng a",
        Some("con gà"),
        "undo_repair",
    ));
    assert_eq!(ov.len(), 6);
    assert_eq!(ov.get("action").and_then(Value::as_str), Some("override"));
    assert_eq!(ov.get("committed").and_then(Value::as_str), Some("cổng a"));
    assert_eq!(ov.get("rejected").and_then(Value::as_str), Some("con gà"));
    assert_eq!(ov.get("reason").and_then(Value::as_str), Some("undo_repair"));

    let ov_empty = parse_object(&feedback_override_json("", "wfh", "wfh", None, "empty_miss"));
    assert_eq!(ov_empty.len(), 5);
    assert!(!ov_empty.contains_key("rejected"));
    assert_eq!(ov_empty.get("reason").and_then(Value::as_str), Some("empty_miss"));
}
