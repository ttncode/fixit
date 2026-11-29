# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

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

[0.2.0]: https://github.com/ttncode/fixit/releases/tag/v0.2.0
[0.1.0]: https://github.com/ttncode/fixit/releases/tag/v0.1.0
