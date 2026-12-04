use super::*;
use std::{
    collections::BTreeMap,
    fs,
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct TempTree(PathBuf);

impl TempTree {
    fn new(label: &str) -> Self {
        loop {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let path = std::env::temp_dir().join(format!(
                "vimek-update-spec-{label}-{}-{nanos}-{id}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create {}: {error}", path.display()),
            }
        }
    }

    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        // Test files are writable; all exclusive Windows handles are scoped inside this guard.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, directory: &Path, result: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, result);
            } else {
                result.insert(path.strip_prefix(root).unwrap().to_owned(), fs::read(&path).unwrap());
            }
        }
    }
    let mut result = BTreeMap::new();
    visit(root, root, &mut result);
    result
}

fn backup_name(relative: &str) -> PathBuf {
    let mut name = PathBuf::from(relative).into_os_string();
    name.push(".vimek-old");
    PathBuf::from(name)
}

fn zip_name(version: &str) -> String {
    format!("VIMEK-{version}-Windows-{}.zip", platform())
}

fn release_json(tag: &str, version: &str) -> serde_json::Value {
    serde_json::json!({
        "tag_name": tag,
        "draft": false,
        "prerelease": false,
        "html_url": "https://github.com/dinhgia2106/VIMEK/releases/tag/test",
        "assets": [
            {
                "name": zip_name(version),
                "browser_download_url": "https://github.com/dinhgia2106/VIMEK/releases/download/test/package.zip",
                "size": 9876543210_u64
            },
            {
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/dinhgia2106/VIMEK/releases/download/test/SHA256SUMS.txt",
                "size": 144
            }
        ]
    })
}

fn parsed_release(value: &serde_json::Value) -> Option<Release> {
    parse_release(&serde_json::to_vec(value).unwrap())
}

#[test]
fn release_platform_matches_the_compiled_pointer_width() {
    #[cfg(target_pointer_width = "64")]
    assert_eq!(platform(), "x64");
    #[cfg(target_pointer_width = "32")]
    assert_eq!(platform(), "x86");
}

#[test]
fn version_core_components_take_precedence_over_lower_components_and_rc() {
    for (candidate, current) in [
        ("2.0.0-rc.1", "1.999.999"),
        ("1.3.0-rc.1", "1.2.999"),
        ("1.2.10", "1.2.9"),
        ("1.2.10-rc.1", "1.2.9"),
    ] {
        assert!(is_newer(candidate, current), "{candidate} should be newer than {current}");
        assert!(!is_newer(current, candidate), "{current} should not be newer than {candidate}");
    }
}

#[test]
fn equal_versions_and_optional_v_prefix_never_offer_an_update() {
    for (candidate, current) in [
        ("1.2.3", "1.2.3"),
        ("v1.2.3", "1.2.3"),
        ("1.2.3", "v1.2.3"),
        ("v1.2.3-rc.12", "1.2.3-rc.12"),
        ("1.2.3-rc.12", "v1.2.3-rc.12"),
    ] {
        assert!(!is_newer(candidate, current), "equal pair {candidate:?}, {current:?}");
    }
}

#[test]
fn invalid_candidate_or_current_version_never_offers_an_update() {
    let mut failures = Vec::new();
    for invalid in [
        "", "garbage", "1.2", "1.2.3.4", "1.x.3", "v", "vv1.2.3",
        "1.2.3-rc.", "1.2.3-rc.x", "1.2.3-rc.-1", "1.2.3-rc.1.2",
    ] {
        let as_candidate = is_newer(invalid, "0.0.1");
        let as_current = is_newer("99.0.0", invalid);
        if as_candidate || as_current {
            failures.push(format!(
                "invalid version {invalid:?}: observed is_newer(invalid, 0.0.1)={as_candidate}, \
                 is_newer(99.0.0, invalid)={as_current}; required false for both"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn releases_accept_optional_v_and_rc_tags_and_preserve_all_exposed_fields() {
    for (tag, version) in [("12.34.56", "12.34.56"), ("v12.34.56-rc.7", "12.34.56-rc.7")] {
        let release = parsed_release(&release_json(tag, version)).expect("valid release");
        assert_eq!(release.version, version);
        assert_eq!(release.zip_name, zip_name(version));
        assert_eq!(release.zip_url, "https://github.com/dinhgia2106/VIMEK/releases/download/test/package.zip");
        assert_eq!(release.zip_size, 9876543210_u64);
        assert_eq!(release.sums_url, "https://github.com/dinhgia2106/VIMEK/releases/download/test/SHA256SUMS.txt");
        assert_eq!(release.page_url, "https://github.com/dinhgia2106/VIMEK/releases/tag/test");
    }
}

#[test]
fn releases_reject_malformed_json_and_invalid_tags() {
    for bytes in [b"{".as_slice(), b"null", b"[]", b"{}"] {
        assert!(parse_release(bytes).is_none(), "unexpected release for {bytes:?}");
    }
    for tag in ["", "v1.2", "v1.2.3.4", "v1.two.3", "v1.2.3-rc.x", "release-1.2.3"] {
        let mut value = release_json("v1.2.3", "1.2.3");
        value["tag_name"] = serde_json::json!(tag);
        assert!(parsed_release(&value).is_none(), "invalid tag {tag:?}");
    }
}

#[test]
fn draft_or_prerelease_releases_are_not_offered() {
    for field in ["draft", "prerelease"] {
        let mut value = release_json("v1.2.3", "1.2.3");
        value[field] = serde_json::json!(true);
        assert!(parsed_release(&value).is_none(), "release marked {field}");
    }
}

#[test]
fn release_requires_both_assets_with_exact_version_platform_and_filename() {
    for missing in [0_usize, 1] {
        let mut value = release_json("v1.2.3", "1.2.3");
        value["assets"].as_array_mut().unwrap().remove(missing);
        assert!(parsed_release(&value).is_none(), "missing asset {missing}");
    }
    let other_platform = if platform() == "x64" { "x86" } else { "x64" };
    for wrong_name in [
        format!("VIMEK-1.2.3-Windows-{other_platform}.zip"),
        zip_name("1.2.4"),
        format!("{}.extra", zip_name("1.2.3")),
        format!("Other-1.2.3-Windows-{}.zip", platform()),
    ] {
        let mut value = release_json("v1.2.3", "1.2.3");
        value["assets"][0]["name"] = serde_json::json!(wrong_name);
        assert!(parsed_release(&value).is_none(), "wrong package name {wrong_name:?}");
    }
    for wrong_name in ["SHA256SUMS", "SHA256SUMS.txt.bak", "nested/SHA256SUMS.txt"] {
        let mut value = release_json("v1.2.3", "1.2.3");
        value["assets"][1]["name"] = serde_json::json!(wrong_name);
        assert!(parsed_release(&value).is_none(), "wrong checksum asset {wrong_name:?}");
    }
}

#[test]
fn either_download_asset_with_non_https_url_rejects_release() {
    for asset in [0_usize, 1] {
        for url in ["http://downloads.example.test/file", "ftp://downloads.example.test/file", "//downloads.example.test/file"] {
            let mut value = release_json("v1.2.3", "1.2.3");
            value["assets"][asset]["browser_download_url"] = serde_json::json!(url);
            assert!(parsed_release(&value).is_none(), "asset {asset} URL {url:?}");
        }
    }
}

#[test]
fn checksum_accepts_uppercase_binary_marker_crlf_and_exact_filename() {
    let upper = "ABCDEF0123456789".repeat(4);
    let other = "1".repeat(64);
    let sums = format!("{other}  package.zip.bak\r\n{upper}  *package.zip\r\n{other}  other.zip\r\n");
    assert_eq!(expected_hash(&sums, "package.zip"), Some(upper.to_lowercase()));
    assert_eq!(expected_hash(&sums, "package"), None);
    assert_eq!(expected_hash(&sums, "PACKAGE.ZIP"), None);
}

#[test]
fn checksum_rejects_bad_hash_length_nonhex_and_missing_filename() {
    for hash in ["a".repeat(63), "b".repeat(65), format!("{}g", "c".repeat(63))] {
        let sums = format!("{hash}  package.zip\n");
        assert_eq!(expected_hash(&sums, "package.zip"), None, "invalid hash {hash:?}");
    }
    let hash = "d".repeat(64);
    for sums in [hash.clone(), format!("{hash}  \r\n"), format!("{hash}  *\r\n")] {
        assert_eq!(expected_hash(&sums, "package.zip"), None, "missing filename in {sums:?}");
    }
}

#[test]
fn sha256_handles_empty_and_binary_files_and_missing_path() {
    let temp = TempTree::new("hash");
    put(&temp.0, "empty", b"");
    put(&temp.0, "binary", &[0, 255, 128, 1]);
    assert_eq!(sha256_file(&temp.0.join("empty")).as_deref(), Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
    assert_eq!(sha256_file(&temp.0.join("binary")).as_deref(), Some("6509423fd9da5c225d2f8619ffae394b40f9f7686fee55a38c54b1424ac65f46"));
    assert_eq!(sha256_file(&temp.0.join("missing")), None);
}

#[test]
fn nested_install_replaces_every_file_backs_up_each_and_retains_unrelated_files() {
    let temp = TempTree::new("nested-install");
    let package = temp.dir("package");
    let installed = temp.dir("installed");
    for (name, old, new) in [
        ("VIMEK.exe", b"old exe".as_slice(), b"new exe".as_slice()),
        ("models/core/model.bin", b"old model", b"new model"),
        ("assets/icon.dat", b"old icon", b"new icon"),
    ] {
        put(&installed, name, old);
        put(&package, name, new);
    }
    put(&installed, "models/custom/user.bin", b"keep custom model");
    put(&installed, "settings.json", b"keep settings");
    put(&package, "models/extra/new.bin", b"new extra model");
    put(&package, "docs/help.txt", b"new help");
    let before = files(&installed);
    let package_files = files(&package);
    let mut required = before.clone();
    for (name, bytes) in &package_files {
        if let Some(old) = before.get(name) {
            required.insert(backup_name(name.to_str().unwrap()), old.clone());
        }
        required.insert(name.clone(), bytes.clone());
    }
    assert!(install_files(&package, &installed).is_ok());
    let observed = files(&installed);
    assert_eq!(observed, required, "installed files must match package plus backups and retained files");
    assert!(observed.keys().all(|path| !path.to_string_lossy().ends_with(".vimek-new")), "staged files remain: {observed:?}");

    // A subsequent update must replace stale backups with the immediately preceding files.
    for (name, bytes) in &package_files {
        let mut next = b"second update: ".to_vec();
        next.extend_from_slice(bytes);
        fs::write(package.join(name), next).unwrap();
    }
    let before_second = files(&installed);
    let mut required_second = before_second.clone();
    for (name, bytes) in files(&package) {
        required_second.insert(backup_name(name.to_str().unwrap()), before_second[&name].clone());
        required_second.insert(name, bytes);
    }
    assert!(install_files(&package, &installed).is_ok(), "second installation must succeed with existing backups");
    assert_eq!(files(&installed), required_second, "backups must contain the immediate previous version after another update");
}

#[test]
fn empty_packages_including_only_empty_subdirectories_fail_without_changing_install() {
    for with_subdirectory in [false, true] {
        let temp = TempTree::new("empty-install");
        let package = temp.dir("package");
        let installed = temp.dir("installed");
        if with_subdirectory {
            fs::create_dir_all(package.join("nested/empty")).unwrap();
        }
        put(&installed, "VIMEK.exe", b"unchanged");
        let before = files(&installed);
        let result = install_files(&package, &installed);
        let after = files(&installed);
        assert!(result.is_err() && after == before, "empty package must fail unchanged; result={result:?}, before={before:?}, after={after:?}");
    }
}

#[cfg(windows)]
#[test]
fn exclusive_target_failure_rolls_back_all_replacements_and_new_files() {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    let mut failures = Vec::new();
    // Lock each target in a fresh run: any fixed traversal order must encounter a late failure.
    for locked_name in ["a.exe", "b.dll", "nested/c.bin"] {
        let temp = TempTree::new("rollback");
        let package = temp.dir("package");
        let installed = temp.dir("installed");
        for (name, old, new) in [
            ("a.exe", b"old a".as_slice(), b"new a".as_slice()),
            ("b.dll", b"old b", b"new b"),
            ("nested/c.bin", b"old c", b"new c"),
        ] {
            put(&installed, name, old);
            put(&package, name, new);
        }
        put(&installed, "nested/keep.txt", b"retained");
        put(&installed, "settings.json", b"retained settings");
        put(&package, "00-new.txt", b"new root file");
        put(&package, "nested/00-new.bin", b"new nested file");
        let required = files(&installed);
        let lock = OpenOptions::new().read(true).share_mode(0).open(installed.join(locked_name)).unwrap();
        let result = install_files(&package, &installed);
        drop(lock);
        let observed = files(&installed);
        if result.is_ok() || observed != required || observed.keys().any(|path| path.to_string_lossy().ends_with(".vimek-new")) {
            failures.push(format!("locked {locked_name}: required Err and unchanged files; observed result={result:?}, files={observed:?}; required files={required:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[cfg(windows)]
#[test]
fn write_locked_ime_dll_uses_numbered_backup_and_cleanup_removes_unlocked_backups() {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::{Duration, Instant};
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};

    // clean_up targets the running executable's directory. Use a unique DLL
    // name there and remove only this test's files, including on assertion failure.
    struct InstalledDll {
        directory: PathBuf,
        name: String,
    }
    impl InstalledDll {
        fn backups(&self) -> Vec<PathBuf> {
            let prefix = format!("{}.vimek-old", self.name);
            fs::read_dir(&self.directory).unwrap().map(|entry| entry.unwrap().path())
                .filter(|path| path.file_name().unwrap().to_string_lossy().starts_with(&prefix))
                .collect()
        }
    }
    impl Drop for InstalledDll {
        fn drop(&mut self) {
            for path in self.backups().into_iter().chain([
                self.directory.join(&self.name),
                self.directory.join(format!("{}.vimek-new", self.name)),
            ]) {
                let _ = fs::remove_file(path);
            }
        }
    }

    let temp = TempTree::new("locked-ime-dll");
    let package = temp.dir("package");
    let installed = InstalledDll {
        directory: std::env::current_exe().unwrap().parent().unwrap().to_owned(),
        name: format!("{}.dll", temp.0.file_name().unwrap().to_string_lossy()),
    };
    let target = installed.directory.join(&installed.name);
    let first_backup = installed.directory.join(format!("{}.vimek-old", installed.name));
    put(&installed.directory, &installed.name, b"version one");
    put(&package, &installed.name, b"version two");

    let share = (FILE_SHARE_READ | FILE_SHARE_DELETE).0;
    let original_lock = OpenOptions::new().read(true).share_mode(share).open(&target).unwrap();
    assert!(OpenOptions::new().write(true).share_mode(share).open(&target).is_err(), "handle must deny writes");
    install_files(&package, &installed.directory).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"version two");
    assert_eq!(fs::read(&first_backup).unwrap(), b"version one");
    drop(original_lock);

    // Keep the previous backup undeletable, as can happen when an application
    // still holds the old IME DLL during a second update.
    let backup_lock = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(&first_backup).unwrap();
    let current_lock = OpenOptions::new().read(true).share_mode(share).open(&target).unwrap();
    put(&package, &installed.name, b"version three");
    install_files(&package, &installed.directory).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"version three");
    assert_eq!(fs::read(&first_backup).unwrap(), b"version one");
    let backups = installed.backups();
    assert_eq!(backups.len(), 2, "both prior versions must survive the update");
    let numbered = backups.iter().find(|path| **path != first_backup).unwrap();
    let numbered_name = numbered.file_name().unwrap().to_string_lossy();
    let prefix = format!("{}.vimek-old", installed.name);
    assert!(numbered_name.strip_prefix(&prefix).unwrap().trim_start_matches(['.', '-']).parse::<u32>().is_ok(), "backup must have a numeric suffix: {numbered_name}");
    assert_eq!(fs::read(numbered).unwrap(), b"version two");
    drop(current_lock);
    drop(backup_lock);

    clean_up();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !installed.backups().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(installed.backups().is_empty(), "unlocked DLL backups must be cleaned up");
    assert_eq!(fs::read(&target).unwrap(), b"version three");
    assert!(!installed.directory.join(format!("{}.vimek-new", installed.name)).exists());
}
