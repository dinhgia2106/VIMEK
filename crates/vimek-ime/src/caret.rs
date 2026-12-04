//! In-process physical screen caret locator for TSF and IMM32/CUAS applications and games.

use vimek_ime_proto::ScreenRect;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, LOGFONTW};
use windows::Win32::UI::HiDpi::{
    GetAwarenessFromDpiAwarenessContext, GetWindowDpiAwarenessContext,
    LogicalToPhysicalPointForPerMonitorDPI, DPI_AWARENESS_PER_MONITOR_AWARE,
};
use windows::Win32::UI::Input::Ime::{
    ImmGetCandidateWindow, ImmGetCompositionFontW, ImmGetCompositionWindow, ImmGetContext,
    ImmReleaseContext, CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_EXCLUDE, CFS_FORCE_POSITION, CFS_POINT,
    CFS_RECT, COMPOSITIONFORM,
};
use windows::Win32::UI::TextServices::{
    ITfContext, ITfContextView, ITfRange, TF_AE_END, TF_ANCHOR_END, TF_DEFAULT_SELECTION,
    TF_SELECTION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCaretPos, GetWindowRect};

const DEFAULT_LINE_HEIGHT: i32 = 24;

/// Queries the active text box or caret position in physical screen coordinates.
/// Call inside an edit session (`ec` present) for `GetTextExt`, or after an edit session (`ec = None`)
/// for IMM32/CUAS game callbacks.
pub unsafe fn locate_caret(
    context: Option<&ITfContext>,
    ec: Option<u32>,
    composition_range: Option<&ITfRange>,
    hwnd: HWND,
) -> Option<ScreenRect> {
    if let (Some(ctx), Some(cookie)) = (context, ec) {
        if let Some(rect) = tsf_text_ext(ctx, cookie, composition_range, hwnd) {
            return Some(rect);
        }
    }
    if !hwnd.is_invalid() {
        if let Some(rect) = imm32_caret(hwnd) {
            return Some(rect);
        }
        if let Some(rect) = win32_caret(hwnd) {
            return Some(rect);
        }
    }
    if let Some(ctx) = context {
        if let Some(rect) = tsf_screen_ext(ctx, hwnd) {
            return Some(rect);
        }
    }
    None
}

unsafe fn tsf_text_ext(
    context: &ITfContext,
    ec: u32,
    composition_range: Option<&ITfRange>,
    fallback_hwnd: HWND,
) -> Option<ScreenRect> {
    let view: ITfContextView = context.GetActiveView().ok()?;
    let hwnd = view.GetWnd().ok().filter(|h| !h.is_invalid()).unwrap_or(fallback_hwnd);

    let mut target_range = composition_range.and_then(|r| r.Clone().ok());
    if target_range.is_none() {
        let mut sel = [TF_SELECTION::default()];
        let mut fetched = 0u32;
        if context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched).is_ok() && fetched > 0 {
            target_range = std::mem::ManuallyDrop::into_inner(std::mem::take(&mut sel[0].range));
        }
    }

    let range = target_range?;
    // Try collapsed end of the range first (the exact caret location).
    if let Ok(end_range) = range.Clone() {
        let _ = end_range.Collapse(ec, TF_ANCHOR_END);
        let mut rc = RECT::default();
        let mut clipped = BOOL(0);
        if view.GetTextExt(ec, &end_range, &mut rc, &mut clipped).is_ok() {
            let sr = normalize_screen_rect(hwnd, rc);
            if sr.is_valid() {
                return Some(sr);
            }
        }
    }

    // Fallback: full composition range's trailing edge.
    let mut rc = RECT::default();
    let mut clipped = BOOL(0);
    if view.GetTextExt(ec, &range, &mut rc, &mut clipped).is_ok() {
        let mut sr = normalize_screen_rect(hwnd, rc);
        if sr.right > sr.left {
            sr.left = sr.right;
            sr.right = sr.left + 1;
        }
        if sr.is_valid() {
            return Some(sr);
        }
    }
    None
}

unsafe fn imm32_caret(hwnd: HWND) -> Option<ScreenRect> {
    let himc = ImmGetContext(hwnd);
    if himc.is_invalid() {
        return None;
    }

    let mut lf = LOGFONTW::default();
    let line_h = if ImmGetCompositionFontW(himc, &mut lf).as_bool() && lf.lfHeight != 0 {
        lf.lfHeight.abs().clamp(12, 96)
    } else {
        DEFAULT_LINE_HEIGHT
    };

    let mut result = None;

    // 1. Candidate exclusion / explicit candidate position (many games set this for chat).
    let mut cand = CANDIDATEFORM::default();
    if ImmGetCandidateWindow(himc, 0, &mut cand).as_bool() {
        if cand.dwStyle == CFS_EXCLUDE
            && (cand.rcArea.right > cand.rcArea.left || cand.rcArea.bottom > cand.rcArea.top)
        {
            let sr = client_rect_to_screen(hwnd, cand.rcArea);
            if sr.is_valid() {
                result = Some(sr);
            }
        } else if (cand.dwStyle & (CFS_CANDIDATEPOS | CFS_EXCLUDE)) != 0
            && (cand.ptCurrentPos.x != 0 || cand.ptCurrentPos.y != 0)
        {
            let sr = client_point_to_screen(hwnd, cand.ptCurrentPos, line_h);
            if sr.is_valid() {
                result = Some(sr);
            }
        }
    }

    // 2. Composition window position (standard IMM32 game integration).
    if result.is_none() {
        let mut comp = COMPOSITIONFORM::default();
        if ImmGetCompositionWindow(himc, &mut comp).as_bool() {
            if (comp.dwStyle & CFS_RECT) != 0
                && (comp.rcArea.right > comp.rcArea.left || comp.rcArea.bottom > comp.rcArea.top)
            {
                let sr = client_rect_to_screen(hwnd, comp.rcArea);
                if sr.is_valid() {
                    result = Some(sr);
                }
            } else if (comp.dwStyle & (CFS_POINT | CFS_FORCE_POSITION)) != 0
                && (comp.ptCurrentPos.x != 0 || comp.ptCurrentPos.y != 0)
            {
                let sr = client_point_to_screen(hwnd, comp.ptCurrentPos, line_h);
                if sr.is_valid() {
                    result = Some(sr);
                }
            }
        }
    }

    let _ = ImmReleaseContext(hwnd, himc);
    result
}

unsafe fn win32_caret(hwnd: HWND) -> Option<ScreenRect> {
    let mut pt = POINT::default();
    if GetCaretPos(&mut pt).is_ok() && (pt.x != 0 || pt.y != 0) {
        let sr = client_point_to_screen(hwnd, pt, DEFAULT_LINE_HEIGHT);
        if sr.is_valid() {
            return Some(sr);
        }
    }
    None
}

unsafe fn tsf_screen_ext(context: &ITfContext, fallback_hwnd: HWND) -> Option<ScreenRect> {
    let view = context.GetActiveView().ok()?;
    let hwnd = view.GetWnd().ok().filter(|h| !h.is_invalid()).unwrap_or(fallback_hwnd);
    let rc = view.GetScreenExt().ok()?;
    let sr = normalize_screen_rect(hwnd, rc);
    if !sr.is_valid() {
        return None;
    }
    let width = sr.right - sr.left;
    let height = sr.bottom - sr.top;
    // DirectX / SDL games report the full game viewport as GetScreenExt; reject oversized boxes
    // so the suggestion popup does not jump to the bottom-left edge of the screen.
    if width > 600 && height > 200 {
        return None;
    }
    if !hwnd.is_invalid() {
        let mut wnd_rc = RECT::default();
        if GetWindowRect(hwnd, &mut wnd_rc).is_ok() {
            let wnd_w = wnd_rc.right - wnd_rc.left;
            let wnd_h = wnd_rc.bottom - wnd_rc.top;
            if wnd_w > 0 && wnd_h > 0 && width >= (wnd_w * 3 / 4) && height >= (wnd_h * 3 / 4) {
                return None;
            }
        }
    }
    Some(ScreenRect {
        left: sr.left,
        top: sr.top,
        right: sr.left + 1,
        bottom: sr.bottom.min(sr.top + 32),
    })
}

unsafe fn needs_dpi_to_physical(hwnd: HWND) -> bool {
    !hwnd.is_invalid()
        && GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd))
            != DPI_AWARENESS_PER_MONITOR_AWARE
}

unsafe fn normalize_screen_rect(hwnd: HWND, rc: RECT) -> ScreenRect {
    let mut tl = POINT { x: rc.left, y: rc.top };
    let mut br = POINT { x: rc.right, y: rc.bottom };
    if needs_dpi_to_physical(hwnd) {
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut tl);
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut br);
    }
    ScreenRect {
        left: tl.x,
        top: tl.y,
        right: br.x,
        bottom: br.y,
    }
}

unsafe fn client_rect_to_screen(hwnd: HWND, rc: RECT) -> ScreenRect {
    let mut tl = POINT { x: rc.left, y: rc.top };
    let mut br = POINT { x: rc.right, y: rc.bottom };
    let _ = ClientToScreen(hwnd, &mut tl);
    let _ = ClientToScreen(hwnd, &mut br);
    if needs_dpi_to_physical(hwnd) {
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut tl);
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut br);
    }
    ScreenRect {
        left: tl.x,
        top: tl.y,
        right: br.x,
        bottom: br.y,
    }
}

unsafe fn client_point_to_screen(hwnd: HWND, pt: POINT, height: i32) -> ScreenRect {
    let mut tl = pt;
    let mut br = POINT { x: pt.x + 1, y: pt.y + height };
    let _ = ClientToScreen(hwnd, &mut tl);
    let _ = ClientToScreen(hwnd, &mut br);
    if needs_dpi_to_physical(hwnd) {
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut tl);
        let _ = LogicalToPhysicalPointForPerMonitorDPI(Some(hwnd), &mut br);
    }
    ScreenRect {
        left: tl.x,
        top: tl.y,
        right: br.x.max(tl.x + 1),
        bottom: br.y.max(tl.y + height),
    }
}

/// Ensures `TF_AE_END` is referenced consistently if callers need selection style helpers.
#[allow(dead_code)]
pub fn default_selection_style() -> windows::Win32::UI::TextServices::TF_SELECTIONSTYLE {
    windows::Win32::UI::TextServices::TF_SELECTIONSTYLE {
        ase: TF_AE_END,
        fInterimChar: BOOL(0),
    }
}
