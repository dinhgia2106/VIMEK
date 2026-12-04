//! Installation, activation, status detection, and removal of the optional macOS
//! InputMethodKit bundle (`VIMEK-IME.app`) in `~/Library/Input Methods/`.

use crate::system;
use std::path::Path;
use vimek_ime_proto::MACOS_IME_INPUT_SOURCE_ID;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeStatus {
    MissingBundle,
    NotInstalled,
    Outdated,
    Installed {
        enabled_in_tis: bool,
        active_profile: bool,
        signed: bool,
    },
}

fn bundle_version(app_bundle: &Path) -> Option<String> {
    let plist = std::fs::read_to_string(app_bundle.join("Contents").join("Info.plist")).ok()?;
    system::parse_plist_string(&plist, "CFBundleVersion")
        .or_else(|| system::parse_plist_string(&plist, "CFBundleShortVersionString"))
}

fn bundle_executable(app_bundle: &Path) -> std::path::PathBuf {
    app_bundle.join("Contents").join("MacOS").join("VIMEK-IME")
}

/// Checks whether the installed bundle is signed with a non-ad-hoc Apple Developer ID.
/// Cached by bundle path and binary/plist modification times so periodic UI refreshes do not
/// spawn `/usr/bin/codesign` every few seconds.
fn is_developer_signed(app_bundle: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::sync::{Mutex, OnceLock};
        use std::time::SystemTime;

        type CacheKey = (std::path::PathBuf, Option<SystemTime>, Option<SystemTime>);
        static CACHE: OnceLock<Mutex<Option<(CacheKey, bool)>>> = OnceLock::new();

        let plist_mtime = std::fs::metadata(app_bundle.join("Contents").join("Info.plist"))
            .and_then(|m| m.modified())
            .ok();
        let bin_mtime = std::fs::metadata(bundle_executable(app_bundle))
            .and_then(|m| m.modified())
            .ok();
        let key = (app_bundle.to_path_buf(), plist_mtime, bin_mtime);

        let mutex = CACHE.get_or_init(|| Mutex::new(None));
        if let Ok(guard) = mutex.lock() {
            if let Some((cached_key, cached_val)) = guard.as_ref() {
                if *cached_key == key {
                    return *cached_val;
                }
            }
        }

        let signed = std::process::Command::new("/usr/bin/codesign")
            .args(["-dv", "--verbose=2"])
            .arg(app_bundle)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .is_some_and(|o| {
                String::from_utf8_lossy(&o.stderr).contains("Authority=Developer ID Application")
            });

        if let Ok(mut guard) = mutex.lock() {
            *guard = Some((key, signed));
        }
        signed
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_bundle;
        false
    }
}

/// Inspects bundled vs installed `VIMEK-IME.app` and Carbon TIS registration state.
pub fn status() -> ImeStatus {
    let Some(bundled) = system::bundled_ime_app_path() else {
        return ImeStatus::MissingBundle;
    };
    let installed = system::installed_ime_app_path();
    if !bundle_executable(&installed).is_file() {
        return ImeStatus::NotInstalled;
    }
    let bundled_ver = bundle_version(&bundled);
    let installed_ver = bundle_version(&installed);
    if bundled_ver.is_some() && bundled_ver != installed_ver {
        return ImeStatus::Outdated;
    }
    let tis = crate::ffi::tis_status(MACOS_IME_INPUT_SOURCE_ID);
    ImeStatus::Installed {
        enabled_in_tis: tis.enabled,
        active_profile: tis.selected,
        signed: is_developer_signed(&installed),
    }
}

/// Recursively copies a directory tree (preserving executable permissions on Unix).
#[cfg(not(target_os = "macos"))]
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &dst_path)?;
            #[cfg(unix)]
            {
                let perms = entry.metadata()?.permissions();
                let _ = std::fs::set_permissions(&dst_path, perms);
            }
        }
    }
    Ok(())
}

/// Installs or updates `~/Library/Input Methods/VIMEK-IME.app` from a `VIMEK.app` bundle root.
pub fn install_from_bundle(vimek_app_root: &Path) -> Result<(), String> {
    let helpers = vimek_app_root
        .join("Contents")
        .join("Helpers")
        .join("VIMEK-IME.app");
    if bundle_executable(&helpers).is_file() {
        return install_from_source(&helpers);
    }
    let legacy_resources = vimek_app_root
        .join("Contents")
        .join("Resources")
        .join("VIMEK-IME.app");
    install_from_source(&legacy_resources)
}

/// Installs or updates `~/Library/Input Methods/VIMEK-IME.app` from `source_ime_app`.
pub fn install_from_source(source_ime_app: &Path) -> Result<(), String> {
    if !bundle_executable(source_ime_app).is_file() {
        return Err("Thiếu gói VIMEK-IME.app đi kèm VIMEK.".into());
    }
    let dest = system::installed_ime_app_path();
    let parent = dest
        .parent()
        .ok_or_else(|| "Không xác định được thư mục ~/Library/Input Methods.".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục Input Methods: {e}"))?;

    // Terminate any running old VIMEK-IME server so macOS loads the updated binary.
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/killall")
            .arg("VIMEK-IME")
            .status();
    }

    let staging = parent.join(format!(".VIMEK-IME.app.tmp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    #[cfg(target_os = "macos")]
    {
        let ok = std::process::Command::new("/usr/bin/ditto")
            .arg(source_ime_app)
            .arg(&staging)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            let _ = std::fs::remove_dir_all(&staging);
            return Err("Không chép được VIMEK-IME.app vào ~/Library/Input Methods.".into());
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        copy_dir_recursive(source_ime_app, &staging)
            .map_err(|e| format!("Không chép được VIMEK-IME.app: {e}"))?;
    }

    let backup = parent.join(format!(".VIMEK-IME.app.old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&backup);
    let had_old = dest.exists();
    if had_old {
        std::fs::rename(&dest, &backup)
            .map_err(|e| format!("Không thay thế được bản VIMEK-IME.app cũ: {e}"))?;
    }
    if let Err(e) = std::fs::rename(&staging, &dest) {
        if had_old {
            let _ = std::fs::rename(&backup, &dest);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("Không cài đặt được VIMEK-IME.app: {e}"));
    }
    if had_old {
        let _ = std::fs::remove_dir_all(&backup);
    }

    let dest_str = dest.to_string_lossy();
    let _ = crate::ffi::tis_register(&dest_str);
    let _ = crate::ffi::tis_set_enabled(MACOS_IME_INPUT_SOURCE_ID, true);
    Ok(())
}

pub fn install_interactive() -> Result<(), String> {
    let source = system::bundled_ime_app_path()
        .ok_or_else(|| "Thiếu gói VIMEK-IME.app trong ứng dụng VIMEK.".to_string())?;
    install_from_source(&source)
}

pub fn activate_vimek_profile() -> Result<(), String> {
    let dest = system::installed_ime_app_path();
    let _ = crate::ffi::tis_register(&dest.to_string_lossy());
    let _ = crate::ffi::tis_set_enabled(MACOS_IME_INPUT_SOURCE_ID, true);
    if crate::ffi::tis_select(MACOS_IME_INPUT_SOURCE_ID) {
        Ok(())
    } else {
        Err(
            "Không thể tự chuyển nguồn gõ: hãy vào Cài đặt hệ thống > Bàn phím > Nguồn nhập liệu và thêm VIMEK (có thể cần đăng xuất rồi đăng nhập lại lần đầu)."
                .into(),
        )
    }
}

pub fn uninstall_interactive() -> Result<(), String> {
    let _ = crate::ffi::tis_set_enabled(MACOS_IME_INPUT_SOURCE_ID, false);
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/killall")
            .arg("VIMEK-IME")
            .status();
    }
    let dest = system::installed_ime_app_path();
    if dest.exists() {
        std::fs::remove_dir_all(&dest)
            .map_err(|e| format!("Không xoá được VIMEK-IME.app: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_and_uninstall_round_trip_in_temp_dir() {
        let root = std::env::temp_dir().join(format!("vimek-imk-inst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("src").join("VIMEK-IME.app");
        let dst_dir = root.join("install");
        std::fs::create_dir_all(src.join("Contents").join("MacOS")).unwrap();
        std::fs::write(src.join("Contents").join("MacOS").join("VIMEK-IME"), b"bin").unwrap();
        std::fs::write(
            src.join("Contents").join("Info.plist"),
            "<dict><key>CFBundleVersion</key><string>1.10.1</string></dict>",
        )
        .unwrap();

        std::env::set_var("VIMEK_IMK_INSTALL_DIR", &dst_dir);
        install_from_source(&src).unwrap();
        assert!(dst_dir
            .join("VIMEK-IME.app/Contents/MacOS/VIMEK-IME")
            .is_file());
        uninstall_interactive().unwrap();
        assert!(!dst_dir.join("VIMEK-IME.app").exists());
        std::env::remove_var("VIMEK_IMK_INSTALL_DIR");
        let _ = std::fs::remove_dir_all(&root);
    }
}

