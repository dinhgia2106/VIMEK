mod common;
use common::{cases, options, Document};
use vimek_core::{InputMethod, Key};

#[test]
fn telex_bracket_undo_requires_the_same_adjacent_key() {
    cases(options, &[
        ("[[", "["), ("{{", "{"), ("]]", "]"), ("}}", "}"),
        ("[[[", "[["), ("{{{", "{{"), ("[{", "[{"), ("[]", "[]"), ("{}", "{}"),
        ("c[[", "c["), ("][", "ươ"), ("][[", "ư["), ("]s[[", "ứ["),
        ("[s[", "[s["), ("[[as", "[as"), ("[[ as", "[ á"),
    ]);
}

#[test]
fn telex_bracket_undo_works_without_spelling_or_restoration() {
    cases(|| { let mut o = options(); o.spell_check = false; o.restore_invalid = false; o }, &[
        ("[[", "["), ("]]", "]"), ("{{", "{"), ("}}", "}"),
    ]);
}

#[test]
fn backspace_after_bracket_undo_allows_a_fresh_bracket() {
    let mut doc = Document::new(options());
    doc.type_keys("[["); doc.expect("[");
    doc.key(Key::Backspace); doc.expect("");
    doc.type_keys("["); doc.expect("ơ");
}

#[test]
fn simple_telex_brackets_are_always_literal() {
    for method in [InputMethod::SimpleTelex1, InputMethod::SimpleTelex2] {
        let mut o = options(); o.method = method;
        let mut doc = Document::new(o);
        doc.type_keys("[ ] { } [[ ]] {{ }}");
        doc.expect("[ ] { } [[ ]] {{ }}");
    }
}

#[test]
fn telex_every_key_and_target_priority() {
    cases(options, &[
        ("as", "á"), ("af", "à"), ("ar", "ả"), ("ax", "ã"), ("aj", "ạ"),
        ("asz", "a"), ("aa", "â"), ("ee", "ê"), ("oo", "ô"),
        ("aw", "ă"), ("uw", "ư"), ("ow", "ơ"), ("tuowng", "tương"),
        ("dd", "đ"), ("w", "ư"), ("[", "ơ"), ("]", "ư"), ("{", "Ơ"), ("}", "Ư"),
        ("s", "s"), ("f", "f"), ("r", "r"), ("x", "x"), ("j", "j"),
        ("z", "z"), ("bz", "bz"), ("cw", "cư"),
    ]);
}

#[test]
fn vni_every_key() {
    cases(|| { let mut o = options(); o.method = InputMethod::Vni; o }, &[
        ("a1", "á"), ("a2", "à"), ("a3", "ả"), ("a4", "ã"), ("a5", "ạ"),
        ("a10", "a"), ("a6", "â"), ("e6", "ê"), ("o6", "ô"),
        ("u7", "ư"), ("o7", "ơ"), ("tuo7ng", "tương"), ("a8", "ă"), ("d9", "đ"),
        ("0", "0"), ("a0", "a0"), ("1", "1"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9"),
    ]);
}

#[test]
fn free_placement_telex_and_simple_one() {
    for method in [InputMethod::Telex, InputMethod::SimpleTelex1] {
        let make = || {
            let mut o = options();
            o.method = match &method { InputMethod::Telex => InputMethod::Telex, _ => InputMethod::SimpleTelex1 };
            o
        };
        cases(make, &[("tieengs", "tiếng"), ("tiengse", "tiếng"), ("tienges", "tiếng"),
            ("dand", "đan"), ("tuongw", "tương")]);
    }
}

#[test]
fn free_placement_vni() {
    cases(|| { let mut o = options(); o.method = InputMethod::Vni; o }, &[
        ("tie6ng1", "tiếng"), ("tieng16", "tiếng"), ("tieng61", "tiếng"), ("dan9", "đan"),
    ]);
}

#[test]
fn undo_locks_the_word_until_a_break() {
    cases(options, &[("aaa", "aa"), ("ass", "as"), ("asss", "ass"), ("ddd", "dd"),
        ("uww", "uw"), ("ww", "w"), ("assaa", "asaa"), ("ass as", "as á")]);
    cases(|| { let mut o = options(); o.method = InputMethod::Vni; o }, &[
        ("a11", "a1"), ("a111", "a11"), ("a11 a1", "a1 á"),
    ]);
}

#[test]
fn different_mark_replaces_previous_mark() {
    cases(options, &[("awa", "â"), ("oow", "ơ")]);
    cases(|| { let mut o = options(); o.method = InputMethod::Vni; o }, &[
        ("a86", "â"), ("o67", "ơ"),
    ]);
}

#[test]
fn simple_telex_differences() {
    for method in [InputMethod::SimpleTelex1, InputMethod::SimpleTelex2] {
        let mut o = options(); o.method = method;
        let mut doc = Document::new(o); doc.type_keys("w []{}"); doc.expect("w []{}");
    }
    cases(|| { let mut o = options(); o.method = InputMethod::SimpleTelex2; o }, &[
        ("tienge", "tienge"), ("dand", "dand"), ("tuongw", "tuongw"),
        ("tieengs", "tiếng"), ("dd", "đ"), ("aw", "ă"), ("oo", "ô"),
    ]);
}

#[test]
fn uppercase_keys_preserve_letter_case() {
    cases(options, &[("Vieetj", "Việt"), ("VIEETJ", "VIỆT"), ("DDUWOWNGF", "ĐƯỜNG"),
        ("aS", "á"), ("As", "Á"), ("dD", "đ"), ("Dd", "Đ")]);
}

#[test]
fn sentence_smoke_tests() {
    cases(options, &[("Tooi yeeu tieengs Vieetj", "Tôi yêu tiếng Việt"),
        ("dduwowngf", "đường"), ("hello world ", "hello world "), ("VIMEK 2026", "VIMEK 2026")]);
    cases(|| { let mut o = options(); o.method = InputMethod::Vni; o }, &[
        ("tie6ng1 Vie6t5", "tiếng Việt"),
    ]);
}

#[test]
fn plain_letters_and_natural_backspace_are_pass_outputs() {
    let mut doc = Document::new(options());
    for c in "ban".chars() {
        let output = doc.key(Key::Char(c));
        assert!(output.is_pass(), "keys {:?}: plain letter must pass", doc.keys);
        assert!(output.pass_key && output.backspaces == 0 && output.text.is_empty(), "keys {:?}", doc.keys);
    }
    let output = doc.key(Key::Backspace);
    assert!(output.is_pass(), "keys {:?}: natural backspace must pass", doc.keys);
    doc.expect("ba");

    let mut doc = Document::new(options());
    doc.type_keys("a");
    let output = doc.key(Key::Char('s'));
    assert!(!output.is_pass(), "keys {:?}: adding a tone requires an edit", doc.keys);
    doc.expect("á");
}
