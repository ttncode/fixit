<div align="center">

<img src="assets/fixit.ico" width="80" alt="fixit logo">

# fixit

**Select text in any Windows app, press a hotkey, and get it back with the grammar fixed or rewritten by Google Gemini.**

[![Release](https://img.shields.io/github/v/release/ttncode/fixit?label=release)](https://github.com/ttncode/fixit/releases/latest)
[![Release workflow](https://github.com/ttncode/fixit/actions/workflows/release.yml/badge.svg)](https://github.com/ttncode/fixit/actions/workflows/release.yml)
[![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4)](#requirements)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[Install](#install) · [Usage](#usage) · [Configuration](#configuration) · [Privacy](#privacy-and-safety) · [Development](#development) · [Changelog](CHANGELOG.md)

</div>

fixit is a small tray app for people who write in English every day and want a second pair of eyes without pasting text into a chat window. It works in the apps you already use (Slack, Discord, Mattermost, Chrome, Notepad, editors) and replaces the selection in place, so `Ctrl+Z` brings the original back.

> **Status:** first release, `0.1.0` (2026-11-29). Windows only. The installer is not code-signed yet.

## Features

- **Two hotkeys out of the box.** `Ctrl+Alt+G` fixes grammar and spelling. `Ctrl+Alt+B` makes the text read better.
- **A popup for choosing.** Select text, hold `Ctrl` and tap `F` twice. A card opens near the text with one tab per style (Fix, Better, Casual, Professional), the result, and **Copy** / **Replace**. It follows light and dark theme, Windows animation settings and High Contrast.
- **Your own styles.** Each style is a plain-language prompt in `config.toml`. Add styles, change hotkeys, and pick a different style per app (for example, casual in Slack, professional in Outlook).
- **Live config.** Saved changes are picked up within 2 seconds, with no restart.
- **One-shot mode for scripts.** `fixit fix` rewrites the current selection once and exits, so launchers and scripts can trigger it.
- **Safe with terminals.** fixit does nothing in Windows Terminal, PowerShell, cmd and console hosts, so it never sends `Ctrl+C` to a running command.
- **Signed self-updates.** **Check for updates** in the tray (and a quiet daily check) installs a new version only after verifying its minisign signature against fixit's release key.

## Requirements

- Windows 10 version 1803 or later, or Windows 11, on x64. fixit calls the Gemini API through the `curl.exe` that ships with Windows.
- A Google Gemini API key. A free key works: get one in [Google AI Studio](https://aistudio.google.com/).

## Install

1. Download `fixit-setup-<version>.exe` from the [latest release](https://github.com/ttncode/fixit/releases/latest).
2. Run it. Windows may show *Windows protected your PC* because the installer is not code-signed: click **More info**, then **Run anyway**.
3. Paste your Gemini API key when the installer asks. It stores the key as the user environment variable `GEMINI_API_KEY`.
4. Optionally tick **Start fixit when I sign in to Windows**, then launch fixit.

The installer is per-user: it installs to `%LOCALAPPDATA%\Programs\fixit`, needs no admin rights, adds a Start menu entry, and uninstalls from **Settings → Apps**. Uninstalling keeps your API key and your config.

<details>
<summary>Portable zip instead of the installer</summary>

Each release also has `fixit-<version>-windows-x64.zip` with `fixit.exe`. Set the key yourself, then run `fixit.exe`:

```powershell
setx GEMINI_API_KEY "<your-gemini-api-key>"
```

`setx` affects programs started after it, so start fixit from a new window or after signing in again.

</details>

<details>
<summary>Verify a download</summary>

Every release asset has a `.minisig` signature and is listed in `SHA256SUMS.txt`. With [minisign](https://jedisct1.github.io/minisign/) installed:

```sh
minisign -Vm fixit-setup-0.1.0.exe -P RWS5msJs3UeFih9J9J+PwfLSwZWgvgoG8Al4XpWEz5/KAM3nKOg2b83P
```

</details>

## Update

fixit checks for a new version once a day and, when it finds one, changes the tray item to **Install fixit <version>…**. Nothing downloads until you choose it. You can also right-click the tray icon and choose **Check for updates** at any time. fixit downloads the installer, checks its signature, installs it and starts again by itself. After a feature update it tells you once and offers the release notes.

If the check fails, the message says why. You can always install the latest release from the [releases page](https://github.com/ttncode/fixit/releases/latest) over the current one: your config and API key stay.

## Uninstall

Open **Settings → Apps → Installed apps**, find **fixit** and choose **Uninstall**. This stops fixit and removes it from the Start menu and from sign-in.

Your data stays, so a reinstall finds it. To remove it too:

- Delete the folder `%APPDATA%\fixit` (your config).
- Delete your API key: `reg delete HKCU\Environment /v GEMINI_API_KEY /f`

## Usage

fixit runs in the notification area. Select text in any app, then:

| Action | Result |
| --- | --- |
| `Ctrl+Alt+G` | Fix grammar and spelling, keep your words and tone. Replaces the selection. |
| `Ctrl+Alt+B` | Rewrite to sound natural and clear. Replaces the selection. |
| Hold `Ctrl`, tap `F` twice | Open the popup: compare styles, then **Copy** or **Replace**. |

In the popup: `Left`/`Right` change style, `Ctrl+C` copies, `Enter` or `Ctrl+R` replaces, `Esc` closes. Drag the card by any empty spot to move it.

If nothing is selected, fixit leaves the text alone. On an error, it shows a short message and the original text stays untouched. Your clipboard is restored after each rewrite.

The tray menu has **Open config**, **Start with Windows**, **Check for updates**, **Help → What's new** and **Help → Report a bug** (opens the bug form with your version filled in), and **Quit fixit**.

### One-shot mode

```powershell
fixit fix
```

`fixit <style>` rewrites the current selection with that style and exits with `0` (replaced), `2` (nothing selected) or `1` (error). Use it from a launcher or a script.

### How a rewrite works

```mermaid
flowchart LR
    A[Hotkey or popup] --> B{Terminal in front?}
    B -- yes --> X[Stop]
    B -- no --> C[Save clipboard, send Ctrl+C]
    C --> D[Send text and style prompt to Gemini]
    D --> E[Paste result with Ctrl+V]
    E --> F[Restore clipboard]
```

fixit pastes the result instead of typing it, so input methods such as Vietnamese Telex do not alter the letters.

## Configuration

fixit creates `%APPDATA%\fixit\config.toml` on first start. Open it from the tray with **Open config**. The default file:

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

# Ctrl+F F: select text, hold Ctrl and tap F twice for the popup
[popup]
enabled = true
tabs = ["fix", "better", "casual", "professional"]
```

- **Hotkeys** combine `ctrl`, `alt`, `shift` and `win` with one key, such as `"ctrl+alt+g"`.
- **Per-app overrides** under `[apps."<exe name>"]` may only reuse hotkeys that are also in `[hotkeys]`.
- **Popup tabs** list up to 5 style names. Set `enabled = false` to turn the popup and its keyboard hook off.

Environment variables:

| Variable | Required | Meaning |
| --- | --- | --- |
| `GEMINI_API_KEY` | Yes | Your Gemini API key. Set by the installer. Never put it in `config.toml`. |
| `GEMINI_MODEL` | No | Gemini model name. Default: `gemini-flash-lite-latest`. |

## Privacy and safety

- fixit sends the text you select, with the style prompt, to the Google Gemini API. The update check contacts GitHub to look up the latest release.
- Under the Gemini free tier, Google may use your content to improve its products and human reviewers may read it. Check the [Gemini API terms](https://aistudio.google.com/docs/terms) before use, and **never run fixit on passwords, tokens or confidential text**.
- Updates are installed only when the installer's minisign signature matches the release key built into fixit.

## Known limits

- A single `Ctrl+F` reaches apps up to 0.3 s later, while fixit waits to see whether a second `F` follows. Terminals and apps running as administrator are not delayed. Turn the popup off to remove the delay.
- fixit does not work in terminals, by design.
- `Ctrl+Alt` acts as `AltGr` on some keyboard layouts. If a hotkey clashes, change it in the config.
- The installer is not code-signed, so SmartScreen warns on first run.

## Development

fixit is a single Rust crate (edition 2024) using the `windows`, `toml` and `minisign-verify` crates. It builds and runs only on Windows.

```powershell
cargo test --locked
cargo build --release --locked
```

The MSVC toolchain embeds the app icon; GNU builds skip it. To build the installer, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DVersion=0.1.0 installer\fixit.iss
```

<details>
<summary>Project layout</summary>

| Path | Role |
| --- | --- |
| `src/main.rs` | Entry point: tray app, or one-shot `fixit <style>` |
| `src/tray.rs` | Tray icon, menu, config reload, update checks |
| `src/rewrite.rs`, `src/gemini.rs` | Copy, call Gemini through `curl.exe`, paste |
| `src/config.rs`, `src/hotkey.rs` | `config.toml` parsing and hotkey registration |
| `src/hook.rs`, `src/doubletap.rs`, `src/popup*.rs` | `Ctrl+F F` detection and the popup card |
| `src/guard.rs` | Terminal block list |
| `src/update.rs` | Release lookup and signature check |
| `installer/fixit.iss` | Inno Setup script |
| `docs/design.md` | Design notes and the reasoning behind them |

</details>

### Manual test checklist

Run before publishing a release:

- [ ] Hotkey fix works in Slack, Mattermost, Discord, Chrome and Notepad.
- [ ] A per-app style override picks the right style.
- [ ] No selection: nothing is pasted and the text is unchanged.
- [ ] Missing `GEMINI_API_KEY`: a clear message.
- [ ] A terminal in front: refused.
- [ ] `Ctrl+Z` restores the original text.
- [ ] Clipboard content is the same before and after.
- [ ] `fixit fix` from a script or launcher works.

Pull requests run the tests and build the installer and portable zip in GitHub Actions. Pushing a `v*` tag also signs the assets and creates a draft release. See [RELEASING.md](RELEASING.md) for the full process.

## Support and security

- Bugs and ideas: [open an issue](https://github.com/ttncode/fixit/issues/new/choose), or use **Help → Report a bug** in the tray.
- Vulnerabilities: report privately as described in [SECURITY.md](SECURITY.md). Only the latest release gets security fixes.

## Credits

The popup's icons are from [Lucide](https://lucide.dev), redrawn as vector shapes: copy and arrow-left-right under the ISC license, check and x (from [Feather](https://feathericons.com)) under the MIT license.

<details>
<summary>License notices</summary>

```
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

```
The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>


## License

[MIT](LICENSE)
