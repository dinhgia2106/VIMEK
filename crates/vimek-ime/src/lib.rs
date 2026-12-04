//! Windows Text Services Framework (TSF) COM DLL for VIMEK.
//!
//! `DllMain` only stores the module handle and disables thread library notifications.

mod caret;
mod display_attr;
mod pipe;
mod register;
mod tsf;

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use vimek_ime_proto::CLSID_VIMEK_TIP_U128;
use windows::core::{implement, BOOL, IUnknown, Interface, Ref, Result, GUID, HRESULT};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOINTERFACE, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::TextServices::ITfTextInputProcessorEx;

const CLSID_VIMEK_TIP: GUID = GUID::from_u128(CLSID_VIMEK_TIP_U128);

static DLL_MODULE: AtomicIsize = AtomicIsize::new(0);
static DLL_REFS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn add_ref() {
    DLL_REFS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn release_ref() {
    let _ = DLL_REFS.try_update(Ordering::AcqRel, Ordering::Acquire, |n| Some(n.saturating_sub(1)));
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    module: HMODULE,
    reason: u32,
    _reserved: *mut c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DLL_MODULE.store(module.0 as isize, Ordering::Release);
        let _ = unsafe { DisableThreadLibraryCalls(module) };
    }
    BOOL(1)
}

#[implement(IClassFactory)]
struct VimekClassFactory;

impl VimekClassFactory {
    fn new() -> Self {
        add_ref();
        Self
    }
}

impl Drop for VimekClassFactory {
    fn drop(&mut self) {
        release_ref();
    }
}

impl IClassFactory_Impl for VimekClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            *ppvobject = std::ptr::null_mut();
        }
        if punkouter.is_some() {
            return Err(E_NOINTERFACE.into());
        }
        let service: ITfTextInputProcessorEx = tsf::VimekTextService::new().into();
        let hr = unsafe { service.query(riid, ppvobject) };
        if hr.is_ok() {
            Ok(())
        } else {
            Err(hr.into())
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            add_ref();
        } else {
            release_ref();
        }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    if DLL_REFS.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    unsafe {
        *ppv = std::ptr::null_mut();
        if *rclsid != CLSID_VIMEK_TIP {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
    }
    let factory: IClassFactory = VimekClassFactory::new().into();
    unsafe { factory.query(riid, ppv) }
}

#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    let raw = DLL_MODULE.load(Ordering::Acquire);
    if raw == 0 {
        return windows::Win32::Foundation::E_FAIL;
    }
    match register::register_server(HMODULE(raw as *mut c_void)) {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    match register::unregister_server() {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}
