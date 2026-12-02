//! Light or dark, as the person chose for apps in Windows settings.

use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

fn personalize(name: windows::core::PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    Some(value)
}

fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
            .is_ok()
            && hc.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
    }
}

/// The taskbar (and its notification area) uses the dark theme.
pub fn taskbar_is_dark() -> bool {
    if let Some(forced) = std::env::var_os("VIMEK_THEME") {
        return forced == "dark";
    }
    !high_contrast() && personalize(w!("SystemUsesLightTheme")) != Some(1)
}

/// Apps use the dark theme.
pub fn is_dark() -> bool {
    if let Some(forced) = std::env::var_os("VIMEK_THEME") {
        return forced == "dark";
    }
    !high_contrast() && personalize(w!("AppsUseLightTheme")) == Some(0)
}

/// Lets this process's context menus follow the dark theme (uxtheme ordinals 135 and 136, used by
/// Windows' own apps; absent on old systems, where nothing happens).
pub fn allow_dark_menus() {
    unsafe {
        let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        if let Some(set_mode) = GetProcAddress(uxtheme, windows::core::PCSTR(135 as *const u8)) {
            let set_mode: extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            set_mode(1); // AllowDark
        }
        if let Some(flush) = GetProcAddress(uxtheme, windows::core::PCSTR(136 as *const u8)) {
            let flush: extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
        let _ = s!("");
    }
}
