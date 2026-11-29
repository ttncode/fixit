# 20261129-popup-ctrl-f-f-ios-style — fixit 0.3.0 Ctrl+F F popup

## Change
- Added: select text, hold Ctrl and tap F twice, and an iOS-style card opens near the text with one tab per style, the result, and Copy / Replace.
- Added: the installer's key page shows three steps to get a Gemini key, with an "Open Google AI Studio" link.
- Changed: a single Ctrl+F reaches apps up to 0.3 s later; the hotkeys wait up to 3 s (was 1 s) for keys to be released.

## Before release
- [x] `cargo test` passes (88 tests) and `cargo check --target x86_64-pc-windows-gnu` is clean, run by `kiln verify` in this session (checked)
- [x] No migration; a 0.2.0 config without `[popup]` gets the popup on with its first 5 styles, by the user's decision (checked)
- [ ] The pull request's CI run on windows-latest is green and its artifact holds `fixit-setup-0.3.0.exe` (confirm)
- [ ] On your PC, the CI installer passes the Popup checklist in README.md "Development": Notepad, Chrome, Slack, Antigravity, Chord running, Windows Terminal, an admin Notepad, Alt+F4, dark/light theme (confirm)
- [ ] The installer key page shows the three steps and the link opens https://aistudio.google.com/apikey (confirm)

## Release steps
1. Merge the pull request.
2. Tag the merge on `main` and push the tag: `git tag v0.3.0 origin/main` then `git push origin v0.3.0`. CI builds the draft release.
3. Download `fixit-setup-0.3.0.exe` from the draft and install it over 0.2.0.
4. Publish the draft on GitHub.

## After release
- [ ] The release page shows `fixit-setup-0.3.0.exe`, the zip and `SHA256SUMS.txt` (confirm)
- [ ] After the upgrade, Ctrl+F F opens the card and Ctrl+Alt+G still fixes text (confirm)

## Rollback
- Trigger: typing lags, Ctrl+F stops reaching apps, or the card leaves fixit stuck.
- Quick relief without a reinstall: set `enabled = false` under `[popup]` in `%APPDATA%\fixit\config.toml`; fixit reloads it within 2 s and removes the hook.
- Steps: delete the v0.3.0 release and tag; revert the merge commit; reinstall `fixit-setup-0.2.0.exe` over it.
- Time: a few minutes (confirm)
- Nothing destructive: the config gains no required keys, and 0.2.0 ignores `[popup]`.
