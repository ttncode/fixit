# Spec: fixit desktop release (0.2.0)

## Objective

The release is downloaded, installed and used like any desktop app:

1. Download `fixit-setup-0.2.0.exe` from the GitHub release.
2. Run it: no admin prompt. It shows the MIT license, then asks for the Gemini API key, offers "Start fixit when I sign in", installs, and offers "Launch fixit now".
3. fixit runs in the tray with its own icon, and the hotkeys work at once with the key just entered.
4. **Settings → Apps** uninstalls it.

Acceptance criteria:

1. A `v0.2.0` tag pushed to GitHub creates a **draft** release with these assets:
   - `fixit-setup-0.2.0.exe`
   - `fixit-v0.2.0-windows-x64.zip`
   - `SHA256SUMS.txt`

   The release notes come from the `0.2.0` section of CHANGELOG.md.
2. Every pull request builds the same setup file and zip on windows-latest and keeps them as a workflow artifact. Nothing is released.
3. The key the installer wrote is used on the next hotkey press, with no sign-out and no restart of fixit.
4. `fixit.exe`, the tray, the Start menu entry and the installer show the fixit icon.
5. Uninstalling stops fixit and removes the program, the Start menu entry and the `Run` value. It keeps `%APPDATA%\fixit\config.toml` and the `GEMINI_API_KEY` user variable.

## Key handling

- New pure function `gemini::pick_key(registry: Option<String>, env: Option<String>) -> Result<String, String>`:
  - Each value is trimmed; an empty value counts as missing.
  - The registry value wins over the process environment. The installer and `setx` write the registry, so it is always current; the environment may be stale from before an install.
  - Neither present: `Err("GEMINI_API_KEY is not set")`.
  - The chosen value still contains `\r` or `\n`: `Err("GEMINI_API_KEY contains a line break")`. Otherwise the line would inject a header into curl's stdin.
  - Returns the trimmed key. That value, and only that value, goes into the `x-goog-api-key` header.
- `rewrite.rs` reads `HKCU\Environment` value `GEMINI_API_KEY` with `RegGetValueW` (`RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ`) on each request, then calls `pick_key(registry, env::var)`.

## Icon

- `assets/make-icon.py`, run with `python3 assets/make-icon.py`. It uses Pillow only, with no font. It draws a dark rounded square (the same gradient as Chord) with a thick white check mark as a polygon, and saves `assets/fixit.ico` at 16, 24, 32, 48, 64, 128 and 256 px. The `.ico` is committed.
- `assets/fixit.rc`: `1 ICON "fixit.ico"`.
- `build.rs` follows Chord's: on MSVC only, `embed_resource::compile("assets/fixit.rc", embed_resource::NONE).manifest_optional().unwrap()`. GNU builds skip it and get the default icon.
- `Cargo.toml`: `[build-dependencies] embed-resource = "3"` (approved by the user).
- `tray.rs`: the icon is `LoadIconW(module, PCWSTR(1 as _))`. windows 0.58 has no `MAKEINTRESOURCE`, and `module` is `GetModuleHandleW(None)` converted from `HMODULE` with `.into()`. It falls back to `IDI_APPLICATION` when the resource is absent, as in a GNU build.

## Installer: `installer/fixit.iss` (Inno Setup 6)

It follows `../chord/installer/chord.iss`, with these differences:

- A new `AppId` GUID, fixit names and URLs, `{localappdata}\Programs\fixit`, and output `target\installer\fixit-setup-<Version>.exe`.
- `ChangesEnvironment=yes`, so Explorer and new programs pick up a new variable.
- A **key page** after the license page, built with `CreateInputQueryPage` and one password field, "Gemini API key". It explains where to get a key (Google AI Studio) and that on the free tier Google may read what you send.
  - Leaving it empty keeps any existing value.
  - When no value exists and the field is empty, a Yes/No confirmation ("fixit will not work until you set a key. Continue?") lets the user go on.
  - The Yes/No confirmation runs in `NextButtonClick(CurPageID = KeyPage.ID)`. Whether a value already exists is checked with `RegQueryStringValue(HKCU, 'Environment', 'GEMINI_API_KEY', …)`.
  - The key is written only in `CurStepChanged(CurStep = ssPostInstall)`, never in `NextButtonClick`: that runs again on every Back and Next and before a Cancel. A non-empty value is written with `RegWriteStringValue(HKCU, 'Environment', 'GEMINI_API_KEY', key)`.
  - The key is never passed to `Log()`, so it stays out of the installer log.
  - `/SILENT` installs skip the key page, which is fine: an existing key is kept.
  - The existing key is never shown.
- `[Tasks]` declares `startup`. A `[Registry]` entry with `Flags: uninsdeletevalue; Tasks: startup` writes the `Run` value `fixit` = `"{app}\fixit.exe"`, the same string `autostart::set` writes, as in Chord.
- `[Files]`: `fixit.exe`, `README.md`, `LICENSE`.
- `PrepareToInstall` and `[UninstallRun]` stop fixit with `taskkill /F /IM fixit.exe`. `CurUninstallStepChanged` deletes the `Run` value.
- Chord's silent-update `[Run]` line is dropped: fixit has no updater.

## CI: `.github/workflows/release.yml`

It follows Chord's, with these differences:

- `on: push: tags: ["v*"]` **and** `pull_request`.
- `VERSION` is set from `Cargo.toml` on every event, because the Package step needs it. The tag-match check and `gh release create` run only when `startsWith(github.ref, 'refs/tags/')`; on a pull request, `github.ref_name` is `N/merge`. The artifact upload runs only when `github.event_name == 'pull_request'`.
- Steps: `cargo test --locked`, then `cargo build --release --locked`, then Inno Setup through `choco install innosetup`, then package the setup file, a zip (`fixit.exe`, `README.md`, `LICENSE`, `CHANGELOG.md`) and `SHA256SUMS.txt`.
- On a pull request: `actions/upload-artifact@v4` with `dist/`.
- On a tag: `gh release create … --draft --verify-tag`, with notes from the CHANGELOG section.

## Version, license, docs

- `Cargo.toml` `version = "0.2.0"`, and `Cargo.lock` regenerated locally with network access so it lists `embed-resource` and its dependencies. Otherwise CI's `--locked` fails.
- `LICENSE`: MIT, "Copyright (c) 2026 iam-truongtrungnghia", the same holder as Chord.
- `CHANGELOG.md` in Keep a Changelog form:
  - `## [0.2.0]` with Added (installer with key page, icon, CI release) and Changed (key read fresh from the user environment, trimmed, and line breaks refused);
  - `## [0.1.0]` with the first version.
- README:
  - **Install** (download the setup file, run it, paste the key, done) replaces Setup steps 1–4. Building from source moves to Development.
  - The installer is unsigned, so Windows SmartScreen shows "Windows protected your PC": choose **More info → Run anyway**.
  - The status line is updated: the installer is built by CI and is not yet checked on a real PC until the draft is.
  - License points to `LICENSE`.
  - One line notes that `GEMINI_MODEL` is still read only when fixit starts.

## Testing

- `gemini::pick_key` gets unit tests, written first:
  - the registry wins over the environment;
  - the environment is the fallback;
  - empty or whitespace-only values count as missing;
  - neither present is an error;
  - trimming is applied;
  - an inner `\n` or `\r` is an error.
- The full step stays `cargo test && cargo check --target x86_64-pc-windows-gnu`.
- The PR's windows-latest run is the integration check for `build.rs`, the MSVC link, the `.iss` and the packaging. It must be green before merge.

## Boundaries

- Always: the key only in `HKCU\Environment` and the process; never in a file, log, argv or the installer log.
- Ask first: any crate beyond `toml`, `windows` and `embed-resource`.
- Never: publish the draft release. Publishing is the user's step, after their check. The implementer pushes the `v0.2.0` tag after merge, because the user asked for the release on 2026-11-29; that tag creates only the draft.

## Non-goals

Code signing, auto-update, an in-app key dialog, winget or scoop, ARM64 builds, and changes to the rewrite flow.

## Success Criteria

1. `cargo test` passes, including the `pick_key` tests.
2. The Windows check is clean.
3. The PR's CI run on windows-latest is green and its artifact holds `fixit-setup-0.2.0.exe`.
4. After merge, the `v0.2.0` tag produces the draft release with the three assets.

## Open Questions

None block the build. Whether the installer works on a real PC is for the user to confirm on the draft.
