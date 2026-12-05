//! Windows platform adapter for the shared VIMEK Control Panel (`vimek_desktop::ui`).

use crate::settings::{Hotkey, ModifierLabels, Settings};
use crate::{ime, insights, ipc, system, theme};
use egui::{FontData, FontDefinitions, FontFamily, Ui};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use vimek_desktop::ui::{
    ImeCopy, ImeUiStatus, NativeStatus, ReleaseInfo, SystemCardCtx, UiPlatform, SEMIBOLD, TITLE,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::GetLastError;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, MB_OK, SW_RESTORE,
    SW_SHOWNORMAL,
};

#[cfg(test)]
pub(crate) use vimek_desktop::ui::{convert_file_on_disk, suggested_output_path};

struct WindowsUiPlatform;

impl UiPlatform for WindowsUiPlatform {
    fn report_startup_error(&self, details: &str) {
        let text = format!(
            "Không mở được cửa sổ VIMEK: máy chưa có trình điều khiển đồ hoạ dùng được              (DirectX 12 hoặc OpenGL). Hãy cập nhật driver card màn hình rồi mở lại.

             VIMEK vẫn chạy ở khay hệ thống.

Chi tiết:
{details}"
        );
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        unsafe {
            MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONERROR);
        }
    }

    fn modifier_labels(&self) -> ModifierLabels {
        ModifierLabels::WINDOWS
    }

    fn hotkey_presets(&self) -> (&'static str, &'static str) {
        ("Ctrl + Alt", "Ctrl + Shift")
    }

    fn language_hint(&self, hotkey: Hotkey) -> String {
        format!(
            "Bấm {} hoặc biểu tượng V/E ở khay hệ thống để chuyển.",
            hotkey.label_with(ModifierLabels::WINDOWS)
        )
    }

    fn about_subtitle(&self) -> &'static str {
        "Bộ gõ tiếng Việt cho Windows, viết bằng Rust."
    }

    fn is_dark(&self) -> bool {
        theme::is_dark()
    }

    fn install_fonts(&self, ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();
        let dir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into())
            .join("Fonts");
        let regular = std::fs::read(dir.join("segoeui.ttf")).ok();
        let bold = std::fs::read(dir.join("seguisb.ttf"))
            .ok()
            .or_else(|| regular.clone());
        if let Some(data) = regular {
            fonts
                .font_data
                .insert("segoe".into(), Arc::new(FontData::from_owned(data)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe".into());
        }
        let mut semibold_family = Vec::new();
        if let Some(data) = bold {
            fonts
                .font_data
                .insert("segoe-semibold".into(), Arc::new(FontData::from_owned(data)));
            semibold_family.push("segoe-semibold".to_string());
        }
        semibold_family.extend(
            fonts
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
        fonts
            .families
            .insert(FontFamily::Name(SEMIBOLD.into()), semibold_family);
        ctx.set_fonts(fonts);
    }

    fn open_url(&self, url: &str) {
        if !url.starts_with("https://") {
            return;
        }
        let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
        unsafe {
            let _ = ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    fn commit_settings(&self, settings: &Settings) {
        let json = serde_json::to_string(settings).unwrap_or_default();
        if !ipc::send(ipc::Command::Settings, &json) {
            let _ = settings.save();
        }
    }

    fn set_language(&self, settings: &Settings, vietnamese: bool) {
        if !ipc::send(ipc::Command::Language, if vietnamese { "1" } else { "0" }) {
            let _ = settings.save();
        }
    }

    fn forget_apps(&self, settings: &Settings) {
        if !ipc::send(ipc::Command::ForgetApps, "") {
            let _ = settings.save();
        }
    }

    fn quit_resident(&self) {
        ipc::send(ipc::Command::Quit, "");
    }

    fn clipboard_text(&self) -> Option<String> {
        system::clipboard_text()
    }

    fn set_clipboard_text(&self, text: &str) -> bool {
        system::set_clipboard_text(text)
    }

    fn native_status(&self) -> NativeStatus {
        match crate::suggest::native_status() {
            crate::suggest::NativeStatus::Ready => NativeStatus::Ready,
            crate::suggest::NativeStatus::NotIncluded => NativeStatus::NotIncluded,
            crate::suggest::NativeStatus::Missing(f) => NativeStatus::Missing(f),
            crate::suggest::NativeStatus::Failed(e) => NativeStatus::Failed(e),
        }
    }

    fn server_answers(&self, port: u16) -> bool {
        crate::suggest::server_answers(port)
    }

    fn native_missing_note(&self, shown: &str, more: &str) -> String {
        format!("Thiếu {shown}{more} cạnh VIMEK nên gợi ý không chạy. Hãy giải nén lại cả thư mục từ bản tải về.")
    }

    fn native_failed_note(&self, error: &str) -> String {
        format!(
            "Không chạy được model nên gợi ý không hiện ({error}). Thường do Windows thiếu Microsoft Visual C++ Redistributable (x64): hãy cài bản mới nhất của gói này từ Microsoft rồi mở lại VIMEK."
        )
    }

    fn native_not_included_note(&self, port: u16) -> String {
        format!("Bản này không kèm model (chỉ bản x64 có). VIMEK dùng máy chủ gợi ý ở 127.0.0.1:{port} nếu có.")
    }

    fn render_system_card(&self, ui: &mut Ui, ctx: &mut SystemCardCtx<'_>) {
        if ctx.toggle_row(ui, "Khởi động cùng Windows", "", |s| &mut s.start_with_windows) {
            ctx.flash("Đã cập nhật khởi động cùng Windows.");
        }
        ctx.separator(ui);
        let elevated = system::is_elevated();
        let note = if elevated {
            "Đang chạy với quyền Admin: gõ được trong các ứng dụng chạy với quyền Admin."
        } else {
            "Cần để gõ trong ứng dụng chạy với quyền Admin. Windows sẽ hỏi xác nhận (UAC)."
        };
        ctx.toggle_row(ui, "Chạy với quyền Admin", note, |s| &mut s.run_as_admin);
        ctx.separator(ui);
        let mut open_ime = false;
        ctx.row(
            ui,
            "Tích hợp IME (TSF)",
            &format!("Trạng thái: {}.", ctx.ime_summary),
            |ui| {
                open_ime = ui.button("Thiết lập…").clicked();
            },
        );
        if open_ime {
            ctx.open_ime_page = true;
        }
    }

    fn ime_copy(&self) -> ImeCopy {
        ImeCopy {
            section_title: "Tích hợp IME (TSF)",
            card_description: "Tuỳ chọn chạy như bộ gõ chuẩn của Windows (Text Services Framework) thay cho móc phím: hiển thị từ đang gõ ngay tại con trỏ và nhận vị trí ô gõ trong ứng dụng cũng như khung chat game hỗ trợ IME để đặt bảng gợi ý AI chính xác.",
            missing_note_prefix: "Thiếu tệp",
            not_installed_note: "Chưa đăng ký với Windows. Cần quyền quản trị (UAC) một lần để cài.",
            outdated_note: "Tệp DLL IME trong thư mục VIMEK mới hơn bản đang cài trong Program Files.",
            unsigned_warning: Some("Lưu ý chưa có chứng chỉ ký số: DLL chưa ký chạy tốt trên ứng dụng desktop và game không chặn DLL lạ; các ứng dụng UWP/AppContainer bảo mật cao hoặc game dùng anti-cheat nhân (Vanguard, EAC, BattlEye…) có thể chặn nạp DLL và VIMEK sẽ tự lùi về bộ gõ thường. Khi chơi game có anti-cheat nhân, nên chuyển Win + Space về bàn phím ENG."),
            busy_note: "Đang cập nhật đăng ký Windows IME…",
            enable_title: "Bật xử lý qua IME (TSF)",
            enable_desc: "Khi đang chọn VIMEK IME trong Windows (Win + Space), xử lý gõ trực tiếp qua TSF.",
            underline_title: "Gạch chân từ đang gõ",
            underline_desc: "Hiển thị nét chấm dưới từ tiếng Việt đang soạn trong chế độ IME.",
            fallback_title: "Tự dùng bộ gõ thường khi ứng dụng không tải IME",
            fallback_desc: "Nếu ứng dụng UWP hoặc game chặn DLL chưa ký, VIMEK tự dùng lại móc phím chuẩn.",
            activate_button: "Chuyển sang VIMEK IME",
            installed_flash: "Đã cài đặt và bật tích hợp IME (TSF).",
            uninstalled_flash: "Đã gỡ cài đặt tích hợp IME (TSF).",
            activated_flash: "Đã chuyển sang VIMEK IME.",
            summary_missing: "Thiếu tệp DLL",
            summary_outdated: "Có bản DLL IME mới",
        }
    }

    fn ime_status(&self) -> ImeUiStatus {
        match ime::register::status() {
            ime::ImeStatus::MissingDll(files) => ImeUiStatus::MissingFiles(files),
            ime::ImeStatus::NotInstalled => ImeUiStatus::NotInstalled,
            ime::ImeStatus::PathMismatch {
                registered,
                expected,
            } => ImeUiStatus::PathMismatch {
                registered,
                expected,
            },
            ime::ImeStatus::Outdated => ImeUiStatus::Outdated,
            ime::ImeStatus::Installed {
                wow64_ready,
                active_profile,
                signed,
            } => {
                let detail_note = if wow64_ready {
                    "Đã đăng ký đủ bản 64-bit và 32-bit (WOW64).".to_string()
                } else {
                    "Đã đăng ký bản chính (thiếu bản 32-bit WOW64 cho ứng dụng/game 32-bit)."
                        .to_string()
                };
                ImeUiStatus::Installed {
                    detail_note,
                    active_profile,
                    signed,
                }
            }
        }
    }

    fn ime_install(&self) -> Result<(), String> {
        ime::register::install_interactive()
    }

    fn ime_uninstall(&self) -> Result<(), String> {
        ime::register::uninstall_interactive()
    }

    fn ime_activate(&self) -> Result<(), String> {
        ime::register::activate_vimek_profile()
    }

    fn browser_fix_description(&self) -> &'static str {
        "Thanh địa chỉ Chrome, Edge, Firefox… tự điền phần còn lại; VIMEK xoá phần đó trước khi sửa chữ."
    }

    fn only_english_layout_description(&self) -> &'static str {
        "Để nguyên phím khi Windows đang dùng bàn phím hoặc bộ gõ của ngôn ngữ khác."
    }

    fn known_games(&self) -> &'static [&'static str] {
        crate::games::KNOWN
    }

    fn known_games_summary(&self) -> String {
        format!(
            "{} game có sẵn: LoL, Valorant, CS2, Dota 2, PUBG, Genshin, FC Online…",
            crate::games::KNOWN.len()
        )
    }

    fn game_mode_description(&self) -> &'static str {
        "Game luôn nhận đúng phím bạn bấm (W, A, S, D… để di chuyển), VIMEK sửa chữ ngay sau đó nên khung chat trong game vẫn gõ được tiếng Việt: w → ư, dduwowngf → đường. Giữ phím (chạy) thì phím đi thẳng, không đổi chữ. Gợi ý AI chỉ hiện khi đang chat (sau khi bấm Enter); nếu game để Fullscreen che mất bảng gợi ý, hãy chọn Borderless. Khi bật tuỳ chọn IME (TSF), game hỗ trợ IME sẽ báo vị trí khung chat để bảng gợi ý AI bám sát ô gõ (chế độ IME chỉ soạn khi con trỏ nằm trong ô nhập chữ; lúc di chuyển ngoài ô chat, phím vẫn về hook/game). Với game dùng anti-cheat nhân (Vanguard, EAC, BattlEye…), nên giữ Win + Space ở ENG để dùng bộ gõ thường."
    }

    fn app_input_hint(&self, games: bool) -> &'static str {
        if games {
            "Tên tệp game, ví dụ game.exe"
        } else {
            "Tên tệp, ví dụ code.exe"
        }
    }

    fn normalize_app_entry(&self, raw: &str) -> String {
        let name = raw.trim().to_lowercase();
        if name.is_empty() {
            return String::new();
        }
        if name.ends_with(".exe") {
            name
        } else {
            format!("{name}.exe")
        }
    }

    fn insights_now(&self) -> u64 {
        insights::now()
    }

    fn insights_privacy_url(&self) -> &'static str {
        insights::PRIVACY_URL
    }

    fn insights_flush(&self) {
        ipc::send(ipc::Command::InsightsFlush, "");
    }

    fn insights_preview(&self) -> Option<String> {
        insights::preview()
    }

    fn insights_forget(&self) -> Result<(), String> {
        insights::forget_from_settings()
    }

    fn update_current_version(&self) -> &'static str {
        crate::update::current_version()
    }

    fn update_check(&self) -> Result<Option<ReleaseInfo>, String> {
        crate::update::check().map(|opt| {
            opt.map(|r| ReleaseInfo {
                version: r.version,
                zip_name: r.zip_name,
                zip_url: r.zip_url,
                zip_size: r.zip_size,
                sums_url: r.sums_url,
                page_url: r.page_url,
            })
        })
    }

    fn update_download_and_install(
        &self,
        release: &ReleaseInfo,
        progress: &Arc<AtomicU64>,
    ) -> Result<PathBuf, String> {
        let win_release = crate::update::Release {
            version: release.version.clone(),
            zip_name: release.zip_name.clone(),
            zip_url: release.zip_url.clone(),
            zip_size: release.zip_size,
            sums_url: release.sums_url.clone(),
            page_url: release.page_url.clone(),
        };
        crate::update::download(&win_release, progress)
            .and_then(|files| crate::update::install(&files))
    }

    fn update_start(&self, target: &Path) -> Result<(), String> {
        crate::update::start(target).map_err(|e| e.to_string())
    }
}

pub fn run(page: String) -> i32 {
    unsafe {
        let _mutex = CreateMutexW(None, true, ipc::SETTINGS_MUTEX);
        if GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            if let Ok(window) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
            }
            return 0;
        }
    }
    vimek_desktop::ui::run(Arc::new(WindowsUiPlatform), page)
}

#[cfg(test)]
mod independent_file_contract_tests {
    use super::{convert_file_on_disk, suggested_output_path};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use vimek_core::{
        convert::{Case, ConvertOptions},
        Charset,
    };

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "vimek-convert-contract-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            if let Ok(entries) = std::fs::read_dir(&self.0) {
                for entry in entries.flatten() {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    fn options() -> ConvertOptions {
        ConvertOptions {
            case: Case::Keep,
            strip_marks: false,
        }
    }

    #[test]
    fn suggested_paths_keep_the_directory_and_file_extension() {
        for name in [
            "folder/input.txt",
            "folder/input.rtf",
            "folder/file.with.dots.txt",
            "folder/no_extension",
        ] {
            let input = Path::new(name);
            for charset in [
                Charset::Unicode,
                Charset::Tcvn3,
                Charset::VniWindows,
                Charset::Cp1258,
            ] {
                let output = suggested_output_path(input, charset);
                assert_eq!(output.parent(), input.parent());
                assert_eq!(output.extension(), input.extension());
                assert_ne!(output, input);
                assert!(output
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&*input.file_stem().unwrap().to_string_lossy()));
                assert_eq!(suggested_output_path(input, charset), output);
            }
        }
    }

    #[test]
    fn disk_conversion_writes_expected_bytes_and_preserves_the_input() {
        let directory = TestDirectory::new();
        let input = directory.0.join("input.txt");
        let output = suggested_output_path(&input, Charset::Tcvn3);
        std::fs::write(&input, "á à đ").unwrap();
        convert_file_on_disk(&input, &output, Charset::Unicode, Charset::Tcvn3, &options())
            .unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), [0xb8, 0x20, 0xb5, 0x20, 0xae]);
        assert_eq!(std::fs::read_to_string(&input).unwrap(), "á à đ");
    }

    #[test]
    fn disk_conversion_preserves_rtf_formatting() {
        let directory = TestDirectory::new();
        let input = directory.0.join("input.rtf");
        let output = suggested_output_path(&input, Charset::Tcvn3);
        std::fs::write(&input, br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}\b \u225?\b0}").unwrap();
        convert_file_on_disk(&input, &output, Charset::Unicode, Charset::Tcvn3, &options())
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            r"{\rtf1\ansi{\fonttbl{\f0 Arial;}}\b \'b8\b0}"
        );
    }

    #[test]
    fn disk_conversion_can_overwrite_the_input_after_reading_it() {
        let directory = TestDirectory::new();
        let path = directory.0.join("in_place.txt");
        std::fs::write(&path, "á").unwrap();
        convert_file_on_disk(&path, &path, Charset::Unicode, Charset::Tcvn3, &options()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), [0xb8]);
        convert_file_on_disk(&path, &path, Charset::Tcvn3, Charset::Unicode, &options()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "á");
    }

    #[test]
    fn disk_conversion_reports_invalid_encoding_without_overwriting_files() {
        let directory = TestDirectory::new();
        let input = directory.0.join("binary.txt");
        let output = directory.0.join("existing.txt");
        let bytes = b"abc\0def";
        std::fs::write(&input, bytes).unwrap();
        std::fs::write(&output, "keep me").unwrap();
        let error =
            convert_file_on_disk(&input, &output, Charset::Unicode, Charset::Tcvn3, &options())
                .unwrap_err();
        assert!(!error.is_empty());
        assert_eq!(std::fs::read(&input).unwrap(), bytes);
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "keep me");
        assert!(
            convert_file_on_disk(&input, &input, Charset::Unicode, Charset::Tcvn3, &options())
                .is_err()
        );
        assert_eq!(std::fs::read(&input).unwrap(), bytes);
    }

    #[test]
    fn disk_conversion_reports_a_missing_input_without_creating_output() {
        let directory = TestDirectory::new();
        let input = directory.0.join("missing.txt");
        let output = directory.0.join("output.txt");
        let error =
            convert_file_on_disk(&input, &output, Charset::Unicode, Charset::Tcvn3, &options())
                .unwrap_err();
        assert!(!error.is_empty());
        assert!(!output.exists());
    }
}
