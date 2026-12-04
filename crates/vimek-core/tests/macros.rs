mod common;
use common::{options, Document};
use vimek_core::MacroTable;
use vimek_core::{Key, macros::{MacroFormat, MacroImportError}};

fn assert_import(text: &str, format: MacroFormat, entries: &[(&str, &str)]) {
    let mut bom_bytes = vec![0xef, 0xbb, 0xbf]; bom_bytes.extend(text.as_bytes());
    for imported in [MacroTable::import_text(text), MacroTable::import_bytes(text.as_bytes()).unwrap(),
        MacroTable::import_bytes(&bom_bytes).unwrap()] {
        assert_eq!(imported.format, format);
        assert_eq!(imported.table.len(), entries.len(), "source {text:?}");
        for &(key, value) in entries {
            assert_eq!(imported.table.lookup(key, false).as_deref(), Some(value), "key {key:?}");
        }
    }
}

#[test]
fn evkey_headers_and_headerless_pipe_files_import() {
    let entries = [("/-", "--------------------------"), ("/wb", "https://example.com/a:b||c"),
        ("/in41", "thông tin 41"), ("/wait", r"C:\path\n")];
    let body = "/-||--------------------------\n/wb||https://example.com/a:b||c\n/in41||thông tin 41\n/wait||C:\\path\\n\n";
    for header in [
        "^C<<Đây là dòng làm dấu Unicode, không được sửa hoặc xoá dòng này>>^C\n",
        "\u{3}<<Đây là dòng làm dấu Unicode, không được sửa hoặc xoá dòng này>>\u{3}\n",
        "#<<Đây là dòng làm dấu Unicode, không được sửa hoặc xoá dòng này>>#\n",
        "<<Đây là dòng làm dấu Unicode, không được sửa hoặc xoá dòng này>>\n", "",
    ] {
        assert_import(&format!("{header}{body}"), MacroFormat::Evkey, &entries);
    }
}

#[test]
fn unikey_and_openkey_import_colons_comments_and_utf16() {
    let body = "; this comment must not become a macro: ignored\nvn:Việt Nam\nurl:https://example.com/a:b||c\npath:C:\\path\\n\n";
    let entries = [("vn", "Việt Nam"), ("url", "https://example.com/a:b||c"), ("path", r"C:\path\n")];
    for (header, format) in [
        (";DO NOT DELETE THIS LINE*** version=1 ***\n", MacroFormat::Unikey),
        (";Compatible OpenKey Macro Data file\n", MacroFormat::OpenKey),
    ] {
        let source = format!("{header}{body}");
        assert_import(&source, format, &entries);
        for little_endian in [true, false] {
            let mut bytes = if little_endian { vec![0xff, 0xfe] } else { vec![0xfe, 0xff] };
            for unit in source.encode_utf16() {
                bytes.extend(if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() });
            }
            let imported = MacroTable::import_bytes(&bytes).unwrap();
            assert_eq!(imported.format, format);
            assert_eq!(imported.table.len(), entries.len());
            for (key, value) in entries {
                assert_eq!(imported.table.lookup(key, false).as_deref(), Some(value));
            }
        }
    }
}

#[test]
fn gotiengviet_plain_and_vimek_import_preserve_their_escape_contracts() {
    for header in ["Đừng xóa dòng này !", "Đừng xoá dòng này !"] {
        assert_import(&format!("{header}\nvn:Việt Nam\npath:C:\\path\\n\n"),
            MacroFormat::GoTiengViet, &[("vn", "Việt Nam"), ("path", r"C:\path\n")]);
    }
    assert_import("a = b\nurl=https://example.com/a:b||c\npath=C:\\path\\n\n", MacroFormat::Plain,
        &[("a", "b"), ("url", "https://example.com/a:b||c"), ("path", r"C:\path\n")]);
    let mut table = MacroTable::new();
    table.insert("vn", "Việt Nam\nnext\tC:\\path");
    table.insert("a\tb\\c\nd", "escaped key");
    assert_import(&table.to_text(), MacroFormat::Vimek,
        &[("vn", "Việt Nam\nnext\tC:\\path"), ("a\tb\\c\nd", "escaped key")]);
}

#[test]
fn macro_import_rejects_invalid_encodings_and_stray_nuls() {
    for bytes in [vec![0xff], vec![0xc3, 0x28], vec![0xff, 0xfe, 0x00],
        vec![0xff, 0xfe, 0x00, 0xd8], vec![0xfe, 0xff, 0xdc, 0x00], b"a=b\0c=d".to_vec()] {
        assert!(matches!(MacroTable::import_bytes(&bytes), Err(MacroImportError::InvalidEncoding)), "bytes {bytes:?}");
    }
}

fn symbol_document(auto_caps: bool, in_english: bool) -> Document {
    let mut o = options(); o.macros = true; o.macro_auto_caps = auto_caps; o.macro_in_english = in_english;
    let mut doc = Document::new(o);
    let mut table = MacroTable::new();
    for (key, value) in [("/-", "divider"), ("/wb", "welcome back"), ("/cta1", "contact one"),
        ("/in4", "short info"), ("/in41", "info one"), ("/in42", "info two"),
        ("c++", "cplusplus"), ("a.b", "dotted"), ("vn", "Việt Nam")] { table.insert(key, value); }
    doc.engine.set_macros(table); doc
}

#[test]
fn symbol_and_digit_macros_expand_only_on_complete_matches() {
    for (keys, expected) in [("/- ", "divider "), ("/wb ", "welcome back "),
        ("/cta1 ", "contact one "), ("/in4 ", "short info "), ("/in41 ", "info one "),
        ("c++ ", "cplusplus "), ("a.b ", "dotted "), ("(vn)", "(Việt Nam)"), ("/WB ", "/WB "),
        ("https://example.com/wb ", "https://example.com/wb "), ("a/wb ", "a/wb ")] {
        let mut doc = symbol_document(false, false); doc.type_keys(keys); doc.expect(expected);
    }
    let mut doc = symbol_document(false, false);
    doc.type_keys("/in4"); doc.expect("/in4");
    doc.type_keys("1"); doc.expect("/in41");
    doc.type_keys(" "); doc.expect("info one ");
}

#[test]
fn symbol_macro_backspace_edits_the_abbreviation() {
    let mut doc = symbol_document(false, false);
    doc.type_keys("/in41"); doc.key(Key::Backspace); doc.expect("/in4");
    doc.type_keys("2 "); doc.expect("info two ");
}

#[test]
fn symbol_macro_caps_and_english_flags_follow_the_contract() {
    for (keys, expected) in [("/WB ", "WELCOME BACK "), ("/Wb ", "Welcome back ")] {
        let mut doc = symbol_document(true, false); doc.type_keys(keys); doc.expect(expected);
    }
    for enabled in [false, true] {
        for (keys, expanded) in [("/- ", "divider "), ("/wb ", "welcome back "), ("/in41 ", "info one ")] {
            let mut doc = symbol_document(false, enabled); doc.engine.set_vietnamese(false);
            doc.type_keys(keys); doc.expect(if enabled { expanded } else { keys });
        }
    }
}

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

#[test]
fn deferred_word_macro_falls_back_when_longer_symbol_macro_is_incomplete() {
    let mut o = options();
    o.macros = true;
    let mut doc = Document::new(o);
    let mut macros = MacroTable::new();
    macros.insert("tp", "thành phố");
    macros.insert("tp.hcm", "Thành phố Hồ Chí Minh");
    doc.engine.set_macros(macros);
    doc.type_keys("tp. ");
    doc.expect("thành phố. ");
}
