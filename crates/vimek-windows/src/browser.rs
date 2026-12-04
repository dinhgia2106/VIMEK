//! Browser address-bar detection for autocomplete-safe text replacement.
//!
//! Browsers highlight inline autocomplete in the address bar (`OmniboxViewViews` in Chromium,
//! `urlbar-input` in Firefox). A `VK_BACK` sent while inline autocomplete is active deletes the
//! highlighted suggestion instead of the character being transformed, causing `dd` -> `dđ`.
//! Probing UI Automation runs on a dedicated background thread so the low-level keyboard hook
//! never blocks on COM/UIA calls.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Browser executables whose address bar may highlight inline autocomplete.
const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "browser.exe",
    "coccoc.exe",
    "arc.exe",
    "zen.exe",
    "floorp.exe",
    "librewolf.exe",
    "thorium.exe",
    "chromium.exe",
    "waterfox.exe",
    "comet.exe",
    "dia.exe",
    "helium.exe",
    "whale.exe",
    "yandex.exe",
    "sidekick.exe",
];

/// Whether the foreground focus is inside a browser address bar and at the end of its text.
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

/// Packs `(generation << 2) | (state as u64)` so state transitions and stale-probe checks are a
/// single atomic operation without read-then-write races.
static STATE_AND_GEN: AtomicU64 = AtomicU64::new(1 << GEN_SHIFT);
static PROBE_ACTIVE: AtomicBool = AtomicBool::new(false);

#[inline]
fn pack(gen: u64, state: AddressBarState) -> u64 {
    (gen << GEN_SHIFT) | (state as u64)
}

#[inline]
fn unpack(packed: u64) -> (u64, AddressBarState) {
    (packed >> GEN_SHIFT, AddressBarState::from_u8((packed & STATE_MASK) as u8))
}

fn set_state(next: AddressBarState) -> u64 {
    let prev = STATE_AND_GEN
        .try_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
            let (gen, _) = unpack(cur);
            Some(pack(gen.wrapping_add(1), next))
        })
        .unwrap_or_else(|cur| cur);
    pack(unpack(prev).0.wrapping_add(1), next)
}

fn transition(from: AddressBarState, to: AddressBarState) -> Option<u64> {
    let mut result = None;
    let _ = STATE_AND_GEN.try_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
        let (gen, cur_state) = unpack(cur);
        if cur_state != from {
            result = None;
            return None;
        }
        let next = pack(gen.wrapping_add(1), to);
        result = Some(next);
        Some(next)
    });
    result
}

fn bump_generation() -> u64 {
    let prev = STATE_AND_GEN
        .try_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
            let (gen, cur_state) = unpack(cur);
            Some(pack(gen.wrapping_add(1), cur_state))
        })
        .unwrap_or_else(|cur| cur);
    let (gen, cur_state) = unpack(prev);
    pack(gen.wrapping_add(1), cur_state)
}

pub fn is_browser_exe(exe: &str) -> bool {
    !exe.is_empty() && BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(exe))
}

pub fn is_address_bar_element(uia_class: &str, uia_automation_id: &str) -> bool {
    let cls = uia_class.trim();
    let id = uia_automation_id.trim();
    cls.eq_ignore_ascii_case("OmniboxViewViews")
        || cls.eq_ignore_ascii_case("urlbar-input")
        || id.eq_ignore_ascii_case("urlbar-input")
}

pub fn state() -> AddressBarState {
    unpack(STATE_AND_GEN.load(Ordering::Acquire)).1
}

pub fn should_probe() -> bool {
    PROBE_ACTIVE.load(Ordering::Acquire)
}

pub fn set_foreground_browser(probe_active: bool) {
    PROBE_ACTIVE.store(probe_active, Ordering::Release);
    let snapshot = set_state(AddressBarState::NotAddressBar);
    if probe_active {
        dispatch_probe(snapshot, 20);
    }
}

/// Resolves the state when UIA confirmed the focused element is a browser address bar,
/// but `TextPattern` could not determine the caret endpoint (for example, an empty address bar
/// or a missing `TextPattern` under a legacy accessibility proxy). When entering from outside the
/// address bar this deliberately assumes `AddressBarAtEnd` so inline autocomplete is cleared, while
/// `AddressBarMidText` is preserved to protect mid-URL edits.
pub(crate) fn resolve_ambiguous_address_bar(
    prev_state: AddressBarState,
    value_is_empty: Option<bool>,
) -> Option<AddressBarState> {
    if value_is_empty == Some(true) {
        return Some(AddressBarState::AddressBarAtEnd);
    }
    match prev_state {
        AddressBarState::NotAddressBar | AddressBarState::AddressBarAtEnd => {
            Some(AddressBarState::AddressBarAtEnd)
        }
        AddressBarState::AddressBarMidText => None,
    }
}

pub fn assume_address_bar_at_end() {
    if !should_probe() {
        return;
    }
    let snapshot = set_state(AddressBarState::AddressBarAtEnd);
    dispatch_probe(snapshot, 25);
}

pub fn mark_mid_text() {
    if !should_probe() {
        return;
    }
    if let Some(snapshot) = transition(AddressBarState::AddressBarAtEnd, AddressBarState::AddressBarMidText) {
        dispatch_probe(snapshot, 15);
    }
}

pub fn mark_at_end() {
    if !should_probe() {
        return;
    }
    if let Some(snapshot) = transition(AddressBarState::AddressBarMidText, AddressBarState::AddressBarAtEnd) {
        dispatch_probe(snapshot, 15);
    }
}

pub fn schedule_probe(delay_ms: u64) {
    if !should_probe() {
        return;
    }
    let snapshot = bump_generation();
    dispatch_probe(snapshot, delay_ms);
}

/// Commits `result` only if `PROBE_ACTIVE` is still set and no state/generation change occurred
/// since `snapshot` was taken. `None` keeps the existing state unchanged.
fn apply_probe_result(snapshot: u64, result: Option<AddressBarState>) -> bool {
    let Some(next_state) = result else {
        return false;
    };
    if !PROBE_ACTIVE.load(Ordering::Acquire) {
        return false;
    }
    let (gen, _) = unpack(snapshot);
    STATE_AND_GEN
        .compare_exchange(snapshot, pack(gen, next_state), Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
}

#[cfg(not(test))]
fn dispatch_probe(snapshot: u64, delay_ms: u64) {
    worker::request(snapshot, delay_ms);
}

#[cfg(test)]
fn dispatch_probe(_snapshot: u64, _delay_ms: u64) {}

#[cfg(not(test))]
mod worker {
    use super::{
        apply_probe_result, is_address_bar_element, resolve_ambiguous_address_bar, unpack,
        AddressBarState, PROBE_ACTIVE, STATE_AND_GEN,
    };
    use std::sync::atomic::Ordering;
    use std::sync::{Condvar, Mutex, Once, OnceLock};
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationValuePattern,
        TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start, UIA_TextPatternId,
        UIA_ValuePatternId,
    };

    struct ProbeSlot {
        pending: Option<(u64, Instant)>,
    }

    fn slot() -> &'static (Mutex<ProbeSlot>, Condvar) {
        static SLOT: OnceLock<(Mutex<ProbeSlot>, Condvar)> = OnceLock::new();
        SLOT.get_or_init(|| (Mutex::new(ProbeSlot { pending: None }), Condvar::new()))
    }

    pub fn request(snapshot: u64, delay_ms: u64) {
        static STARTED: Once = Once::new();
        let pair = slot();
        STARTED.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("vimek-browser-focus".into())
                .spawn(worker_loop);
        });
        let target = Instant::now() + Duration::from_millis(delay_ms);
        let mut guard = pair.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending = Some((snapshot, target));
        pair.1.notify_one();
    }

    fn worker_loop() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
            let (mu, cv) = slot();
            loop {
                let snapshot = {
                    let mut guard = mu.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        let Some((pending_snapshot, target)) = guard.pending else {
                            guard = cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                            continue;
                        };
                        let now = Instant::now();
                        if now < target {
                            let (g, _) = cv
                                .wait_timeout(guard, target.saturating_duration_since(now))
                                .unwrap_or_else(|e| e.into_inner());
                            guard = g;
                            continue;
                        }
                        guard.pending = None;
                        break pending_snapshot;
                    }
                };
                if !PROBE_ACTIVE.load(Ordering::Acquire)
                    || unpack(STATE_AND_GEN.load(Ordering::Acquire)).0 != unpack(snapshot).0
                {
                    continue;
                }
                let (_, prev_state) = unpack(snapshot);
                let next_state = match uia.as_ref() {
                    Some(u) => probe_address_bar(u, prev_state),
                    None => Some(AddressBarState::NotAddressBar),
                };
                let _ = apply_probe_result(snapshot, next_state);
            }
        }
    }

    unsafe fn probe_address_bar(uia: &IUIAutomation, prev_state: AddressBarState) -> Option<AddressBarState> {
        let Ok(element) = uia.GetFocusedElement() else {
            return Some(AddressBarState::NotAddressBar);
        };
        let uia_class = element
            .CurrentClassName()
            .map(|s| String::from_utf16_lossy(&s))
            .unwrap_or_default();
        let uia_id = element
            .CurrentAutomationId()
            .map(|s| String::from_utf16_lossy(&s))
            .unwrap_or_default();
        if !is_address_bar_element(&uia_class, &uia_id) {
            return Some(AddressBarState::NotAddressBar);
        }
        if let Ok(text) = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            if let (Ok(doc), Ok(selection)) = (text.DocumentRange(), text.GetSelection()) {
                let len = selection.Length().unwrap_or(0);
                if len > 0 {
                    if let Ok(sel) = selection.GetElement(len - 1) {
                        if let Ok(cmp) = sel.CompareEndpoints(
                            TextPatternRangeEndpoint_End,
                            &doc,
                            TextPatternRangeEndpoint_End,
                        ) {
                            if cmp < 0 {
                                if let Ok(trailing) = doc.Clone() {
                                    if trailing
                                        .MoveEndpointByRange(
                                            TextPatternRangeEndpoint_Start,
                                            &sel,
                                            TextPatternRangeEndpoint_End,
                                        )
                                        .is_ok()
                                        && trailing
                                            .MoveEndpointByRange(
                                                TextPatternRangeEndpoint_End,
                                                &doc,
                                                TextPatternRangeEndpoint_End,
                                            )
                                            .is_ok()
                                    {
                                        if let Ok(bstr) = trailing.GetText(4) {
                                            let s = String::from_utf16_lossy(&bstr);
                                            if s.chars().any(|c| !matches!(c, '\r' | '\n' | '\0')) {
                                                return Some(AddressBarState::AddressBarMidText);
                                            }
                                        }
                                    }
                                }
                            }
                            return Some(AddressBarState::AddressBarAtEnd);
                        }
                    }
                }
            }
        }
        let value_is_empty = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .ok()
            .and_then(|v| v.CurrentValue().ok())
            .map(|b| String::from_utf16_lossy(&b).is_empty());
        resolve_ambiguous_address_bar(prev_state, value_is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BrowserStateGuard;

    impl Drop for BrowserStateGuard {
        fn drop(&mut self) {
            set_foreground_browser(false);
        }
    }

    #[test]
    fn known_browser_executables_match_in_every_ascii_case() {
        for exe in [
            "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe",
            "vivaldi.exe", "browser.exe", "coccoc.exe", "arc.exe", "zen.exe",
            "floorp.exe", "librewolf.exe", "thorium.exe", "chromium.exe",
            "waterfox.exe", "comet.exe", "dia.exe", "helium.exe", "whale.exe",
            "yandex.exe", "sidekick.exe",
        ] {
            assert!(is_browser_exe(exe), "{exe}");
            assert!(is_browser_exe(&exe.to_ascii_uppercase()), "{exe}");
        }
        assert!(is_browser_exe("ChRoMe.ExE"));
    }

    #[test]
    fn empty_and_unrelated_executables_are_not_browsers() {
        for exe in ["", "notepad.exe", "code.exe", "explorer.exe", "CHROME.EXE.bak"] {
            assert!(!is_browser_exe(exe), "{exe:?}");
        }
    }

    #[test]
    fn address_bar_identification_accepts_trimmed_case_insensitive_uia_names() {
        for (class, id) in [
            ("OmniboxViewViews", ""),
            (" \tOMNIBOXviewVIEWS\r\n", "unrelated"),
            ("urlbar-input", ""),
            (" \tURLBAR-Input\n", "unrelated"),
            ("Edit", "urlbar-input"),
            ("", " \tURLBAR-INPUT\r\n"),
        ] {
            assert!(is_address_bar_element(class, id), "{class:?}, {id:?}");
        }
    }

    #[test]
    fn web_content_and_unrelated_controls_are_not_address_bars() {
        for (class, id) in [
            ("", ""), (" \t", "\n"), ("Chrome_RenderWidgetHostHWND", ""),
            ("Edit", ""), ("Edit", "search"), ("", "OmniboxViewViews"),
            ("OmniboxViewViewsChild", ""), ("", "urlbar-input-child"),
        ] {
            assert!(!is_address_bar_element(class, id), "{class:?}, {id:?}");
        }
    }

    #[test]
    fn state_transitions_and_stale_probe_rejection() {
        let _lock = crate::state::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = BrowserStateGuard;

        // Inactive browser does not probe or assume AddressBarAtEnd.
        set_foreground_browser(false);
        assert!(!should_probe());
        assert_eq!(state(), AddressBarState::NotAddressBar);
        assume_address_bar_at_end();
        assert_eq!(state(), AddressBarState::NotAddressBar);

        // Active browser: probe commits when generation matches.
        set_foreground_browser(true);
        assert!(should_probe());
        let snap1 = STATE_AND_GEN.load(Ordering::Acquire);
        assert!(apply_probe_result(snap1, Some(AddressBarState::AddressBarAtEnd)));
        assert_eq!(state(), AddressBarState::AddressBarAtEnd);

        // Stale probe after mark_mid_text is rejected.
        let snap_at_end = STATE_AND_GEN.load(Ordering::Acquire);
        mark_mid_text();
        assert_eq!(state(), AddressBarState::AddressBarMidText);
        assert!(!apply_probe_result(snap_at_end, Some(AddressBarState::AddressBarAtEnd)));
        assert_eq!(state(), AddressBarState::AddressBarMidText);

        // None (ambiguous UIA result) leaves current state intact.
        let snap_mid = STATE_AND_GEN.load(Ordering::Acquire);
        assert!(!apply_probe_result(snap_mid, None));
        assert_eq!(state(), AddressBarState::AddressBarMidText);

        // mark_at_end transitions MidText -> AtEnd, without flipping NotAddressBar.
        mark_at_end();
        assert_eq!(state(), AddressBarState::AddressBarAtEnd);

        // schedule_probe bumps generation so an older snapshot cannot commit.
        let snap_before_schedule = STATE_AND_GEN.load(Ordering::Acquire);
        schedule_probe(10);
        assert!(!apply_probe_result(snap_before_schedule, Some(AddressBarState::NotAddressBar)));
        assert_eq!(state(), AddressBarState::AddressBarAtEnd);

        // Turning probing off rejects pending probes and resets to NotAddressBar.
        let snap_before_off = STATE_AND_GEN.load(Ordering::Acquire);
        set_foreground_browser(false);
        assert_eq!(state(), AddressBarState::NotAddressBar);
        assert!(!apply_probe_result(snap_before_off, Some(AddressBarState::AddressBarAtEnd)));
        assert_eq!(state(), AddressBarState::NotAddressBar);
    }

    #[test]
    fn ambiguous_address_bar_resolution_covers_every_state_and_value() {
        use AddressBarState::{AddressBarAtEnd, AddressBarMidText, NotAddressBar};

        let cases = [
            (NotAddressBar, Some(true), Some(AddressBarAtEnd)),
            (NotAddressBar, Some(false), Some(AddressBarAtEnd)),
            (NotAddressBar, None, Some(AddressBarAtEnd)),
            (AddressBarAtEnd, Some(true), Some(AddressBarAtEnd)),
            (AddressBarAtEnd, Some(false), Some(AddressBarAtEnd)),
            (AddressBarAtEnd, None, Some(AddressBarAtEnd)),
            (AddressBarMidText, Some(true), Some(AddressBarAtEnd)),
            (AddressBarMidText, Some(false), None),
            (AddressBarMidText, None, None),
        ];

        for (previous, value_is_empty, expected) in cases {
            assert_eq!(
                super::resolve_ambiguous_address_bar(previous, value_is_empty),
                expected,
                "previous={previous:?}, value_is_empty={value_is_empty:?}",
            );
        }
    }
}
