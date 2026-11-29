# fixit

![Release](https://img.shields.io/github/v/release/ttncode/fixit) ![Platform: Windows 10 1803+](https://img.shields.io/badge/platform-Windows%2010%201803%2B-0078D6) ![Rust edition 2024](https://img.shields.io/badge/rust-edition%202024-orange)

Select text in any Windows app, press a hotkey, and fixit replaces it with a grammar-fixed or rewritten version from Gemini. The style depends on the hotkey and on the app in front. It is for people writing in English as a second language who want correct sentences without pasting into a chat.

**Status: early.** The hotkeys have been used on one Windows 11 PC. The Ctrl+F F popup and the in-app update have not been checked on a real PC yet, so the [manual checklist](docs/design.md#manual-test-checklist) is still open.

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

1. Download `fixit-setup-<version>.exe` from the [latest release](https://github.com/ttncode/fixit/releases/latest). A portable `fixit-<version>-windows-x64.zip` is there too.
2. Run it. The installer is not signed, so Windows SmartScreen may say "Windows protected your PC": choose **More info**, then **Run anyway**. No admin rights are needed.
3. Paste your Gemini API key when setup asks for it. The page shows how to get one in three steps, with an **Open Google AI Studio** link. Leave **Start fixit when I sign in** ticked if you want it at every sign-in.
4. Finish setup. fixit starts in the notification area. Click its icon for the menu: the version, **Open config**, **Check for updates**, **Start with Windows**, **Help** and **Quit fixit**.

On the free tier, Google may use what you send to improve its products, and people may read it. Never select passwords, tokens or confidential text.

To change the key later, run setup again, or run `setx GEMINI_API_KEY "<your key>"`: fixit reads it on the next hotkey press. The optional `GEMINI_MODEL` (default `gemini-flash-lite-latest`) is read only when fixit starts.

## Update

fixit checks for a new version once a day without interrupting you. When one is out, the tray menu shows **Install fixit <version>…**; otherwise choose **Check for updates**. fixit downloads the installer, checks that it is signed with fixit's release key, installs it and starts again. It refuses an installer without that signature.

If the update fails, the message says why. You can always download the newest installer from the [latest release](https://github.com/ttncode/fixit/releases/latest) and run it over the old version: your config and key are kept.

## Uninstall

Uninstall from **Settings → Apps → fixit**. It removes the program and the sign-in entry, and keeps your config (`%APPDATA%\fixit`) and your `GEMINI_API_KEY`. To remove those too, delete the `%APPDATA%\fixit` folder and run `reg delete HKCU\Environment /v GEMINI_API_KEY /f`.

## Support

- Something wrong? Use **Help → Report a bug** in the tray menu, or the [bug form](https://github.com/ttncode/fixit/issues/new?template=bug_report.yml). Include the version from the first line of the tray menu.
- Ideas: the [feature form](https://github.com/ttncode/fixit/issues/new?template=feature_request.yml).
- Security problems: report them privately, as [SECURITY.md](SECURITY.md) explains.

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

## Popup

Select text, hold **Ctrl** and tap **F** twice. A card opens near the text and starts rewriting it with the first style. Pick another style from the tabs at the top; each one is fetched once and kept while the card is open.

| Action | Mouse | Keyboard |
|---|---|---|
| Change style | click a tab | Left / Right |
| Copy the result | **Copy** | Ctrl+C |
| Replace the selection | **Replace** | Enter |
| Close | the × button, or click anywhere else | Esc |
| Move between controls | | Tab / Shift+Tab |

The card follows the Windows light or dark theme, uses plain fades when Windows animations are turned off, and uses the system colors in High Contrast.

To spot Ctrl+F F, fixit watches the keyboard with a system-wide hook. It looks only for Ctrl and F, never stores or logs keys, and is off when `enabled = false`. Some security tools flag programs that do this.

**Copy** puts the result in your clipboard like any copy, so it shows in Win+V history and clipboard sync. Replace and the hotkeys do not.

**The trade-off:** to see a second F, fixit holds a single Ctrl+F back for up to 0.3 s before passing it on, so Find opens that much later in every app. Ctrl+F sent by other tools (Chord, AutoHotkey) is never held back, and terminals are left alone. To turn the popup off, set `enabled = false` under `[popup]` in the config.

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
- `[popup]`: `enabled` turns the Ctrl+F F popup on or off; `tabs` lists up to 5 styles, in tab order. Without a `[popup]` section the popup is on and shows the first 5 styles.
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

The modules `json`, `hotkey`, `config`, `gemini`, `guard`, `doubletap`, `layout`, `popup_state` and `style` are pure and tested, and so is the release parsing and signature check in `update`. `rewrite`, `tray`, `autostart`, `hook` and `popup` call Windows and are tested by hand. The checklist is in [docs/design.md](docs/design.md#manual-test-checklist). Also check:

- Switching windows while the request runs: nothing is pasted, and a message appears.
- `fixit fix` from Chord, before the tray app has ever run: the config is created and the rewrite works.
- **Open config** on a PC with no app for `.toml`: Notepad opens.
- A Windows user name with non-ASCII letters (the request file sits in `%TEMP%`).
- With fixit running, `setx GEMINI_API_KEY "<other key>"`: the next hotkey press uses the new key, with no restart.

Popup (Ctrl+F F):

- In Notepad, Chrome, Slack and Antigravity: select text, Ctrl+F F opens the card near the text; each tab shows its result; Copy and Replace work; Esc, × and clicking elsewhere close it.
- A single Ctrl+F still opens Find (slightly later); holding Ctrl+F opens Find once.
- With Chord running: Chord's own chords still work, and Ctrl+F F still opens the card.
- In Windows Terminal: Ctrl+F opens Find at once and no card appears.
- Dark and light theme; Windows "Animation effects" off gives fades only; High Contrast uses system colors.
- Alt+F4 on the card closes it, and Ctrl+F F works again right after.
- In Notepad run as administrator: Ctrl+F opens Find at once and no card appears.
- Ctrl+F then quickly typing a word: Find gets every letter, in order.
- Tab to ×, Copy or Replace and press Space: that control acts. Enter on × closes, never replaces.

Update, once a newer release is published:

- On a PC with the older version, **Check for updates** offers the new one, installs it and fixit starts again showing the new version in its menu.
- **Check for updates** on the newest version says it is the latest; with the network off it says GitHub could not be reached.
- **Help → Report a bug** opens the bug form with the version and Windows filled in.

Installer, on the draft release before publishing it:

- The key page shows the three steps; **Open Google AI Studio** opens https://aistudio.google.com/apikey, and the "Create API key" wording matches the page.
- Fresh install with a key: fixit launches from the last page, and the first hotkey press works without signing out.
- Run setup again and leave the key empty: the existing key is kept.
- Leave the key empty with no key set: a confirmation appears; Back and Cancel write nothing.
- Upgrade while fixit runs: setup replaces `fixit.exe`, and the new version starts.
- **Start fixit when I sign in**: fixit starts at the next sign-in.
- Uninstall: fixit, the Start menu entry and the `Run` value are gone, even one written by the tray's **Start with Windows**; `%APPDATA%\fixit` and `GEMINI_API_KEY` remain.
- The icon shows on the installer, `fixit.exe`, the tray and the Start menu.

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

MIT. See [LICENSE](LICENSE).
