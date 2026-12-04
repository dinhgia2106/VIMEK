# VIMEK

**English** | [Tiếng Việt](README.vi.md)

A Vietnamese input method for Windows and macOS, developed by [GrazT](https://github.com/dinhgia2106).
VIMEK is a single small program written in Rust. It has a compact control panel that follows
your system's light or dark appearance, and makes switching between Vietnamese and English easy.

> VIMEK is in alpha. Feedback and contributions are welcome.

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
- Optional native OS IME integration: Windows TSF and macOS InputMethodKit (see [docs/ime.md](docs/ime.md) and [docs/macos.md](docs/macos.md)).
- High-DPI / Retina and light/dark support.

## Download

Download VIMEK from the [VIMEK website](https://dinhgia2106.github.io/VIMEK/en/)
or [GitHub Releases](https://github.com/dinhgia2106/VIMEK/releases): choose x64 or x86,
extract the whole ZIP, and run VIMEK. Alpha builds are not code-signed yet.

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
See [docs/macos.md](docs/macos.md) for macOS setup, Accessibility permissions, InputMethodKit integration, and building on macOS.

## Build from source

Install [Rust](https://rustup.rs) (MSVC toolchain) and the Visual Studio
**Desktop development with C++** build tools, then:

```powershell
cargo test --workspace
cargo build --release -p vimek-windows   # target/release/VIMEK.exe
./scripts/build-windows.ps1              # tests, then dist/x64/VIMEK64.exe
./scripts/build-windows.ps1 -Platform x86
```

`VIMEK.exe` alone runs the input method (keyboard hook and tray); `VIMEK.exe --settings` opens the
control panel in its own process. The typing engine is `crates/vimek-core`; its behaviour is
specified in [docs/spec/engine.md](docs/spec/engine.md).
Close any running VIMEK instance before building into the same directory.

See [AI suggestion backends](docs/ai-suggestions.md) for the optional native ONNX build,
OmniIME model bundle and local learning from explicit candidate choices.

## Contributing

Bug reports, feature suggestions, and pull requests are welcome.
See [CONTRIBUTING.md (Vietnamese)](CONTRIBUTING.md) to get started.

## Author and license

VIMEK is developed and maintained by **GrazT**. It is independent code and licensed under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md): the source is public, and you may use, change
and share it for any noncommercial purpose (this is not an OSI open-source license).
See [NOTICE.md](NOTICE.md) for third-party acknowledgments.
