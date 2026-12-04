//! Auto-update from GitHub Releases for macOS (`VIMEK-<version>-macOS-{arm64,x64}.zip`).
//!
//! Downloads over HTTPS (`NSURLSession`), verifies SHA-256 against `SHA256SUMS.txt`, extracts
//! via `/usr/bin/ditto -xk` (preserving symlinks, Mach-O permissions, and signatures), stops the
//! resident process, atomically swaps the `.app` bundle (rolling back on failure), updates
//! `~/Library/Input Methods/VIMEK-IME.app` when installed, and launches the new `VIMEK.app`.

use crate::{ipc, state};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use vimek_desktop::sha256::{expected_sha256, is_newer, parse_version, sha256_file};
use vimek_desktop::ui::ReleaseInfo;

pub const LATEST_URL: &str = "https://api.github.com/repos/dinhgia2106/VIMEK/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/dinhgia2106/VIMEK/releases/download/";
const PAGE_PREFIX: &str = "https://github.com/dinhgia2106/VIMEK/releases/";
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(60);

pub fn platform() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Parses GitHub `releases/latest` JSON for a specific macOS architecture (`arm64` or `x64`).
pub fn parse_release_for_platform(json: &[u8], arch: &str) -> Option<ReleaseInfo> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = v["tag_name"].as_str()?;
    let version = version.strip_prefix('v').unwrap_or(version).to_string();
    parse_version(&version)?;
    let zip_name = format!("VIMEK-{version}-macOS-{arch}.zip");
    let assets = v["assets"].as_array()?;
    let asset = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name));
    let zip = asset(&zip_name)?;
    let sums = asset("SHA256SUMS.txt")?;
    let download = |u: &str| u.starts_with(DOWNLOAD_PREFIX).then(|| u.to_string());
    let page = v["html_url"]
        .as_str()
        .filter(|u| u.starts_with(PAGE_PREFIX))
        .unwrap_or("");
    Some(ReleaseInfo {
        zip_url: download(zip["browser_download_url"].as_str()?)?,
        zip_size: zip["size"].as_u64().unwrap_or(0),
        sums_url: download(sums["browser_download_url"].as_str()?)?,
        page_url: page.to_string(),
        zip_name,
        version,
    })
}

pub fn parse_release(json: &[u8]) -> Option<ReleaseInfo> {
    parse_release_for_platform(json, platform())
}

pub fn check() -> Result<Option<ReleaseInfo>, String> {
    let url = if cfg!(debug_assertions) {
        std::env::var("VIMEK_UPDATE_URL")
            .ok()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| LATEST_URL.into())
    } else {
        LATEST_URL.to_string()
    };
    let (status, body) = crate::ffi::http_request(
        "GET",
        &url,
        &[("Accept", "application/vnd.github+json")],
        &[],
        1 << 20,
        15_000,
    )
    .ok_or_else(|| "không kết nối được GitHub".to_string())?;
    if status != 200 {
        return Err(format!("GitHub trả lời mã {status}"));
    }
    let release = parse_release(&body)
        .ok_or_else(|| "không đọc được thông tin bản phát hành macOS".to_string())?;
    Ok(is_newer(&release.version, current_version()).then_some(release))
}

fn latest_cell() -> &'static Mutex<Option<ReleaseInfo>> {
    static LATEST: OnceLock<Mutex<Option<ReleaseInfo>>> = OnceLock::new();
    LATEST.get_or_init(|| Mutex::new(None))
}

pub fn available() -> Option<ReleaseInfo> {
    latest_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn start_checks() {
    let _ = std::thread::Builder::new()
        .name("vimek-update".into())
        .spawn(|| {
            std::thread::sleep(FIRST_CHECK_AFTER);
            loop {
                if state::settings().check_updates {
                    if let Ok(Some(release)) = check() {
                        let mut latest = latest_cell().lock().unwrap_or_else(|e| e.into_inner());
                        if latest.as_ref() != Some(&release) {
                            *latest = Some(release);
                            drop(latest);
                            state::push_event(state::ResidentEvent::UpdateAvailable);
                        }
                    }
                }
                std::thread::sleep(CHECK_EVERY);
            }
        });
}

/// Atomically swaps `target_app` (e.g. `/Applications/VIMEK.app`) with `staged_app` (e.g. from
/// an extracted release), rolling back to the previous bundle if replacing fails.
pub fn swap_app_bundle(target_app: &Path, staged_app: &Path) -> Result<(), String> {
    if !staged_app.is_dir() {
        return Err("bản tải về không chứa VIMEK.app hợp lệ".into());
    }
    let parent = target_app
        .parent()
        .ok_or_else(|| "không xác định được thư mục chứa VIMEK.app".to_string())?;
    let name = target_app
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("VIMEK.app");
    let pid = std::process::id();
    let backup = parent.join(format!(".{name}.vimek-old-{pid}"));
    let _ = std::fs::remove_dir_all(&backup);

    let had_old = target_app.exists();
    if had_old {
        std::fs::rename(target_app, &backup).map_err(|_| {
            "không thể ghi đè VIMEK.app tại vị trí hiện tại (hãy chuyển VIMEK.app vào thư mục Applications)".to_string()
        })?;
    }
    if let Err(e) = std::fs::rename(staged_app, target_app) {
        if had_old {
            let _ = std::fs::rename(&backup, target_app);
        }
        return Err(format!("không cài được bản mới: {e}"));
    }
    if had_old {
        let _ = std::fs::remove_dir_all(&backup);
    }
    Ok(())
}

/// Downloads, SHA-256 verifies, unpacks, and installs `release` over the running `.app` bundle.
pub fn download_and_install(
    release: &ReleaseInfo,
    progress: &AtomicU64,
) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let target_app = crate::system::app_bundle_root(&exe).ok_or_else(|| {
        "chỉ hỗ trợ tự cập nhật khi chạy từ gói VIMEK.app".to_string()
    })?;
    if target_app.to_string_lossy().contains("AppTranslocation") {
        return Err(
            "VIMEK đang chạy trong vùng cách ly (App Translocation): hãy kéo VIMEK.app vào Applications rồi thử lại."
                .into(),
        );
    }

    let (status, sums_bytes) = crate::ffi::http_request(
        "GET",
        &release.sums_url,
        &[],
        &[],
        256 * 1024,
        20_000,
    )
    .ok_or_else(|| "không tải được tệp SHA256SUMS.txt".to_string())?;
    if status != 200 {
        return Err(format!("tải SHA256SUMS.txt lỗi mã {status}"));
    }
    let sums_text = String::from_utf8(sums_bytes)
        .map_err(|_| "tệp SHA256SUMS.txt không hợp lệ".to_string())?;
    let expected = expected_sha256(&sums_text, &release.zip_name)
        .ok_or_else(|| "không tìm thấy mã SHA-256 cho gói macOS trong bản phát hành".to_string())?;

    let stage_root = target_app
        .parent()
        .unwrap_or_else(|| Path::new("/tmp"))
        .join(format!(".vimek-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage_root);
    std::fs::create_dir_all(&stage_root).map_err(|_| {
        "không có quyền ghi vào thư mục chứa VIMEK.app (hãy đặt VIMEK.app trong Applications hoặc ~/Applications)".to_string()
    })?;

    let zip_path = stage_root.join(&release.zip_name);
    if !crate::ffi::http_download(&release.zip_url, &zip_path, progress, 180_000) {
        let _ = std::fs::remove_dir_all(&stage_root);
        return Err("tải gói cập nhật thất bại".into());
    }
    let actual = sha256_file(&zip_path).map_err(|e| {
        let _ = std::fs::remove_dir_all(&stage_root);
        format!("không tính được SHA-256: {e}")
    })?;
    if actual != expected {
        let _ = std::fs::remove_dir_all(&stage_root);
        return Err("mã kiểm tra SHA-256 không khớp".into());
    }

    let unpack_dir = stage_root.join("unpacked");
    std::fs::create_dir_all(&unpack_dir).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("/usr/bin/ditto")
        .args(["-xk", &zip_path.to_string_lossy(), &unpack_dir.to_string_lossy()])
        .status()
        .map_err(|e| format!("không giải nén được gói: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&stage_root);
        return Err("giải nén gói cập nhật thất bại".into());
    }

    let staged_app = unpack_dir.join("VIMEK.app");
    if !staged_app.join("Contents").join("MacOS").join("VIMEK").is_file() {
        let _ = std::fs::remove_dir_all(&stage_root);
        return Err("gói cập nhật thiếu tệp thực thi VIMEK.app".into());
    }

    // Stop the running resident before swapping the bundle.
    ipc::send(ipc::Command::Quit, "");
    for _ in 0..30 {
        if !ipc::send(ipc::Command::InsightsFlush, "") {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let swap_res = swap_app_bundle(&target_app, &staged_app);
    let _ = std::fs::remove_dir_all(&stage_root);
    swap_res?;

    // If InputMethodKit IME was installed, sync the updated VIMEK-IME.app too.
    if crate::system::installed_ime_app_path().is_dir() {
        let _ = crate::ime::register::install_from_bundle(&target_app);
    }

    Ok(target_app)
}

pub fn start(app_bundle: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-n")
        .arg(app_bundle)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("open trả về lỗi".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_arm64_and_x64_release_assets() {
        let json = br#"{
            "tag_name": "v1.11.0",
            "draft": false,
            "prerelease": false,
            "html_url": "https://github.com/dinhgia2106/VIMEK/releases/tag/v1.11.0",
            "assets": [
                {
                    "name": "VIMEK-1.11.0-macOS-arm64.zip",
                    "size": 123456,
                    "browser_download_url": "https://github.com/dinhgia2106/VIMEK/releases/download/v1.11.0/VIMEK-1.11.0-macOS-arm64.zip"
                },
                {
                    "name": "VIMEK-1.11.0-macOS-x64.zip",
                    "size": 65432,
                    "browser_download_url": "https://github.com/dinhgia2106/VIMEK/releases/download/v1.11.0/VIMEK-1.11.0-macOS-x64.zip"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "size": 512,
                    "browser_download_url": "https://github.com/dinhgia2106/VIMEK/releases/download/v1.11.0/SHA256SUMS.txt"
                }
            ]
        }"#;
        let arm = parse_release_for_platform(json, "arm64").unwrap();
        assert_eq!(arm.version, "1.11.0");
        assert_eq!(arm.zip_name, "VIMEK-1.11.0-macOS-arm64.zip");
        let x64 = parse_release_for_platform(json, "x64").unwrap();
        assert_eq!(x64.zip_name, "VIMEK-1.11.0-macOS-x64.zip");
    }

    #[test]
    fn atomic_swap_replaces_bundle_and_cleans_backup() {
        let dir = std::env::temp_dir().join(format!("vimek-mac-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("VIMEK.app");
        let staged = dir.join("staged").join("VIMEK.app");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("ver"), "old").unwrap();
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("ver"), "new").unwrap();

        swap_app_bundle(&target, &staged).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("ver")).unwrap(), "new");
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
