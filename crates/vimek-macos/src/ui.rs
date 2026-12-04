//! macOS platform adapter for the shared VIMEK Control Panel (`vimek_desktop::ui`).

use crate::{ffi, games, ime, insights, ipc, suggest, system, update};
use egui::{Color32, FontData, FontDefinitions, FontFamily, RichText, Ui};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use vimek_desktop::settings::{Hotkey, ModifierLabels, Settings};
use vimek_desktop::ui::{
    primary_button, ImeCopy, ImeUiStatus, NativeStatus, ReleaseInfo, SystemCardCtx, UiPlatform,
    SEMIBOLD,
};

struct MacUiPlatform;

impl UiPlatform for MacUiPlatform {
    fn modifier_labels(&self) -> ModifierLabels {
        ModifierLabels::MACOS
    }

    fn hotkey_presets(&self) -> (&'static str, &'static str) {
        ("Control + Option", "Control + Shift")
    }

    fn language_hint(&self, hotkey: Hotkey) -> String {
        format!(
            "Bấm {} hoặc biểu tượng V/E trên thanh menu để chuyển.",
            hotkey.label_with(ModifierLabels::MACOS)
        )
    }

    fn about_subtitle(&self) -> &'static str {
        "Bộ gõ tiếng Việt cho macOS, viết bằng Rust."
    }

    fn is_dark(&self) -> bool {
        if let Some(forced) = std::env::var_os("VIMEK_THEME") {
            return forced == "dark";
        }
        ffi::query_dark_mode()
    }

    fn install_fonts(&self, ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();
        // Prefer Apple SF Pro system UI font, falling back to Supplemental Arial/Helvetica.
        let regular_candidates = [
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ];
        let bold_candidates = [
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        ];
        let regular = regular_candidates
            .iter()
            .find_map(|p| std::fs::read(p).ok());
        let bold = bold_candidates
            .iter()
            .find_map(|p| std::fs::read(p).ok())
            .or_else(|| regular.clone());

        if let Some(data) = regular {
            fonts
                .font_data
                .insert("macos-ui".into(), Arc::new(FontData::from_owned(data)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "macos-ui".into());
        }
        let mut semibold_family = Vec::new();
        if let Some(data) = bold {
            fonts.font_data.insert(
                "macos-ui-semibold".into(),
                Arc::new(FontData::from_owned(data)),
            );
            semibold_family.push("macos-ui-semibold".to_string());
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
        let _ = system::open_url(url);
    }

    fn commit_settings(&self, settings: &Settings) {
        let json = serde_json::to_string(settings).unwrap_or_default();
        if !ipc::send(ipc::Command::Settings, &json) {
            let _ = settings.save();
            let _ = system::set_startup(settings.start_at_login);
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
        suggest::native_status()
    }

    fn server_answers(&self, port: u16) -> bool {
        suggest::server_answers(port)
    }

    fn native_missing_note(&self, shown: &str, more: &str) -> String {
        format!("Thiếu {shown}{more} trong gói VIMEK.app nên gợi ý không chạy. Hãy cài lại bản VIMEK macOS đầy đủ.")
    }

    fn native_failed_note(&self, error: &str) -> String {
        format!(
            "Không chạy được model nên gợi ý không hiện ({error}). Gợi ý AI tích hợp trên Apple Silicon cần macOS 14 trở lên."
        )
    }

    fn native_not_included_note(&self, port: u16) -> String {
        format!("Bản Intel (x64) không kèm model tích hợp (chỉ bản Apple Silicon có ONNX Runtime 1.24+). VIMEK dùng máy chủ gợi ý ở 127.0.0.1:{port} nếu có.")
    }

    fn render_system_card(&self, ui: &mut Ui, ctx: &mut SystemCardCtx<'_>) {
        if ctx.toggle_row(
            ui,
            "Khởi động cùng macOS",
            "Tự mở VIMEK ở thanh menu khi đăng nhập (LaunchAgent).",
            |s| &mut s.start_at_login,
        ) {
            ctx.flash("Đã cập nhật khởi động cùng macOS.");
        }
        ctx.separator(ui);
        let trusted = system::accessibility_trusted(false);
        let amber = Color32::from_rgb(217, 119, 6);
        let note = if trusted {
            "Đã được cấp quyền Trợ năng: móc phím CGEventTap và các phím tắt toàn cục hoạt động bình thường."
        } else {
            "Cần bật VIMEK trong Cài đặt hệ thống > Quyền riêng tư & Bảo mật > Trợ năng (Accessibility) để gõ ở chế độ móc phím."
        };
        let p = *ctx.palette;
        ctx.row(ui, "Quyền Trợ năng (Accessibility)", note, |ui| {
            if trusted {
                ui.label(RichText::new("Đã cấp quyền").color(p.accent));
            } else {
                if ui.add(primary_button("Mở Cài đặt…", &p)).clicked() {
                    let _ = system::accessibility_trusted(true);
                    let _ = system::open_accessibility_settings();
                }
                ui.label(RichText::new("Chưa cấp").color(amber));
            }
        });
        ctx.separator(ui);
        let mut open_ime = false;
        ctx.row(
            ui,
            "Tích hợp IME (InputMethodKit)",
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
            section_title: "Tích hợp IME (InputMethodKit)",
            card_description: "Tuỳ chọn chạy như nguồn nhập liệu chuẩn của macOS (InputMethodKit trong ~/Library/Input Methods) thay cho móc phím: hiển thị từ đang gõ ngay tại con trỏ (không lỗi gợi ý thanh địa chỉ) và lấy toạ độ con trỏ chính xác cho bảng gợi ý AI.",
            missing_note_prefix: "Thiếu gói",
            not_installed_note: "Chưa cài vào ~/Library/Input Methods/VIMEK-IME.app (không cần quyền quản trị).",
            outdated_note: "Gói VIMEK-IME.app trong VIMEK.app mới hơn bản đang cài trong ~/Library/Input Methods.",
            unsigned_warning: Some("Lưu ý khi cài lần đầu hoặc chưa ký Developer ID: nếu macOS chưa hiện VIMEK trong danh sách nguồn gõ ngay, hãy mở Cài đặt hệ thống > Bàn phím > Nguồn nhập liệu > Sửa > thêm Tiếng Việt > VIMEK (hoặc đăng xuất rồi đăng nhập lại một lần)."),
            busy_note: "Đang cập nhật nguồn nhập liệu macOS…",
            enable_title: "Bật xử lý qua IME (InputMethodKit)",
            enable_desc: "Khi đang chọn nguồn gõ VIMEK trên macOS (Control + Space / Globe), xử lý soạn thảo trực tiếp qua InputMethodKit.",
            underline_title: "Gạch chân từ đang gõ",
            underline_desc: "Hiển thị gạch chân dưới từ tiếng Việt đang soạn trong chế độ IME.",
            fallback_title: "Tự dùng móc phím khi ứng dụng không hỗ trợ IME",
            fallback_desc: "Nếu game hoặc ứng dụng không kết nối InputMethodKit, VIMEK tự chuyển về móc phím CGEventTap.",
            activate_button: "Chuyển sang VIMEK IME",
            installed_flash: "Đã cài đặt và bật tích hợp IME (InputMethodKit).",
            uninstalled_flash: "Đã gỡ cài đặt tích hợp IME (InputMethodKit).",
            activated_flash: "Đã chuyển sang nguồn gõ VIMEK IME.",
            summary_missing: "Thiếu gói IME",
            summary_outdated: "Có bản IME mới",
        }
    }

    fn ime_status(&self) -> ImeUiStatus {
        match ime::register::status() {
            ime::ImeStatus::MissingBundle => {
                ImeUiStatus::MissingFiles(vec!["VIMEK-IME.app".to_string()])
            }
            ime::ImeStatus::NotInstalled => ImeUiStatus::NotInstalled,
            ime::ImeStatus::Outdated => ImeUiStatus::Outdated,
            ime::ImeStatus::Installed {
                enabled_in_tis,
                active_profile,
                signed,
            } => {
                let detail_note = if enabled_in_tis {
                    "Đã cài trong ~/Library/Input Methods/VIMEK-IME.app và đã bật trong Nguồn nhập liệu."
                        .to_string()
                } else {
                    "Đã cài trong ~/Library/Input Methods/VIMEK-IME.app. Hãy bật VIMEK trong Cài đặt hệ thống > Bàn phím > Nguồn nhập liệu."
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
        "Thanh địa chỉ Safari, Chrome, Edge, Arc, Firefox và Spotlight tự điền phần còn lại; VIMEK xoá phần gợi ý đó trước khi sửa chữ."
    }

    fn only_english_layout_description(&self) -> &'static str {
        "Để nguyên phím khi macOS đang dùng bộ gõ của ngôn ngữ khác (Nhật, Trung, Hàn…)."
    }

    fn known_games(&self) -> &'static [&'static str] {
        games::KNOWN
    }

    fn known_games_summary(&self) -> String {
        format!(
            "{} game macOS phổ biến: LoL, Dota 2, WoW, Roblox, Minecraft, BG3, Terraria…",
            games::KNOWN.len()
        )
    }

    fn game_mode_description(&self) -> &'static str {
        "Game luôn nhận đúng phím bạn bấm (W, A, S, D… để di chuyển), VIMEK sửa chữ ngay sau đó nên khung chat trong game vẫn gõ được tiếng Việt: w → ư, dduwowngf → đường. Giữ phím (chạy) thì phím đi thẳng, không đổi chữ. Gợi ý AI chỉ hiện khi đang chat (sau khi bấm Enter hoặc /)."
    }

    fn app_input_hint(&self, games_mode: bool) -> &'static str {
        if games_mode {
            "Bundle ID hoặc tên game, ví dụ com.roblox.RobloxPlayer"
        } else {
            "Bundle ID hoặc tên ứng dụng, ví dụ com.microsoft.VSCode"
        }
    }

    fn normalize_app_entry(&self, raw: &str) -> String {
        games::normalize_entry(raw)
    }

    fn can_pick_app(&self) -> bool {
        true
    }

    fn pick_app_entry(&self) -> Option<String> {
        let picked = rfd::FileDialog::new()
            .set_directory("/Applications")
            .add_filter("Ứng dụng macOS", &["app"])
            .pick_file()?;
        system::bundle_id_from_app_path(&picked).or_else(|| {
            picked
                .file_stem()
                .and_then(|s| s.to_str())
                .map(games::normalize_entry)
        })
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
        update::current_version()
    }

    fn update_check(&self) -> Result<Option<ReleaseInfo>, String> {
        update::check()
    }

    fn update_download_and_install(
        &self,
        release: &ReleaseInfo,
        progress: &Arc<AtomicU64>,
    ) -> Result<PathBuf, String> {
        update::download_and_install(release, progress)
    }

    fn update_start(&self, target: &Path) -> Result<(), String> {
        update::start(target)
    }
}

pub fn run(page: String) -> i32 {
    let Some(_lock) = ipc::InstanceLock::try_acquire(&ipc::settings_lock_path()) else {
        ffi::activate_settings_window();
        return 0;
    };
    ffi::app_init(false);
    vimek_desktop::ui::run(Arc::new(MacUiPlatform), page)
}
