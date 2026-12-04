//! Updates from GitHub Releases. The resident VIMEK checks once a day and tells the person; the
//! settings window downloads the package for this platform, checks its SHA-256 against the
//! release's `SHA256SUMS.txt` and unpacks it, then installs it itself: it closes the resident
//! VIMEK and waits for it to exit, swaps the files in all or nothing (Windows lets a running
//! executable be renamed), and starts the new VIMEK. Nothing is ever run from the download folder.

use crate::{ipc, net, state};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The latest published (non-prerelease) release (`VIMEK_UPDATE_URL` overrides it in debug builds).
pub const LATEST_URL: &str = "https://api.github.com/repos/dinhgia2106/VIMEK/releases/latest";
/// Where release files and pages may come from.
const DOWNLOAD_PREFIX: &str = "https://github.com/dinhgia2106/VIMEK/releases/download/";
const PAGE_PREFIX: &str = "https://github.com/dinhgia2106/VIMEK/releases/";
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(60);
/// Suffixes of the files staged next to, and set aside from, the installed ones.
const NEW: &str = ".vimek-new";
const OLD: &str = ".vimek-old";
/// The folders a package holds besides the files next to VIMEK.
const PACKAGE_FOLDERS: [&str; 2] = ["suggest", "native-licenses"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub zip_name: String,
    pub zip_url: String,
    pub zip_size: u64,
    pub sums_url: String,
    pub page_url: String,
}

pub fn platform() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "x64"
    } else {
        "x86"
    }
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `1.2.3` or `1.2.3-rc.4` as comparable parts.
fn parse_version(v: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let v = v.trim();
    let v = v.strip_prefix('v').unwrap_or(v);
    let (core, pre) = match v.split_once('-') {
        // Prereleases are `rc.N` only (AGENTS.md).
        Some((c, p)) => {
            let n = p.strip_prefix("rc.")?;
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (c, Some(p.to_string()))
        }
        None => (v, None),
    };
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??, pre);
    parts.next().is_none().then_some(version)
}

/// Whether `candidate` is a later version than `current` (a release is later than its
/// prereleases; `rc.10` is later than `rc.9`).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some(a), Some(b)) = (parse_version(candidate), parse_version(current)) else { return false };
    if (a.0, a.1, a.2) != (b.0, b.1, b.2) {
        return (a.0, a.1, a.2) > (b.0, b.1, b.2);
    }
    match (&a.3, &b.3) {
        (None, Some(_)) => true,
        (Some(x), Some(y)) => {
            let num = |s: &str| s.trim_start_matches("rc.").parse::<u64>().unwrap_or(0);
            num(x) > num(y)
        }
        _ => false,
    }
}

/// The release described by GitHub's `releases/latest` JSON, with this platform's package.
pub fn parse_release(json: &[u8]) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = v["tag_name"].as_str()?.to_string();
    let version = version.strip_prefix('v').unwrap_or(&version).to_string();
    parse_version(&version)?;
    let zip_name = format!("VIMEK-{version}-Windows-{}.zip", platform());
    let assets = v["assets"].as_array()?;
    let asset = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name));
    let zip = asset(&zip_name)?;
    let sums = asset("SHA256SUMS.txt")?;
    // Only this repository's release files over HTTPS; the page link only if it is a release page.
    let download = |u: &str| u.starts_with(DOWNLOAD_PREFIX).then(|| u.to_string());
    let page = v["html_url"].as_str().filter(|u| u.starts_with(PAGE_PREFIX)).unwrap_or("");
    Some(Release {
        zip_url: download(zip["browser_download_url"].as_str()?)?,
        zip_size: zip["size"].as_u64().unwrap_or(0),
        sums_url: download(sums["browser_download_url"].as_str()?)?,
        page_url: page.to_string(),
        zip_name,
        version,
    })
}

/// The newer release, if any.
pub fn check() -> Result<Option<Release>, String> {
    let url = if cfg!(debug_assertions) {
        std::env::var("VIMEK_UPDATE_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| LATEST_URL.into())
    } else {
        LATEST_URL.to_string()
    };
    let (status, body) = net::get(&url, "Accept: application/vnd.github+json\r\n", 1 << 20).ok_or("không kết nối được GitHub")?;
    if status != 200 {
        return Err(format!("GitHub trả lời mã {status}"));
    }
    let release = parse_release(&body).ok_or("không đọc được thông tin bản phát hành")?;
    Ok(is_newer(&release.version, current_version()).then_some(release))
}

// ---------------------------------------------------------------- background check (resident)

fn latest_cell() -> &'static Mutex<Option<Release>> {
    static LATEST: OnceLock<Mutex<Option<Release>>> = OnceLock::new();
    LATEST.get_or_init(|| Mutex::new(None))
}

/// The newer release found by the background check.
pub fn available() -> Option<Release> {
    latest_cell().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Checks a minute after start, then once a day, while the setting is on; posts
/// `WM_VIMEK_UPDATE` to the main window when a newer release appears.
pub fn start_checks() {
    let _ = std::thread::Builder::new().name("vimek-update".into()).spawn(|| {
        std::thread::sleep(FIRST_CHECK_AFTER);
        loop {
            if state::settings().check_updates {
                if let Ok(Some(release)) = check() {
                    let mut latest = latest_cell().lock().unwrap_or_else(|e| e.into_inner());
                    if latest.as_ref() != Some(&release) {
                        *latest = Some(release);
                        drop(latest);
                        state::post_main(state::WM_VIMEK_UPDATE, 0);
                    }
                }
            }
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

// ---------------------------------------------------------------- download (settings window)

/// The download folder: inside the install folder (writable, as checked), so where VIMEK needs
/// Admin rights to be replaced, its update cannot be swapped by a process without them either.
fn staging_root() -> PathBuf {
    install_dir().unwrap_or_else(std::env::temp_dir).join(".vimek-update")
}

/// SHA-256 of a file, lowercase hex.
fn sha256_file(path: &Path) -> Option<String> {
    use std::io::Read;
    use windows::Win32::Security::Cryptography::{
        BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    };
    let mut file = std::fs::File::open(path).ok()?;
    unsafe {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        if BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0).is_err() {
            return None;
        }
        let mut buf = vec![0u8; 1 << 20];
        let mut ok = true;
        loop {
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if BCryptHashData(hash, &buf[..n], 0).is_err() {
                        ok = false;
                        break;
                    }
                }
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        let mut digest = [0u8; 32];
        ok &= BCryptFinishHash(hash, &mut digest, 0).is_ok();
        let _ = BCryptDestroyHash(hash);
        ok.then(|| digest.iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// The expected hash of `name` in a `SHA256SUMS.txt` (`<hex>  <name>` lines).
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
    })
}

/// Counts bytes written, for a progress bar.
struct Progress<'a, W> {
    inner: W,
    done: &'a AtomicU64,
}

impl<W: std::io::Write> std::io::Write for Progress<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.done.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The executable in this platform's package.
fn exe_name() -> Option<String> {
    Some(format!("VIMEK{}.exe", if platform() == "x64" { 64 } else { 32 }))
}

/// The folder VIMEK runs from.
fn install_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))
}

/// Whether this process may write in the install folder (not under Program Files without Admin).
fn install_writable(install: &Path) -> bool {
    let probe = install.join(".vimek-write-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Downloads, checks and unpacks `release`; returns the unpacked folder.
pub fn download(release: &Release, done: &AtomicU64) -> Result<PathBuf, String> {
    let install = install_dir().ok_or("không biết thư mục cài")?;
    if !install_writable(&install) {
        return Err("VIMEK nằm trong thư mục cần quyền Admin: bật \"Chạy với quyền Admin\" rồi cập nhật lại".into());
    }
    let dir = staging_root().join(&release.version);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("không tạo được thư mục tạm: {e}"))?;
    let (status, sums) = net::get(&release.sums_url, "", 64 * 1024).ok_or("không tải được SHA256SUMS.txt")?;
    if status != 200 {
        return Err(format!("SHA256SUMS.txt: mã {status}"));
    }
    let expected = expected_hash(&String::from_utf8_lossy(&sums), &release.zip_name).ok_or("SHA256SUMS.txt không có gói này")?;

    let zip = dir.join(&release.zip_name);
    {
        let file = std::fs::File::create(&zip).map_err(|e| format!("không ghi được gói: {e}"))?;
        let mut sink = Progress { inner: std::io::BufWriter::new(file), done };
        let status = net::request("GET", &release.zip_url, "", &[], 2 << 30, &mut sink);
        if status != Some(200) {
            drop(sink);
            let _ = std::fs::remove_file(&zip);
            return Err(status.map_or("tải gói bị gián đoạn".into(), |s| format!("tải gói: mã {s}")));
        }
        std::io::Write::flush(&mut sink).map_err(|e| format!("không ghi được gói: {e}"))?;
    }
    if sha256_file(&zip).as_deref() != Some(expected.as_str()) {
        let _ = std::fs::remove_file(&zip);
        return Err("gói tải về không khớp SHA-256".into());
    }

    let files = dir.join("files");
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let tar = system.join("System32").join("tar.exe");
    let ok = std::process::Command::new(tar)
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&files)
        .creation_flags_no_window()
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return Err("không giải nén được gói".into());
    }
    let exe = exe_name().ok_or("không biết tên VIMEK")?;
    if !files.join(&exe).is_file() {
        return Err(format!("gói không có {exe}"));
    }
    Ok(files)
}

trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
}

impl NoWindow for std::process::Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        self.creation_flags(CREATE_NO_WINDOW)
    }
}

// ---------------------------------------------------------------- install (settings window)

/// Every file under `root`, as paths relative to it.
fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&rel)) else { continue };
        for e in entries.flatten() {
            let path = rel.join(e.file_name());
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() => out.push(path),
                _ => {}
            }
        }
    }
    out
}

fn backup_path_for(target: &Path) -> PathBuf {
    let primary = with_suffix(target, OLD);
    let _ = std::fs::remove_file(&primary);
    if !primary.exists() {
        return primary;
    }
    for i in 1..=64 {
        let alt = with_suffix(target, &format!("{OLD}-{i}"));
        let _ = std::fs::remove_file(&alt);
        if !alt.exists() {
            return alt;
        }
    }
    primary
}

fn is_old_backup(name: &str) -> bool {
    if name.ends_with(OLD) {
        return true;
    }
    name.rsplit_once(OLD)
        .is_some_and(|(_, tail)| tail.strip_prefix('-').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Retries `f` for a while: files of the closing VIMEK stay locked for a moment.
fn retry(mut f: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let start = Instant::now();
    loop {
        match f() {
            Ok(()) => return Ok(()),
            Err(e) if start.elapsed() > Duration::from_secs(15) => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
}

/// Copies every file of `files` into `install`, all or nothing: each file is first copied next to
/// its target, then the targets are set aside and the new files renamed in; any failure puts the
/// old files back.
pub fn install_files(files: &Path, install: &Path) -> Result<(), String> {
    let list = files_under(files);
    if list.is_empty() {
        return Err("gói rỗng".into());
    }
    for rel in &list {
        let target = install.join(rel);
        let staged = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::copy(files.join(rel), with_suffix(&target, NEW)));
        if let Err(e) = staged {
            for r in &list {
                let _ = std::fs::remove_file(with_suffix(&install.join(r), NEW));
            }
            return Err(format!("{}: {e}", target.display()));
        }
    }
    let mut swapped: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let mut failure = None;
    for rel in &list {
        let target = install.join(rel);
        let existed = target.exists();
        let old = existed.then(|| backup_path_for(&target));
        let result = (|| {
            if let Some(old_path) = &old {
                retry(|| std::fs::rename(&target, old_path))?;
            }
            retry(|| std::fs::rename(with_suffix(&target, NEW), &target))
        })();
        match result {
            Ok(()) => swapped.push((target, old)),
            Err(e) => {
                if let Some(old_path) = &old {
                    if !target.exists() {
                        let _ = std::fs::rename(old_path, &target);
                    }
                }
                failure = Some(format!("{}: {e}", target.display()));
                break;
            }
        }
    }
    if let Some(error) = failure {
        let mut restored = true;
        for (target, old) in swapped.iter().rev() {
            restored &= retry(|| std::fs::remove_file(target)).is_ok();
            if let Some(old_path) = old {
                restored &= retry(|| std::fs::rename(old_path, target)).is_ok();
            }
        }
        for rel in &list {
            let _ = std::fs::remove_file(with_suffix(&install.join(rel), NEW));
        }
        if !restored {
            return Err(format!("{error}; không khôi phục được hết tệp cũ, hãy tải lại VIMEK"));
        }
        return Err(error);
    }
    Ok(())
}

/// Whether a resident VIMEK still holds its single-instance mutex (an elevated one included:
/// opening its mutex is then refused, which says it exists all the same).
fn resident_running() -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED};
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, ipc::RESIDENT_MUTEX) } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            true
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// Asks the resident VIMEK to quit and waits until it is gone (its mutex released, its files free).
fn close_resident() -> Result<(), String> {
    if !resident_running() && ipc::resident().is_none() {
        return Ok(());
    }
    ipc::send(ipc::Command::Quit, "");
    let start = Instant::now();
    while resident_running() || ipc::resident().is_some() {
        if start.elapsed() > Duration::from_secs(30) {
            return Err("VIMEK đang chạy không tắt được".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

/// Starts the installed VIMEK (in the background, without opening its settings window).
pub fn start(exe: &Path) -> std::io::Result<()> {
    std::process::Command::new(exe).args(["--replace", "--startup"]).spawn().map(|_| ())
}

/// Installs the unpacked package over the running VIMEK and returns the executable to start.
/// On failure the old files are back and the old VIMEK is started again.
pub fn install(files: &Path) -> Result<PathBuf, String> {
    let install = install_dir().ok_or("không biết thư mục cài")?;
    let exe = install.join(exe_name().ok_or("không biết tên VIMEK")?);
    if let Err(e) = close_resident() {
        return Err(format!("{e}. VIMEK vẫn là bản cũ"));
    }
    match install_files(files, &install) {
        Ok(()) => Ok(exe),
        Err(e) => {
            let _ = start(&exe);
            Err(format!("{e}. VIMEK vẫn là bản cũ"))
        }
    }
}

/// On start, in the background: removes what an update left behind (the files set aside, the
/// unpacked package).
pub fn clean_up() {
    let _ = std::thread::Builder::new().name("vimek-update-clean".into()).spawn(|| {
        let Some(install) = install_dir() else { return };
        let _ = std::fs::remove_dir_all(staging_root());
        // Only where a package puts files: next to VIMEK and in its own folders.
        let mut files: Vec<PathBuf> = std::fs::read_dir(&install)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| PathBuf::from(e.file_name()))
            .collect();
        for folder in PACKAGE_FOLDERS {
            files.extend(files_under(&install.join(folder)).into_iter().map(|rel| Path::new(folder).join(rel)));
        }
        for rel in files {
            let name = rel.to_string_lossy();
            if is_old_backup(&name) || name.ends_with(NEW) {
                let _ = retry(|| std::fs::remove_file(install.join(&rel)));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("1.3.0", "1.2.0"));
        assert!(is_newer("v2.0.0", "1.9.9"));
        assert!(is_newer("1.3.0", "1.3.0-rc.2"));
        assert!(is_newer("1.3.0-rc.10", "1.3.0-rc.9"));
        assert!(!is_newer("1.3.0-rc.1", "1.3.0"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(is_newer("1.10.0", "1.9.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn release_json() {
        let json = format!(
            r#"{{"tag_name":"v9.1.0","draft":false,"prerelease":false,"html_url":"https://github.com/dinhgia2106/VIMEK/releases/tag/v9.1.0",
            "assets":[{{"name":"VIMEK-9.1.0-Windows-{p}.zip","size":123,"browser_download_url":"https://github.com/dinhgia2106/VIMEK/releases/download/v9.1.0/a.zip"}},
                      {{"name":"SHA256SUMS.txt","size":1,"browser_download_url":"https://github.com/dinhgia2106/VIMEK/releases/download/v9.1.0/s.txt"}}]}}"#,
            p = platform()
        );
        let r = parse_release(json.as_bytes()).unwrap();
        assert_eq!((r.version.as_str(), r.zip_size, r.zip_url.as_str()), ("9.1.0", 123, "https://github.com/dinhgia2106/VIMEK/releases/download/v9.1.0/a.zip"));
        assert_eq!(r.page_url, "https://github.com/dinhgia2106/VIMEK/releases/tag/v9.1.0");
        assert!(parse_release(json.replace("\"prerelease\":false", "\"prerelease\":true").as_bytes()).is_none());
        // Files only from this repository's releases; a foreign page link is dropped.
        for other in ["http://github.com/dinhgia2106/VIMEK/releases/download/v9.1.0/a.zip", "https://evil.example/a.zip", "https://github.com/someone/else/releases/download/v9.1.0/a.zip"] {
            assert!(parse_release(json.replace("https://github.com/dinhgia2106/VIMEK/releases/download/v9.1.0/a.zip", other).as_bytes()).is_none(), "{other}");
        }
        let foreign = parse_release(json.replace("https://github.com/dinhgia2106/VIMEK/releases/tag/v9.1.0", "file:///C:/Windows/notepad.exe").as_bytes()).unwrap();
        assert_eq!(foreign.page_url, "");
    }

    #[test]
    fn sums() {
        let h = "a".repeat(64);
        let sums = format!("{h}  VIMEK-1.0.0-Windows-x64.zip\n{}  other.zip\n", "b".repeat(64));
        assert_eq!(expected_hash(&sums, "VIMEK-1.0.0-Windows-x64.zip"), Some(h));
        assert_eq!(expected_hash(&sums, "missing.zip"), None);
    }

    #[test]
    fn sha256_of_a_file() {
        let path = std::env::temp_dir().join(format!("vimek-sha-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(sha256_file(&path).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(path);
    }

    /// The whole path against GitHub: `cargo test -p vimek-windows live_update -- --ignored`
    /// (downloads this platform's package of the latest release).
    #[test]
    #[ignore]
    fn live_update_download() {
        let (status, body) = net::get(LATEST_URL, "Accept: application/vnd.github+json\r\n", 1 << 20).unwrap();
        assert_eq!(status, 200);
        let release = parse_release(&body).expect("latest release has this platform's package");
        let done = AtomicU64::new(0);
        let files = download(&release, &done).unwrap();
        assert_eq!(done.load(Ordering::Relaxed), release.zip_size);
        assert!(files.join(format!("VIMEK{}.exe", if platform() == "x64" { 64 } else { 32 })).is_file());
        let install = staging_root().join("install-test");
        let _ = std::fs::remove_dir_all(&install);
        std::fs::create_dir_all(&install).unwrap();
        install_files(&files, &install).unwrap();
        assert_eq!(files_under(&files).len(), files_under(&install).len());
        let _ = std::fs::remove_dir_all(staging_root());
    }

    #[test]
    fn install_swaps_all_files() {
        let root = std::env::temp_dir().join(format!("vimek-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (files, install) = (root.join("files"), root.join("install"));
        std::fs::create_dir_all(files.join("suggest")).unwrap();
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(files.join("VIMEK64.exe"), "new exe").unwrap();
        std::fs::write(files.join("suggest").join("m.onnx"), "new model").unwrap();
        std::fs::write(install.join("VIMEK64.exe"), "old exe").unwrap();
        std::fs::write(install.join("keep.txt"), "mine").unwrap();
        install_files(&files, &install).unwrap();
        assert_eq!(std::fs::read_to_string(install.join("VIMEK64.exe")).unwrap(), "new exe");
        assert_eq!(std::fs::read_to_string(install.join("suggest").join("m.onnx")).unwrap(), "new model");
        assert_eq!(std::fs::read_to_string(install.join("keep.txt")).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(with_suffix(&install.join("VIMEK64.exe"), OLD)).unwrap(), "old exe");
        assert!(!with_suffix(&install.join("VIMEK64.exe"), NEW).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
#[path = "update_spec_tests.rs"]
mod spec_tests;
