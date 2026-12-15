# VIMEK

**English** | [Tiếng Việt](README.vi.md)

A Vietnamese input method for Windows, macOS, Android and iOS, developed by [GrazT](https://github.com/dinhgia2106).
VIMEK is a single small program written in Rust. It has a compact control panel that follows
your system's light or dark appearance, and makes switching between Vietnamese and English easy.

> VIMEK is in alpha. Feedback is welcome: open an issue on GitHub.

![VIMEK interface](docs/images/dashboard-light.png)

## Features

- Five ways of typing: AI (type without marks, AI suggests them), Telex + AI, VNI + AI, Telex and VNI, with tones placed anywhere in the word.
- Spell checking that leaves English words alone (`windows`, `what` stay as typed).
- Old or modern tone placement (`hòa` / `hoà`), Quick Telex, quick initial and final consonants,
  automatic capital at the start of a sentence.
- Unicode, Unicode combining, CP1258, TCVN3 (ABC) and VNI Windows; text conversion, including
  VIQR, case changes and accent removal, with a clipboard shortcut.
- Text expansion with import and export, per-app input mode memory, and a list of apps that
  always type English.
- Game mode, on by default for popular games and for any game you add: letter keys reach the game as pressed (W/A/S/D move), and VIMEK
  fixes the text right after, so in-game chat still types Vietnamese (`w` → `ư`).
- Switch with **Ctrl+Alt** (Windows) / **Control+Option** (macOS), **Ctrl+Shift** or your own shortcut, or click the V/E icon.
- AI suggestions for text typed without accents or spaces (`xinchao` → `xin chào`), running
  inside VIMEK on your computer (Windows x64 and macOS Apple Silicon).
- Optional native OS IME integration: Windows TSF and macOS InputMethodKit.
- An Android keyboard (Android 8.0 or newer) with the same Telex, VNI, spell checking, shortcuts and
  on-device AI suggestions shown on the suggestion bar, plus emoji, clipboard history and text
  selection tools.
- An iPhone and iPad keyboard (iOS / iPadOS 16 or newer) with Telex, VNI and on-device AI suggestions.
- High-DPI / Retina and light/dark support.

## Download

Download VIMEK for Windows (64-bit) from the [VIMEK website](https://vimek.vn/en/)
or [GitHub Releases](https://github.com/dinhgia2106/VIMEK/releases),
extract the whole ZIP, and run VIMEK. Alpha builds are not code-signed yet.

For Android, download the `Android.apk` file from the same release, install it (allow installing
from your browser or file manager if Android asks), open VIMEK and follow the two setup steps.
The AI suggestion package (about 190 MB) downloads the first time you turn suggestions on.

For iPhone and iPad, get VIMEK on the [App Store](https://apps.apple.com/app/vimek/id6846422658), open
the app and follow the steps to add the keyboard. The AI suggestion package downloads the first time
you turn suggestions on.

## Usage

Open VIMEK: the control panel appears and the **V** (Vietnamese) or **E** (English) icon sits in
the system tray. To avoid conflicts, select the **ENG** keyboard and turn off other Vietnamese
input methods.

The default shortcut is **Ctrl+Alt**: hold Ctrl and press and release Alt to switch; repeat while
holding Ctrl to switch again. Click the tray icon to switch, or right-click it for the menu.

| Input method | Type | Result |
| --- | --- | --- |
| Telex | `Tooi yeeu tieengs Vieetj` | Tôi yêu tiếng Việt |
| VNI | `tie6ng1 Vie6t5` | tiếng Việt |

Settings are stored in `%APPDATA%\VIMEK\settings.json` (Windows) or `~/Library/Application Support/VIMEK/settings.json` (macOS).
VIMEK for macOS is being finished: there is no macOS package yet.

## Feedback

Bug reports and feature suggestions are welcome:
[open an issue](https://github.com/dinhgia2106/VIMEK/issues).

## Author and license

VIMEK is developed and maintained by **GrazT**. It is proprietary software, licensed under the
[VIMEK Software License 1.0](LICENSE.md): free for personal non-commercial use and non-profit
educational or academic research; reverse engineering, decompiling, decrypting, or extracting
components is prohibited. Its source code is not published. Commercial and enterprise users must
contact **grazt@vimek.vn** for a license. The AI suggestion models are also governed by the
**VIMEK Model License 2.0** (in the package, `suggest/licenses/vimek-models.txt`).
See [NOTICE.md](NOTICE.md) for third-party acknowledgments.
