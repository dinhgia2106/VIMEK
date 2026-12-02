mod common;
use common::{cases, options, Document};

#[test]
fn tone_placement_old_style() {
    cases(options, &[
        ("hoaf", "hòa"), ("hoef", "hòe"), ("thuyr", "thủy"), ("khuyur", "khuỷu"),
        ("ngoaif", "ngoài"), ("nguowif", "người"), ("tieengs", "tiếng"),
        ("khuyeen", "khuyên"), ("khuyeenf", "khuyền"), ("quys", "quý"),
        ("giaf", "già"), ("gif", "gì"), ("giuf", "giù"),
        ("hais", "hái"), ("muaf", "mùa"), ("cuar", "của"),
        ("hoanf", "hoàn"), ("huynhf", "huỳnh"), ("toans", "toán"),
        ("muoons", "muốn"), ("cuwas", "cứa"), ("bawsn", "bắn"),
    ]);
}

#[test]
fn modern_style_only_changes_open_oa_oe_uy() {
    cases(|| { let mut o = options(); o.modern_tone = true; o }, &[
        ("hoaf", "hoà"), ("hoef", "hoè"), ("thuyr", "thuỷ"),
        ("khuyur", "khuỷu"), ("ngoaif", "ngoài"), ("quys", "quý"), ("giaf", "già"),
        ("hoanf", "hoàn"), ("muaf", "mùa"),
    ]);
}

#[test]
fn tone_moves_as_the_vowel_group_and_final_grow() {
    let mut doc = Document::new(options());
    for (keys, expected) in [("hos", "hó"), ("a", "hóa"), ("n", "hoán")] {
        doc.type_keys(keys); doc.expect(expected);
        assert_eq!(doc.engine.word(), expected, "keys {:?}: Unicode word", doc.keys);
    }
    let mut doc = Document::new(options());
    for (keys, expected) in [("tis", "tí"), ("e", "tíe"), ("e", "tiế"), ("ng", "tiếng")] {
        doc.type_keys(keys); doc.expect(expected);
    }
}

#[test]
fn horn_completion_and_word_end_normalization() {
    let mut doc = Document::new(options());
    for (keys, expected) in [("dduwo", "đưo"), ("n", "đươn"), ("gf", "đường")] {
        doc.type_keys(keys); doc.expect(expected);
    }
    cases(options, &[("thuowr ", "thuở "), ("tuowi", "tươi"), ("huowu", "hươu")]);
}
