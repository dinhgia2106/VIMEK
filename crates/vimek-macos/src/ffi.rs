//! FFI bridge between Rust and the macOS Objective-C SDK layer (`native/*.m`).
//!
//! On non-macOS targets, safe no-op stubs are compiled so every Rust state machine and contract
//! test builds and executes locally on Windows/Linux.

#[cfg(target_os = "macos")]
use std::ffi::{CStr, CString};
#[cfg(not(target_os = "macos"))]
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
#[cfg(target_os = "macos")]
use std::os::raw::c_void;
use vimek_ime_proto::ScreenRect;

/// Accessibility snapshot of the currently focused UI element (queried off the hook thread).
#[derive(Clone, Debug, Default)]
pub struct AxFocusInfo {
    pub focus_id: i64,
    pub is_password: bool,
    pub caret: Option<ScreenRect>,
    pub role: String,
    pub subrole: String,
    pub identifier: String,
    pub title: String,
    pub description: String,
    pub sel_location: Option<usize>,
    pub sel_length: Option<usize>,
    pub text_length: Option<usize>,
}

/// Carbon TIS input source registration state bitflags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TisStatus {
    pub registered: bool,
    pub enabled: bool,
    pub selected: bool,
}

#[cfg(target_os = "macos")]
#[repr(C)]
struct RawAxFocusInfo {
    focus_id: i64,
    is_password: c_int,
    has_caret: c_int,
    caret_l: i32,
    caret_t: i32,
    caret_r: i32,
    caret_b: i32,
    role: *mut c_char,
    subrole: *mut c_char,
    identifier: *mut c_char,
    title: *mut c_char,
    description: *mut c_char,
    sel_location: i64,
    sel_length: i64,
    text_length: i64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
struct RawHttpResult {
    status: c_int,
    body: *mut u8,
    body_len: usize,
}

#[cfg(target_os = "macos")]
extern "C" {
    fn vimek_mac_app_init(is_resident: c_int);
    fn vimek_mac_app_run();
    fn vimek_mac_app_stop();
    fn vimek_mac_wake_main();
    fn vimek_mac_tray_update(
        vietnamese: c_int,
        rgba: *const u8,
        width: c_int,
        height: c_int,
        tooltip_utf8: *const c_char,
        menu_json_utf8: *const c_char,
    );
    fn vimek_mac_notify_update(title_utf8: *const c_char, body_utf8: *const c_char);
    fn vimek_mac_beep();
    fn vimek_mac_is_dark() -> c_int;
    fn vimek_mac_menu_bar_is_dark() -> c_int;
    fn vimek_mac_clipboard_get() -> *mut c_char;
    fn vimek_mac_clipboard_set(utf8: *const c_char) -> c_int;
    fn vimek_mac_string_free(ptr: *mut c_char);
    fn vimek_mac_bytes_free(ptr: *mut u8);
    fn vimek_mac_open_url(utf8: *const c_char) -> c_int;
    fn vimek_mac_open_accessibility_settings() -> c_int;
    fn vimek_mac_refresh_active_app();
    fn vimek_mac_schedule_save_timer(ms: u32);
    fn vimek_mac_activate_settings_window();
    fn vimek_mac_bundle_id_of_app(app_path_utf8: *const c_char) -> *mut c_char;

    fn vimek_mac_accessibility_trusted(prompt: c_int) -> c_int;
    fn vimek_mac_is_secure_input() -> c_int;
    fn vimek_mac_key_is_down(mac_keycode: u16) -> c_int;
    fn vimek_mac_mouse_location(out_x: *mut i32, out_y: *mut i32) -> c_int;
    fn vimek_mac_event_tap_run();
    fn vimek_mac_event_tap_stop();
    fn vimek_mac_send_delete_selection();
    fn vimek_mac_send_backspaces(count: u32);
    fn vimek_mac_send_unicode_chunk(utf16: *const u16, len: u32);
    fn vimek_mac_send_key(mac_keycode: u16, flags: u64, down_only: c_int);

    fn vimek_mac_ax_focused_info(out: *mut RawAxFocusInfo) -> c_int;
    fn vimek_mac_ax_focus_info_free(info: *mut RawAxFocusInfo);
    fn vimek_mac_ax_text_before_caret(max_chars: u32) -> *mut c_char;

    fn vimek_mac_tis_register(app_path_utf8: *const c_char) -> c_int;
    fn vimek_mac_tis_set_enabled(source_id_utf8: *const c_char, enabled: c_int) -> c_int;
    fn vimek_mac_tis_select(source_id_utf8: *const c_char) -> c_int;
    fn vimek_mac_tis_status(source_id_utf8: *const c_char) -> c_int;

    fn vimek_mac_popup_show(
        json_utf8: *const c_char,
        caret_l: i32,
        caret_t: i32,
        caret_r: i32,
        caret_b: i32,
        dark: c_int,
    );
    fn vimek_mac_popup_move(caret_l: i32, caret_t: i32, caret_r: i32, caret_b: i32);
    fn vimek_mac_popup_hide();

    fn vimek_mac_http_request(
        method: *const c_char,
        url: *const c_char,
        headers_json: *const c_char,
        body: *const u8,
        body_len: usize,
        max_bytes: usize,
        timeout_ms: u32,
        out: *mut RawHttpResult,
    ) -> c_int;
    fn vimek_mac_http_download(
        url: *const c_char,
        dest_path: *const c_char,
        progress_cb: Option<extern "C" fn(u64, *mut c_void)>,
        user_data: *mut c_void,
        timeout_ms: u32,
    ) -> c_int;
    fn vimek_mac_protect_data(
        plain: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> c_int;
    fn vimek_mac_unprotect_data(
        sealed: *const u8,
        len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> c_int;
    fn vimek_mac_random_bytes(buf: *mut u8, len: usize) -> c_int;
    fn vimek_mac_dlopen_probe(path_utf8: *const c_char) -> *mut c_char;
}

#[cfg(target_os = "macos")]
unsafe fn take_owned_cstring(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    vimek_mac_string_free(ptr);
    Some(s)
}

#[cfg(target_os = "macos")]
unsafe fn borrow_cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

pub fn app_init(is_resident: bool) {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_app_init(c_int::from(is_resident));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = is_resident;
}

pub fn app_run() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_app_run();
    }
}

pub fn app_stop() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_app_stop();
    }
}

pub fn wake_main_loop() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_wake_main();
    }
}

pub fn tray_update(
    vietnamese: bool,
    rgba: &[u8],
    width: u32,
    height: u32,
    tooltip: &str,
    menu_json: &str,
) {
    #[cfg(target_os = "macos")]
    {
        let Ok(tip) = CString::new(tooltip) else { return };
        let Ok(menu) = CString::new(menu_json) else { return };
        unsafe {
            vimek_mac_tray_update(
                c_int::from(vietnamese),
                rgba.as_ptr(),
                width as c_int,
                height as c_int,
                tip.as_ptr(),
                menu.as_ptr(),
            );
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (vietnamese, rgba, width, height, tooltip, menu_json);
}

pub fn notify_update(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        let (Ok(t), Ok(b)) = (CString::new(title), CString::new(body)) else {
            return;
        };
        unsafe {
            vimek_mac_notify_update(t.as_ptr(), b.as_ptr());
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (title, body);
}

pub fn beep() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_beep();
    }
}

pub fn query_dark_mode() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_is_dark() != 0;
    }
    #[cfg(not(target_os = "macos"))]
    false
}

pub fn query_menu_bar_dark() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_menu_bar_is_dark() != 0;
    }
    #[cfg(not(target_os = "macos"))]
    true
}

pub fn clipboard_get() -> Option<String> {
    #[cfg(target_os = "macos")]
    unsafe {
        return take_owned_cstring(vimek_mac_clipboard_get());
    }
    #[cfg(not(target_os = "macos"))]
    None
}

pub fn clipboard_set(text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(text) else { return false };
        unsafe { return vimek_mac_clipboard_set(c.as_ptr()) != 0 };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = text;
        false
    }
}

pub fn open_url(url: &str) -> bool {
    if !url.starts_with("https://") {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(url) else { return false };
        unsafe { return vimek_mac_open_url(c.as_ptr()) != 0 };
    }
    #[cfg(not(target_os = "macos"))]
    false
}

pub fn open_accessibility_settings() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_open_accessibility_settings() != 0;
    }
    #[cfg(not(target_os = "macos"))]
    false
}

pub fn refresh_active_app() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_refresh_active_app();
    }
}

pub fn schedule_save_timer(ms: u32) {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_schedule_save_timer(ms);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = ms;
}

pub fn activate_settings_window() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_activate_settings_window();
    }
}

pub fn bundle_id_of_app(app_path: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let c = CString::new(app_path).ok()?;
        unsafe { return take_owned_cstring(vimek_mac_bundle_id_of_app(c.as_ptr())) };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_path;
        None
    }
}

pub fn accessibility_trusted(prompt: bool) -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_accessibility_trusted(c_int::from(prompt)) != 0;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = prompt;
        false
    }
}

pub fn is_secure_input() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_is_secure_input() != 0;
    }
    #[cfg(not(target_os = "macos"))]
    false
}

pub fn key_is_down(mac_keycode: u16) -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_key_is_down(mac_keycode) != 0;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = mac_keycode;
        false
    }
}

pub fn mouse_location() -> Option<(i32, i32)> {
    #[cfg(target_os = "macos")]
    unsafe {
        let (mut x, mut y) = (0i32, 0i32);
        if vimek_mac_mouse_location(&mut x, &mut y) != 0 {
            return Some((x, y));
        }
        return None;
    }
    #[cfg(not(target_os = "macos"))]
    None
}

pub fn event_tap_run() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_event_tap_run();
    }
}

pub fn event_tap_stop() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_event_tap_stop();
    }
}

pub fn send_delete_selection() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_send_delete_selection();
    }
}

pub fn send_backspaces(count: u32) {
    if count == 0 {
        return;
    }
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_send_backspaces(count);
    }
}

pub fn send_unicode_chunk(utf16: &[u16]) {
    if utf16.is_empty() {
        return;
    }
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_send_unicode_chunk(utf16.as_ptr(), utf16.len() as u32);
    }
}

pub fn send_key(mac_keycode: u16, flags: u64, down_only: bool) {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_send_key(mac_keycode, flags, c_int::from(down_only));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (mac_keycode, flags, down_only);
}

pub fn ax_focused_info() -> Option<AxFocusInfo> {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut raw = RawAxFocusInfo {
            focus_id: 0,
            is_password: 0,
            has_caret: 0,
            caret_l: 0,
            caret_t: 0,
            caret_r: 0,
            caret_b: 0,
            role: std::ptr::null_mut(),
            subrole: std::ptr::null_mut(),
            identifier: std::ptr::null_mut(),
            title: std::ptr::null_mut(),
            description: std::ptr::null_mut(),
            sel_location: -1,
            sel_length: -1,
            text_length: -1,
        };
        if vimek_mac_ax_focused_info(&mut raw) == 0 {
            return None;
        }
        let caret = if raw.has_caret != 0 {
            let r = ScreenRect {
                left: raw.caret_l,
                top: raw.caret_t,
                right: raw.caret_r,
                bottom: raw.caret_b,
            };
            r.is_valid().then_some(r)
        } else {
            None
        };
        let info = AxFocusInfo {
            focus_id: raw.focus_id,
            is_password: raw.is_password != 0,
            caret,
            role: borrow_cstr(raw.role),
            subrole: borrow_cstr(raw.subrole),
            identifier: borrow_cstr(raw.identifier),
            title: borrow_cstr(raw.title),
            description: borrow_cstr(raw.description),
            sel_location: usize::try_from(raw.sel_location).ok(),
            sel_length: usize::try_from(raw.sel_length).ok(),
            text_length: usize::try_from(raw.text_length).ok(),
        };
        vimek_mac_ax_focus_info_free(&mut raw);
        return Some(info);
    }
    #[cfg(not(target_os = "macos"))]
    None
}

pub fn ax_text_before_caret(max_chars: u32) -> Option<String> {
    #[cfg(target_os = "macos")]
    unsafe {
        return take_owned_cstring(vimek_mac_ax_text_before_caret(max_chars));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = max_chars;
        None
    }
}

pub fn tis_register(app_path: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(app_path) else { return false };
        unsafe { return vimek_mac_tis_register(c.as_ptr()) != 0 };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_path;
        false
    }
}

pub fn tis_set_enabled(source_id: &str, enabled: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(source_id) else { return false };
        unsafe { return vimek_mac_tis_set_enabled(c.as_ptr(), c_int::from(enabled)) != 0 };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (source_id, enabled);
        false
    }
}

pub fn tis_select(source_id: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(source_id) else { return false };
        unsafe { return vimek_mac_tis_select(c.as_ptr()) != 0 };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = source_id;
        false
    }
}

pub fn tis_status(source_id: &str) -> TisStatus {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(source_id) else {
            return TisStatus::default();
        };
        let bits = unsafe { vimek_mac_tis_status(c.as_ptr()) };
        return TisStatus {
            registered: bits & 1 != 0,
            enabled: bits & 2 != 0,
            selected: bits & 4 != 0,
        };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = source_id;
        TisStatus::default()
    }
}

pub fn popup_show(json: &str, caret: ScreenRect, dark: bool) {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(json) else { return };
        unsafe {
            vimek_mac_popup_show(
                c.as_ptr(),
                caret.left,
                caret.top,
                caret.right,
                caret.bottom,
                c_int::from(dark),
            );
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (json, caret, dark);
}

pub fn popup_move(caret: ScreenRect) {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_popup_move(caret.left, caret.top, caret.right, caret.bottom);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = caret;
}

pub fn popup_hide() {
    #[cfg(target_os = "macos")]
    unsafe {
        vimek_mac_popup_hide();
    }
}

pub fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    max_bytes: usize,
    timeout_ms: u32,
) -> Option<(u16, Vec<u8>)> {
    #[cfg(target_os = "macos")]
    {
        let m = CString::new(method).ok()?;
        let u = CString::new(url).ok()?;
        let mut map = serde_json::Map::new();
        for &(k, v) in headers {
            map.insert(k.to_string(), serde_json::Value::String(v.to_string()));
        }
        let headers_json = CString::new(serde_json::Value::Object(map).to_string()).ok()?;
        let mut raw = RawHttpResult {
            status: 0,
            body: std::ptr::null_mut(),
            body_len: 0,
        };
        let ok = unsafe {
            vimek_mac_http_request(
                m.as_ptr(),
                u.as_ptr(),
                headers_json.as_ptr(),
                body.as_ptr(),
                body.len(),
                max_bytes,
                timeout_ms,
                &mut raw,
            )
        };
        if ok == 0 {
            if !raw.body.is_null() {
                unsafe { vimek_mac_bytes_free(raw.body) };
            }
            return None;
        }
        let bytes = if !raw.body.is_null() && raw.body_len > 0 {
            let slice = unsafe { std::slice::from_raw_parts(raw.body, raw.body_len) }.to_vec();
            unsafe { vimek_mac_bytes_free(raw.body) };
            slice
        } else {
            if !raw.body.is_null() {
                unsafe { vimek_mac_bytes_free(raw.body) };
            }
            Vec::new()
        };
        return Some((raw.status as u16, bytes));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (method, url, headers, body, max_bytes, timeout_ms);
        None
    }
}

pub fn http_download(
    url: &str,
    dest: &std::path::Path,
    progress: &std::sync::atomic::AtomicU64,
    timeout_ms: u32,
) -> bool {
    #[cfg(target_os = "macos")]
    {
        extern "C" fn on_progress(bytes: u64, user_data: *mut c_void) {
            if !user_data.is_null() {
                let counter = unsafe { &*(user_data as *const std::sync::atomic::AtomicU64) };
                counter.store(bytes, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let (Ok(u), Ok(d)) = (
            CString::new(url),
            CString::new(dest.to_string_lossy().as_ref()),
        ) else {
            return false;
        };
        let ptr = progress as *const std::sync::atomic::AtomicU64 as *mut c_void;
        unsafe {
            return vimek_mac_http_download(u.as_ptr(), d.as_ptr(), Some(on_progress), ptr, timeout_ms)
                != 0;
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (url, dest, progress, timeout_ms);
        false
    }
}

pub fn protect_data(plain: &[u8]) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut out_ptr: *mut u8 = std::ptr::null_mut();
        let mut out_len: usize = 0;
        if vimek_mac_protect_data(plain.as_ptr(), plain.len(), &mut out_ptr, &mut out_len) == 0
            || out_ptr.is_null()
        {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out_ptr, out_len).to_vec();
        vimek_mac_bytes_free(out_ptr);
        return Some(bytes);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = plain;
        None
    }
}

pub fn unprotect_data(sealed: &[u8]) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut out_ptr: *mut u8 = std::ptr::null_mut();
        let mut out_len: usize = 0;
        if vimek_mac_unprotect_data(sealed.as_ptr(), sealed.len(), &mut out_ptr, &mut out_len) == 0
            || out_ptr.is_null()
        {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out_ptr, out_len).to_vec();
        vimek_mac_bytes_free(out_ptr);
        return Some(bytes);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = sealed;
        None
    }
}

pub fn random_bytes(buf: &mut [u8]) -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return vimek_mac_random_bytes(buf.as_mut_ptr(), buf.len()) != 0;
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Deterministic-free fallback for non-macOS tests only.
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x5649_4D4Bu64, |d| d.as_nanos() as u64)
            ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for b in buf.iter_mut() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *b = (seed & 0xFF) as u8;
        }
        true
    }
}

pub fn dlopen_probe(path: &std::path::Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let Ok(c) = CString::new(path.to_string_lossy().as_ref()) else {
            return Some("invalid path".into());
        };
        unsafe { return take_owned_cstring(vimek_mac_dlopen_probe(c.as_ptr())) };
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        None
    }
}

// ---------------------------------------------------------------- callbacks from Objective-C

#[no_mangle]
pub extern "C" fn vimek_rust_on_key_event(
    event_type: c_int,
    keycode: u16,
    flags: u64,
    is_repeat: c_int,
) -> c_int {
    c_int::from(crate::hook::on_cg_key_event(
        event_type,
        keycode,
        flags,
        is_repeat != 0,
    ))
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_mouse_event(button: c_int, is_down: c_int) {
    crate::hook::on_cg_mouse_event(button, is_down != 0);
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_menu_action(action_id: c_int, arg: c_int) {
    crate::resident::on_menu_action(action_id, arg);
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_active_app(
    pid: u32,
    bundle_id: *const c_char,
    app_name: *const c_char,
) {
    let bid = if bundle_id.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(bundle_id) }
            .to_string_lossy()
            .into_owned()
    };
    let name = if app_name.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(app_name) }
            .to_string_lossy()
            .into_owned()
    };
    crate::resident::on_active_app(pid, bid, name);
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_input_source(is_english: c_int, is_vimek_imk: c_int) {
    crate::state::set_input_source(is_english != 0, is_vimek_imk != 0);
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_popup_click(index: c_int) {
    if index >= 0 {
        crate::suggest::on_popup_clicked(index as usize);
    }
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_theme_change(app_dark: c_int, menu_dark: c_int) {
    crate::state::set_theme(app_dark != 0, menu_dark != 0);
    crate::resident::on_theme_changed();
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_accessibility_changed(trusted: c_int) {
    crate::state::set_accessibility_trusted(trusted != 0);
    crate::state::push_event(crate::state::ResidentEvent::StateChanged { play_sound: false });
}

#[no_mangle]
pub extern "C" fn vimek_rust_on_save_timer() {
    crate::resident::on_save_timer();
}

#[no_mangle]
pub extern "C" fn vimek_rust_drain_events() {
    crate::resident::drain_events();
}
