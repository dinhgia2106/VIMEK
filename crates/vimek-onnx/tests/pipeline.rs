//! Optional, independent model integration tests. No models or DLLs are downloaded.
//!
//! Set VIMEK_MODEL_RUNS and VIMEK_PARITY_FIXTURES to enable these tests.
//! VIMEK_PYTHON additionally enables history interchange through Python's public API.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use vimek_onnx::{Backend, Paths};

struct Case {
    context: String,
    screen: String,
    raw: String,
    k: usize,
    python: Vec<String>,
    python_elastic: Option<Vec<String>>,
}

struct Models {
    runs: PathBuf,
    cases: Vec<Case>,
}

fn optional_models() -> Option<Models> {
    let runs = std::env::var_os("VIMEK_MODEL_RUNS");
    let fixtures = std::env::var_os("VIMEK_PARITY_FIXTURES");
    if runs.is_none() && fixtures.is_none() {
        return None;
    }
    let runs = PathBuf::from(runs.expect("set VIMEK_MODEL_RUNS with VIMEK_PARITY_FIXTURES"));
    let fixture_path =
        PathBuf::from(fixtures.expect("set VIMEK_PARITY_FIXTURES with VIMEK_MODEL_RUNS"));
    let value: Value =
        serde_json::from_slice(&std::fs::read(fixture_path).expect("read Python fixtures"))
            .expect("Python fixture JSON");
    let cases: Vec<Case> = value
        .as_array()
        .expect("fixtures must be a JSON array")
        .iter()
        .map(|row| Case {
            context: row["context"].as_str().expect("fixture context").to_owned(),
            screen: row["screen"].as_str().expect("fixture screen").to_owned(),
            raw: row["raw"].as_str().expect("fixture raw").to_owned(),
            k: usize::try_from(row["k"].as_u64().expect("fixture k")).expect("k fits usize"),
            python: row["python"]
                .as_array()
                .expect("Python candidates array")
                .iter()
                .map(|value| value.as_str().expect("candidate string").to_owned())
                .collect(),
            python_elastic: row.get("python_elastic").and_then(|v| v.as_array()).map(|arr| {
                arr.iter()
                    .map(|value| value.as_str().expect("elastic candidate string").to_owned())
                    .collect()
            }),
        })
        .collect();
    assert!(
        !cases.is_empty(),
        "enabled parity tests need nonempty fixtures"
    );
    Some(Models { runs, cases })
}

fn paths(models: &Models, history: Option<&Path>) -> Paths {
    let (boundary_dir, tagger_dir, lm_dir) = if models.runs.join("ds-boundary-v5").is_dir()
        && models.runs.join("ds-tagger-v8-sfcrf").is_dir()
        && models.runs.join("ds-syllable-lm-v8").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v5", "ds-tagger-v8-sfcrf", "ds-syllable-lm-v8")
    } else if models.runs.join("ds-boundary-v4").is_dir()
        && models.runs.join("ds-tagger-v7-sfcrf").is_dir()
        && models.runs.join("ds-syllable-lm-v7").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v4", "ds-tagger-v7-sfcrf", "ds-syllable-lm-v7")
    } else if models.runs.join("ds-boundary-v3").is_dir()
        && models.runs.join("ds-tagger-v3-crf").is_dir()
        && models.runs.join("ds-syllable-lm-v6").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v6")
    } else if models.runs.join("ds-boundary-v3").is_dir()
        && models.runs.join("ds-tagger-v3-crf").is_dir()
        && models.runs.join("ds-syllable-lm-v5").is_dir()
        && std::env::var_os("VIMEK_LEGACY_MODELS").is_none()
    {
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v5")
    } else {
        ("ds-boundary-v2", "ds-tagger-large", "ds-syllable-lm")
    };
    let weights = std::env::var_os("VIMEK_MODEL_WEIGHTS").map(PathBuf::from);
    Paths {
        boundary: models.runs.join(boundary_dir),
        tagger: models.runs.join(tagger_dir),
        lm: models.runs.join(lm_dir),
        history: history.map(Path::to_path_buf),
        weights,
        threads: 4,
    }
}

fn suggestions(backend: &mut Backend, case: &Case) -> Vec<String> {
    backend
        .suggest(&case.context, &case.screen, &case.raw, case.k)
        .expect("model suggestions")
}

fn ambiguous_case(models: &Models) -> &Case {
    models
        .cases
        .iter()
        .find(|case| case.raw == "toi" && case.python.len() >= 2)
        .expect("history integration needs an ambiguous 'toi' fixture with at least two candidates")
}

fn assert_improved_without_injection(before: &[String], after: &[String], chosen: &str) {
    let mut before_set = before.to_vec();
    let mut after_set = after.to_vec();
    before_set.sort();
    after_set.sort();
    assert_eq!(
        after_set, before_set,
        "history may only rerank generated candidates"
    );
    let original_rank = before.iter().position(|value| value == chosen).unwrap();
    let learned_rank = after.iter().position(|value| value == chosen).unwrap();
    assert!(
        learned_rank < original_rank,
        "explicit choices must improve the selected candidate's rank"
    );
}

#[test]
fn model_candidates_match_python_golden_order_exactly() {
    let Some(models) = optional_models() else {
        return;
    };
    let mut backend = Backend::load(paths(&models, None)).expect("load local models/runtime");
    for case in &models.cases {
        assert_eq!(
            suggestions(&mut backend, case),
            case.python,
            "raw={:?}, context={:?}, screen={:?}, k={}",
            case.raw,
            case.context,
            case.screen,
            case.k
        );
        if let Some(expected_elastic) = &case.python_elastic {
            let rust_elastic = backend
                .suggest_elastic(&case.context, &case.screen, &case.raw, 32)
                .expect("model elastic suggestions");
            assert_eq!(
                &rust_elastic, expected_elastic,
                "ELASTIC MISMATCH raw={:?}, context={:?}, screen={:?}",
                case.raw, case.context, case.screen
            );
        }
    }
    // Revisit contexts after unrelated requests to detect stale state reuse.
    for case in models.cases.iter().rev() {
        assert_eq!(suggestions(&mut backend, case), case.python);
    }
    // Verify elastic pruning does not panic on orphan-stub or mixed-Unicode inputs.
    for raw in ["toih", "toi h", "windows", "congacanhcongb", "congacongbà", "cungco"] {
        let _ = backend
            .suggest_elastic("", raw, raw, 32)
            .expect("elastic suggest must succeed without underflow or panic");
    }
}

#[test]
fn disabled_history_rejects_selection_and_telex_keeps_its_word() {
    let Some(models) = optional_models() else {
        return;
    };
    let mut backend = Backend::load(paths(&models, None)).expect("load local models/runtime");
    assert!(backend.select("", "toi", "tôi").is_err());
    assert!(backend
        .suggest("", "tôi", "tooi", 5)
        .expect("known Telex syllable")
        .is_empty());
}

#[test]
fn unsupported_casefold_or_non_bmp_input_returns_an_error_for_fallback() {
    let Some(models) = optional_models() else {
        return;
    };
    let mut backend = Backend::load(paths(&models, None)).expect("load local models/runtime");
    for (context, screen, raw) in [
        ("Σ ", "toi", "toi"),
        ("", "Σ", "Σ"),
        ("", "🙂", "🙂"),
        ("🙂 ", "toi", "toi"),
    ] {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            backend.suggest(context, screen, raw, 5)
        }));
        assert!(result.is_ok(), "unsupported input must not panic");
        assert!(
            result.unwrap().is_err(),
            "unsupported input must request HTTP fallback"
        );
    }
}

#[test]
fn explicit_history_reranks_generated_candidates_and_survives_reload() {
    let Some(models) = optional_models() else {
        return;
    };
    let case = ambiguous_case(&models);
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("history.json");
    let chosen = &case.python[1];
    let learned;
    {
        let mut backend =
            Backend::load(paths(&models, Some(&file))).expect("history-enabled model");
        let before = suggestions(&mut backend, case);
        assert_eq!(before, case.python);
        assert!(
            backend.select(&case.context, &case.raw, "khác").is_err(),
            "unrelated selection must be rejected"
        );
        assert_eq!(suggestions(&mut backend, case), before);
        for _ in 0..64 {
            backend
                .select(&case.context, &case.raw, chosen)
                .expect("explicit matching selection");
        }
        learned = suggestions(&mut backend, case);
        assert_improved_without_injection(&before, &learned, chosen);
    }
    let persisted: Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).expect("valid persistent JSON");
    assert!(matches!(persisted["version"].as_u64(), Some(1 | 2)));
    let entries = persisted["entries"].as_array().expect("persisted entries");
    assert!(!entries.is_empty());
    assert!(entries
        .iter()
        .any(|entry| entry["candidate"].as_str() == Some(chosen)));
    for entry in entries {
        assert!(
            entry["context"].is_string()
                && entry["raw"].is_string()
                && entry["candidate"].is_string()
        );
        assert!(entry["count"]
            .as_f64()
            .is_some_and(|value| value.is_finite() && value > 0.0));
        assert!(entry["updated"].as_f64().is_some_and(f64::is_finite));
    }
    let mut reloaded =
        Backend::load(paths(&models, Some(&file))).expect("reload persisted history");
    assert_eq!(suggestions(&mut reloaded, case), learned);
}

#[test]
fn corrupt_history_recovers_but_unsupported_valid_history_is_preserved() {
    let Some(models) = optional_models() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("history.json");
    std::fs::write(&file, b"{unfinished JSON").unwrap();
    let mut recovered =
        Backend::load(paths(&models, Some(&file))).expect("corrupt JSON should recover gracefully");
    assert_eq!(
        suggestions(&mut recovered, &models.cases[0]),
        models.cases[0].python
    );
    drop(recovered);
    let original = serde_json::to_vec(&json!({"version":1,"entries":[{
        "context":"Σ ","raw":"toi","candidate":"tôi","count":2.0,"updated":1_800_000_000.0
    }]}))
    .unwrap();
    std::fs::write(&file, &original).unwrap();
    assert!(
        Backend::load(paths(&models, Some(&file))).is_err(),
        "unsupported valid history must preserve the HTTP fallback path"
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        original,
        "valid unsupported history must not be reset or overwritten"
    );
}

#[test]
fn native_and_python_history_interoperate_via_public_interfaces() {
    let Some(models) = optional_models() else {
        return;
    };
    let Some(python) = std::env::var_os("VIMEK_PYTHON") else {
        return;
    };
    let case = ambiguous_case(&models);
    let temp = tempfile::tempdir().unwrap();
    let native_file = temp.path().join("native-history.json");
    let python_file = temp.path().join("python-history.json");
    let chosen = &case.python[1];
    {
        let mut backend = Backend::load(paths(&models, Some(&native_file))).unwrap();
        for _ in 0..64 {
            backend.select(&case.context, &case.raw, chosen).unwrap();
        }
    }
    let script = "import json,sys\nfrom virestore.personalization import SelectionHistory\nnative=SelectionHistory(path=sys.argv[1])\ncandidates=json.loads(sys.argv[6])\nprint(json.dumps(native.scores(sys.argv[3],sys.argv[4],candidates)))\nother=SelectionHistory(path=sys.argv[2])\nfor _ in range(64): other.record(sys.argv[3],sys.argv[4],sys.argv[5])\n";
    let output = Command::new(python)
        .arg("-c")
        .arg(script)
        .arg(&native_file)
        .arg(&python_file)
        .arg(&case.context)
        .arg(&case.raw)
        .arg(chosen)
        .arg(serde_json::to_string(&case.python).unwrap())
        .output()
        .expect("run Python history public API");
    assert!(
        output.status.success(),
        "Python history interchange failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scores: Vec<f64> = serde_json::from_slice(&output.stdout).expect("Python history bonuses");
    assert_eq!(scores.len(), case.python.len());
    assert!(
        scores[1] > 0.0
            && scores
                .iter()
                .enumerate()
                .all(|(index, value)| index == 1 || scores[1] > *value)
    );
    let mut backend =
        Backend::load(paths(&models, Some(&python_file))).expect("load Python-written history");
    assert_improved_without_injection(&case.python, &suggestions(&mut backend, case), chosen);
}

#[test]
fn nonzero_eos_ranking_configuration_requests_http_fallback() {
    let Some(models) = optional_models() else {
        return;
    };
    drop(
        Backend::load(paths(&models, None))
            .expect("baseline must load before testing EOS rejection"),
    );
    let temp = tempfile::tempdir().unwrap();
    let weights = temp.path().join("weights.json");
    let original = serde_json::to_vec(&json!({
        "weights": [1.0, 0.5, 0.25, 1.8], "eos_weight": 0.3, "lm_eos_weight": 0.0
    }))
    .unwrap();
    std::fs::write(&weights, &original).unwrap();
    let mut config = paths(&models, None);
    config.weights = Some(weights.clone());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Backend::load(config)));
    assert!(
        result.is_ok(),
        "unsupported EOS configuration must not panic"
    );
    match result.unwrap() {
        Ok(_) => panic!("native EOS is unsupported and must fall back to HTTP"),
        Err(error) => assert!(
            error.to_string().to_lowercase().contains("eos"),
            "EOS rejection must explain the unsupported option: {error}"
        ),
    }
    assert_eq!(std::fs::read(weights).unwrap(), original);
}

#[test]
fn canonical_zero_eos_ignores_nonzero_or_invalid_legacy_alias() {
    let Some(models) = optional_models() else {
        return;
    };
    let base_cfg = paths(&models, None);
    let base_json: Value = if let Some(wp) = &base_cfg.weights {
        let parsed: Value = serde_json::from_slice(&std::fs::read(wp).expect("read base weights"))
            .expect("parse base weights");
        if parsed.is_array() {
            json!({ "weights": parsed })
        } else {
            parsed
        }
    } else {
        json!({ "weights": [1.0, 0.5, 0.25, 1.8] })
    };
    let temp = tempfile::tempdir().unwrap();
    let weights = temp.path().join("weights.json");
    for alias in [json!(0.5), json!("invalid"), Value::Null] {
        let mut obj = base_json.clone();
        obj["eos_weight"] = json!(0.0);
        obj["lm_eos_weight"] = alias.clone();
        std::fs::write(&weights, serde_json::to_vec(&obj).unwrap()).unwrap();
        let mut config = paths(&models, None);
        config.weights = Some(weights.clone());
        let mut backend = Backend::load(config)
            .expect("effective primary EOS zero must ignore the unused legacy alias");
        for case in &models.cases {
            assert_eq!(
                suggestions(&mut backend, case),
                case.python,
                "unused EOS alias changed the baseline order: {alias}"
            );
        }
    }
}
