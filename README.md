# fixit

![Platform: Windows 10 1803+](https://img.shields.io/badge/platform-Windows%2010%201803%2B-0078D6) ![Rust edition 2024](https://img.shields.io/badge/rust-edition%202024-orange)

Select text in any Windows app, press a hotkey, and fixit replaces it with a grammar-fixed or rewritten version from Gemini. The style depends on the hotkey and on the app in front. It is for people writing in English as a second language who want correct sentences without pasting into a chat.

**Status: early.** The installer and `fixit.exe` are built by CI on Windows, but fixit has not yet been checked on a real PC, so the [manual checklist](docs/design.md#manual-test-checklist) is still open.

Design notes and the reasoning behind them: [docs/design.md](docs/design.md).

## How it works

```mermaid
flowchart LR
    A["Hotkey, or<br/>fixit fix"] --> B{"App in front<br/>is a terminal?"}
    B -- yes --> X[Stop]
    B -- no --> C["Save clipboard,<br/>send Ctrl+C"]
    C --> D["curl.exe to Gemini<br/>generateContent"]
    D --> E["Send Ctrl+V,<br/>restore clipboard"]
```

On any error the selected text stays as it was, and a short message appears.

## Requirements

- Windows 10 version 1803 or later, which ships `curl.exe`.
- A Gemini API key. You can get one free in Google AI Studio.

## Install

1. Download `fixit-setup-<version>.exe` from [Releases](https://github.com/ttncode/fixit/releases).
2. Run it. The installer is not signed, so Windows SmartScreen may say "Windows protected your PC": choose **More info**, then **Run anyway**. No admin rights are needed.
3. Paste your Gemini API key when setup asks for it. Tick **Start fixit when I sign in** if you want it at every sign-in.
4. Finish setup. fixit starts in the notification area. Right-click its icon for **Open config**, **Start with Windows** and **Quit**.

On the free tier, Google may use what you send to improve its products, and people may read it. Never select passwords, tokens or confidential text.

To change the key later, run setup again, or run `setx GEMINI_API_KEY "<your key>"`: fixit reads it on the next hotkey press. The optional `GEMINI_MODEL` (default `gemini-flash-lite-latest`) is read only when fixit starts.

Uninstall from **Settings → Apps → fixit**. It keeps your config (`%APPDATA%\fixit`) and your `GEMINI_API_KEY`.

## Use

| Mode | How | Result |
|---|---|---|
| Background | `fixit` (no arguments) | Tray app; config hotkeys work in every app |
| One-shot | `fixit <style>`, e.g. `fixit fix` | One rewrite of the current selection, then exit |

One-shot exit codes: `0` text replaced, `2` nothing selected, `1` error (shown in a message box).

From a [Chord](https://github.com/ttncode/chord) chord file:

```toml
"/gr" = { name = "Fix grammar", shell = "fixit fix" }
```

`Ctrl+Z` in the app should bring the original text back. This is on the manual checklist and not yet checked.

## Config

`%APPDATA%\fixit\config.toml`, created with these defaults on first start:

```toml
[hotkeys]
"ctrl+alt+g" = "fix"
"ctrl+alt+b" = "better"

[styles]
fix          = "Fix grammar and spelling only. Keep my words, tone and formatting. Return only the text."
better       = "Rewrite to sound natural and clear, like a native speaker. Keep the meaning. Return only the text."
casual       = "Rewrite as a short, friendly chat message. Return only the text."
professional = "Rewrite as a polite, professional work message. Return only the text."

# Per app: the same hotkey picks a different style for the app in front
[apps."slack.exe"]
"ctrl+alt+b" = "casual"
[apps."outlook.exe"]
"ctrl+alt+b" = "professional"
```

- Hotkeys: `ctrl`, `alt`, `shift`, `win`, plus one key (`a`–`z`, `0`–`9`, `f1`–`f24`, `space`, `enter`, `tab`, `insert`, `delete`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`, `left`, `right`).
- An `[apps]` hotkey must also be in `[hotkeys]`. It only changes the style.
- Saved changes apply within 2 seconds, without a restart. If the file has an error, fixit keeps the last good config and shows the error.

## Behaviour and limits

- fixit is off in terminals (Windows Terminal, cmd, PowerShell, conhost). There, `Ctrl+C` with nothing selected would stop the running command.
- The result is pasted, never typed, so Vietnamese Telex and other IMEs cannot change it.
- Only clipboard **text** is saved and put back. An image or file on the clipboard is lost after a rewrite.
- With nothing selected, VS Code and its forks (Antigravity) copy the whole current line, and fixit would rewrite and paste that line. Set `"editor.emptySelectionClipboard": false` in their settings. Visual Studio and Notepad++ mark such a copy, and fixit ignores it.
- If you switch to another window while fixit waits for Gemini, nothing is pasted.
- Apps running as administrator do not receive fixit's keys, so nothing happens there.
- fixit keeps its own clipboard writes out of clipboard history (Win+V). The app's own copy of your selection may still appear there.
- The API key reaches `curl.exe` through stdin. It is never in a file, an argument or a log.

## Development

| Task | Command |
|---|---|
| Tests (any OS) | `cargo test` |
| Check the Windows build from Linux/WSL | `cargo check --target x86_64-pc-windows-gnu` |
| Build on Windows | `cargo build --release` (Rust 1.85+; without Visual Studio Build Tools, first `rustup override set stable-x86_64-pc-windows-gnu`, which builds without the icon) |
| Build the installer on Windows | `iscc /DVersion=<version> installer\fixit.iss` (Inno Setup 6), after the release build |
| Redraw the icon | `python3 assets/make-icon.py` (Pillow) |
| Release | Bump `version` in `Cargo.toml`, add the `CHANGELOG.md` section, push tag `v<version>`. CI builds a draft release; test the installer, then publish it. |

Every pull request builds the installer on Windows and keeps it as a workflow artifact.

The modules `json`, `hotkey`, `config`, `gemini` and `guard` are pure and tested. `rewrite`, `tray` and `autostart` call Windows and are tested by hand. The checklist is in [docs/design.md](docs/design.md#manual-test-checklist). Also check:

- Switching windows while the request runs: nothing is pasted, and a message appears.
- `fixit fix` from Chord, before the tray app has ever run: the config is created and the rewrite works.
- **Open config** on a PC with no app for `.toml`: Notepad opens.
- A Windows user name with non-ASCII letters (the request file sits in `%TEMP%`).
- With fixit running, `setx GEMINI_API_KEY "<other key>"`: the next hotkey press uses the new key, with no restart.

Installer, on the draft release before publishing it:

- Fresh install with a key: fixit launches from the last page, and the first hotkey press works without signing out.
- Run setup again and leave the key empty: the existing key is kept.
- Leave the key empty with no key set: a confirmation appears; Back and Cancel write nothing.
- Upgrade while fixit runs: setup replaces `fixit.exe`, and the new version starts.
- **Start fixit when I sign in**: fixit starts at the next sign-in.
- Uninstall: fixit, the Start menu entry and the `Run` value are gone, even one written by the tray's **Start with Windows**; `%APPDATA%\fixit` and `GEMINI_API_KEY` remain.
- The icon shows on the installer, `fixit.exe`, the tray and the Start menu.

## License

MIT. See [LICENSE](LICENSE).
