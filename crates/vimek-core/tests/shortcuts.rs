mod common;
use common::{cases, options};

#[test]
fn shortcuts_are_off_by_default() {
    cases(options, &[("cc", "cc"), ("gg", "gg"), ("kk", "kk"), ("nn", "nn"),
        ("pp", "pp"), ("qq", "qq"), ("tt", "tt"), ("f", "f"), ("j", "j"),
        ("ag", "ag"), ("ah", "ah"), ("ak", "ak")]);
}

#[test]
fn every_quick_telex_pair_and_case() {
    cases(|| { let mut o = options(); o.quick_telex = true; o }, &[
        ("cc", "ch"), ("gg", "gi"), ("kk", "kh"), ("nn", "ng"),
        ("pp", "ph"), ("qq", "qu"), ("tt", "th"),
        ("CC", "CH"), ("Cc", "Ch"), ("cC", "ch"), ("GG", "GI"),
        ("kka ", "kha "), ("cca ", "cha "),
    ]);
}

#[test]
fn every_quick_initial() {
    cases(|| { let mut o = options(); o.quick_initial = true; o }, &[
        ("f", "ph"), ("j", "gi"), ("w", "qu"),
        ("fa ", "pha "), ("ja ", "gia "), ("wa ", "qua "),
    ]);
}

#[test]
fn uppercase_quick_initial_at_an_empty_word() {
    // Section 3: a quick initial starts the word; only its first letter follows the key case.
    cases(|| { let mut o = options(); o.quick_initial = true; o }, &[
        ("F", "Ph"), ("J", "Gi"), ("W", "Qu"),
    ]);
}

#[test]
fn quick_final_requires_an_acceptable_result_and_direct_vowel() {
    cases(|| { let mut o = options(); o.quick_final = true; o }, &[
        ("ag", "ang"), ("ah", "anh"), ("ak", "ach"),
        ("AG", "ANG"), ("Ah", "Anh"), ("aG", "aNg"),
        ("ug", "ung"), ("uh", "uh"), ("uk", "uk"),
        ("ang", "ang"), ("aks ", "ách "),
    ]);
}
