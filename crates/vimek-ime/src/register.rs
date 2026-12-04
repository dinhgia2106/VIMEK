//! COM and TSF registration helpers for `DllRegisterServer` / `DllUnregisterServer`.

use vimek_ime_proto::{
    CLSID_VIMEK_TIP_STR, CLSID_VIMEK_TIP_U128, GUID_VIMEK_PROFILE_U128, IME_PROFILE_DESC,
    LANGID_VIETNAMESE,
};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, GUID_TFCAT_TIP_KEYBOARD, TF_URP_ALLPROFILES,
};

const CLSID_VIMEK: GUID = GUID::from_u128(CLSID_VIMEK_TIP_U128);
const GUID_PROFILE: GUID = GUID::from_u128(GUID_VIMEK_PROFILE_U128);

const CATEGORIES: &[GUID] = &[
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn module_path(module: HMODULE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(module), &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

fn set_reg_sz(key: HKEY, name: Option<&str>, value: &str) -> Result<(), windows::core::Error> {
    let data = wide(value);
    let name_w = name.map(wide);
    let pname = name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    unsafe { RegSetValueExW(key, pname, None, REG_SZ, Some(bytes)) }.ok()
}

pub fn register_server(module: HMODULE) -> windows::core::Result<()> {
    let dll_path = module_path(module).ok_or_else(windows::core::Error::from_thread)?;
    let clsid_subkey = format!("Software\\Classes\\CLSID\\{CLSID_VIMEK_TIP_STR}");
    let inproc_subkey = format!("{clsid_subkey}\\InprocServer32");
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(&clsid_subkey).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let res = set_reg_sz(key, None, IME_PROFILE_DESC);
        let _ = RegCloseKey(key);
        res?;

        let mut inproc = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(&inproc_subkey).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut inproc,
            None,
        )
        .ok()?;
        let r1 = set_reg_sz(inproc, None, &dll_path);
        let r2 = set_reg_sz(inproc, Some("ThreadingModel"), "Apartment");
        let _ = RegCloseKey(inproc);
        r1?;
        r2?;

        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> windows::core::Result<()> {
            let mgr: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
            let desc: Vec<u16> = IME_PROFILE_DESC.encode_utf16().collect();
            let icon: Vec<u16> = dll_path.encode_utf16().collect();
            mgr.RegisterProfile(
                &CLSID_VIMEK,
                LANGID_VIETNAMESE,
                &GUID_PROFILE,
                &desc,
                &icon,
                0,
                HKL::default(),
                0,
                true,
                0,
            )?;
            let cat: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
            for guid in CATEGORIES {
                cat.RegisterCategory(&CLSID_VIMEK, guid, &CLSID_VIMEK)?;
            }
            Ok(())
        })();
        if com_hr.is_ok() {
            CoUninitialize();
        }
        result
    }
}

pub fn unregister_server() -> windows::core::Result<()> {
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(cat) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) {
            for guid in CATEGORIES {
                let _ = cat.UnregisterCategory(&CLSID_VIMEK, guid, &CLSID_VIMEK);
            }
            let _ = cat.UnregisterCategory(
                &CLSID_VIMEK,
                &windows::Win32::UI::TextServices::GUID_TFCAT_TIPCAP_SECUREMODE,
                &CLSID_VIMEK,
            );
        }
        if let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = mgr.UnregisterProfile(&CLSID_VIMEK, LANGID_VIETNAMESE, &GUID_PROFILE, TF_URP_ALLPROFILES);
        }
        if com_hr.is_ok() {
            CoUninitialize();
        }
        let clsid_subkey = format!("Software\\Classes\\CLSID\\{CLSID_VIMEK_TIP_STR}");
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(wide(&clsid_subkey).as_ptr()));
    }
    Ok(())
}

