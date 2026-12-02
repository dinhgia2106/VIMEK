mod common;
use common::{options, Document};
use vimek_core::MacroTable;

fn document(auto_caps: bool, in_english: bool) -> Document {
    let mut o = options(); o.macros = true; o.macro_auto_caps = auto_caps; o.macro_in_english = in_english;
    let mut doc = Document::new(o);
    let mut macros = MacroTable::new(); macros.insert("bt", "bình thường");
    doc.engine.set_macros(macros); doc
}

#[test]
fn exact_macros_expand_only_at_the_break() {
    let mut doc = document(false, false); doc.type_keys("bt"); doc.expect("bt");
    doc.type_keys(" "); doc.expect("bình thường ");
    for (keys, expected) in [("BT ", "BT "), ("Bt,", "Bt,"), ("bt\n", "bình thường\n")] {
        let mut doc = document(false, false); doc.type_keys(keys); doc.expect(expected);
    }
}

#[test]
fn macro_auto_caps_follows_uppercase_and_first_letter() {
    for (keys, expected) in [("bt ", "bình thường "), ("BT ", "BÌNH THƯỜNG "), ("Bt ", "Bình thường ")] {
        let mut doc = document(true, false); doc.type_keys(keys); doc.expect(expected);
    }
}

#[test]
fn macros_match_displayed_word_or_original_keys() {
    for abbreviation in ["á", "as"] {
        let mut doc = document(false, false); let mut macros = MacroTable::new();
        macros.insert(abbreviation, "mở rộng"); doc.engine.set_macros(macros);
        doc.type_keys("as "); doc.expect("mở rộng ");
    }
}

#[test]
fn macro_in_english_flag_controls_expansion() {
    for (enabled, expected) in [(false, "bt "), (true, "bình thường ")] {
        let mut doc = document(true, enabled); doc.engine.set_vietnamese(false);
        doc.keys.push_str("<English>"); doc.type_keys("bt "); doc.expect(expected);
    }
    let mut doc = Document::new(options()); let mut macros = MacroTable::new();
    macros.insert("bt", "bình thường"); doc.engine.set_macros(macros);
    doc.type_keys("bt "); doc.expect("bt ");
}

#[test]
fn macro_table_lookup_remove_and_iteration() {
    let mut table = MacroTable::new(); table.insert("bt", "bình thường");
    assert_eq!(table.len(), 1, "keys/macro abbreviation: bt");
    for (typed, auto_caps, expected) in [("bt", false, Some("bình thường")),
        ("BT", false, None), ("BT", true, Some("BÌNH THƯỜNG")), ("Bt", true, Some("Bình thường"))] {
        assert_eq!(table.lookup(typed, auto_caps).as_deref(), expected, "keys {typed:?}, auto_caps={auto_caps}");
    }
    let entries: Vec<_> = table.iter().collect();
    assert_eq!(entries, vec![("bt", "bình thường")], "keys/macro abbreviation: bt");
    assert!(table.remove("bt"), "keys/macro abbreviation: bt");
    assert!(!table.remove("bt"), "keys/macro abbreviation: bt");
    assert_eq!(table.len(), 0, "keys/macro abbreviation: bt");
}

#[test]
fn macro_text_round_trip_escapes_newline_tab_and_backslash() {
    let mut table = MacroTable::new(); table.insert("bt", "dòng một\ndòng hai\tC:\\VIMEK");
    let serialized = table.to_text();
    assert_eq!(serialized.trim_end_matches('\n'), "bt\tdòng một\\ndòng hai\\tC:\\\\VIMEK", "keys/macro abbreviation: bt");
    let parsed = MacroTable::from_text(&serialized);
    assert_eq!(parsed.lookup("bt", false).as_deref(), Some("dòng một\ndòng hai\tC:\\VIMEK"), "keys/macro abbreviation: bt");
    let mut table = MacroTable::new(); table.insert("a\tb\\c\nd", "x\ty\\z\n");
    let parsed = MacroTable::from_text(&table.to_text());
    assert_eq!(parsed.lookup("a\tb\\c\nd", false).as_deref(), Some("x\ty\\z\n"), "keys/macro abbreviation: a<tab>b\\c<newline>d");
}
