mod common;
use common::{cases, options, Document};
use vimek_core::{charset, Charset, Key};

#[test]
fn word_breaks_finalize_before_typing_the_break() {
    cases(options, &[("aa as", "aa á"), ("aa.as", "aa.á"), ("aa1as", "aa1á"),
        ("aa\nas", "aa\ná"), ("aa\tas", "aa\tá"), ("dd!", "đ!")]);
}

#[test]
fn backspace_preserves_marks_and_moves_the_tone_old_style() {
    let mut doc = Document::new(options());
    doc.type_keys("hoans"); doc.expect("hoán");
    doc.key(Key::Backspace); doc.expect("hóa");
    doc.key(Key::Backspace); doc.expect("hó");
    doc.key(Key::Backspace); doc.expect("h");
    doc.key(Key::Backspace); doc.expect("");
    doc.key(Key::Backspace); doc.expect("");
    let mut doc = Document::new(options());
    doc.type_keys("tieengs"); doc.key(Key::Backspace); doc.expect("tiến");
}

#[test]
fn backspace_single_space_revives_the_previous_word() {
    let mut doc = Document::new(options());
    doc.type_keys("tieeng "); doc.key(Key::Backspace); doc.type_keys("s"); doc.expect("tiếng");
    assert_eq!(doc.engine.word(), "tiếng", "keys {:?}", doc.keys);
}

#[test]
fn literal_space_revival_example_from_section_six() {
    let mut doc = Document::new(options());
    doc.type_keys("tieeng "); doc.key(Key::Backspace); doc.type_keys("s"); doc.expect("tiếng");
}

#[test]
fn navigation_and_reset_end_the_word_without_finalizing_it() {
    for reset in [false, true] {
        let mut doc = Document::new(options()); doc.type_keys("aa"); doc.expect("â");
        if reset { doc.keys.push_str("<reset>"); doc.engine.reset(); }
        else { let output = doc.key(Key::Break); assert!(output.is_pass(), "keys {:?}", doc.keys); }
        assert_eq!(doc.engine.word(), "", "keys {:?}", doc.keys);
        doc.type_keys("s"); doc.expect("âs");
    }
}

#[test]
fn escape_restore_is_optional_and_consumes_the_escape() {
    let mut o = options(); o.escape_restores = true;
    let mut doc = Document::new(o); doc.type_keys("tieengs");
    let output = doc.key(Key::Escape); doc.expect("tieengs");
    assert!(!output.pass_key, "keys {:?}: restore consumes Escape", doc.keys);
    let mut doc = Document::new(options()); doc.type_keys("tieengs");
    let output = doc.key(Key::Escape); doc.expect("tiếng");
    assert!(output.is_pass(), "keys {:?}: disabled Escape passes", doc.keys);
}

#[test]
fn auto_capitalize_starts_unknown_then_follows_sentence_boundaries() {
    cases(|| { let mut o = options(); o.auto_capitalize = true; o }, &[
        ("ban", "ban"), ("ban. ban! ban? ban\nban", "ban. Ban! Ban? Ban\nBan"),
        ("ban, ban", "ban, ban"), ("ban.ban", "ban.ban"), ("ban. as", "ban. Á"),
    ]);
}

#[test]
fn reset_and_navigation_forget_pending_capitalization() {
    for reset in [false, true] {
        let mut o = options(); o.auto_capitalize = true;
        let mut doc = Document::new(o); doc.type_keys("ban. ");
        if reset { doc.engine.reset(); doc.keys.push_str("<reset>"); }
        else { doc.key(Key::Break); }
        doc.type_keys("ban"); doc.expect("ban. ban");
    }
}

#[test]
fn english_mode_passes_typing_and_switching_ends_the_word() {
    let mut doc = Document::new(options());
    assert!(doc.engine.is_vietnamese(), "keys {:?}: starts Vietnamese", doc.keys);
    doc.type_keys("aa"); doc.engine.set_vietnamese(false); doc.keys.push_str("<English>");
    assert!(!doc.engine.is_vietnamese(), "keys {:?}", doc.keys);
    doc.type_keys("as 123"); doc.expect("âas 123");
    doc.engine.set_vietnamese(true); doc.keys.push_str("<Vietnamese>");
    doc.type_keys("as"); doc.expect("âas 123á");
}

#[test]
fn set_options_ends_the_word() {
    let mut doc = Document::new(options()); doc.type_keys("aa");
    let mut o = options(); o.modern_tone = true; doc.engine.set_options(o);
    doc.keys.push_str("<set_options>"); doc.type_keys("hoaf"); doc.expect("âhoà");
    assert!(doc.engine.options().modern_tone, "keys {:?}", doc.keys);
}

#[test]
fn document_editing_counts_encoded_characters_and_word_is_unicode() {
    for make_charset in [
        || Charset::Unicode, || Charset::UnicodeCombining, || Charset::Cp1258,
        || Charset::Tcvn3, || Charset::VniWindows,
    ] {
        let mut o = options(); o.charset = make_charset();
        let mut doc = Document::new(o); doc.type_keys("hoans");
        assert_eq!(doc.text, charset::encode("hoán", make_charset()), "keys {:?}: encoded document", doc.keys);
        assert_eq!(doc.engine.word(), "hoán", "keys {:?}: Unicode word", doc.keys);
        doc.key(Key::Backspace);
        assert_eq!(doc.text, charset::encode("hóa", make_charset()), "keys {:?}: tone moved after encoded deletion", doc.keys);
        doc.key(Key::Backspace);
        assert_eq!(doc.text, charset::encode("hó", make_charset()), "keys {:?}: remove encoded vowel", doc.keys);
    }
}
