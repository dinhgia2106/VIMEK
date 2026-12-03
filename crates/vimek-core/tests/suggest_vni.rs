//! Independent contract tests for VNI support in `SuggestRun`.

use vimek_core::suggest::SuggestRun;
use vimek_core::{Engine, InputMethod, Key, Options};

fn engine_for(method: InputMethod) -> Engine {
    Engine::new(Options { method, ..Options::default() })
}

fn feed_char(engine: &mut Engine, run: &mut SuggestRun, c: char) {
    let out = engine.key(Key::Char(c));
    run.erase(out.backspaces);
    run.append_str(&out.text);
    if out.pass_key {
        run.append(c);
    }
    run.key(c);
}

fn feed_backspace(engine: &mut Engine, run: &mut SuggestRun) {
    let out = engine.key(Key::Backspace);
    run.erase(out.backspaces);
    run.append_str(&out.text);
    if out.pass_key {
        run.erase(1);
    }
}

fn feed_str(engine: &mut Engine, run: &mut SuggestRun, keys: &str) {
    for c in keys.chars() {
        if c == '\u{8}' {
            feed_backspace(engine, run);
        } else {
            feed_char(engine, run, c);
        }
    }
}

#[test]
fn new_defaults_to_telex_and_same_method_keeps_run() {
    let mut engine = engine_for(InputMethod::Telex);
    let mut run = SuggestRun::new();

    feed_str(&mut engine, &mut run, "tieengs");
    assert_eq!(run.window(), "tiếng");
    assert_eq!(run.model_raw(), "tieengs");

    let key_before = run.request_key();
    run.set_method(InputMethod::Telex);
    assert!(!run.is_empty());
    assert_eq!(run.window(), "tiếng");
    assert_eq!(run.model_raw(), "tieengs");
    assert_eq!(run.request_key(), key_before);
}

#[test]
fn set_method_clears_only_when_method_changes() {
    let mut engine = engine_for(InputMethod::Vni);
    let mut run = SuggestRun::new();
    run.set_method(InputMethod::Vni);

    feed_str(&mut engine, &mut run, "To6i ye6u tie6ng1");
    assert_eq!(run.context(), "Tôi yêu ");
    assert_eq!(run.window(), "tiếng");
    assert_eq!(run.model_raw(), "tieng");

    // Re-setting the same method must not clear the run.
    run.set_method(InputMethod::Vni);
    assert!(!run.is_empty());
    assert_eq!(run.context(), "Tôi yêu ");
    assert_eq!(run.window(), "tiếng");
    assert_eq!(run.model_raw(), "tieng");

    // Changing method clears the entire run (context, window, screen, raw).
    run.set_method(InputMethod::Telex);
    assert!(run.is_empty());
    assert_eq!(run.context(), "");
    assert_eq!(run.window(), "");
    assert_eq!(run.screen(), "");
    assert_eq!(run.raw(), "");
    assert_eq!(run.model_raw(), "");
}

#[test]
fn reset_preserves_vni_method() {
    let mut engine = engine_for(InputMethod::Vni);
    let mut run = SuggestRun::new();
    run.set_method(InputMethod::Vni);

    feed_str(&mut engine, &mut run, "tie6ng1");
    assert_eq!(run.model_raw(), "tieng");

    run.reset();
    engine.reset();
    assert!(run.is_empty());

    feed_str(&mut engine, &mut run, "Vie6t5");
    assert_eq!(run.window(), "Việt");
    assert_eq!(run.model_raw(), "Viet");

    // Request key must still match a fresh VNI run and differ from a Telex run.
    let mut fresh_vni = SuggestRun::new();
    fresh_vni.set_method(InputMethod::Vni);
    let mut vni_engine = engine_for(InputMethod::Vni);
    feed_str(&mut vni_engine, &mut fresh_vni, "Vie6t5");
    assert_eq!(run.request_key(), fresh_vni.request_key());

    let mut telex = SuggestRun::new();
    let mut telex_engine = engine_for(InputMethod::Telex);
    feed_str(&mut telex_engine, &mut telex, "Vieetj");
    assert_ne!(run.request_key(), telex.request_key());
}

#[test]
fn vni_model_raw_strips_marks_and_drops_consumed_digits() {
    let cases = [
        ("tie6ng1", "tiếng", "tieng"),
        ("Vie6t5", "Việt", "Viet"),
        ("d9u7o7ng2", "đường", "duong"),
        ("D9U7O7NG2", "ĐƯỜNG", "DUONG"),
        ("a61", "ấ", "a"),
        ("a81", "ắ", "a"),
        ("o62", "ồ", "o"),
        ("o73", "ở", "o"),
        ("u74", "ữ", "u"),
        ("e65", "ệ", "e"),
        ("a10", "a", "a"),
        ("hoa2", "hòa", "hoa"),
        ("To6i", "Tôi", "Toi"),
    ];

    for (keys, want_window, want_model_raw) in cases {
        let mut engine = engine_for(InputMethod::Vni);
        let mut run = SuggestRun::new();
        run.set_method(InputMethod::Vni);

        feed_str(&mut engine, &mut run, keys);
        assert_eq!(run.window(), want_window, "window for {keys:?}");
        assert_eq!(run.model_raw(), want_model_raw, "model_raw for {keys:?}");
    }
}

#[test]
fn vni_model_raw_preserves_uppercase_punctuation_and_literal_digits() {
    // Pure literal digits.
    let mut engine = engine_for(InputMethod::Vni);
    let mut run = SuggestRun::new();
    run.set_method(InputMethod::Vni);
    feed_str(&mut engine, &mut run, "2026");
    assert_eq!(run.window(), "2026");
    assert_eq!(run.model_raw(), "2026");

    // Consonant + literal digits (digits not consumed as marks).
    engine.reset();
    run.reset();
    feed_str(&mut engine, &mut run, "V2026");
    assert_eq!(run.window(), "V2026");
    assert_eq!(run.model_raw(), "V2026");

    // Escaped double digit in VNI leaves a literal digit in the window.
    engine.reset();
    run.reset();
    feed_str(&mut engine, &mut run, "a11");
    assert_eq!(run.window(), "a1");
    assert_eq!(run.model_raw(), "a1");

    // Mixed consumed digits, punctuation, uppercase, and literal digits in one window.
    engine.reset();
    run.reset();
    feed_str(&mut engine, &mut run, "tie6ng1,Vie6t5-2026!");
    assert_eq!(run.window(), "tiếng,Việt-2026!");
    assert_eq!(run.model_raw(), "tieng,Viet-2026!");
}

#[test]
fn vni_model_raw_reflects_current_window_only_and_handles_backspace() {
    let mut engine = engine_for(InputMethod::Vni);
    let mut run = SuggestRun::new();
    run.set_method(InputMethod::Vni);

    feed_str(&mut engine, &mut run, "Xin cha2o tie6ng1");
    assert_eq!(run.context(), "Xin chào ");
    assert_eq!(run.window(), "tiếng");
    assert_eq!(run.model_raw(), "tieng");

    // Backspace edits the current window and model_raw updates accordingly.
    feed_backspace(&mut engine, &mut run);
    assert_eq!(run.window(), "tiến");
    assert_eq!(run.model_raw(), "tien");
}

#[test]
fn telex_model_raw_behavior_is_unchanged() {
    let mut engine = engine_for(InputMethod::Telex);
    let mut run = SuggestRun::new();

    feed_str(&mut engine, &mut run, "Hello xinchao,toilaGia");
    assert_eq!(run.context(), "Hello ");
    assert_eq!(run.window(), "xinchao,toilaGia");
    assert_eq!(run.model_raw(), "xinchao,toilaGia");

    engine.reset();
    run.reset();
    feed_str(&mut engine, &mut run, "dduwowngf");
    assert_eq!(run.window(), "đường");
    assert_eq!(run.model_raw(), "dduwowngf");
}

#[test]
fn request_key_distinguishes_identical_chunks_across_methods() {
    let mut telex_engine = engine_for(InputMethod::Telex);
    let mut telex = SuggestRun::new();
    feed_str(&mut telex_engine, &mut telex, "Hello xinchao");

    let mut vni_engine = engine_for(InputMethod::Vni);
    let mut vni = SuggestRun::new();
    vni.set_method(InputMethod::Vni);
    feed_str(&mut vni_engine, &mut vni, "Hello xinchao");

    // Identical context, window, screen, and model_raw.
    assert_eq!(telex.context(), vni.context());
    assert_eq!(telex.window(), vni.window());
    assert_eq!(telex.screen(), vni.screen());
    assert_eq!(telex.model_raw(), vni.model_raw());

    // Request key must still distinguish the two methods.
    assert_ne!(telex.request_key(), vni.request_key());

    // Different non-VNI methods with identical chunks should also be distinguished.
    let mut st1_engine = engine_for(InputMethod::SimpleTelex1);
    let mut st1 = SuggestRun::new();
    st1.set_method(InputMethod::SimpleTelex1);
    feed_str(&mut st1_engine, &mut st1, "Hello xinchao");

    let mut st2_engine = engine_for(InputMethod::SimpleTelex2);
    let mut st2 = SuggestRun::new();
    st2.set_method(InputMethod::SimpleTelex2);
    feed_str(&mut st2_engine, &mut st2, "Hello xinchao");

    assert_ne!(vni.request_key(), st1.request_key());
    assert_ne!(vni.request_key(), st2.request_key());
    assert_ne!(telex.request_key(), st1.request_key());
    assert_ne!(telex.request_key(), st2.request_key());
    assert_ne!(st1.request_key(), st2.request_key());
}
