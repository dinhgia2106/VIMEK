//! TSF Text Input Processor (`ITfTextInputProcessorEx`) and COM sinks for VIMEK.

use crate::caret;
use crate::display_attr::{VimekEnumDisplayAttrInfo, GUID_VIMEK_DISPLAY_ATTR_INPUT};
use crate::pipe::PipeClient;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use vimek_ime_proto::{
    ImeRequest, ImeResponse, KeyAction, ScreenRect, TestAction, FLAG_ALT, FLAG_CAPS, FLAG_CTRL,
    FLAG_EXTENDED, FLAG_SHIFT, FLAG_WIN,
};
use windows::core::{implement, BOOL, IUnknown, IUnknownImpl, Interface, Ref, Result, GUID};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::System::Variant::{
    VariantClear, VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4, VT_UNKNOWN,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, VK_CAPITAL, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_NUMLOCK, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, InputScope, ITfCategoryMgr,
    ITfCompartmentMgr, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext,
    ITfContextComposition, ITfContextView, ITfDisplayAttributeInfo, ITfDisplayAttributeProvider,
    ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfEditSession, ITfEditSession_Impl,
    ITfInputScope, ITfInsertAtSelection, ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr,
    ITfRange, ITfSource, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfTextInputProcessor_Impl, ITfTextLayoutSink, ITfTextLayoutSink_Impl, ITfThreadMgr,
    ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl, TfLayoutCode,
    GUID_COMPARTMENT_EMPTYCONTEXT, GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_PROP_ATTRIBUTE,
    GUID_PROP_INPUTSCOPE, IS_PASSWORD, TF_AE_END, TF_ANCHOR_END, TF_ANCHOR_START,
    TF_DEFAULT_SELECTION, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC,
    TF_E_SYNCHRONOUS, TF_IAS_QUERYONLY, TF_INVALID_COOKIE, TF_LC_CHANGE, TF_SELECTION,
    TF_SELECTIONSTYLE, TS_SD_READONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetMessageTime, GetWindowLongW, GWL_STYLE,
};

const SYSTEM_PROCESSES: &[&str] = &[
    "csrss.exe",
    "winlogon.exe",
    "lsass.exe",
    "logonui.exe",
    "consent.exe",
    "credentialuibroker.exe",
];

/// Wrapper for Apartment-threaded (STA) COM interfaces inside `#[implement]` types that require
/// `Send + Sync`. VIMEK registers as `ThreadingModel = Apartment` and accesses these only on
/// the owning STA thread.
struct StaCom<T>(T);

unsafe impl<T> Send for StaCom<T> {}
unsafe impl<T> Sync for StaCom<T> {}

struct ActiveComp {
    context: StaCom<ITfContext>,
    comp: StaCom<ITfComposition>,
}

#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfTextLayoutSink,
    ITfDisplayAttributeProvider
)]
pub struct VimekTextService {
    inner: Mutex<ServiceInner>,
    composition: Arc<Mutex<Option<ActiveComp>>>,
    ending_self: Arc<AtomicBool>,
}

struct ServiceInner {
    inert: bool,
    thread_mgr: Option<StaCom<ITfThreadMgr>>,
    client_id: u32,
    thread_mgr_cookie: u32,
    layout_cookie: u32,
    layout_context: Option<StaCom<ITfContext>>,
    display_attr_atom: u32,
    pipe: PipeClient,
    last_test_key: Option<(i32, usize, isize, bool)>,
}

impl VimekTextService {
    pub fn new() -> Self {
        crate::add_ref();
        let exe_name = current_exe_name();
        let inert = SYSTEM_PROCESSES.iter().any(|p| exe_name.eq_ignore_ascii_case(p));
        Self {
            inner: Mutex::new(ServiceInner {
                inert,
                thread_mgr: None,
                client_id: 0,
                thread_mgr_cookie: TF_INVALID_COOKIE,
                layout_cookie: TF_INVALID_COOKIE,
                layout_context: None,
                display_attr_atom: 0,
                pipe: PipeClient::new(exe_name),
                last_test_key: None,
            }),
            composition: Arc::new(Mutex::new(None)),
            ending_self: Arc::new(AtomicBool::new(false)),
        }
    }

    fn clear_layout_sink(&self) {
        let (ctx, cookie) = {
            let Ok(mut inner) = self.inner.try_lock() else { return };
            (
                inner.layout_context.take().map(|c| c.0),
                std::mem::replace(&mut inner.layout_cookie, TF_INVALID_COOKIE),
            )
        };
        if let Some(ctx) = ctx {
            if cookie != TF_INVALID_COOKIE {
                if let Ok(src) = ctx.cast::<ITfSource>() {
                    unsafe {
                        let _ = src.UnadviseSink(cookie);
                    }
                }
            }
        }
    }

    fn attach_layout_sink(&self, context: &ITfContext, sink: ITfTextLayoutSink) {
        self.clear_layout_sink();
        let Ok(src) = context.cast::<ITfSource>() else { return };
        if let Ok(cookie) = unsafe { src.AdviseSink(&ITfTextLayoutSink::IID, &sink) } {
            if let Ok(mut inner) = self.inner.try_lock() {
                inner.layout_context = Some(StaCom(context.clone()));
                inner.layout_cookie = cookie;
            }
        }
    }

    fn send_focus_state(&self, context: Option<&ITfContext>, focused: bool) {
        let hwnd = context.map(context_hwnd).unwrap_or_else(focused_hwnd);
        let (editable, mut password) = match context {
            Some(ctx) => context_flags(ctx, hwnd),
            None => (false, false),
        };
        let mut caret = None;
        if focused && editable && !password {
            let (found_caret, scope_pw) = self.query_context_state(context, hwnd);
            if scope_pw {
                password = true;
            } else {
                caret = found_caret;
            }
        }
        let Ok(mut inner) = self.inner.try_lock() else { return };
        if inner.inert {
            return;
        }
        let Some(sid) = inner.pipe.ensure_connected() else { return };
        let pid = unsafe { GetCurrentProcessId() };
        let tid = unsafe { GetCurrentThreadId() };
        let _ = inner.pipe.request(&ImeRequest::Focus {
            session_id: sid,
            pid,
            tid,
            hwnd: hwnd.0 as isize as i64,
            focused,
            editable,
            password,
            caret,
        });
    }

    fn query_caret(&self, context: Option<&ITfContext>, hwnd: HWND) -> Option<ScreenRect> {
        self.query_context_state(context, hwnd).0
    }

    fn query_context_state(&self, context: Option<&ITfContext>, hwnd: HWND) -> (Option<ScreenRect>, bool) {
        if let Some(ctx) = context {
            let tid = self.inner.try_lock().ok().map_or(0, |i| i.client_id);
            let comp_range = self
                .composition
                .try_lock()
                .ok()
                .and_then(|c| c.as_ref().and_then(|active| unsafe { active.comp.0.GetRange().ok() }));
            let rect_out = Arc::new(Mutex::new(None));
            let password_out = Arc::new(AtomicBool::new(false));
            let session: ITfEditSession = CaretReadSession::new(
                StaCom(ctx.clone()),
                comp_range.map(StaCom),
                hwnd.0 as isize,
                rect_out.clone(),
                password_out.clone(),
            )
            .into();
            if tid != 0 && request_edit_session(ctx, tid, &session, false, false) {
                let is_pw = password_out.load(Ordering::Acquire);
                if let Some(r) = rect_out.lock().ok().and_then(|g| *g) {
                    return (Some(r), is_pw);
                }
                if is_pw {
                    return (None, true);
                }
            }
        }
        (unsafe { caret::locate_caret(context, None, None, hwnd) }, false)
    }
}

impl VimekTextService_Impl {
    fn finish_active_composition(&self) {
        let active_ctx = self
            .composition
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|a| a.context.0.clone()));
        let Some(ctx) = active_ctx else {
            return;
        };
        let (tid, atom) = self
            .inner
            .try_lock()
            .ok()
            .map_or((0, 0), |i| (i.client_id, i.display_attr_atom));
        let ended = if tid != 0 {
            let sink = self.to_interface::<ITfCompositionSink>();
            let session: ITfEditSession = KeyEditSession::new(
                StaCom(ctx.clone()),
                StaCom(sink),
                self.composition.clone(),
                self.ending_self.clone(),
                atom,
                0,
                KeyAction::Commit { text: String::new() },
                Arc::new(Mutex::new(None)),
            )
            .into();
            request_edit_session(&ctx, tid, &session, true, true)
        } else {
            false
        };
        if !ended {
            if let Ok(mut guard) = self.composition.lock() {
                *guard = None;
            }
        }
        if let Ok(mut inner) = self.inner.try_lock() {
            let sid = inner.pipe.session_id();
            if sid != 0 && !inner.inert {
                let _ = inner.pipe.request(&ImeRequest::Reset { session_id: sid });
            }
        }
    }
}

impl Drop for VimekTextService {
    fn drop(&mut self) {
        crate::release_ref();
    }
}

impl ITfTextInputProcessor_Impl for VimekTextService_Impl {
    fn Activate(&self, ptim: Ref<ITfThreadMgr>, tid: u32) -> Result<()> {
        ITfTextInputProcessorEx_Impl::ActivateEx(self, ptim, tid, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        self.finish_active_composition();
        self.clear_layout_sink();
        let (thread_mgr, client_id, tm_cookie, inert) = {
            let Ok(mut inner) = self.inner.try_lock() else {
                return Ok(());
            };
            inner.last_test_key = None;
            let inert = inner.inert;
            if !inert && inner.pipe.session_id() != 0 {
                let sid = inner.pipe.session_id();
                let pid = unsafe { GetCurrentProcessId() };
                let tid = unsafe { GetCurrentThreadId() };
                let _ = inner.pipe.request(&ImeRequest::Focus {
                    session_id: sid,
                    pid,
                    tid,
                    hwnd: 0,
                    focused: false,
                    editable: false,
                    password: false,
                    caret: None,
                });
            }
            inner.pipe.disconnect();
            let tm = inner.thread_mgr.take().map(|c| c.0);
            let cookie = std::mem::replace(&mut inner.thread_mgr_cookie, TF_INVALID_COOKIE);
            let cid = std::mem::replace(&mut inner.client_id, 0);
            (tm, cid, cookie, inert)
        };
        if let Ok(mut comp) = self.composition.try_lock() {
            *comp = None;
        }
        if inert {
            return Ok(());
        }
        if let Some(tm) = thread_mgr {
            if client_id != 0 {
                if let Ok(ks) = tm.cast::<ITfKeystrokeMgr>() {
                    unsafe {
                        let _ = ks.UnadviseKeyEventSink(client_id);
                    }
                }
            }
            if tm_cookie != TF_INVALID_COOKIE {
                if let Ok(src) = tm.cast::<ITfSource>() {
                    unsafe {
                        let _ = src.UnadviseSink(tm_cookie);
                    }
                }
            }
        }
        Ok(())
    }
}

impl ITfTextInputProcessorEx_Impl for VimekTextService_Impl {
    fn ActivateEx(&self, ptim: Ref<ITfThreadMgr>, tid: u32, _dwflags: u32) -> Result<()> {
        let Some(tm) = ptim.as_ref() else {
            return Err(E_FAIL.into());
        };
        let inert = {
            let Ok(mut inner) = self.inner.try_lock() else {
                return Err(E_FAIL.into());
            };
            inner.thread_mgr = Some(StaCom(tm.clone()));
            inner.client_id = tid;
            inner.inert
        };
        if inert {
            return Ok(());
        }

        if let Ok(cat) = unsafe { CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) } {
            if let Ok(atom) = unsafe { cat.RegisterGUID(&GUID_VIMEK_DISPLAY_ATTR_INPUT) } {
                if let Ok(mut inner) = self.inner.try_lock() {
                    inner.display_attr_atom = atom;
                }
            }
        }

        if let Ok(src) = tm.cast::<ITfSource>() {
            let sink = self.to_interface::<ITfThreadMgrEventSink>();
            if let Ok(cookie) = unsafe { src.AdviseSink(&ITfThreadMgrEventSink::IID, &sink) } {
                if let Ok(mut inner) = self.inner.try_lock() {
                    inner.thread_mgr_cookie = cookie;
                }
            }
        }

        if let Ok(ks) = tm.cast::<ITfKeystrokeMgr>() {
            let sink = self.to_interface::<ITfKeyEventSink>();
            let _ = unsafe { ks.AdviseKeyEventSink(tid, &sink, true) };
        }

        let _ = self.inner.try_lock().map(|mut i| i.pipe.ensure_connected());
        if let Ok(doc) = unsafe { tm.GetFocus() } {
            if let Ok(ctx) = unsafe { doc.GetTop() } {
                self.attach_layout_sink(&ctx, self.to_interface::<ITfTextLayoutSink>());
                self.send_focus_state(Some(&ctx), true);
            }
        }
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for VimekTextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(&self, pdimfocus: Ref<ITfDocumentMgr>, _pdimprevfocus: Ref<ITfDocumentMgr>) -> Result<()> {
        self.finish_active_composition();
        if let Ok(mut inner) = self.inner.try_lock() {
            inner.last_test_key = None;
        }
        if let Some(doc) = pdimfocus.as_ref() {
            if let Ok(ctx) = unsafe { doc.GetTop() } {
                self.attach_layout_sink(&ctx, self.to_interface::<ITfTextLayoutSink>());
                self.send_focus_state(Some(&ctx), true);
                return Ok(());
            }
        }
        self.clear_layout_sink();
        self.send_focus_state(None, false);
        Ok(())
    }

    fn OnPushContext(&self, pic: Ref<ITfContext>) -> Result<()> {
        if let Some(ctx) = pic.as_ref() {
            self.attach_layout_sink(ctx, self.to_interface::<ITfTextLayoutSink>());
            self.send_focus_state(Some(ctx), true);
        }
        Ok(())
    }

    fn OnPopContext(&self, pic: Ref<ITfContext>) -> Result<()> {
        if let Some(popped) = pic.as_ref() {
            let matches_active = self
                .composition
                .lock()
                .ok()
                .is_some_and(|g| g.as_ref().is_some_and(|a| same_com_object(&a.context.0, popped)));
            if matches_active {
                self.finish_active_composition();
            }
        }
        let tm = self.inner.try_lock().ok().and_then(|i| i.thread_mgr.as_ref().map(|c| c.0.clone()));
        if let Some(tm) = tm {
            if let Ok(doc) = unsafe { tm.GetFocus() } {
                if let Ok(ctx) = unsafe { doc.GetTop() } {
                    self.attach_layout_sink(&ctx, self.to_interface::<ITfTextLayoutSink>());
                    self.send_focus_state(Some(&ctx), true);
                    return Ok(());
                }
            }
        }
        self.clear_layout_sink();
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for VimekTextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> Result<()> {
        if let Ok(mut inner) = self.inner.try_lock() {
            inner.last_test_key = None;
        }
        if !fforeground.as_bool() {
            self.finish_active_composition();
            self.send_focus_state(None, false);
        } else {
            let tm = self.inner.try_lock().ok().and_then(|i| i.thread_mgr.as_ref().map(|c| c.0.clone()));
            if let Some(doc) = tm.and_then(|t| unsafe { t.GetFocus().ok() }) {
                if let Ok(ctx) = unsafe { doc.GetTop() } {
                    self.send_focus_state(Some(&ctx), true);
                    return Ok(());
                }
            }
            self.send_focus_state(None, true);
        }
        Ok(())
    }

    fn OnTestKeyDown(&self, pic: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let vk = (wparam.0 & 0xFFFF) as u16;
        if is_modifier_or_lock_vk(vk) {
            return Ok(BOOL(0));
        }
        let msg_time = unsafe { GetMessageTime() };
        if let Ok(inner) = self.inner.try_lock() {
            if let Some((t, w, l, cached)) = inner.last_test_key {
                if t == msg_time && w == wparam.0 && l == lparam.0 {
                    return Ok(BOOL::from(cached));
                }
            }
        }
        let Some(ctx) = pic.as_ref() else {
            return Ok(BOOL(0));
        };
        let hwnd = context_hwnd(ctx);
        let (editable, mut password) = context_flags(ctx, hwnd);
        let (scan, flags, repeat) = key_params(lparam);
        let mut caret = None;
        if editable && !password {
            let (found_caret, scope_pw) = self.query_context_state(Some(ctx), hwnd);
            if scope_pw {
                password = true;
            } else {
                caret = found_caret;
            }
        }

        let resp = {
            let Ok(mut inner) = self.inner.try_lock() else {
                return Ok(BOOL(0));
            };
            if inner.inert {
                return Ok(BOOL(0));
            }
            let Some(sid) = inner.pipe.ensure_connected() else {
                return Ok(BOOL(0));
            };
            if !inner.pipe.ime_enabled() {
                return Ok(BOOL(0));
            }
            let pid = unsafe { GetCurrentProcessId() };
            let tid = unsafe { GetCurrentThreadId() };
            inner.pipe.request(&ImeRequest::TestKey {
                session_id: sid,
                pid,
                tid,
                hwnd: hwnd.0 as isize as i64,
                vk,
                scan,
                flags,
                repeat,
                editable,
                password,
                caret,
            })
        };

        let Some(ImeResponse::TestResult(action)) = resp else {
            return Ok(BOOL(0));
        };
        let eat = match action {
            TestAction::Pass => false,
            TestAction::Eat => true,
            TestAction::CommitAndPass { text } => {
                let (tid, atom) = self
                    .inner
                    .try_lock()
                    .ok()
                    .map_or((0, 0), |i| (i.client_id, i.display_attr_atom));
                if tid != 0 {
                    let sink = self.to_interface::<ITfCompositionSink>();
                    let rect_out = Arc::new(Mutex::new(None));
                    let session: ITfEditSession = KeyEditSession::new(
                        StaCom(ctx.clone()),
                        StaCom(sink),
                        self.composition.clone(),
                        self.ending_self.clone(),
                        atom,
                        hwnd.0 as isize,
                        KeyAction::Commit { text },
                        rect_out,
                    )
                    .into();
                    let _ = request_edit_session(ctx, tid, &session, true, true);
                }
                false
            }
        };
        if let Ok(mut inner) = self.inner.try_lock() {
            inner.last_test_key = Some((msg_time, wparam.0, lparam.0, eat));
        }
        Ok(BOOL::from(eat))
    }

    fn OnTestKeyUp(&self, _pic: Ref<ITfContext>, _wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn OnKeyDown(&self, pic: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        if let Ok(mut inner) = self.inner.try_lock() {
            inner.last_test_key = None;
        }
        let vk = (wparam.0 & 0xFFFF) as u16;
        if is_modifier_or_lock_vk(vk) {
            return Ok(BOOL(0));
        }
        let Some(ctx) = pic.as_ref() else {
            return Ok(BOOL(0));
        };
        let hwnd = context_hwnd(ctx);
        let (editable, mut password) = context_flags(ctx, hwnd);
        let (scan, flags, repeat) = key_params(lparam);
        let mut pre_caret = None;
        if editable && !password {
            let (found_caret, scope_pw) = self.query_context_state(Some(ctx), hwnd);
            if scope_pw {
                password = true;
            } else {
                pre_caret = found_caret;
            }
        }

        let resp = {
            let Ok(mut inner) = self.inner.try_lock() else {
                return Ok(BOOL(0));
            };
            if inner.inert {
                return Ok(BOOL(0));
            }
            let Some(sid) = inner.pipe.ensure_connected() else {
                return Ok(BOOL(0));
            };
            let pid = unsafe { GetCurrentProcessId() };
            let tid = unsafe { GetCurrentThreadId() };
            inner.pipe.request(&ImeRequest::KeyDown {
                session_id: sid,
                pid,
                tid,
                hwnd: hwnd.0 as isize as i64,
                vk,
                scan,
                flags,
                repeat,
                editable,
                password,
                caret: pre_caret,
            })
        };

        let Some(ImeResponse::KeyResult(action)) = resp else {
            return Ok(BOOL(0));
        };
        match action {
            KeyAction::Pass => Ok(BOOL(0)),
            KeyAction::Swallow => Ok(BOOL(1)),
            other => {
                let (tid, atom) = self
                    .inner
                    .try_lock()
                    .ok()
                    .map_or((0, 0), |i| (i.client_id, i.display_attr_atom));
                if tid == 0 {
                    return Ok(BOOL(0));
                }
                let sink = self.to_interface::<ITfCompositionSink>();
                let rect_out = Arc::new(Mutex::new(None));
                let session: ITfEditSession = KeyEditSession::new(
                    StaCom(ctx.clone()),
                    StaCom(sink),
                    self.composition.clone(),
                    self.ending_self.clone(),
                    atom,
                    hwnd.0 as isize,
                    other,
                    rect_out.clone(),
                )
                .into();
                if !request_edit_session(ctx, tid, &session, true, true) {
                    if let Ok(mut inner) = self.inner.try_lock() {
                        let sid = inner.pipe.session_id();
                        if sid != 0 && !inner.inert {
                            let _ = inner.pipe.request(&ImeRequest::Reset { session_id: sid });
                        }
                    }
                    return Ok(BOOL(0));
                }
                let post_imm = if !hwnd.is_invalid() {
                    unsafe { caret::locate_caret(None, None, None, hwnd) }
                } else {
                    None
                };
                let fresh = rect_out.lock().ok().and_then(|g| *g).or(post_imm);
                if let Some(rect) = fresh {
                    if Some(rect) != pre_caret {
                        if let Ok(mut inner) = self.inner.try_lock() {
                            let sid = inner.pipe.session_id();
                            if sid != 0 {
                                let pid = unsafe { GetCurrentProcessId() };
                                let tid = unsafe { GetCurrentThreadId() };
                                let _ = inner.pipe.request(&ImeRequest::Caret {
                                    session_id: sid,
                                    pid,
                                    tid,
                                    caret: Some(rect),
                                });
                            }
                        }
                    }
                }
                Ok(BOOL(1))
            }
        }
    }

    fn OnKeyUp(&self, _pic: Ref<ITfContext>, _wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        if let Ok(mut inner) = self.inner.try_lock() {
            inner.last_test_key = None;
        }
        Ok(BOOL(0))
    }

    fn OnPreservedKey(&self, _pic: Ref<ITfContext>, _rguid: *const GUID) -> Result<BOOL> {
        Ok(BOOL(0))
    }
}

impl ITfCompositionSink_Impl for VimekTextService_Impl {
    fn OnCompositionTerminated(&self, _ecwrite: u32, _pcomposition: Ref<ITfComposition>) -> Result<()> {
        if self.ending_self.load(Ordering::Acquire) {
            return Ok(());
        }
        if let Ok(mut comp) = self.composition.try_lock() {
            *comp = None;
        }
        if let Ok(mut inner) = self.inner.try_lock() {
            let sid = inner.pipe.session_id();
            if sid != 0 && !inner.inert {
                let _ = inner
                    .pipe
                    .request(&ImeRequest::CompositionTerminated { session_id: sid });
            }
        }
        Ok(())
    }
}

impl ITfTextLayoutSink_Impl for VimekTextService_Impl {
    fn OnLayoutChange(
        &self,
        pic: Ref<ITfContext>,
        lcode: TfLayoutCode,
        pview: Ref<ITfContextView>,
    ) -> Result<()> {
        if lcode != TF_LC_CHANGE {
            return Ok(());
        }
        let ctx = pic.as_ref();
        let hwnd = pview
            .as_ref()
            .and_then(|v| unsafe { v.GetWnd().ok() })
            .filter(|h| !h.is_invalid())
            .or_else(|| ctx.map(context_hwnd))
            .unwrap_or_else(focused_hwnd);
        let rect = self.query_caret(ctx, hwnd);
        if let Some(rect) = rect {
            if let Ok(mut inner) = self.inner.try_lock() {
                let sid = inner.pipe.session_id();
                if sid != 0 && !inner.inert {
                    let pid = unsafe { GetCurrentProcessId() };
                    let tid = unsafe { GetCurrentThreadId() };
                    let _ = inner.pipe.request(&ImeRequest::Caret {
                        session_id: sid,
                        pid,
                        tid,
                        caret: Some(rect),
                    });
                }
            }
        }
        Ok(())
    }
}

impl ITfDisplayAttributeProvider_Impl for VimekTextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(VimekEnumDisplayAttrInfo::new().into())
    }

    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        if guid.is_null() {
            return Err(E_FAIL.into());
        }
        let wanted = unsafe { *guid };
        if wanted == GUID_VIMEK_DISPLAY_ATTR_INPUT {
            Ok(crate::display_attr::VimekDisplayAttrInfo::new().into())
        } else {
            Err(E_FAIL.into())
        }
    }
}

// ---------------------------------------------------------------- edit sessions

fn same_com_object<A: Interface, B: Interface>(a: &A, b: &B) -> bool {
    match (a.cast::<IUnknown>(), b.cast::<IUnknown>()) {
        (Ok(ua), Ok(ub)) => ua.as_raw() == ub.as_raw(),
        _ => false,
    }
}

fn request_edit_session(
    ctx: &ITfContext,
    tid: u32,
    session: &ITfEditSession,
    read_write: bool,
    allow_async: bool,
) -> bool {
    let access = if read_write { TF_ES_READWRITE } else { TF_ES_READ };
    let sync_res = unsafe { ctx.RequestEditSession(tid, session, TF_ES_SYNC | access) };
    if matches!(sync_res, Ok(hr) if hr.is_ok()) {
        return true;
    }
    if allow_async && matches!(sync_res, Ok(hr) if hr == TF_E_SYNCHRONOUS) {
        let async_res = unsafe { ctx.RequestEditSession(tid, session, TF_ES_ASYNCDONTCARE | access) };
        if matches!(async_res, Ok(hr) if hr.is_ok()) {
            return true;
        }
    }
    false
}

unsafe fn context_is_password_scope(ctx: &ITfContext, ec: u32) -> bool {
    let mut sel = [TF_SELECTION::default()];
    let mut fetched = 0u32;
    if ctx.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched).is_err() || fetched == 0 {
        return false;
    }
    let Some(range) = ManuallyDrop::into_inner(std::mem::take(&mut sel[0].range)) else {
        return false;
    };
    let Ok(prop) = ctx.GetProperty(&GUID_PROP_INPUTSCOPE) else {
        return false;
    };
    let Ok(mut val) = prop.GetValue(ec, &range) else {
        return false;
    };
    let mut is_pw = false;
    if val.Anonymous.Anonymous.vt == VT_UNKNOWN {
        if let Some(unk) = val.Anonymous.Anonymous.Anonymous.punkVal.as_ref() {
            if let Ok(scope) = unk.cast::<ITfInputScope>() {
                let mut scopes: *mut InputScope = std::ptr::null_mut();
                let mut count = 0u32;
                if scope.GetInputScopes(&mut scopes, &mut count).is_ok() && !scopes.is_null() {
                    let slice = std::slice::from_raw_parts(scopes, count as usize);
                    is_pw = slice.contains(&IS_PASSWORD);
                    CoTaskMemFree(Some(scopes as *const _));
                }
            }
        }
    }
    let _ = VariantClear(&mut val);
    is_pw
}

#[implement(ITfEditSession)]
struct CaretReadSession {
    context: StaCom<ITfContext>,
    comp_range: Option<StaCom<ITfRange>>,
    hwnd_raw: isize,
    rect_out: Arc<Mutex<Option<ScreenRect>>>,
    password_out: Arc<AtomicBool>,
}

impl CaretReadSession {
    fn new(
        context: StaCom<ITfContext>,
        comp_range: Option<StaCom<ITfRange>>,
        hwnd_raw: isize,
        rect_out: Arc<Mutex<Option<ScreenRect>>>,
        password_out: Arc<AtomicBool>,
    ) -> Self {
        crate::add_ref();
        Self {
            context,
            comp_range,
            hwnd_raw,
            rect_out,
            password_out,
        }
    }
}

impl Drop for CaretReadSession {
    fn drop(&mut self) {
        crate::release_ref();
    }
}

impl ITfEditSession_Impl for CaretReadSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let hwnd = HWND(self.hwnd_raw as *mut _);
        let is_pw = unsafe { context_is_password_scope(&self.context.0, ec) };
        if is_pw {
            self.password_out.store(true, Ordering::Release);
            return Ok(());
        }
        let rect = unsafe {
            caret::locate_caret(
                Some(&self.context.0),
                Some(ec),
                self.comp_range.as_ref().map(|r| &r.0),
                hwnd,
            )
        };
        if let Ok(mut out) = self.rect_out.lock() {
            *out = rect;
        }
        Ok(())
    }
}

#[implement(ITfEditSession)]
struct KeyEditSession {
    context: StaCom<ITfContext>,
    sink: StaCom<ITfCompositionSink>,
    composition: Arc<Mutex<Option<ActiveComp>>>,
    ending_self: Arc<AtomicBool>,
    display_attr_atom: u32,
    hwnd_raw: isize,
    action: KeyAction,
    rect_out: Arc<Mutex<Option<ScreenRect>>>,
}

impl KeyEditSession {
    #[allow(clippy::too_many_arguments)]
    fn new(
        context: StaCom<ITfContext>,
        sink: StaCom<ITfCompositionSink>,
        composition: Arc<Mutex<Option<ActiveComp>>>,
        ending_self: Arc<AtomicBool>,
        display_attr_atom: u32,
        hwnd_raw: isize,
        action: KeyAction,
        rect_out: Arc<Mutex<Option<ScreenRect>>>,
    ) -> Self {
        crate::add_ref();
        Self {
            context,
            sink,
            composition,
            ending_self,
            display_attr_atom,
            hwnd_raw,
            action,
            rect_out,
        }
    }
}

impl Drop for KeyEditSession {
    fn drop(&mut self) {
        crate::release_ref();
    }
}

impl ITfEditSession_Impl for KeyEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        unsafe {
            match &self.action {
                KeyAction::Pass | KeyAction::Swallow => Ok(()),
                KeyAction::UpdateComposition {
                    text,
                    cursor_utf16,
                    underline,
                } => self.apply_update(ec, text, *cursor_utf16, *underline),
                KeyAction::Commit { text } => self.apply_commit(ec, text),
                KeyAction::ReplaceAndCommit {
                    delete_before_comp_utf16,
                    text,
                } => self.apply_replace_and_commit(ec, *delete_before_comp_utf16, text),
                KeyAction::CancelComposition => self.apply_cancel(ec),
            }
        }
    }
}

impl KeyEditSession {
    fn hwnd(&self) -> HWND {
        HWND(self.hwnd_raw as *mut _)
    }

    fn current_comp(&self) -> Option<ITfComposition> {
        let mut guard = self.composition.lock().ok()?;
        let active = guard.as_ref()?;
        if same_com_object(&active.context.0, &self.context.0) {
            Some(active.comp.0.clone())
        } else {
            *guard = None;
            None
        }
    }

    unsafe fn ensure_composition(&self, ec: u32) -> Result<ITfComposition> {
        if let Some(existing) = self.current_comp() {
            return Ok(existing);
        }
        let insert: ITfInsertAtSelection = self.context.0.cast()?;
        let range = insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;
        let ctx_comp: ITfContextComposition = self.context.0.cast()?;
        let comp = ctx_comp.StartComposition(ec, &range, &self.sink.0)?;
        if let Ok(mut guard) = self.composition.lock() {
            *guard = Some(ActiveComp {
                context: StaCom(self.context.0.clone()),
                comp: StaCom(comp.clone()),
            });
        }
        Ok(comp)
    }

    unsafe fn set_display_attr(&self, ec: u32, range: &ITfRange, underline: bool) {
        let Ok(prop) = self.context.0.GetProperty(&GUID_PROP_ATTRIBUTE) else { return };
        if underline && self.display_attr_atom != 0 {
            let var = VARIANT {
                Anonymous: VARIANT_0 {
                    Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                        vt: VT_I4,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: VARIANT_0_0_0 {
                            lVal: self.display_attr_atom as i32,
                        },
                    }),
                },
            };
            let _ = prop.SetValue(ec, range, &var);
        } else {
            let _ = prop.Clear(ec, range);
        }
    }

    unsafe fn set_selection(&self, ec: u32, range: ITfRange) {
        let mut sel = [TF_SELECTION {
            range: ManuallyDrop::new(Some(range)),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_END,
                fInterimChar: BOOL(0),
            },
        }];
        let _ = self.context.0.SetSelection(ec, &sel);
        ManuallyDrop::drop(&mut sel[0].range);
    }

    unsafe fn set_caret_at_offset(
        &self,
        ec: u32,
        range: &ITfRange,
        utf16_offset: u32,
        text_utf16_len: usize,
    ) {
        if let Ok(sel_range) = range.Clone() {
            if (utf16_offset as usize) >= text_utf16_len {
                let _ = sel_range.Collapse(ec, TF_ANCHOR_END);
            } else {
                let _ = sel_range.Collapse(ec, TF_ANCHOR_START);
                if utf16_offset > 0 {
                    let mut shifted = 0i32;
                    let _ = sel_range.ShiftEnd(ec, utf16_offset as i32, &mut shifted, std::ptr::null());
                    let _ = sel_range.Collapse(ec, TF_ANCHOR_END);
                }
            }
            self.set_selection(ec, sel_range);
        }
    }

    unsafe fn end_active_composition(&self, ec: u32) {
        let comp = self
            .composition
            .lock()
            .ok()
            .and_then(|mut g| g.take().map(|a| a.comp.0));
        if let Some(comp) = comp {
            self.ending_self.store(true, Ordering::Release);
            let _ = comp.EndComposition(ec);
            self.ending_self.store(false, Ordering::Release);
        }
    }

    unsafe fn apply_update(
        &self,
        ec: u32,
        text: &str,
        cursor_utf16: u32,
        underline: bool,
    ) -> Result<()> {
        let comp = self.ensure_composition(ec)?;
        let range = comp.GetRange()?;
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let utf16_len = utf16.len();
        range.SetText(ec, 0, &utf16)?;
        self.set_display_attr(ec, &range, underline);
        self.set_caret_at_offset(ec, &range, cursor_utf16, utf16_len);
        let rect = caret::locate_caret(Some(&self.context.0), Some(ec), Some(&range), self.hwnd());
        if let Ok(mut out) = self.rect_out.lock() {
            *out = rect;
        }
        Ok(())
    }

    unsafe fn apply_commit(&self, ec: u32, text: &str) -> Result<()> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        if let Some(comp) = self.current_comp() {
            let range = comp.GetRange()?;
            if !utf16.is_empty() {
                range.SetText(ec, 0, &utf16)?;
            }
            self.set_display_attr(ec, &range, false);
            if let Ok(end_range) = range.Clone() {
                let _ = end_range.Collapse(ec, TF_ANCHOR_END);
                self.set_selection(ec, end_range);
            }
            self.end_active_composition(ec);
        } else if !utf16.is_empty() {
            let insert: ITfInsertAtSelection = self.context.0.cast()?;
            let range = insert.InsertTextAtSelection(ec, Default::default(), &utf16)?;
            if let Ok(end_range) = range.Clone() {
                let _ = end_range.Collapse(ec, TF_ANCHOR_END);
                self.set_selection(ec, end_range);
            }
        }
        Ok(())
    }

    unsafe fn apply_replace_and_commit(
        &self,
        ec: u32,
        delete_before_comp_utf16: u32,
        text: &str,
    ) -> Result<()> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let comp = self.current_comp();
        let base_range = if let Some(comp) = &comp {
            Some(comp.GetRange()?)
        } else {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            if self.context.0.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched).is_ok()
                && fetched > 0
            {
                ManuallyDrop::into_inner(std::mem::take(&mut sel[0].range))
            } else {
                None
            }
        };

        if let Some(range) = base_range {
            if delete_before_comp_utf16 > 0 {
                if let Ok(edit_range) = range.Clone() {
                    let mut shifted = 0i32;
                    let req = -(delete_before_comp_utf16 as i32);
                    if edit_range.ShiftStart(ec, req, &mut shifted, std::ptr::null()).is_ok()
                        && shifted == req
                    {
                        if let Some(c) = &comp {
                            let _ = c.ShiftStart(ec, &edit_range);
                        }
                        self.set_display_attr(ec, &edit_range, false);
                        edit_range.SetText(ec, 0, &utf16)?;
                        if let Ok(end_range) = edit_range.Clone() {
                            let _ = end_range.Collapse(ec, TF_ANCHOR_END);
                            self.set_selection(ec, end_range);
                        }
                        if comp.is_some() {
                            self.end_active_composition(ec);
                        }
                        return Ok(());
                    }
                }
            }
        }

        self.apply_commit(ec, text)
    }

    unsafe fn apply_cancel(&self, ec: u32) -> Result<()> {
        if let Some(comp) = self.current_comp() {
            if let Ok(range) = comp.GetRange() {
                let _ = range.SetText(ec, 0, &[]);
                self.set_display_attr(ec, &range, false);
            }
            self.end_active_composition(ec);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- helpers

fn current_exe_name() -> String {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buf[..len]);
    path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase()
}

fn focused_hwnd() -> HWND {
    unsafe { GetFocus() }
}

fn context_hwnd(context: &ITfContext) -> HWND {
    unsafe {
        context
            .GetActiveView()
            .and_then(|v| v.GetWnd())
            .ok()
            .filter(|h| !h.is_invalid())
            .unwrap_or_else(focused_hwnd)
    }
}

fn context_flags(context: &ITfContext, hwnd: HWND) -> (bool, bool) {
    unsafe {
        let mut editable = true;
        if let Ok(status) = context.GetStatus() {
            if status.dwDynamicFlags & TS_SD_READONLY != 0 {
                editable = false;
            }
        }
        if editable {
            if let Ok(mgr) = context.cast::<ITfCompartmentMgr>() {
                for guid in [GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_COMPARTMENT_EMPTYCONTEXT] {
                    if let Ok(comp) = mgr.GetCompartment(&guid) {
                        if let Ok(mut val) = comp.GetValue() {
                            let nonzero =
                                val.Anonymous.Anonymous.vt == VT_I4 && val.Anonymous.Anonymous.Anonymous.lVal != 0;
                            let _ = VariantClear(&mut val);
                            if nonzero {
                                editable = false;
                                break;
                            }
                        }
                    }
                }
            }
        }
        let mut password = false;
        if !hwnd.is_invalid() {
            let mut class_buf = [0u16; 128];
            let n = GetClassNameW(hwnd, &mut class_buf) as usize;
            let class = String::from_utf16_lossy(&class_buf[..n]).to_ascii_lowercase();
            let is_edit = class == "edit"
                || class.starts_with("richedit")
                || (class.starts_with("windowsforms") && class.contains(".edit."))
                || class.ends_with("edit");
            if is_edit && (GetWindowLongW(hwnd, GWL_STYLE) & 0x20) != 0 {
                password = true;
            }
        }
        (editable, password)
    }
}

fn is_modifier_or_lock_vk(vk: u16) -> bool {
    vk == VK_SHIFT.0
        || vk == VK_CONTROL.0
        || vk == VK_MENU.0
        || vk == VK_LSHIFT.0
        || vk == VK_RSHIFT.0
        || vk == VK_LCONTROL.0
        || vk == VK_RCONTROL.0
        || vk == VK_LMENU.0
        || vk == VK_RMENU.0
        || vk == VK_LWIN.0
        || vk == VK_RWIN.0
        || vk == VK_CAPITAL.0
        || vk == VK_NUMLOCK.0
        || vk == VK_SCROLL.0
}

fn key_params(lparam: LPARAM) -> (u16, u8, bool) {
    let raw = lparam.0 as usize;
    let scan = ((raw >> 16) & 0xFF) as u16;
    let extended = (raw & (1 << 24)) != 0;
    let repeat = (raw & (1 << 30)) != 0;
    let mut flags = 0u8;
    unsafe {
        if GetKeyState(VK_SHIFT.0 as i32) < 0 {
            flags |= FLAG_SHIFT;
        }
        if (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 {
            flags |= FLAG_CAPS;
        }
        if GetKeyState(VK_CONTROL.0 as i32) < 0 {
            flags |= FLAG_CTRL;
        }
        if GetKeyState(VK_MENU.0 as i32) < 0 {
            flags |= FLAG_ALT;
        }
        if GetKeyState(VK_LWIN.0 as i32) < 0 || GetKeyState(VK_RWIN.0 as i32) < 0 {
            flags |= FLAG_WIN;
        }
    }
    if extended {
        flags |= FLAG_EXTENDED;
    }
    (scan, flags, repeat)
}
