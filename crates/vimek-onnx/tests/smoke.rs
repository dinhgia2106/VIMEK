//! A release check with the real OmniIME models: the backend loads, proposes the expected words for
//! unspaced input without accents, and answers quickly enough for typing.
//!
//! Set VIMEK_MODEL_RUNS to a folder holding ds-boundary-v3, ds-tagger-v3-crf and
//! ds-syllable-lm-v5 (or the legacy ds-boundary-v2, ds-tagger-large and ds-syllable-lm bundle),
//! and put onnxruntime.dll beside the test executable. Without VIMEK_MODEL_RUNS the test does
//! nothing.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use vimek_onnx::{Backend, Paths};

#[test]
fn real_models_segment_and_mark_unspaced_input() {
    let Some(runs) = std::env::var_os("VIMEK_MODEL_RUNS").map(PathBuf::from) else { return };
    let (boundary_dir, tagger_dir, lm_dir) = if runs.join("ds-boundary-v5").is_dir()
        && runs.join("ds-tagger-v8-sfcrf").is_dir()
        && runs.join("ds-syllable-lm-v8").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v5", "ds-tagger-v8-sfcrf", "ds-syllable-lm-v8")
    } else if runs.join("ds-boundary-v4").is_dir()
        && runs.join("ds-tagger-v7-sfcrf").is_dir()
        && runs.join("ds-syllable-lm-v7").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v4", "ds-tagger-v7-sfcrf", "ds-syllable-lm-v7")
    } else if runs.join("ds-boundary-v3").is_dir()
        && runs.join("ds-tagger-v3-crf").is_dir()
        && runs.join("ds-syllable-lm-v6").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v6")
    } else if runs.join("ds-boundary-v3").is_dir()
        && runs.join("ds-tagger-v3-crf").is_dir()
        && runs.join("ds-syllable-lm-v5").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v5")
    } else {
        ("ds-boundary-v2", "ds-tagger-large", "ds-syllable-lm")
    };
    let weights_file = runs.join("weights.json");
    let mut backend = Backend::load(Paths {
        boundary: runs.join(boundary_dir),
        tagger: runs.join(tagger_dir),
        lm: runs.join(lm_dir),
        history: None,
        weights: weights_file.is_file().then_some(weights_file),
        threads: 4,
    })
    .expect("native backend loads with the real models");

    let cases = [
        ("", "xinchao", "xin chào"),
        ("", "homnaytroidepqua", "hôm nay trời đẹp quá"),
        ("Tôi ", "yeuvietnam", "yêu việt nam"),
    ];
    let mut slowest = Duration::ZERO;
    for (context, typed, expected) in cases {
        let start = Instant::now();
        let candidates = backend.suggest(context, typed, typed, 5).expect("suggest");
        let took = start.elapsed();
        slowest = slowest.max(took);
        println!("{typed:>18} -> {candidates:?} ({} ms)", took.as_millis());
        assert!(
            candidates.iter().any(|c| c.to_lowercase() == expected),
            "{typed}: expected {expected:?} among {candidates:?}"
        );
    }
    // The worker answers off the keyboard hook; a reply should still come well within a second.
    assert!(slowest < Duration::from_millis(800), "slowest request took {slowest:?}");
}
