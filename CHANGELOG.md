# Changelog

All notable changes to fixit are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-06

### Added

- After an update that adds features, fixit tells you once which version you now have and offers to open its release notes. Fix-only updates stay quiet.

### Fixed

- The popup tabs now appear in the same order on every PC. If your config has no `[popup]` section, the tabs follow the order of your `[styles]` instead of alphabetical order.

## [0.1.1] - 2026-12-03

### Added

- Drag the popup card by any empty spot; it then stays where you put it.
- **Ctrl+R** in the popup replaces the selection and closes the card, like Enter.

### Changed

- The pointer becomes a hand over the popup's tabs and buttons, and stays an arrow over a button you cannot use yet.

## [0.1.0] - 2026-11-29

### Added

- Select text in any Windows app and press a hotkey to fix or rewrite it with Google Gemini: **Ctrl+Alt+G** fixes grammar and spelling, **Ctrl+Alt+B** makes it read better. The result replaces the selection.
- A popup: select text, hold **Ctrl** and tap **F** twice. A card opens near the text with one tab per style (Fix, Better, Casual, Professional), the result, and **Copy** / **Replace**. It follows the light and dark theme, Windows animation settings and High Contrast. Turn it off with `enabled = false` under `[popup]` in the config.
- Your own styles, hotkeys and per-app styles in `%APPDATA%\fixit\config.toml`. fixit picks up changes within 2 seconds, with no restart.
- An installer, `fixit-setup-0.1.0.exe`. It installs fixit for your user only, with no admin prompt, and asks for your Gemini API key with three steps showing how to get one. It offers **Start fixit when I sign in**, adds a Start menu entry, and uninstalls from Settings → Apps.
- **Check for updates** in the tray menu. fixit also checks once a day without interrupting you. It installs an update only after checking the update's signature.
- The tray menu shows the fixit version, **What's new**, and **Report a bug**, which opens the bug form with your version filled in.

### Known limits

- A single Ctrl+F reaches apps up to 0.3 s later, while fixit waits to see whether a second F follows. Terminals and apps running as administrator are not delayed.
- fixit does nothing in terminals (Windows Terminal, PowerShell, cmd), so it never stops a running command.
- The installer is not code-signed yet: Windows may show *Windows protected your PC*. Click **More info → Run anyway**.

[Unreleased]: https://github.com/ttncode/fixit/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/ttncode/fixit/releases/tag/v0.2.0
[0.1.1]: https://github.com/ttncode/fixit/releases/tag/v0.1.1
[0.1.0]: https://github.com/ttncode/fixit/releases/tag/v0.1.0
