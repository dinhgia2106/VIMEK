//! Browser address-bar and Spotlight/Raycast autocomplete detection on macOS.
//!
//! Browsers (Safari, Chrome, Edge, Brave, Arc, Firefox…) and Spotlight highlight inline
//! autocomplete text after the caret. Sending Backspace while inline autocomplete is selected
//! deletes the highlighted suggestion instead of the preceding character (`dd` -> `dđ`).
//! Accessibility probing runs on a dedicated background thread so the `CGEventTap` callback
//! never blocks on IPC to the target application.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// macOS browser and launcher bundle IDs / app names whose input bar highlights inline autocomplete.
const AUTOCOMPLETE_APPS: &[&str] = &[
    "com.apple.safari",
    "safari",
    "com.google.chrome",
    "google chrome",
    "com.microsoft.edgemac",
    "microsoft edge",
    "org.mozilla.firefox",
    "firefox",
    "com.brave.browser",
    "brave browser",
    "com.operasoftware.opera",
    "com.operasoftware.operagx",
    "opera",
    "com.vivaldi.vivaldi",
    "vivaldi",
    "com.coccoc.coccoc",
    "coccoc",
    "company.thebrowser.browser",
    "arc",
    "app.zen-browser.zen",
    "zen",
    "org.mozilla.floorp",
    "floorp",
    "org.mozilla.librewolf",
    "librewolf",
    "org.chromium.chromium",
    "chromium",
    "net.waterfox.waterfox",
    "waterfox",
    "com.kagi.kagimacos",
    "orion",
    "com.apple.spotlight",
    "spotlight",
    "com.raycast.macos",
    "raycast",
    "com.runningwithcrayons.alfred",
    "alfred",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AddressBarState {
    NotAddressBar = 0,
    AddressBarAtEnd = 1,
    AddressBarMidText = 2,
}

impl AddressBarState {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => AddressBarState::AddressBarAtEnd,
            2 => AddressBarState::AddressBarMidText,
            _ => AddressBarState::NotAddressBar,
        }
    }
}

const STATE_MASK: u64 = 0b11;
const GEN_SHIFT: u32 = 2;

static STATE_AND_GEN: AtomicU64 = AtomicU64::new(1 << GEN_SHIFT);
static PROBE_ACTIVE: AtomicBool = AtomicBool::new(false);

#[inline]
fn pack(gen: u64, state: AddressBarState) -> u64 {
    (gen << GEN_SHIFT) | (state as u64)
}

#[inline]
fn unpack(packed: u64) -> (u64, AddressBarState) {
    (
        packed >> GEN_SHIFT,
        AddressBarState::from_u8((packed & STATE_MASK) as u8),
    )
}

fn set_state(next: AddressBarState) -> u64 {
    let mut cur = STATE_AND_GEN.load(Ordering::Acquire);
    loop {
        let (gen, _) = unpack(cur);
        let next_packed = pack(gen.wrapping_add(1), next);
        match STATE_AND_GEN.compare_exchange_weak(
            cur,
            next_packed,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => return next_packed,
            Err(actual) => cur = actual,
        }
    }
}

fn transition(from: AddressBarState, to: AddressBarState) -> Option<u64> {
    let mut cur = STATE_AND_GEN.load(Ordering::Acquire);
    loop {
        let (gen, cur_state) = unpack(cur);
        if cur_state != from {
            return None;
        }
        let next = pack(gen.wrapping_add(1), to);
        match STATE_AND_GEN.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(next),
            Err(actual) => cur = actual,
        }
    }
}

fn bump_generation() -> u64 {
    let mut cur = STATE_AND_GEN.load(Ordering::Acquire);
    loop {
        let (gen, cur_state) = unpack(cur);
        let next = pack(gen.wrapping_add(1), cur_state);
        match STATE_AND_GEN.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return next,
            Err(actual) => cur = actual,
        }
    }
}

pub fn is_autocomplete_app(bundle_id: &str, app_name: &str) -> bool {
    let bid = crate::games::normalize_entry(bundle_id);
    let name = crate::games::normalize_entry(app_name);
    (!bid.is_empty() && AUTOCOMPLETE_APPS.contains(&bid.as_str()))
        || (!name.is_empty() && AUTOCOMPLETE_APPS.contains(&name.as_str()))
}

/// Identifies macOS browser omnibox / URL bar and Spotlight/Raycast search fields from AX attributes.
pub fn is_address_bar_ax(
    role: &str,
    subrole: &str,
    identifier: &str,
    title: &str,
    description: &str,
) -> bool {
    let role_l = role.trim().to_ascii_lowercase();
    let sub_l = subrole.trim().to_ascii_lowercase();
    let id_l = identifier.trim().to_ascii_lowercase();
    let title_l = title.trim().to_ascii_lowercase();
    let desc_l = description.trim().to_ascii_lowercase();

    if id_l == "web_browser_address_and_search_field"
        || id_l == "omniboxviewviews"
        || id_l == "urlbar-input"
        || id_l == "spotlightsearchfield"
        || id_l.contains("addressandsearch")
    {
        return true;
    }

    let is_text_input = role_l == "axtextfield" || role_l == "axcombobox";
    if !is_text_input {
        return false;
    }
    if sub_l == "axsearchfield" {
        return true;
    }
    for text in [title_l.as_str(), desc_l.as_str()] {
        if text.contains("address and search")
            || text.contains("address bar")
            || text.contains("smart search field")
            || text.contains("url")
            || text.contains("spotlight")
            || text.contains("địa chỉ")
        {
            return true;
        }
    }
    false
}

/// Computes `AddressBarState` from AX focus attributes and caret range.
pub fn classify_ax_focus(info: &crate::ffi::AxFocusInfo) -> AddressBarState {
    if !is_address_bar_ax(
        &info.role,
        &info.subrole,
        &info.identifier,
        &info.title,
        &info.description,
    ) {
        return AddressBarState::NotAddressBar;
    }
    match (info.sel_location, info.sel_length, info.text_length) {
        (Some(loc), Some(sel_len), Some(total)) => {
            if loc.saturating_add(sel_len) >= total {
                AddressBarState::AddressBarAtEnd
            } else {
                AddressBarState::AddressBarMidText
            }
        }
        _ => AddressBarState::AddressBarMidText,
    }
}

pub fn state() -> AddressBarState {
    unpack(STATE_AND_GEN.load(Ordering::Acquire)).1
}

pub fn reset() {
    set_state(AddressBarState::NotAddressBar);
}

pub fn assume_address_bar_at_end() {
    set_state(AddressBarState::AddressBarAtEnd);
    schedule_probe(20);
}

pub fn mark_at_end() {
    let _ = transition(
        AddressBarState::AddressBarMidText,
        AddressBarState::AddressBarAtEnd,
    );
}

pub fn mark_mid_text() {
    let _ = transition(
        AddressBarState::AddressBarAtEnd,
        AddressBarState::AddressBarMidText,
    );
}

pub fn set_foreground(active: bool) {
    PROBE_ACTIVE.store(active, Ordering::Release);
    set_state(AddressBarState::NotAddressBar);
    if active {
        schedule_probe(25);
    }
}

#[derive(Default)]
struct ProbeQueue {
    deadline: Option<Instant>,
    generation: u64,
    stopping: bool,
}

fn probe_channel() -> &'static (Mutex<ProbeQueue>, Condvar) {
    static CH: OnceLock<(Mutex<ProbeQueue>, Condvar)> = OnceLock::new();
    CH.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("vimek-browser-probe".into())
            .spawn(probe_worker);
        (Mutex::new(ProbeQueue::default()), Condvar::new())
    })
}

pub fn schedule_probe(delay_ms: u64) {
    if !PROBE_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let gen = unpack(bump_generation()).0;
    let (mu, cv) = probe_channel();
    let mut q = mu.lock().unwrap_or_else(|e| e.into_inner());
    q.deadline = Some(Instant::now() + Duration::from_millis(delay_ms));
    q.generation = gen;
    cv.notify_one();
}

pub fn shutdown() {
    let (mu, cv) = probe_channel();
    let mut q = mu.lock().unwrap_or_else(|e| e.into_inner());
    q.stopping = true;
    cv.notify_all();
}

fn apply_probe_result(expected_gen: u64, next: AddressBarState) -> bool {
    let mut cur = STATE_AND_GEN.load(Ordering::Acquire);
    loop {
        let (cur_gen, _) = unpack(cur);
        if cur_gen != expected_gen {
            return false;
        }
        let packed = pack(cur_gen.wrapping_add(1), next);
        match STATE_AND_GEN.compare_exchange_weak(cur, packed, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => return true,
            Err(actual) => cur = actual,
        }
    }
}

fn probe_worker() {
    let (mu, cv) = probe_channel();
    loop {
        let target_gen = {
            let mut q = mu.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if q.stopping {
                    return;
                }
                match q.deadline {
                    None => q = cv.wait(q).unwrap_or_else(|e| e.into_inner()),
                    Some(dl) => {
                        let now = Instant::now();
                        if now >= dl {
                            q.deadline = None;
                            break q.generation;
                        }
                        let (next_q, _) = cv
                            .wait_timeout(q, dl - now)
                            .unwrap_or_else(|e| e.into_inner());
                        q = next_q;
                    }
                }
            }
        };

        if !PROBE_ACTIVE.load(Ordering::Acquire) {
            continue;
        }
        let next = crate::ffi::ax_focused_info()
            .map(|info| classify_ax_focus(&info))
            .unwrap_or(AddressBarState::NotAddressBar);
        let _ = apply_probe_result(target_gen, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_macos_browsers_and_spotlight() {
        assert!(is_autocomplete_app("com.apple.Safari", "Safari"));
        assert!(is_autocomplete_app("com.google.Chrome", "Google Chrome"));
        assert!(is_autocomplete_app("company.thebrowser.Browser", "Arc"));
        assert!(is_autocomplete_app("com.apple.Spotlight", "Spotlight"));
        assert!(is_autocomplete_app("com.raycast.macos", "Raycast"));
        assert!(!is_autocomplete_app("com.apple.Notes", "Notes"));
    }

    #[test]
    fn ax_address_bar_classification_distinguishes_end_and_mid() {
        let at_end = crate::ffi::AxFocusInfo {
            role: "AXTextField".into(),
            identifier: "WEB_BROWSER_ADDRESS_AND_SEARCH_FIELD".into(),
            sel_location: Some(5),
            sel_length: Some(10),
            text_length: Some(15),
            ..Default::default()
        };
        assert_eq!(classify_ax_focus(&at_end), AddressBarState::AddressBarAtEnd);

        let mid = crate::ffi::AxFocusInfo {
            role: "AXTextField".into(),
            identifier: "WEB_BROWSER_ADDRESS_AND_SEARCH_FIELD".into(),
            sel_location: Some(3),
            sel_length: Some(0),
            text_length: Some(15),
            ..Default::default()
        };
        assert_eq!(classify_ax_focus(&mid), AddressBarState::AddressBarMidText);

        let web_editor = crate::ffi::AxFocusInfo {
            role: "AXTextArea".into(),
            title: "Document".into(),
            sel_location: Some(10),
            sel_length: Some(0),
            text_length: Some(10),
            ..Default::default()
        };
        assert_eq!(
            classify_ax_focus(&web_editor),
            AddressBarState::NotAddressBar
        );
    }

    #[test]
    fn stale_probe_is_rejected_after_state_change() {
        reset();
        let gen = unpack(bump_generation()).0;
        let _ = set_state(AddressBarState::AddressBarAtEnd);
        assert!(!apply_probe_result(gen, AddressBarState::NotAddressBar));
        assert_eq!(state(), AddressBarState::AddressBarAtEnd);
    }
}
