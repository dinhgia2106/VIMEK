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
];

const BROWSER: &[&str] = &[
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "opera_gx.exe", "vivaldi.exe",
    "browser.exe", "coccoc.exe", "arc.exe", "zen.exe", "iexplore.exe", "chromium.exe", "librewolf.exe",
    "waterfox.exe", "floorp.exe",
];

const OFFICE: &[&str] = &[
    "winword.exe", "excel.exe", "powerpnt.exe", "outlook.exe", "olk.exe", "onenote.exe", "notepad.exe",
    "wordpad.exe", "soffice.bin", "soffice.exe", "swriter.exe", "scalc.exe", "simpress.exe", "wps.exe", "et.exe",
    "wpp.exe", "obsidian.exe", "notion.exe", "evernote.exe", "thunderbird.exe", "acrobat.exe", "acrord32.exe",
    "foxitpdfeditor.exe", "typora.exe", "joplin.exe", "logseq.exe", "mailspring.exe",
];

const CODE: &[&str] = &[
    "code.exe", "code - insiders.exe", "cursor.exe", "windsurf.exe", "antigravity.exe", "zed.exe", "devenv.exe",
    "idea64.exe", "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "goland64.exe",
    "phpstorm64.exe", "rustrover64.exe", "datagrip64.exe", "studio64.exe", "sublime_text.exe", "notepad++.exe",
    "windowsterminal.exe", "wt.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe", "nvim-qt.exe",
    "gvim.exe", "emacs.exe", "alacritty.exe", "wezterm-gui.exe",
];

/// Applications never collected from: password managers, remote desktop and remote shells, and
/// the Windows credential and lock screens.
pub const BUILTIN_EXCLUDED: &[&str] = &[
    "keepass.exe", "keepassxc.exe", "1password.exe", "bitwarden.exe", "dashlane.exe", "lastpass.exe",
    "enpass.exe", "roboform.exe", "nordpass.exe", "proton pass.exe", "keeper.exe", "mstsc.exe",
    "anydesk.exe", "teamviewer.exe", "ultraviewer.exe", "ultraviewer_desktop.exe", "rustdesk.exe",
    "parsecd.exe", "putty.exe", "kitty.exe", "winscp.exe", "mobaxterm.exe", "termius.exe", "securecrt.exe",
    "credentialuibroker.exe", "consent.exe", "logonui.exe", "lockapp.exe", "vimek.exe", "vimek64.exe", "vimek32.exe",
];

/// The category of an executable name (`zalo.exe`, `Chrome.exe`; a full path is accepted too).
pub fn categorize(exe: &str) -> Category {
    let name = file_name(exe);
    let has = |list: &[&str]| list.iter().any(|a| a.eq_ignore_ascii_case(&name));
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
/// exclusion, or one of `extra` (compared case-insensitively, `.exe` optional).
pub fn is_excluded(exe: &str, extra: &[String]) -> bool {
    let name = file_name(exe);
    if name.is_empty() {
        return true;
    }
    // `.exe` is optional on either side.
    let bare = |s: &str| -> String {
        let s = s.trim().to_lowercase();
        s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
    };
    let target = bare(&name);
    let same = |a: &str| bare(a) == target;
    BUILTIN_EXCLUDED.iter().any(|a| same(a)) || extra.iter().any(|a| same(a))
}

fn file_name(exe: &str) -> String {
    exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}
