mod common;
use common::{cases, options, Document};

#[test]
fn invalid_english_words_restore_immediately_and_stay_literal() {
    cases(options, &[("windows", "windows"), ("what", "what"), ("were", "were"),
        ("windows ", "windows "), ("what ", "what "), ("were ", "were ")]);
    let mut doc = Document::new(options());
    for (keys, expected) in [("w", "ư"), ("i", "ưi"), ("n", "win"), ("dows", "windows")] {
        doc.type_keys(keys); doc.expect(expected);
    }
}

#[test]
fn incomplete_syllable_restores_at_break_but_no_vowel_does_not() {
    cases(options, &[("aa ", "aa "), ("aw ", "aw "), ("dd ", "đ "),
        ("aa,", "aa,"), ("aa\n", "aa\n"), ("aasn ", "ấn ")]);
}

#[test]
fn disabled_spell_check_applies_marks_to_invalid_words() {
    cases(|| { let mut o = options(); o.spell_check = false; o }, &[
        ("abcs", "ábc"), ("aa ", "â "), ("kas ", "ká "), ("acfr", "ảc"),
    ]);
}

#[test]
fn disabled_restore_keeps_an_incomplete_transformation() {
    cases(|| { let mut o = options(); o.restore_invalid = false; o }, &[("aa ", "â ")]);
}

#[test]
fn spelling_initial_and_stopped_final_constraints() {
    cases(options, &[("kas ", "kas "), ("ghas ", "ghas "), ("nghas ", "nghas "),
        ("ces ", "ces "), ("qys ", "qys "), ("gias ", "giá "),
        ("kees ", "kế "), ("ghees ", "ghế "), ("nghees ", "nghế "),
        ("acs ", "ác "), ("achj ", "ạch "), ("apf ", "apf "), ("atr ", "atr "),
        ("caf", "cà"), ("caft", "caft")]);
}

#[test]
fn syllable_groups_and_permitted_finals_complete() {
    cases(options, &[
        ("bawng ", "băng "), ("baan ", "bân "), ("beeng ", "beeng "),
        ("beenh ", "bênh "), ("dduwng ", "đưng "), ("bown ", "bơn "),
        ("buoon ", "buôn "), ("tuowng ", "tương "), ("yeen ", "yên "),
        ("quyeen ", "quyên "), ("hoawn ", "hoăn "), ("khuan ", "khuan "),
        ("khuaan ", "khuân "), ("khuee ", "khuê "), ("huynh ", "huynh "),
        ("yeeu ", "yêu "), ("tieeu ", "tiêu "), ("ngoois ", "ngối "),
    ]);
}

#[test]
fn foreign_initials_require_the_option() {
    cases(options, &[("fas ", "fas "), ("jas ", "jas "), ("zas ", "zas ")]);
    cases(|| { let mut o = options(); o.allow_foreign_consonants = true; o }, &[
        ("fas ", "fá "), ("jas ", "já "), ("zas ", "zá "),
    ]);
}
