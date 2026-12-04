//! AI suggestion worker, native ONNX (`vimek-onnx`) + local HTTP fallback, Accessibility/Secure
//! Input password & terminal protection, and floating `NSPanel` candidate popup coordinator.

use crate::state;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
#[cfg(feature = "native-onnx")]
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use vimek_core::suggest::{
    commit_json, elastic_chunk_json, parse_candidates, selection_choice_json, SuggestRun,
};
use vimek_core::InputMethod;
use vimek_desktop::ui::NativeStatus;
use vimek_ime_proto::ScreenRect;

const SHOWN: usize = 5;
const REQUEST_K: usize = 32;

/// Files required under the suggestion models directory (`suggest/models/`).
pub const MODEL_FILES: &[&str] = &[
    "boundary/config.json",
    "boundary/lexicon.json",
    "boundary/boundary.int8.onnx",
    "tagger/config.json",
    "tagger/tagger.int8.onnx",
    "lm/config.json",
    "lm/syllables.json",
    "lm/lm.int8.onnx",
];

#[derive(Clone, Default)]
struct Job {
    key: String,
    context: String,
    screen: String,
    raw: String,
    app_pid: u32,
    game: bool,
    ime_caret: Option<ScreenRect>,
    from_ime: bool,
    bundle_id: String,
    app_name: String,
}

#[derive(Clone)]
struct Selection {
    context: String,
    raw: String,
    candidate: String,
    rejected: Option<String>,
}

#[derive(Clone)]
struct CommitJob {
    text: String,
    app_pid: u32,
    game: bool,
    from_ime: bool,
    bundle_id: String,
    app_name: String,
}

#[derive(Default)]
struct Shared {
    stopping: bool,
    queued: Option<Job>,
    wanted: String,
    wanted_window: String,
    displayed_key: String,
    displayed: Vec<String>,
    requested_page: usize,
    displayed_page: usize,
    last_caret: Option<ScreenRect>,
    ime_live_caret: Option<ScreenRect>,
    worker: bool,
    visible: bool,
    selections: VecDeque<Selection>,
    commits: VecDeque<CommitJob>,
}

// 0: uninitialized, 1: native ONNX owns history, 2: HTTP server owns history.
#[cfg(feature = "native-onnx")]
static BACKEND_MODE: AtomicU8 = AtomicU8::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn client() -> &'static (Mutex<Shared>, Condvar) {
    static CLIENT: OnceLock<(Mutex<Shared>, Condvar)> = OnceLock::new();
    CLIENT.get_or_init(Default::default)
}

fn load_error_path() -> PathBuf {
    crate::system::app_support_dir().join("suggest-load-error.txt")
}

#[cfg(feature = "native-onnx")]
fn record_load_error(error: Option<&str>) {
    let path = load_error_path();
    match error {
        Some(err) => {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, err);
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Checks whether the required runtime and model files exist at `runtime_path` and `models_dir`.
pub fn native_status_in(runtime_path: &Path, models_dir: &Path) -> NativeStatus {
    let mut missing = Vec::new();
    if !runtime_path.is_file() {
        missing.push("libonnxruntime.dylib".to_string());
    }
    for rel in MODEL_FILES {
        if !models_dir.join(rel).is_file() {
            missing.push(format!("suggest/models/{rel}"));
        }
    }
    if missing.is_empty() {
        NativeStatus::Ready
    } else {
        NativeStatus::Missing(missing)
    }
}

pub fn native_status() -> NativeStatus {
    if !cfg!(feature = "native-onnx") {
        return NativeStatus::NotIncluded;
    }
    let (Some(runtime), Some(models)) = (
        crate::system::onnx_runtime_path(),
        crate::system::suggest_models_dir(),
    ) else {
        let mut files = vec!["libonnxruntime.dylib".to_string()];
        files.extend(MODEL_FILES.iter().map(|f| format!("suggest/models/{f}")));
        return NativeStatus::Missing(files);
    };
    let status = native_status_in(&runtime, &models);
    if status != NativeStatus::Ready {
        return status;
    }
    static PROBE: OnceLock<Option<String>> = OnceLock::new();
    if let Some(error) = PROBE.get_or_init(|| crate::ffi::dlopen_probe(&runtime)) {
        return NativeStatus::Failed(error.clone());
    }
    match std::fs::read_to_string(load_error_path()).ok() {
        Some(err) if !err.trim().is_empty() => NativeStatus::Failed(err.trim().to_string()),
        _ => NativeStatus::Ready,
    }
}

#[cfg(feature = "native-onnx")]
fn load_native() -> Option<vimek_onnx::Backend> {
    let models_dir = crate::system::suggest_models_dir()?;
    if models_dir.join("fuzzy.enabled").is_file() {
        return None;
    }
    let personalize =
        state::settings().ai_personalize || models_dir.join("personalization.enabled").is_file();
    let history = personalize.then(|| crate::system::app_support_dir().join("suggest-history.json"));
    let weights = models_dir.join("weights.json");
    let loaded = vimek_onnx::Backend::load(vimek_onnx::Paths {
        boundary: models_dir.join("boundary"),
        tagger: models_dir.join("tagger"),
        lm: models_dir.join("lm"),
        history,
        weights: weights.is_file().then_some(weights),
        threads: 4,
    });
    match loaded {
        Ok(backend) => {
            record_load_error(None);
            Some(backend)
        }
        Err(e) => {
            record_load_error(Some(&format!("{e:#}")));
            None
        }
    }
}

// ---------------------------------------------------------------- local HTTP fallback

fn http(port: u16, method: &str, path: &str, body: &str, timeout: Duration) -> Option<(u16, String)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: VIMEK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok()?;
    let split = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&response[..split]);
    let body = &response[split + 4..];
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    let chunked = head.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    let body = if chunked { dechunk(body) } else { body.to_vec() };
    Some((status, String::from_utf8_lossy(&body).into_owned()))
}

fn dechunk(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(eol) = body.windows(2).position(|w| w == b"\r\n") {
        let size = String::from_utf8_lossy(&body[..eol]);
        let Ok(n) = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16) else {
            break;
        };
        let rest = &body[eol + 2..];
        if n == 0 || rest.len() < n {
            break;
        }
        out.extend_from_slice(&rest[..n]);
        body = rest[n..].strip_prefix(b"\r\n").unwrap_or(&rest[n..]);
    }
    out
}

pub fn server_answers(port: u16) -> bool {
    matches!(
        http(port, "GET", "/health", "", Duration::from_millis(400)),
        Some((200, _))
    )
}

// ---------------------------------------------------------------- public API

pub fn visible() -> bool {
    lock(&client().0).visible
}

pub fn shown_for(run: &SuggestRun) -> Vec<String> {
    let key = run.request_key();
    let s = lock(&client().0);
    if !s.visible || s.wanted != key || s.displayed_key != key {
        return Vec::new();
    }
    let start = s.displayed_page * SHOWN;
    s.displayed
        .iter()
        .skip(start)
        .take(SHOWN)
        .cloned()
        .collect()
}

pub fn top_for(run: &SuggestRun) -> Option<String> {
    let key = run.request_key();
    let s = lock(&client().0);
    if !s.visible || s.wanted != key || s.displayed_key != key {
        return None;
    }
    s.displayed.first().cloned()
}

pub fn has_pages(run: &SuggestRun) -> bool {
    let key = run.request_key();
    let s = lock(&client().0);
    s.visible && s.wanted == key && s.displayed_key == key && s.displayed.len() > SHOWN
}

pub fn turn_page(run: &SuggestRun, forward: bool) -> bool {
    let key = run.request_key();
    let (mu, _) = client();
    let (payload, caret) = {
        let mut s = lock(mu);
        if !s.visible || s.wanted != key || s.displayed_key != key || s.displayed.len() <= SHOWN {
            return false;
        }
        let total_pages = s.displayed.len().div_ceil(SHOWN);
        let next_page = if forward {
            (s.displayed_page + 1) % total_pages
        } else if s.displayed_page == 0 {
            total_pages - 1
        } else {
            s.displayed_page - 1
        };
        if next_page == s.displayed_page {
            return false;
        }
        s.displayed_page = next_page;
        s.requested_page = next_page;
        let payload = build_popup_json(&s.displayed, next_page, state::settings().method);
        let caret = s.last_caret.unwrap_or(ScreenRect {
            left: 200,
            top: 200,
            right: 201,
            bottom: 220,
        });
        (payload, caret)
    };
    crate::ffi::popup_show(&payload, caret, state::is_dark());
    true
}

pub fn hide() {
    let (mu, _) = client();
    let was_visible = {
        let mut s = lock(mu);
        s.queued = None;
        s.wanted.clear();
        s.wanted_window.clear();
        s.displayed_key.clear();
        s.displayed.clear();
        s.requested_page = 0;
        s.displayed_page = 0;
        std::mem::replace(&mut s.visible, false)
    };
    if was_visible {
        crate::ffi::popup_hide();
    }
}

pub fn update_live_caret(caret: Option<ScreenRect>) {
    let Some(rect) = caret.filter(|r| r.is_valid()) else {
        return;
    };
    let should_move = {
        let mut s = lock(&client().0);
        s.ime_live_caret = Some(rect);
        if s.visible {
            s.last_caret = Some(rect);
            true
        } else {
            false
        }
    };
    if should_move {
        crate::ffi::popup_move(rect);
    }
}

pub fn changed(run: &SuggestRun, game: bool) {
    enqueue_changed(run, game, None, false);
}

pub fn changed_from_ime(run: &SuggestRun, game: bool, caret: Option<ScreenRect>) {
    enqueue_changed(run, game, caret, true);
}

fn enqueue_changed(run: &SuggestRun, game: bool, ime_caret: Option<ScreenRect>, from_ime: bool) {
    if !run.ends_in_word() {
        hide();
        return;
    }
    let raw = run.model_raw();
    if raw.is_empty() {
        hide();
        return;
    }
    let app = state::active_app();
    let key = run.request_key();
    let job = Job {
        key: key.clone(),
        context: run.context(),
        screen: run.window(),
        raw,
        app_pid: app.pid,
        game,
        ime_caret,
        from_ime,
        bundle_id: app.bundle_id,
        app_name: app.name,
    };
    let (mu, cv) = client();
    {
        let mut s = lock(mu);
        if !s.worker {
            s.worker = true;
            let _ = std::thread::Builder::new()
                .name("vimek-suggest".into())
                .spawn(worker_loop);
        }
        s.wanted = key;
        s.wanted_window = job.screen.clone();
        s.requested_page = 0;
        s.queued = Some(job);
    }
    cv.notify_one();
}

pub fn selected_choice(run: &SuggestRun, candidate: &str, rejected: Option<String>) {
    let raw = run.model_raw();
    if raw.is_empty() {
        return;
    }
    let (mu, cv) = client();
    {
        let mut s = lock(mu);
        if s.selections.len() >= 32 {
            s.selections.pop_front();
        }
        s.selections.push_back(Selection {
            context: run.context(),
            raw,
            candidate: candidate.to_string(),
            rejected,
        });
    }
    cv.notify_one();
}

pub fn committed(text: &str, game: bool, from_ime: bool) {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.is_ascii() {
        return;
    }
    let app = state::active_app();
    let (mu, cv) = client();
    {
        let mut s = lock(mu);
        if !s.worker {
            return;
        }
        if s.commits.len() >= 16 {
            s.commits.pop_front();
        }
        s.commits.push_back(CommitJob {
            text: trimmed.to_string(),
            app_pid: app.pid,
            game,
            from_ime,
            bundle_id: app.bundle_id,
            app_name: app.name,
        });
    }
    cv.notify_one();
}

pub fn on_popup_clicked(index: usize) {
    if index >= SHOWN {
        return;
    }
    if crate::ime::server::is_foreground_claimed(state::active_app().pid) {
        let kc = if state::settings().method == InputMethod::Vni {
            [
                crate::keymap::kvk::F1,
                crate::keymap::kvk::F2,
                crate::keymap::kvk::F3,
                crate::keymap::kvk::F4,
                crate::keymap::kvk::F5,
            ][index]
        } else {
            [
                crate::keymap::kvk::ANSI_1,
                crate::keymap::kvk::ANSI_2,
                crate::keymap::kvk::ANSI_3,
                crate::keymap::kvk::ANSI_4,
                crate::keymap::kvk::ANSI_5,
            ][index]
        };
        crate::ffi::send_key(kc, 0, false);
    } else {
        crate::hook::pick_suggestion_from_popup(index);
    }
}

pub fn shutdown() {
    let (mu, cv) = client();
    {
        let mut s = lock(mu);
        s.stopping = true;
        s.queued = None;
        s.visible = false;
    }
    cv.notify_all();
    crate::ffi::popup_hide();
}

/// Builds the JSON payload read by `native/popup.m` to draw the candidate strip.
pub fn build_popup_json(candidates: &[String], page: usize, method: InputMethod) -> String {
    let total_pages = candidates.len().div_ceil(SHOWN).max(1);
    let page = page.min(total_pages - 1);
    let start = page * SHOWN;
    let items: Vec<serde_json::Value> = candidates
        .iter()
        .skip(start)
        .take(SHOWN)
        .enumerate()
        .map(|(i, text)| {
            let key = if method == InputMethod::Vni {
                format!("F{}", i + 1)
            } else {
                format!("{}", i + 1)
            };
            serde_json::json!({
                "key": key,
                "text": vimek_core::suggest::proper_case(text),
            })
        })
        .collect();
    serde_json::json!({
        "items": items,
        "page": page + 1,
        "total_pages": total_pages,
    })
    .to_string()
}

/// Checks whether `job` should be suppressed (password field, secure input, app switched, or
/// unverified terminal echo). Returns `None` to suppress, or `Some(ax_caret)` when safe.
/// Runs exclusively on the background suggest worker (never on the event-tap or IMK request thread).
fn check_job_focus(job: &Job, mu: &Mutex<Shared>, cv: &Condvar) -> Option<Option<ScreenRect>> {
    if crate::ffi::is_secure_input() {
        return None;
    }
    if job.app_pid != 0 {
        let current_pid = state::active_app().pid;
        if current_pid != 0 && current_pid != job.app_pid {
            return None;
        }
    }
    if job.from_ime {
        // IMK clients already report secure input and caret bounds directly; avoid synchronous AX
        // IPC unless the active app is a standalone terminal that needs echo verification.
        if !crate::terminal::is_terminal_app(&job.bundle_id, &job.app_name, "", "", "", "") {
            return Some(None);
        }
    }
    let ax = crate::ffi::ax_focused_info();
    let Some(info) = ax else {
        // Without AX info, fail closed for terminals, allow non-terminal apps (e.g. games).
        return (!crate::terminal::is_terminal_app(&job.bundle_id, &job.app_name, "", "", "", ""))
            .then_some(None);
    };
    if info.is_password {
        return None;
    }
    let title_or_desc = if !info.title.is_empty() {
        info.title.as_str()
    } else {
        info.description.as_str()
    };
    if !crate::terminal::is_terminal_app(
        &job.bundle_id,
        &job.app_name,
        &info.role,
        &info.subrole,
        &info.identifier,
        title_or_desc,
    ) {
        return Some(info.caret);
    }
    let before = crate::ffi::ax_text_before_caret(512);
    match crate::terminal::classify_terminal_text(before.as_deref(), &job.screen, &job.raw) {
        crate::terminal::TerminalCheck::Echoed => return Some(info.caret),
        crate::terminal::TerminalCheck::Password => return None,
        crate::terminal::TerminalCheck::Unverified => {}
    }

    // Brief 30ms wait for terminal render lag, then re-verify.
    {
        let s = lock(mu);
        let (s, _) = cv
            .wait_timeout_while(s, Duration::from_millis(30), |s| {
                !s.stopping && s.wanted == job.key
            })
            .unwrap_or_else(|e| e.into_inner());
        if s.stopping || s.wanted != job.key {
            return None;
        }
    }
    if crate::ffi::is_secure_input() {
        return None;
    }
    let before = crate::ffi::ax_text_before_caret(512);
    (crate::terminal::classify_terminal_text(before.as_deref(), &job.screen, &job.raw)
        == crate::terminal::TerminalCheck::Echoed)
        .then_some(info.caret)
}

fn commit_is_sensitive(c: &CommitJob) -> bool {
    if crate::ffi::is_secure_input() {
        return true;
    }
    if c.app_pid != 0 {
        let current_pid = state::active_app().pid;
        if current_pid != 0 && current_pid != c.app_pid {
            return true;
        }
    }
    if c.from_ime {
        return crate::terminal::is_terminal_app(&c.bundle_id, &c.app_name, "", "", "", "");
    }
    let Some(info) = crate::ffi::ax_focused_info() else {
        return true;
    };
    if info.is_password {
        return true;
    }
    let title_or_desc = if !info.title.is_empty() {
        info.title.as_str()
    } else {
        info.description.as_str()
    };
    crate::terminal::is_terminal_app(
        &c.bundle_id,
        &c.app_name,
        &info.role,
        &info.subrole,
        &info.identifier,
        title_or_desc,
    )
}

fn resolve_caret(job: &Job, ax_caret: Option<ScreenRect>) -> ScreenRect {
    if let Some(r) = job.ime_caret.filter(|r| r.is_valid()) {
        return r;
    }
    if let Some(r) = crate::ime::server::latest_caret() {
        return r;
    }
    if let Some(r) = ax_caret.filter(|r| r.is_valid()) {
        return r;
    }
    if !job.game && !job.from_ime {
        if let Some(info) = crate::ffi::ax_focused_info() {
            if let Some(r) = info.caret {
                return r;
            }
        }
    }
    if let Some((x, y)) = crate::ffi::mouse_location() {
        return ScreenRect {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 20,
        };
    }
    ScreenRect {
        left: 200,
        top: 200,
        right: 201,
        bottom: 220,
    }
}

fn worker_loop() {
    #[cfg(feature = "native-onnx")]
    let mut native = load_native();
    #[cfg(feature = "native-onnx")]
    BACKEND_MODE.store(if native.is_some() { 1 } else { 2 }, Ordering::Release);

    let (mu, cv) = client();
    loop {
        let (job, selection, commit) = {
            let mut s = lock(mu);
            while !s.stopping
                && s.queued.is_none()
                && s.selections.is_empty()
                && s.commits.is_empty()
            {
                s = cv.wait(s).unwrap_or_else(|e| e.into_inner());
            }
            if s.stopping {
                break;
            }
            if let Some(selection) = s.selections.pop_front() {
                (None, Some(selection), None)
            } else if let Some(commit) = s.commits.pop_front() {
                (None, None, Some(commit))
            } else {
                (s.queued.take(), None, None)
            }
        };

        let (port, personalize, method) = {
            let st = state::settings();
            (st.ai_suggest_port, st.ai_personalize, st.method)
        };

        if let Some(selection) = selection {
            if !personalize {
                continue;
            }
            #[cfg(feature = "native-onnx")]
            if let Some(backend) = native.as_mut() {
                let _ = backend.select_choice(
                    &selection.context,
                    &selection.raw,
                    &selection.candidate,
                    selection.rejected.as_deref(),
                );
                continue;
            }
            let body = selection_choice_json(
                &selection.context,
                &selection.raw,
                &selection.candidate,
                selection.rejected.as_deref(),
            );
            let _ = http(port, "POST", "/select", &body, Duration::from_millis(1000));
            continue;
        }

        if let Some(commit) = commit {
            if !personalize || (!commit.game && commit_is_sensitive(&commit)) {
                continue;
            }
            #[cfg(feature = "native-onnx")]
            if let Some(backend) = native.as_mut() {
                let _ = backend.commit(&commit.text);
                continue;
            }
            let body = commit_json(&commit.text);
            let _ = http(port, "POST", "/commit", &body, Duration::from_millis(1000));
            continue;
        }

        let Some(job) = job else {
            continue;
        };
        let ax_caret = if job.game {
            None
        } else {
            let Some(caret) = check_job_focus(&job, mu, cv) else {
                hide();
                continue;
            };
            caret
        };

        let raw_candidates: Option<Vec<String>> = {
            #[cfg(feature = "native-onnx")]
            {
                if let Some(backend) = native.as_mut() {
                    match backend.suggest_elastic(&job.context, &job.screen, &job.raw, REQUEST_K) {
                        Ok(list) => Some(list),
                        Err(e) => {
                            record_load_error(Some(&format!("{e:#}")));
                            native = None;
                            BACKEND_MODE.store(2, Ordering::Release);
                            None
                        }
                    }
                } else {
                    None
                }
            }
            #[cfg(not(feature = "native-onnx"))]
            {
                None
            }
        }
        .or_else(|| {
            let body = elastic_chunk_json(&job.context, &job.screen, &job.raw, REQUEST_K);
            let (status, resp) =
                http(port, "POST", "/chunk", &body, Duration::from_millis(1000))?;
            if status == 200 {
                parse_candidates(&resp)
            } else {
                None
            }
        });

        let Some(raw_list) = raw_candidates else {
            continue;
        };
        let mut seen: Vec<String> = Vec::new();
        let list: Vec<String> = SuggestRun::distinct(&raw_list, raw_list.len())
            .into_iter()
            .filter(|c| {
                let shown = vimek_core::suggest::proper_case(c);
                let is_new = !seen.contains(&shown);
                seen.push(shown);
                is_new
            })
            .take(REQUEST_K)
            .collect();

        let caret = resolve_caret(&job, ax_caret);
        let to_show: Option<(String, ScreenRect)> = {
            let mut s = lock(mu);
            if s.stopping || s.wanted != job.key {
                None
            } else if list.is_empty() {
                s.displayed.clear();
                s.displayed_key.clear();
                s.visible = false;
                drop(s);
                crate::ffi::popup_hide();
                None
            } else {
                let page = s.requested_page.min(list.len().div_ceil(SHOWN).saturating_sub(1));
                s.displayed = list;
                s.displayed_key = job.key;
                s.displayed_page = page;
                s.last_caret = Some(caret);
                s.visible = true;
                let json = build_popup_json(&s.displayed, page, method);
                Some((json, caret))
            }
        };
        if let Some((json, caret)) = to_show {
            crate::insights::suggestion_shown();
            crate::ffi::popup_show(&json, caret, state::is_dark());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_json_formats_telex_digits_and_vni_function_keys() {
        let items: Vec<String> = (1..=7).map(|i| format!("từ {i}")).collect();
        let telex: serde_json::Value =
            serde_json::from_str(&build_popup_json(&items, 0, InputMethod::Telex)).unwrap();
        assert_eq!(telex["page"], 1);
        assert_eq!(telex["total_pages"], 2);
        assert_eq!(telex["items"].as_array().unwrap().len(), 5);
        assert_eq!(telex["items"][0]["key"], "1");
        assert_eq!(telex["items"][4]["key"], "5");

        let vni: serde_json::Value =
            serde_json::from_str(&build_popup_json(&items, 1, InputMethod::Vni)).unwrap();
        assert_eq!(vni["page"], 2);
        assert_eq!(vni["total_pages"], 2);
        assert_eq!(vni["items"].as_array().unwrap().len(), 2);
        assert_eq!(vni["items"][0]["key"], "F1");
        assert_eq!(vni["items"][1]["key"], "F2");
    }

    #[test]
    fn native_status_reports_missing_files_cleanly() {
        let dir = std::env::temp_dir().join(format!("vimek-mac-native-{}", std::process::id()));
        let status = native_status_in(&dir.join("libonnxruntime.dylib"), &dir.join("models"));
        match status {
            NativeStatus::Missing(files) => {
                assert!(files.contains(&"libonnxruntime.dylib".to_string()));
                assert_eq!(files.len(), MODEL_FILES.len() + 1);
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }
}
