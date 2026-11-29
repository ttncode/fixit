# Brief — 20261129-release-fixit-as-desktop-app-ci

## What is asked

On 2026-11-29 the user asked, in their words: "Please release it like a real desktop app." They expect installing to be "install & run this installer `fixit.exe` -> set API key -> done".

- **Who:** the user, on their own Windows PC, and anyone who downloads fixit from the public repo.
- **Success:** a GitHub release has `fixit-setup-<version>.exe`. Running it installs fixit with no admin prompt and asks for the Gemini key; fixit then works with no `setx` and no sign-out. It has an icon, a Start menu entry, an optional "start when I sign in", and an uninstaller.
- **Decided by the user (2026-11-29):** license MIT, like Chord; the key is entered on an installer page; an icon in Chord's style, which allows the build-only crate `embed-resource`.
- **Out of scope:** code signing (no certificate exists), auto-update, winget or scoop, and any change to the rewrite flow itself.

## What I found

- The user's Chord repo (`../chord`) already ships this way, and the pattern carries over:
  - `.github/workflows/release.yml`: on a `v*` tag, a windows-latest runner tests, builds, runs Inno Setup, packages a setup file, a zip and SHA256 sums, and creates a **draft** release from the CHANGELOG section.
  - `installer/chord.iss`: per-user (`PrivilegesRequired=lowest`), `{localappdata}\Programs\chord`, a startup task writing the HKCU `Run` value, launch at the finish, and `taskkill` before upgrade and uninstall.
  - `build.rs`: embeds `assets/chord.rc` (`1 ICON "chord.ico"`) on MSVC only; GNU builds skip it.
  - `assets/make-icon.py`: Pillow draws the icon. Pillow 12.3.0 and DejaVu Sans Bold are installed here.
  - `LICENSE`: MIT, "Copyright (c) 2026 iam-truongtrungnghia".
- fixit reads the key with `std::env::var` at `src/rewrite.rs:250`. A process's environment is fixed when it starts, so a key the installer writes would not reach a running fixit or Explorer until sign-out. Reading `HKCU\Environment` (where `setx` writes) on each press removes that.
- The earlier review found that the key is checked trimmed but sent untrimmed, which is header injection by CR or LF (`20261121…/review.md` #11). This work touches that line.
- The tray uses `IDI_APPLICATION` (`src/tray.rs:201`).
- Nothing can link a Windows `.exe` here (no mingw), so the CI windows runner is the only place the installer can be built and checked. A `pull_request` trigger lets it be built before merge.

## Still unknown

- Whether the installer and app work on a real PC: the user checks the draft release before publishing it.

## Past learnings

none relevant: the project keeps no learnings.

## Classification

**full**: a new subsystem (CI release pipeline, installer, icon) plus a change to how the key is read.
