mod common;
use vimek_core::{charset::{decode, encode}, Charset};

// Handwritten precomposed oracle, in none / sắc / huyền / hỏi / ngã / nặng order.
// No normalization library or engine output is used to create these expectations.
const VOWELS: &[(&str, &str, &str, &str)] = &[
    ("aáàảãạ", "AÁÀẢÃẠ", "a", ""),
    ("ăắằẳẵặ", "ĂẮẰẲẴẶ", "a", "\u{306}"),
    ("âấầẩẫậ", "ÂẤẦẨẪẬ", "a", "\u{302}"),
    ("eéèẻẽẹ", "EÉÈẺẼẸ", "e", ""),
    ("êếềểễệ", "ÊẾỀỂỄỆ", "e", "\u{302}"),
    ("iíìỉĩị", "IÍÌỈĨỊ", "i", ""),
    ("oóòỏõọ", "OÓÒỎÕỌ", "o", ""),
    ("ôốồổỗộ", "ÔỐỒỔỖỘ", "o", "\u{302}"),
    ("ơớờởỡợ", "ƠỚỜỞỠỢ", "o", "\u{31b}"),
    ("uúùủũụ", "UÚÙỦŨỤ", "u", ""),
    ("ưứừửữự", "ƯỨỪỬỮỰ", "u", "\u{31b}"),
    ("yýỳỷỹỵ", "YÝỲỶỸỴ", "y", ""),
];
const TONES: [&str; 6] = ["", "\u{301}", "\u{300}", "\u{309}", "\u{303}", "\u{323}"];

#[test]
fn all_vietnamese_vowels_and_tones_round_trip_in_every_charset() {
    let charsets: [(&str, fn() -> Charset); 6] = [
        ("Unicode", || Charset::Unicode), ("UnicodeCombining", || Charset::UnicodeCombining),
        ("Cp1258", || Charset::Cp1258), ("Tcvn3", || Charset::Tcvn3),
        ("VniWindows", || Charset::VniWindows), ("Viqr", || Charset::Viqr),
    ];
    let mut failures = Vec::new();
    for (name, make) in charsets {
        for &(lower, upper, _, _) in VOWELS {
            for (uppercase, row) in [(false, lower), (true, upper)] {
                for (tone, letter) in row.chars().enumerate() {
                    let source = letter.to_string();
                    let expected = if name == "Tcvn3" && uppercase && tone != 0 {
                        lower.chars().nth(tone).unwrap().to_string()
                    } else { source.clone() };
                    let encoded = encode(&source, make());
                    let actual = decode(&encoded, make());
                    if actual != expected {
                        failures.push(format!("keys/source {source:?}, {name}, encoded {encoded:?}: actual {actual:?}, expected {expected:?}"));
                    }
                }
            }
        }
        for letter in "bcdđghklmnpqrstvxBCDĐGHKLMNPQRSTVX".chars() {
            let source = letter.to_string();
            let encoded = encode(&source, make());
            let actual = decode(&encoded, make());
            if actual != source {
                failures.push(format!("keys/source {source:?}, {name}: actual {actual:?}, expected {source:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn combining_and_cp1258_forms_match_independent_decomposition_table() {
    let mut failures = Vec::new();
    for &(lower, upper, base, shape) in VOWELS {
        for (uppercase, row) in [(false, lower), (true, upper)] {
            let base = if uppercase { base.to_uppercase() } else { base.to_string() };
            let shaped = row.chars().next().unwrap();
            for (tone_index, letter) in row.chars().enumerate() {
                let tone = TONES[tone_index];
                // Dot below (CCC 220) precedes circumflex/breve (CCC 230),
                // but follows a horn (CCC 216).
                let nfd = if tone_index == 5 && !shape.is_empty() && shape != "\u{31b}" {
                    format!("{base}{tone}{shape}")
                } else { format!("{base}{shape}{tone}") };
                let cp1258 = format!("{shaped}{tone}");
                for (name, encoded, expected) in [
                    ("NFD", encode(&letter.to_string(), Charset::UnicodeCombining), nfd.clone()),
                    ("Cp1258", encode(&letter.to_string(), Charset::Cp1258), cp1258.clone()),
                ] {
                    if encoded != expected {
                        failures.push(format!("keys/source {letter:?}, {name}: actual {encoded:?}, expected {expected:?}"));
                    }
                }
                let actual = decode(&nfd, Charset::UnicodeCombining);
                if actual != letter.to_string() {
                    failures.push(format!("keys/source {nfd:?}, NFD decode: actual {actual:?}, expected {letter:?}"));
                }
            }
        }
    }
    assert_eq!(encode("đĐ", Charset::UnicodeCombining), "đĐ", "keys/source đĐ");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn tcvn3_known_windows_1252_characters() {
    for (source, expected) in [("á", "\u{b8}"), ("đ", "\u{ae}"), ("Đ", "\u{a7}")] {
        assert_eq!(encode(source, Charset::Tcvn3), expected, "keys/source {source:?}: TCVN3 encoding");
        assert_eq!(decode(expected, Charset::Tcvn3), source, "keys/source {expected:?}: TCVN3 decoding");
    }
    assert_eq!(decode(&encode("Á", Charset::Tcvn3), Charset::Tcvn3), "á", "keys/source Á: documented uppercase tone loss");
}

#[test]
fn vni_windows_known_pairs_and_single_bytes() {
    for (source, expected) in [("á", "a\u{f9}"), ("ơ", "\u{f4}"), ("đ", "\u{f1}")] {
        assert_eq!(encode(source, Charset::VniWindows), expected, "keys/source {source:?}: VNI encoding");
        assert_eq!(decode(expected, Charset::VniWindows), source, "keys/source {expected:?}: VNI decoding");
    }
}

#[test]
fn viqr_known_sentence_and_each_mark() {
    for (source, expected) in [("tiếng Việt", "tie^'ng Vie^.t"), ("á", "a'"), ("à", "a`"),
        ("ả", "a?"), ("ã", "a~"), ("ạ", "a."), ("â", "a^"), ("ă", "a("),
        ("ơ", "o+"), ("ư", "u+"), ("đ", "dd")] {
        assert_eq!(encode(source, Charset::Viqr), expected, "keys/source {source:?}: VIQR encoding");
        assert_eq!(decode(expected, Charset::Viqr), source, "keys/source {expected:?}: VIQR decoding");
    }
}

#[test]
fn unrepresentable_characters_are_preserved() {
    for make in [|| Charset::Unicode, || Charset::UnicodeCombining, || Charset::Cp1258,
        || Charset::Tcvn3, || Charset::VniWindows, || Charset::Viqr] {
        let source = "🙂中";
        assert_eq!(encode(source, make()), source, "keys/source {source:?}: encode foreign characters");
        assert_eq!(decode(source, make()), source, "keys/source {source:?}: decode foreign characters");
    }
}
