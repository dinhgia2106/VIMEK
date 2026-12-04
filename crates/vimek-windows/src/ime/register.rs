//! Registration, user layout activation, status inspection, and Authenticode signature checks
//! for VIMEK's TSF IME DLLs.

use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use vimek_ime_proto::{
    CLSID_VIMEK_TIP_STR, CLSID_VIMEK_TIP_U128, DLL_NAME_X64, DLL_NAME_X86,
    GUID_VIMEK_PROFILE_U128, IME_PROFILE_DESC, INSTALL_LAYOUT_SPEC, LANGID_VIETNAMESE,
};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HLOCAL, HWND, LocalFree, WAIT_OBJECT_0};
use windows::Win32::Security::Authorization::{
    ConvertStringSidToSidW, GetNamedSecurityInfoW, SetEntriesInAclW, SetNamedSecurityInfoW,
    EXPLICIT_ACCESS_W, GRANT_ACCESS, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP,
    TRUSTEE_W,
};
use windows::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows::Win32::Security::{
    ACL, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION, OBJECT_INHERIT_ACE,
    PSECURITY_DESCRIPTOR, PSID,
};
use windows::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_WOW64_32KEY, KEY_WOW64_64KEY, KEY_WRITE,
    REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, HKL};
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX64, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, ITfInputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT, GUID_TFCAT_TIPCAP_SECUREMODE,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT, GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIP_KEYBOARD, TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
    TF_IPPMF_ENABLEPROFILE, TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR,
    TF_URP_ALLPROFILES,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PeekMessageW, MSG, PM_NOREMOVE, SW_HIDE,
};

const CLSID_VIMEK: GUID = GUID::from_u128(CLSID_VIMEK_TIP_U128);
const GUID_PROFILE: GUID = GUID::from_u128(GUID_VIMEK_PROFILE_U128);

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub const EXIT_OK: u32 = 0;
pub const EXIT_GENERIC: u32 = 1;
pub const EXIT_MISSING_DLL: u32 = 2;
pub const EXIT_STAGE_FAILED: u32 = 3;
pub const EXIT_REGISTRY_FAILED: u32 = 4;
pub const EXIT_COM_FAILED: u32 = 5;

static VIMEK_PROFILE_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_PROFILE_REFRESH_MS: AtomicU64 = AtomicU64::new(0);

const CATEGORIES: &[GUID] = &[
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

const ILOT_UNINSTALL: u32 = 0x0000_0001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeStatus {
    MissingDll(Vec<String>),
    NotInstalled,
    PathMismatch {
        registered: String,
        expected: String,
    },
    Outdated,
    Installed {
        wow64_ready: bool,
        active_profile: bool,
        signed: bool,
    },
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn install_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let Ok(pw) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) else {
            return None;
        };
        if pw.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *pw.0.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(pw.0, len));
        CoTaskMemFree(Some(pw.0 as *const _));
        (!s.is_empty()).then(|| PathBuf::from(s))
    }
}

/// Admin-only directory inside `%ProgramFiles%` where registered TSF DLLs are staged so unprivileged
/// processes cannot replace a DLL loaded into elevated processes.
pub fn system_ime_dir() -> Option<PathBuf> {
    let base = known_folder(&FOLDERID_ProgramFilesX64).or_else(|| known_folder(&FOLDERID_ProgramFiles))?;
    Some(base.join("VIMEK").join("IME"))
}

fn is_reparse_point(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
        .unwrap_or(false)
}

fn ensure_safe_dir(dest_dir: &Path) -> Result<(), (u32, String)> {
    let Some(vimek_dir) = dest_dir.parent() else {
        return Err((EXIT_STAGE_FAILED, "Đường dẫn thư mục IME không hợp lệ.".into()));
    };
    if let Some(program_files) = vimek_dir.parent() {
        if !program_files.is_dir() || is_reparse_point(program_files) {
            return Err((EXIT_STAGE_FAILED, "Thư mục Program Files không hợp lệ.".into()));
        }
    }
    for dir in [vimek_dir, dest_dir] {
        match std::fs::symlink_metadata(dir) {
            Ok(meta) => {
                if !meta.is_dir() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                    return Err((
                        EXIT_STAGE_FAILED,
                        format!("Thư mục đích không an toàn: {}", dir.display()),
                    ));
                }
            }
            Err(_) => {
                std::fs::create_dir(dir).map_err(|e| {
                    (EXIT_STAGE_FAILED, format!("Không tạo được thư mục {}: {e}", dir.display()))
                })?;
                if is_reparse_point(dir) {
                    return Err((
                        EXIT_STAGE_FAILED,
                        format!("Thư mục đích không an toàn: {}", dir.display()),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn files_equal(a: &Path, b: &Path) -> bool {
    let Ok(ma) = std::fs::metadata(a) else {
        return false;
    };
    let Ok(mb) = std::fs::metadata(b) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    let Ok(mut fa) = std::fs::File::open(a) else {
        return false;
    };
    let Ok(mut fb) = std::fs::File::open(b) else {
        return false;
    };
    let mut ba = [0u8; 8192];
    let mut bb = [0u8; 8192];
    loop {
        let Ok(na) = fa.read(&mut ba) else {
            return false;
        };
        let Ok(nb) = fb.read(&mut bb) else {
            return false;
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

fn expected_dlls(dir: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    if cfg!(target_pointer_width = "64") {
        let x64 = dir.join(DLL_NAME_X64);
        let x86 = dir.join(DLL_NAME_X86);
        (x64.is_file().then_some(x64), x86.is_file().then_some(x86))
    } else {
        let x86 = dir.join(DLL_NAME_X86);
        (None, x86.is_file().then_some(x86))
    }
}

fn native_dll(dir: &Path) -> Option<PathBuf> {
    let name = if cfg!(target_pointer_width = "64") {
        DLL_NAME_X64
    } else {
        DLL_NAME_X86
    };
    let path = dir.join(name);
    path.is_file().then_some(path)
}

fn read_inproc_path(wow_flag: REG_SAM_FLAGS) -> Option<String> {
    let subkey = format!("Software\\Classes\\CLSID\\{CLSID_VIMEK_TIP_STR}\\InprocServer32");
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(&subkey).as_ptr()),
            None,
            KEY_QUERY_VALUE | wow_flag,
            &mut key,
        )
        .is_err()
        {
            return None;
        }
        let mut typ = REG_VALUE_TYPE::default();
        let mut buf = [0u16; 1024];
        let mut bytes = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            key,
            PCWSTR::null(),
            None,
            Some(&mut typ),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut bytes),
        )
        .is_ok();
        let _ = RegCloseKey(key);
        if !ok || typ != REG_SZ || bytes < 2 {
            return None;
        }
        let units = (bytes as usize / 2).min(buf.len());
        let text = String::from_utf16_lossy(&buf[..units]);
        Some(text.trim_end_matches('\0').to_string())
    }
}

fn paths_equal(a: &str, b: &Path) -> bool {
    let na = Path::new(a);
    match (std::fs::canonicalize(na), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a.eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

pub fn status() -> ImeStatus {
    let Some(dir) = install_dir() else {
        return ImeStatus::MissingDll(vec![if cfg!(target_pointer_width = "64") {
            DLL_NAME_X64.into()
        } else {
            DLL_NAME_X86.into()
        }]);
    };
    let Some(local_native) = native_dll(&dir) else {
        let name = if cfg!(target_pointer_width = "64") {
            DLL_NAME_X64
        } else {
            DLL_NAME_X86
        };
        return ImeStatus::MissingDll(vec![name.into()]);
    };
    let Some(stage_dir) = system_ime_dir() else {
        return ImeStatus::NotInstalled;
    };
    let expected_native = stage_dir.join(if cfg!(target_pointer_width = "64") {
        DLL_NAME_X64
    } else {
        DLL_NAME_X86
    });

    let native_flag = if cfg!(target_pointer_width = "64") {
        KEY_WOW64_64KEY
    } else {
        KEY_WOW64_32KEY
    };
    let Some(reg_native) = read_inproc_path(native_flag) else {
        return ImeStatus::NotInstalled;
    };
    if !paths_equal(&reg_native, &expected_native) {
        return ImeStatus::PathMismatch {
            registered: reg_native,
            expected: expected_native.to_string_lossy().into_owned(),
        };
    }
    if !expected_native.is_file() || !files_equal(&local_native, &expected_native) {
        return ImeStatus::Outdated;
    }

    let wow64_ready = if cfg!(target_pointer_width = "64") {
        let local_x86 = dir.join(DLL_NAME_X86);
        let expected_x86 = stage_dir.join(DLL_NAME_X86);
        let reg_x86 = read_inproc_path(KEY_WOW64_32KEY);
        if let Some(p) = &reg_x86 {
            if paths_equal(p, &expected_x86) && local_x86.is_file() && !files_equal(&local_x86, &expected_x86) {
                return ImeStatus::Outdated;
            }
        }
        expected_x86.is_file() && reg_x86.is_some_and(|p| paths_equal(&p, &expected_x86))
    } else {
        true
    };

    let active_profile = refresh_profile_active_now();
    let signed = is_authenticode_signed(&expected_native);
    ImeStatus::Installed {
        wow64_ready,
        active_profile,
        signed,
    }
}

pub fn is_authenticode_signed(path: &Path) -> bool {
    let path_w = wide(&path.to_string_lossy());
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path_w.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut file_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe { WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        let _ = WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _);
    }
    status == 0
}

fn current_profile_is_vimek() -> bool {
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let active = (|| -> Option<bool> {
            let mgr: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut profile = TF_INPUTPROCESSORPROFILE::default();
            mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile).ok()?;
            Some(
                profile.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
                    && profile.clsid == CLSID_VIMEK
                    && profile.guidProfile == GUID_PROFILE,
            )
        })()
        .unwrap_or(false);
        if com_hr.is_ok() {
            CoUninitialize();
        }
        active
    }
}

/// Synchronously updates the cached VIMEK active-profile state (for UI / registration paths,
/// never call from the low-level keyboard hook).
pub fn refresh_profile_active_now() -> bool {
    let active = current_profile_is_vimek();
    VIMEK_PROFILE_ACTIVE.store(active, Ordering::Release);
    active
}

/// Triggers an asynchronous TSF profile check on a dedicated worker thread so the low-level hook
/// never invokes COM synchronously.
pub fn schedule_profile_refresh() {
    static WORKER: OnceLock<(Mutex<bool>, Condvar)> = OnceLock::new();
    static STARTED: std::sync::Once = std::sync::Once::new();
    let pair = WORKER.get_or_init(|| (Mutex::new(false), Condvar::new()));
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("vimek-ime-profile".into())
            .spawn(move || loop {
                {
                    let mut pending = pair.0.lock().unwrap_or_else(|e| e.into_inner());
                    while !*pending {
                        pending = pair.1.wait(pending).unwrap_or_else(|e| e.into_inner());
                    }
                    *pending = false;
                }
                let active = current_profile_is_vimek();
                VIMEK_PROFILE_ACTIVE.store(active, Ordering::Release);
            });
    });
    let mut pending = pair.0.lock().unwrap_or_else(|e| e.into_inner());
    *pending = true;
    pair.1.notify_one();
}

/// Checks whether the foreground window uses VIMEK's Vietnamese TSF profile without calling COM
/// on the hook thread.
#[cfg_attr(test, allow(dead_code))]
pub fn foreground_profile_is_vimek() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        let thread = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(thread).0 as usize;
        if (hkl & 0xFFFF) != usize::from(LANGID_VIETNAMESE) {
            return false;
        }
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let last = LAST_PROFILE_REFRESH_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(last) >= 250
        && LAST_PROFILE_REFRESH_MS
            .compare_exchange(last, now_ms, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        schedule_profile_refresh();
    }
    VIMEK_PROFILE_ACTIVE.load(Ordering::Acquire)
}

fn set_reg_sz(key: HKEY, name: Option<&str>, value: &str) -> Result<(), String> {
    let data = wide(value);
    let name_w = name.map(wide);
    let pname = name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    unsafe { RegSetValueExW(key, pname, None, REG_SZ, Some(bytes)) }
        .ok()
        .map_err(|e| format!("RegSetValueExW: {e}"))
}

fn write_clsid_view(dll_path: &Path, wow_flag: REG_SAM_FLAGS) -> Result<(), String> {
    let clsid_subkey = format!("Software\\Classes\\CLSID\\{CLSID_VIMEK_TIP_STR}");
    let inproc_subkey = format!("{clsid_subkey}\\InprocServer32");
    let dll_str = dll_path.to_string_lossy();
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(&clsid_subkey).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE | wow_flag,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|e| format!("Không tạo được khoá COM CLSID: {e}"))?;
        let r0 = set_reg_sz(key, None, IME_PROFILE_DESC);
        let _ = RegCloseKey(key);
        r0?;

        let mut inproc = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(&inproc_subkey).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE | wow_flag,
            None,
            &mut inproc,
            None,
        )
        .ok()
        .map_err(|e| format!("Không tạo được InprocServer32: {e}"))?;
        let r1 = set_reg_sz(inproc, None, &dll_str);
        let r2 = set_reg_sz(inproc, Some("ThreadingModel"), "Apartment");
        let _ = RegCloseKey(inproc);
        r1?;
        r2?;
    }
    Ok(())
}

fn delete_clsid_view(wow_flag: REG_SAM_FLAGS) {
    let clsid_subkey = format!("Software\\Classes\\CLSID\\{CLSID_VIMEK_TIP_STR}");
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!("Software\\Classes\\CLSID"),
            None,
            KEY_WRITE | wow_flag,
            &mut root,
        )
        .is_ok()
        {
            let _ = RegDeleteTreeW(root, PCWSTR(wide(CLSID_VIMEK_TIP_STR).as_ptr()));
            let _ = RegCloseKey(root);
        } else {
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(wide(&clsid_subkey).as_ptr()));
        }
    }
}

/// Best-effort grant of Read+Execute permissions for `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) and
/// `ALL RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2`), extending the existing DACL so existing
/// admin/SYSTEM and inherited ACEs are preserved.
fn grant_appcontainer_rx(path: &Path, inherit: bool) {
    let path_w = wide(&path.to_string_lossy());
    unsafe {
        let mut sids: Vec<PSID> = Vec::new();
        for sid_str in ["S-1-15-2-1", "S-1-15-2-2"] {
            let mut sid = PSID::default();
            if ConvertStringSidToSidW(PCWSTR(wide(sid_str).as_ptr()), &mut sid).is_ok() && !sid.is_invalid() {
                sids.push(sid);
            }
        }
        if sids.is_empty() {
            return;
        }
        let mut existing_dacl: *mut ACL = std::ptr::null_mut();
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let got = GetNamedSecurityInfoW(
            PCWSTR(path_w.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut existing_dacl),
            None,
            &mut sd,
        );
        if got.0 == 0 {
            let inheritance = if inherit {
                OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
            } else {
                Default::default()
            };
            let eas: Vec<EXPLICIT_ACCESS_W> = sids
                .iter()
                .map(|&sid| EXPLICIT_ACCESS_W {
                    grfAccessPermissions: (FILE_GENERIC_READ | FILE_GENERIC_EXECUTE).0,
                    grfAccessMode: GRANT_ACCESS,
                    grfInheritance: inheritance,
                    Trustee: TRUSTEE_W {
                        pMultipleTrustee: std::ptr::null_mut(),
                        MultipleTrusteeOperation:
                            windows::Win32::Security::Authorization::NO_MULTIPLE_TRUSTEE,
                        TrusteeForm: TRUSTEE_IS_SID,
                        TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                        ptstrName: PWSTR(sid.0 as *mut u16),
                    },
                })
                .collect();
            let mut new_acl: *mut ACL = std::ptr::null_mut();
            let old_acl = (!existing_dacl.is_null()).then_some(existing_dacl as *const ACL);
            let err = SetEntriesInAclW(Some(&eas), old_acl, &mut new_acl);
            if err.0 == 0 && !new_acl.is_null() {
                let _ = SetNamedSecurityInfoW(
                    PCWSTR(path_w.as_ptr()),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(new_acl),
                    None,
                );
                let _ = LocalFree(Some(HLOCAL(new_acl as *mut _)));
            }
        }
        if !sd.0.is_null() {
            let _ = LocalFree(Some(HLOCAL(sd.0)));
        }
        for sid in sids {
            let _ = LocalFree(Some(HLOCAL(sid.0)));
        }
    }
}

fn cleanup_old_staged_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.contains(".vimek-old") || name.ends_with(".vimek-tmp") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn move_aside_locked(dest: &Path, name: &str) -> Result<(), (u32, String)> {
    for n in 1..=64u32 {
        let backup = dest.with_file_name(format!("{name}.vimek-old-{n}"));
        if backup.exists() {
            continue;
        }
        match std::fs::rename(dest, &backup) {
            Ok(()) => return Ok(()),
            Err(e) if n == 64 => {
                return Err((
                    EXIT_STAGE_FAILED,
                    format!("Không thể thay thế tệp đang bị khoá {}: {e}", dest.display()),
                ));
            }
            Err(_) => continue,
        }
    }
    Err((EXIT_STAGE_FAILED, format!("Không thể thay thế {}", dest.display())))
}

fn stage_dll(src: &Path, dest_dir: &Path) -> Result<PathBuf, (u32, String)> {
    let Some(name_os) = src.file_name() else {
        return Err((EXIT_STAGE_FAILED, "Tên tệp DLL không hợp lệ.".into()));
    };
    let name = name_os.to_string_lossy();
    let dest = dest_dir.join(name_os);
    cleanup_old_staged_files(dest_dir);

    let tmp = dest_dir.join(format!("{name}.vimek-tmp"));
    let _ = std::fs::remove_file(&tmp);
    std::fs::copy(src, &tmp).map_err(|e| {
        (EXIT_STAGE_FAILED, format!("Không sao chép được {} vào {}: {e}", src.display(), dest_dir.display()))
    })?;
    grant_appcontainer_rx(&tmp, false);

    if std::fs::rename(&tmp, &dest).is_err() {
        if dest.exists() {
            if let Err(err) = move_aside_locked(&dest, &name) {
                let _ = std::fs::remove_file(&tmp);
                return Err(err);
            }
        }
        if let Err(e) = std::fs::rename(&tmp, &dest) {
            let _ = std::fs::remove_file(&tmp);
            return Err((EXIT_STAGE_FAILED, format!("Không cài được {}: {e}", dest.display())));
        }
    }
    grant_appcontainer_rx(&dest, false);
    Ok(dest)
}

/// Registers VIMEK's COM CLSIDs (x64 + WOW64 x86), TSF profile, and capability categories in HKLM,
/// staging DLLs into `%ProgramFiles%\VIMEK\IME` so non-admin processes cannot hijack elevated targets.
pub fn register_system_with_code() -> Result<(), (u32, String)> {
    let dir = install_dir()
        .ok_or_else(|| (EXIT_MISSING_DLL, "Không xác định được thư mục cài đặt VIMEK.".to_string()))?;
    let (local_x64, local_x86) = expected_dlls(&dir);
    if cfg!(target_pointer_width = "64") && local_x64.is_none() {
        return Err((EXIT_MISSING_DLL, format!("Thiếu tệp {DLL_NAME_X64} cạnh VIMEK.")));
    }
    if cfg!(target_pointer_width = "32") && local_x86.is_none() {
        return Err((EXIT_MISSING_DLL, format!("Thiếu tệp {DLL_NAME_X86} cạnh VIMEK.")));
    }

    let stage_dir = system_ime_dir()
        .ok_or_else(|| (EXIT_STAGE_FAILED, "Không xác định được thư mục Program Files.".to_string()))?;
    ensure_safe_dir(&stage_dir)?;
    grant_appcontainer_rx(&stage_dir, true);

    let staged_x64 = match &local_x64 {
        Some(p) => Some(stage_dll(p, &stage_dir)?),
        None => None,
    };
    let staged_x86 = match &local_x86 {
        Some(p) => Some(stage_dll(p, &stage_dir)?),
        None => None,
    };

    if let Some(p) = &staged_x64 {
        write_clsid_view(p, KEY_WOW64_64KEY).map_err(|e| (EXIT_REGISTRY_FAILED, e))?;
    }
    if let Some(p) = &staged_x86 {
        write_clsid_view(p, KEY_WOW64_32KEY).map_err(|e| (EXIT_REGISTRY_FAILED, e))?;
    }

    let icon_path = staged_x64
        .as_ref()
        .or(staged_x86.as_ref())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Result<(), (u32, String)> {
            let mgr: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| (EXIT_COM_FAILED, format!("CoCreateInstance(ITfInputProcessorProfileMgr): {e}")))?;
            let desc: Vec<u16> = IME_PROFILE_DESC.encode_utf16().collect();
            let icon: Vec<u16> = icon_path.encode_utf16().collect();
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
            )
            .map_err(|e| (EXIT_COM_FAILED, format!("RegisterProfile: {e}")))?;

            let cat: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| (EXIT_COM_FAILED, format!("CoCreateInstance(ITfCategoryMgr): {e}")))?;
            for guid in CATEGORIES {
                cat.RegisterCategory(&CLSID_VIMEK, guid, &CLSID_VIMEK)
                    .map_err(|e| (EXIT_COM_FAILED, format!("RegisterCategory: {e}")))?;
            }
            let _ = cat.UnregisterCategory(&CLSID_VIMEK, &GUID_TFCAT_TIPCAP_SECUREMODE, &CLSID_VIMEK);
            Ok(())
        })();
        if com_hr.is_ok() {
            CoUninitialize();
        }
        result
    }
}

/// Removes VIMEK's TSF profile, categories, and COM CLSID keys from HKLM and deletes staged DLLs.
pub fn unregister_system_with_code() -> Result<(), (u32, String)> {
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(cat) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) {
            for guid in CATEGORIES {
                let _ = cat.UnregisterCategory(&CLSID_VIMEK, guid, &CLSID_VIMEK);
            }
            let _ = cat.UnregisterCategory(&CLSID_VIMEK, &GUID_TFCAT_TIPCAP_SECUREMODE, &CLSID_VIMEK);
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
    }
    delete_clsid_view(KEY_WOW64_64KEY);
    delete_clsid_view(KEY_WOW64_32KEY);
    if let Some(stage_dir) = system_ime_dir() {
        cleanup_old_staged_files(&stage_dir);
        let _ = std::fs::remove_file(stage_dir.join(DLL_NAME_X64));
        let _ = std::fs::remove_file(stage_dir.join(DLL_NAME_X86));
        let _ = std::fs::remove_dir(&stage_dir);
        if let Some(vimek_dir) = stage_dir.parent() {
            let _ = std::fs::remove_dir(vimek_dir);
        }
    }
    Ok(())
}

/// Registers VIMEK's TSF IME system-wide. Must be run elevated.
pub fn register_system() -> Result<(), String> {
    register_system_with_code().map_err(|(_, msg)| msg)
}

/// Removes VIMEK's TSF IME system registration. Must be run elevated.
pub fn unregister_system() -> Result<(), String> {
    unregister_system_with_code().map_err(|(_, msg)| msg)
}

fn call_install_layout_or_tip(flags: u32) -> bool {
    type InstallLayoutOrTipFn = unsafe extern "system" fn(PCWSTR, u32) -> windows::core::BOOL;
    unsafe {
        let Ok(module) = LoadLibraryW(windows::core::w!("input.dll")) else {
            return false;
        };
        let proc = GetProcAddress(module, windows::core::s!("InstallLayoutOrTip"));
        let ok = match proc {
            Some(f) => {
                let func: InstallLayoutOrTipFn = std::mem::transmute(f);
                func(PCWSTR(wide(INSTALL_LAYOUT_SPEC).as_ptr()), flags).as_bool()
            }
            None => false,
        };
        let _ = FreeLibrary(module);
        ok
    }
}

pub fn enable_for_current_user() -> Result<(), String> {
    let ok = call_install_layout_or_tip(0);
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = profiles.EnableLanguageProfile(&CLSID_VIMEK, LANGID_VIETNAMESE, &GUID_PROFILE, true);
        }
        if com_hr.is_ok() {
            CoUninitialize();
        }
    }
    if ok {
        Ok(())
    } else {
        Err("Không thêm được bộ gõ VIMEK vào danh sách bàn phím của Windows.".into())
    }
}

pub fn disable_for_current_user() {
    let _ = call_install_layout_or_tip(ILOT_UNINSTALL);
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = profiles.EnableLanguageProfile(&CLSID_VIMEK, LANGID_VIETNAMESE, &GUID_PROFILE, false);
        }
        if com_hr.is_ok() {
            CoUninitialize();
        }
    }
    VIMEK_PROFILE_ACTIVE.store(false, Ordering::Release);
}

fn activation_flag_candidates() -> [u32; 4] {
    [
        TF_IPPMF_FORSESSION,
        TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE,
        TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
        TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
    ]
}

pub fn activate_vimek_profile() -> Result<(), String> {
    let _ = enable_for_current_user();
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Result<(), String> {
            let mgr: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("ITfInputProcessorProfileMgr: {e}"))?;
            let mut last_err = None;
            for flags in activation_flag_candidates() {
                match mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_VIETNAMESE,
                    &CLSID_VIMEK,
                    &GUID_PROFILE,
                    HKL::default(),
                    flags,
                ) {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => last_err = Some(e),
                }
            }
            match last_err {
                None => Ok(()),
                Some(e) => Err(format!(
                    "Không chuyển được sang VIMEK IME ({e}). Bạn có thể bấm Win + Space để chọn VIMEK."
                )),
            }
        })();
        if com_hr.is_ok() {
            CoUninitialize();
        }
        if result.is_ok() {
            let _ = refresh_profile_active_now();
        }
        result
    }
}

fn error_for_exit_code(code: u32) -> String {
    match code {
        EXIT_MISSING_DLL => "Thiếu tệp DLL IME cạnh VIMEK.".into(),
        EXIT_STAGE_FAILED => {
            "Không sao chép được DLL IME vào Program Files (tệp có thể đang bị khoá bởi ứng dụng khác).".into()
        }
        EXIT_REGISTRY_FAILED => "Không ghi được khoá COM/TSF vào Registry HKLM.".into(),
        EXIT_COM_FAILED => "Không đăng ký được hồ sơ TSF với Windows.".into(),
        _ => format!("Đăng ký IME thất bại (mã {code})."),
    }
}

fn run_elevated_helper(flag: &str) -> Result<(), String> {
    if crate::system::is_elevated() {
        return if flag == "--register-ime-system" {
            register_system()
        } else {
            unregister_system()
        };
    }

    let exe_w = wide(&crate::system::exe_path());
    let args_w = wide(flag);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: windows::core::w!("runas"),
        lpFile: PCWSTR(exe_w.as_ptr()),
        lpParameters: PCWSTR(args_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let ok = unsafe { ShellExecuteExW(&mut info) }.is_ok();
    let proc_handle = info.hProcess;
    if !ok {
        return Err("Đã huỷ xác nhận quyền quản trị (UAC).".into());
    }
    let mut exit_code = EXIT_GENERIC;
    if !proc_handle.is_invalid() {
        unsafe {
            if WaitForSingleObject(proc_handle, INFINITE) == WAIT_OBJECT_0 {
                let _ = GetExitCodeProcess(proc_handle, &mut exit_code);
            }
            let _ = CloseHandle(proc_handle);
        }
    }
    if exit_code == EXIT_OK {
        Ok(())
    } else {
        Err(error_for_exit_code(exit_code))
    }
}

pub fn install_interactive() -> Result<(), String> {
    run_elevated_helper("--register-ime-system")?;
    enable_for_current_user()?;
    let _ = activate_vimek_profile();
    Ok(())
}

pub fn uninstall_interactive() -> Result<(), String> {
    disable_for_current_user();
    run_elevated_helper("--unregister-ime-system")
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::TextServices::TF_PROFILETYPE_KEYBOARDLAYOUT;

    #[test]
    fn activation_flags_always_include_session_scope() {
        let candidates = activation_flag_candidates();
        assert!(!candidates.is_empty());
        for flags in candidates {
            assert_ne!(flags, 0);
            assert_ne!(
                flags & TF_IPPMF_FORSESSION,
                0,
                "ActivateProfile must target the desktop session rather than process-local state"
            );
        }
    }

    #[test]
    #[ignore = "mutates live Windows TSF active input profile; restores on drop"]
    fn live_activate_and_restore_profile() {
        struct RestoreProfile(Option<TF_INPUTPROCESSORPROFILE>);
        impl Drop for RestoreProfile {
            fn drop(&mut self) {
                let Some(prev) = self.0 else { return };
                unsafe {
                    let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    if let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                        &CLSID_TF_InputProcessorProfiles,
                        None,
                        CLSCTX_INPROC_SERVER,
                    ) {
                        let (clsid, guid, hkl) = if prev.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                            (GUID::zeroed(), GUID::zeroed(), prev.hkl)
                        } else {
                            (prev.clsid, prev.guidProfile, HKL::default())
                        };
                        let _ = mgr.ActivateProfile(
                            prev.dwProfileType,
                            prev.langid,
                            &clsid,
                            &guid,
                            hkl,
                            TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
                        );
                    }
                    if com_hr.is_ok() {
                        CoUninitialize();
                    }
                }
                let _ = refresh_profile_active_now();
            }
        }

        let prev = unsafe {
            let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let prof = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()
            .and_then(|mgr| {
                let mut p = TF_INPUTPROCESSORPROFILE::default();
                mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p).ok().map(|()| p)
            });
            if com_hr.is_ok() {
                CoUninitialize();
            }
            prof
        };
        let _restore = RestoreProfile(prev);

        activate_vimek_profile().expect("activate_vimek_profile should succeed on live desktop");
        assert!(current_profile_is_vimek(), "VIMEK profile should be active right after activation");
    }
}
