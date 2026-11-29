# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-11-29

### Added

- A popup: select text, hold Ctrl and tap F twice. An iOS-style card opens near the text with one tab per style, the result, and Copy / Replace. It follows the light and dark theme, Windows animation settings and High Contrast. Turn it off with `[popup] enabled = false`.
- The installer's key page explains in three steps how to get a free Gemini key, with an "Open Google AI Studio" link.

### Changed

- A single Ctrl+F reaches apps up to 0.3 s later, while fixit waits to see whether a second F follows. Terminals and keys sent by other tools are not delayed.
- After a hotkey, fixit now waits up to 3 s (was 1 s) for you to release the keys before copying the selection.
- The hotkeys put your clipboard back right after copying the selection, instead of after pasting the result.

## [0.2.0] - 2026-11-29

### Added

- An installer, `fixit-setup-0.2.0.exe`. It installs fixit for your user only, with no admin prompt. It asks for your Gemini API key, offers "Start fixit when I sign in", adds a Start menu entry, and can be uninstalled from Settings → Apps.
- fixit's own icon on the program, the tray, the Start menu and the installer.
- MIT license.

### Changed

- fixit reads `GEMINI_API_KEY` from your user environment on each hotkey press, so a key set by the installer or with `setx` works at once, with no sign-out.
- Spaces and line endings around the key are trimmed, and a key containing a line break is refused.

## [0.1.0] - 2026-11-29

### Added

- First version, built from source: press a hotkey in any Windows app to fix or rewrite the selected text with Gemini.

[0.3.0]: https://github.com/ttncode/fixit/releases/tag/v0.3.0
[0.2.0]: https://github.com/ttncode/fixit/releases/tag/v0.2.0
[0.1.0]: https://github.com/ttncode/fixit/releases/tag/v0.1.0
