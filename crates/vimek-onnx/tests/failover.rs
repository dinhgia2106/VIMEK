//! Model-free integration tests for the optional native backend's failure path.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use vimek_onnx::{Backend, Paths};

fn missing_root() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "vimek-independent-missing-models-{}-{nonce}",
        std::process::id()
    ));
    assert!(
        !root.exists(),
        "test fixture must name a nonexistent directory"
    );
    root
}

fn paths(root: &std::path::Path) -> Paths {
    Paths {
        boundary: root.join("boundary"),
        tagger: root.join("tagger"),
        lm: root.join("lm"),
        history: None,
        weights: None,
        threads: 1,
    }
}

fn assert_load_error_without_panic(paths: Paths) {
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Backend::load(paths)));
    assert!(
        attempt.is_ok(),
        "missing models/runtime must return an error, never panic"
    );
    match attempt.unwrap() {
        Ok(_) => panic!("missing models unexpectedly initialized the backend"),
        Err(error) => assert!(
            !error.to_string().trim().is_empty(),
            "load error must explain its cause"
        ),
    }
}

#[test]
fn missing_models_return_a_descriptive_error_without_a_runtime_installation() {
    let root = missing_root();
    assert_load_error_without_panic(paths(&root));
    assert!(
        !root.exists(),
        "failed loading must not create missing model directories"
    );
}

#[test]
fn repeated_load_failures_remain_safe() {
    let root = missing_root();
    for _ in 0..5 {
        assert_load_error_without_panic(paths(&root));
    }
}

#[test]
fn unicode_model_paths_and_optional_files_fail_without_panicking() {
    let root = missing_root().join("thiếu-mô-hình-🙂");
    let mut config = paths(&root);
    config.history = Some(root.join("lịch-sử.json"));
    config.weights = Some(root.join("trọng-số.json"));
    config.threads = 4;
    assert_load_error_without_panic(config);
}
