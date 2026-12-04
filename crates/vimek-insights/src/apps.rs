//! Applications: the category sent with each count, and the ones never collected from.

use serde::{Deserialize, Serialize};

/// The kind of application text was typed in, from its executable name only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Chat,
    Browser,
    Office,
    Code,
    Other,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::Chat, Category::Browser, Category::Office, Category::Code, Category::Other];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Chat => "chat",
            Category::Browser => "browser",
            Category::Office => "office",
            Category::Code => "code",
            Category::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

const CHAT: &[&str] = &[
    "zalo.exe", "telegram.exe", "discord.exe", "messenger.exe", "slack.exe", "teams.exe", "ms-teams.exe",
    "skype.exe", "viber.exe", "whatsapp.exe", "signal.exe", "line.exe", "lark.exe", "feishu.exe", "wechat.exe",
    "weixin.exe", "kakaotalk.exe", "element.exe",
    // macOS bundle identifiers and app names
    "com.vng.zalo", "zalo", "ru.keepcoder.telegram", "telegram", "com.hnc.discord", "discord",
    "com.facebook.archon", "com.facebook.archon.developerid", "messenger", "com.tinyspeck.slackmacgap", "slack",
    "com.microsoft.teams", "com.microsoft.teams2", "microsoft teams", "com.skype.skype", "skype",
    "com.viber.osx", "viber", "net.whatsapp.whatsapp", "whatsapp", "org.whispersystems.signal-desktop", "signal",
    "jp.naver.line.mac", "line", "com.electron.lark", "lark", "com.tencent.xinwechat", "wechat",
    "com.kakao.kakaotalkmac", "kakaotalk", "im.riot.app", "element", "com.apple.mobilesms", "messages",
];

const BROWSER: &[&str] = &[
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "opera_gx.exe", "vivaldi.exe",
    "browser.exe", "coccoc.exe", "arc.exe", "zen.exe", "iexplore.exe", "chromium.exe", "librewolf.exe",
    "waterfox.exe", "floorp.exe",
    // macOS bundle identifiers and app names
    "com.apple.safari", "safari", "com.google.chrome", "google chrome", "com.microsoft.edgemac", "microsoft edge",
    "org.mozilla.firefox", "firefox", "com.brave.browser", "brave browser", "com.operasoftware.opera", "opera",
    "com.operasoftware.operagx", "com.vivaldi.vivaldi", "vivaldi", "com.coccoc.coccoc", "coccoc",
    "company.thebrowser.browser", "arc", "app.zen-browser.zen", "zen", "org.chromium.chromium", "chromium",
    "org.mozilla.librewolf", "librewolf", "net.waterfox.waterfox", "waterfox", "org.mozilla.floorp", "floorp",
    "com.kagi.kagimacos", "orion",
];

const OFFICE: &[&str] = &[
    "winword.exe", "excel.exe", "powerpnt.exe", "outlook.exe", "olk.exe", "onenote.exe", "notepad.exe",
    "wordpad.exe", "soffice.bin", "soffice.exe", "swriter.exe", "scalc.exe", "simpress.exe", "wps.exe", "et.exe",
    "wpp.exe", "obsidian.exe", "notion.exe", "evernote.exe", "thunderbird.exe", "acrobat.exe", "acrord32.exe",
    "foxitpdfeditor.exe", "typora.exe", "joplin.exe", "logseq.exe", "mailspring.exe",
    // macOS bundle identifiers and app names
    "com.microsoft.word", "microsoft word", "com.microsoft.excel", "microsoft excel",
    "com.microsoft.powerpoint", "microsoft powerpoint", "com.microsoft.outlook", "microsoft outlook",
    "com.microsoft.onenote.mac", "microsoft onenote", "com.apple.iwork.pages", "pages",
    "com.apple.iwork.numbers", "numbers", "com.apple.iwork.keynote", "keynote",
    "com.apple.notes", "notes", "com.apple.mail", "mail", "com.apple.textedit", "textedit",
    "org.libreoffice.script", "libreoffice", "com.kingsoft.wpsoffice.mac", "wpsoffice",
    "md.obsidian", "obsidian", "notion.id", "notion", "com.evernote.evernote", "evernote",
    "org.mozilla.thunderbird", "thunderbird", "com.adobe.acrobat.pro", "com.adobe.reader",
    "abnerworks.typora", "typora", "net.cozic.joplin-desktop", "joplin", "com.electron.logseq", "logseq",
    "com.mailspring.mailspring", "mailspring",
];

const CODE: &[&str] = &[
    "code.exe", "code - insiders.exe", "cursor.exe", "windsurf.exe", "antigravity.exe", "zed.exe", "devenv.exe",
    "idea64.exe", "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "goland64.exe",
    "phpstorm64.exe", "rustrover64.exe", "datagrip64.exe", "studio64.exe", "sublime_text.exe", "notepad++.exe",
    "windowsterminal.exe", "wt.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe", "nvim-qt.exe",
    "gvim.exe", "emacs.exe", "alacritty.exe", "wezterm-gui.exe",
    // macOS bundle identifiers and app names
    "com.microsoft.vscode", "com.microsoft.vscodeinsiders", "visual studio code", "code",
    "com.todesktop.230313mzl4w4u92", "cursor", "com.exafunction.windsurf", "windsurf",
    "com.google.antigravity", "antigravity", "dev.zed.zed", "zed", "com.apple.dt.xcode", "xcode",
    "com.jetbrains.intellij", "com.jetbrains.intellij.ce", "com.jetbrains.pycharm", "com.jetbrains.pycharm.ce",
    "com.jetbrains.webstorm", "com.jetbrains.rider", "com.jetbrains.clion", "com.jetbrains.goland",
    "com.jetbrains.phpstorm", "com.jetbrains.rustrover", "com.jetbrains.datagrip", "com.google.android.studio",
    "com.sublimetext.4", "com.sublimetext.3", "sublime text", "com.apple.terminal", "terminal",
    "com.googlecode.iterm2", "iterm2", "dev.warp.warp-stable", "warp", "org.alacritty", "io.alacritty",
    "alacritty", "com.github.wez.wezterm", "wezterm", "net.kovidgoyal.kitty", "kitty",
    "com.mitchellh.ghostty", "ghostty", "org.gnu.emacs", "emacs",
];

/// Applications never collected from: password managers, remote desktop and remote shells, and
/// credential / lock screens on Windows and macOS.
pub const BUILTIN_EXCLUDED: &[&str] = &[
    "keepass.exe", "keepassxc.exe", "1password.exe", "bitwarden.exe", "dashlane.exe", "lastpass.exe",
    "enpass.exe", "roboform.exe", "nordpass.exe", "proton pass.exe", "keeper.exe", "mstsc.exe",
    "anydesk.exe", "teamviewer.exe", "ultraviewer.exe", "ultraviewer_desktop.exe", "rustdesk.exe",
    "parsecd.exe", "putty.exe", "kitty.exe", "winscp.exe", "mobaxterm.exe", "termius.exe", "securecrt.exe",
    "credentialuibroker.exe", "consent.exe", "logonui.exe", "lockapp.exe", "vimek.exe", "vimek64.exe", "vimek32.exe",
    // macOS exclusions: password managers, remote desktop/SSH, security dialogs, VIMEK itself
    "com.apple.keychainaccess", "keychain access", "com.apple.passwords", "passwords",
    "com.apple.securityagent", "securityagent", "com.apple.loginwindow", "loginwindow",
    "com.apple.screensharing", "screen sharing", "com.agilebits.onepassword7", "com.1password.1password",
    "1password", "com.bitwarden.desktop", "bitwarden", "org.keepassxc.keepassxc", "keepassxc",
    "com.dashlane.dashlanephonefinal", "dashlane", "com.lastpass.lastpass", "lastpass",
    "in.sinew.enpass-desktop", "enpass", "com.nordpass.macos", "nordpass", "me.proton.pass.electron",
    "proton pass", "com.callpod.keeper", "keeper", "com.microsoft.rdc.macos", "windows app",
    "com.philandro.anydesk", "anydesk", "com.teamviewer.teamviewer", "teamviewer",
    "com.carriez.rustdesk", "rustdesk", "tv.parsec.www", "parsec", "com.termius-dmg.mac", "termius",
    "com.vandyke.securecrt", "securecrt", "net.kovidgoyal.kitty",
    "vn.grazt.vimek", "vn.grazt.vimek.inputmethod", "vimek", "vimek-ime",
];

/// The category of an executable name or bundle identifier (`zalo.exe`, `com.apple.Safari`; a full path is accepted too).
pub fn categorize(exe: &str) -> Category {
    let name = file_name(exe);
    let stripped = name.strip_suffix(".app").unwrap_or(&name);
    let has = |list: &[&str]| {
        list.iter()
            .any(|a| a.eq_ignore_ascii_case(&name) || a.eq_ignore_ascii_case(stripped))
    };
    if has(CHAT) {
        Category::Chat
    } else if has(BROWSER) {
        Category::Browser
    } else if has(OFFICE) {
        Category::Office
    } else if has(CODE) {
        Category::Code
    } else {
        Category::Other
    }
}

/// True when nothing may be collected in `exe`: an unknown (empty) application, a built-in
/// exclusion, or one of `extra` (compared case-insensitively, `.exe` and `.app` optional).
pub fn is_excluded(exe: &str, extra: &[String]) -> bool {
    let name = file_name(exe);
    if name.is_empty() {
        return true;
    }
    // `.exe` and `.app` are optional on either side.
    let bare = |s: &str| -> String {
        let s = s.trim().to_lowercase();
        let s = s.strip_suffix(".exe").unwrap_or(&s);
        s.strip_suffix(".app").unwrap_or(s).to_string()
    };
    let target = bare(&name);
    let same = |a: &str| bare(a) == target;
    BUILTIN_EXCLUDED.iter().any(|a| same(a)) || extra.iter().any(|a| same(a))
}

fn file_name(exe: &str) -> String {
    exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}
