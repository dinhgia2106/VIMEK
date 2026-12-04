//! Browser address-bar detection for autocomplete-safe text replacement.
//!
//! Browsers highlight inline autocomplete in the address bar (`OmniboxViewViews` in Chromium,
//! `urlbar-input` in Firefox). A `VK_BACK` sent while inline autocomplete is active deletes the
//! highlighted suggestion instead of the character being transformed, causing `dd` -> `dđ`.
//! Probing UI Automation runs on a dedicated background thread so the low-level keyboard hook
//! never blocks on COM/UIA calls.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

/// Browser executables whose address bar may highlight inline autocomplete.
pub const BROWSERS: &[&str] = &[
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

static STATE: AtomicU8 = AtomicU8::new(AddressBarState::NotAddressBar as u8);
static FOREGROUND_IS_BROWSER: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(1);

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
    AddressBarState::from_u8(STATE.load(Ordering::Acquire))
}

pub fn foreground_is_browser() -> bool {
    FOREGROUND_IS_BROWSER.load(Ordering::Acquire)
}

pub fn set_foreground_browser(is_browser: bool) {
    FOREGROUND_IS_BROWSER.store(is_browser, Ordering::Release);
    STATE.store(AddressBarState::NotAddressBar as u8, Ordering::Release);
    GENERATION.fetch_add(1, Ordering::AcqRel);
    if is_browser {
        schedule_probe(0);
    }
}

pub fn assume_address_bar_at_end() {
    if !foreground_is_browser() {
        return;
    }
    STATE.store(AddressBarState::AddressBarAtEnd as u8, Ordering::Release);
    GENERATION.fetch_add(1, Ordering::AcqRel);
    schedule_probe(25);
}

pub fn mark_mid_text() {
    if state() == AddressBarState::AddressBarAtEnd {
        STATE.store(AddressBarState::AddressBarMidText as u8, Ordering::Release);
        GENERATION.fetch_add(1, Ordering::AcqRel);
        schedule_probe(15);
    }
}

pub fn mark_at_end() {
    if state() == AddressBarState::AddressBarMidText {
        STATE.store(AddressBarState::AddressBarAtEnd as u8, Ordering::Release);
        GENERATION.fetch_add(1, Ordering::AcqRel);
        schedule_probe(15);
    }
}

#[cfg(not(test))]
pub fn schedule_probe(delay_ms: u64) {
    if !foreground_is_browser() {
        return;
    }
    let gen = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    worker::request(gen, delay_ms);
}

#[cfg(test)]
pub fn schedule_probe(_delay_ms: u64) {
    if !foreground_is_browser() {
        return;
    }
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

#[cfg(not(test))]
mod worker {
    use super::{is_address_bar_element, AddressBarState, FOREGROUND_IS_BROWSER, GENERATION, STATE};
    use std::sync::atomic::Ordering;
    use std::sync::{Condvar, Mutex, Once, OnceLock};
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationTextPattern, TextPatternRangeEndpoint_End,
        TextPatternRangeEndpoint_Start, UIA_TextPatternId,
    };

    struct ProbeSlot {
        pending: Option<(u64, Instant)>,
    }

    fn slot() -> &'static (Mutex<ProbeSlot>, Condvar) {
        static SLOT: OnceLock<(Mutex<ProbeSlot>, Condvar)> = OnceLock::new();
        SLOT.get_or_init(|| (Mutex::new(ProbeSlot { pending: None }), Condvar::new()))
    }

    pub fn request(gen: u64, delay_ms: u64) {
        static STARTED: Once = Once::new();
        let pair = slot();
        STARTED.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("vimek-browser-focus".into())
                .spawn(worker_loop);
        });
        let target = Instant::now() + Duration::from_millis(delay_ms);
        let mut guard = pair.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending = Some((gen, target));
        pair.1.notify_one();
    }

    fn worker_loop() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
            let (mu, cv) = slot();
            loop {
                let gen = {
                    let mut guard = mu.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        let Some((pending_gen, target)) = guard.pending else {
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
                        break pending_gen;
                    }
                };
                if !FOREGROUND_IS_BROWSER.load(Ordering::Acquire)
                    || GENERATION.load(Ordering::Acquire) != gen
                {
                    continue;
                }
                let next_state = match uia.as_ref() {
                    Some(u) => probe_address_bar(u),
                    None => AddressBarState::NotAddressBar,
                };
                if FOREGROUND_IS_BROWSER.load(Ordering::Acquire)
                    && GENERATION.load(Ordering::Acquire) == gen
                {
                    STATE.store(next_state as u8, Ordering::Release);
                }
            }
        }
    }

    unsafe fn probe_address_bar(uia: &IUIAutomation) -> AddressBarState {
        let Ok(element) = uia.GetFocusedElement() else {
            return AddressBarState::NotAddressBar;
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
            return AddressBarState::NotAddressBar;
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
                                                return AddressBarState::AddressBarMidText;
                                            }
                                        }
                                    }
                                }
                            }
                            return AddressBarState::AddressBarAtEnd;
                        }
                    }
                }
            }
        }
        AddressBarState::AddressBarAtEnd
    }
}
